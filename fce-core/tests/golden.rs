//! Conformidade do núcleo de cálculo com os vetores de referência de `referencia/` (origem em docs/VALIDACAO.md):
//! as mesmas entradas precisam dar os mesmos campos, os mesmos textos e números iguais com tolerância relativa de 1e-9.
//! `FCE_REGRAVAR=1 cargo test -p fce-core --test golden` aceita os resultados atuais como referência nova.
#[path = "../../referencia/ler.rs"]
mod referencia;
use serde_json::Value;

const TOL: f64 = 1e-9;

/// Tolerância relativa por campo. A posição do máximo de uma função quase plana (flecha máxima) é mal
/// condicionada: o ruído de arredondamento do `pow`/`sqrt` de cada plataforma a desloca em ~1e-6 cm
/// sem alterar o valor da flecha. A flecha da viga completa é iterada com 48 barras por vão: num balanço curto, mudar o
/// último algarismo da entrada já a move em ~1e-9. Esses campos usam 1e-7; todos os demais, 1e-9.
fn tolerancia(caminho: &str) -> f64 {
    if caminho.starts_with(".vaos[") && caminho.contains("].verif[") { return 1e-8; }   // inclui a da flecha
    if caminho.ends_with("dflx.max.x") || caminho.ends_with("dflx.min.x") || caminho.ends_with(".xai") || caminho.ends_with("contra.x") || (caminho.starts_with(".vaos[") && caminho.contains("].flecha.")) { 1e-7 } else { TOL }
}

fn comparar(esperado: &Value, obtido: &Value, caminho: &str, difs: &mut Vec<String>) {
    match (esperado, obtido) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if a != b && !((a - b).abs() <= tolerancia(caminho) * 1f64.max(a.abs()).max(b.abs())) {
                difs.push(format!("{caminho}: referência = {a}, programa = {b}"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() { difs.push(format!("{caminho}: tamanho referência = {}, programa = {}", a.len(), b.len())); }
            for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() { comparar(x, y, &format!("{caminho}[{i}]"), difs); }
        }
        (Value::Object(a), Value::Object(b)) => {
            // A posição de um extremo cujo valor é ~0 (ex.: flecha máxima nula, igual nas duas pontas) é indeterminada.
            let nulo = |o: &serde_json::Map<String, Value>, k: &str| o.get(k).and_then(|v| v.as_f64()).is_some_and(|v| v.abs() < 1e-9);
            let indeterminado = |k: &str| (k == "x" && nulo(a, "w") && nulo(b, "w")) || (k == "xai" && nulo(a, "ai") && nulo(b, "ai"));
            for (k, x) in a {
                if indeterminado(k) { continue; }
                match b.get(k) {
                    Some(y) => comparar(x, y, &format!("{caminho}.{k}"), difs),
                    None => difs.push(format!("{caminho}.{k}: só na referência")),
                }
            }
            for k in b.keys() { if !a.contains_key(k) { difs.push(format!("{caminho}.{k}: só no programa")); } }
        }
        (a, b) => { if a != b { difs.push(format!("{caminho}: referência = {a}, programa = {b}")); } }
    }
}

/// Roda todos os casos de `api` e exige igualdade com a referência.
fn conferir(api: &str, rodar: impl Fn(&[Value]) -> Value) {
    let mut casos = referencia::ler_casos(api);
    assert!(!casos.is_empty(), "{api}: sem casos");
    let (total, mut falhas, mut recusas) = (casos.len(), Vec::new(), 0usize);
    for (i, c) in casos.iter_mut().enumerate() {
        let args = c["args"].as_array().expect("args");
        let esperado = &c["out"];
        if esperado.get("ok") == Some(&Value::Bool(false)) { recusas += 1; }
        let obtido = rodar(args);
        let mut difs = Vec::new();
        comparar(esperado, &obtido, "", &mut difs);
        if !difs.is_empty() {
            falhas.push(format!("caso {i}: {} diferença(s); primeira: {}\n    entrada: {}", difs.len(), difs[0],
                                serde_json::to_string(&args).unwrap().chars().take(300).collect::<String>()));
            c["out"] = obtido;
        }
    }
    println!("{api}: {total} casos ({recusas} recusados pela validação), {} divergentes", falhas.len());
    if falhas.is_empty() { return; }
    let lista = falhas.iter().take(6).cloned().collect::<Vec<_>>().join("\n  ");
    if referencia::regravar() {
        referencia::gravar_casos(api, &casos);
        println!("{api}: referência regravada. Primeiras mudanças:\n  {lista}");
        return;
    }
    panic!("{api}: {} de {total} casos divergem da referência. Primeiros:\n  {lista}", falhas.len());
}

/// Roda `api` pelo despachante (o mesmo que a linha de comando e a janela usam) e exige igualdade com a referência.
fn conferir_api(api: &str) {
    conferir(api, |a| fce_core::api::chamar(api, a).unwrap_or_else(|e| panic!("{api}: {e}")));
}

macro_rules! paridade {
    ($($nome:ident => $api:expr),* $(,)?) => { $( #[test] fn $nome() { conferir_api($api); } )* };
}

#[test]
fn js_to_fixed() {
    let casos = referencia::ler_casos("js.toFixed");
    let mut falhas = Vec::new();
    for c in &casos {
        let c = c.as_array().unwrap();
        let esperado = c[2].as_str().unwrap();
        let v = match &c[0] {
            Value::Null => match esperado { "NaN" => f64::NAN, "Infinity" => f64::INFINITY, _ => f64::NEG_INFINITY },
            x => x.as_f64().unwrap(),
        };
        let obtido = fce_core::js::to_fixed(v, c[1].as_u64().unwrap() as usize);
        if obtido != esperado { falhas.push(format!("toFixed({v}, {}): referência = {esperado}, programa = {obtido}", c[1])); }
    }
    assert!(falhas.is_empty(), "{} divergências em {} casos:\n{}", falhas.len(), casos.len(), falhas.iter().take(15).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn js_to_exponential() {
    let casos = referencia::ler_casos("js.toExponential");
    let mut falhas = Vec::new();
    for c in &casos {
        let c = c.as_array().unwrap();
        let esperado = c[2].as_str().unwrap();
        let v = match &c[0] {
            Value::Null => match esperado { "NaN" => f64::NAN, "Infinity" => f64::INFINITY, _ => f64::NEG_INFINITY },
            x => x.as_f64().unwrap(),
        };
        let obtido = fce_core::js::to_exponential(v, c[1].as_u64().unwrap() as usize);
        // O V8 difere no último dígito em raros casos de empate quase exato; aceita-se 1 unidade no último dígito.
        let igual = obtido == esperado || {
            let (m1, e1) = esperado.split_once('e').unwrap_or((esperado, ""));
            let (m2, e2) = obtido.split_once('e').unwrap_or((&obtido, ""));
            e1 == e2 && match (m1.parse::<f64>(), m2.parse::<f64>()) {
                (Ok(a), Ok(b)) => (a - b).abs() <= 1.01 * 10f64.powi(-(c[1].as_i64().unwrap() as i32)),
                _ => false,
            }
        };
        if !igual { falhas.push(format!("toExponential({v}, {}): referência = {esperado}, programa = {obtido}", c[1])); }
    }
    assert!(falhas.is_empty(), "{} divergências em {} casos:\n{}", falhas.len(), casos.len(), falhas.iter().take(15).cloned().collect::<Vec<_>>().join("\n"));
}

paridade! {
    flexao_dimensionar => "VigaFlexao.dimensionar",
    flexao_verificar => "VigaFlexao.verificar",
    cisalhamento_projetar => "VigaCisalhamento.projetar",
    cisalhamento_zonear => "VigaCisalhamento.zonear",
    cisalhamento_zonear_auto => "VigaCisalhamento.zonearAuto",
    continua_analisar => "VigaContinua.analisar",
    vigas_resumo => "VigaVigas.resumo",
    flechas_viga => "VigaFlechas.viga",
    flechas_laje => "VigaFlechas.laje",
    pilares_calcular => "VigaPilares.calcular",
    pilares_opcoes => "VigaPilares.opcoes",
    pilares_diagramas => "VigaPilares.diagramas",
    composta_dimensionar => "VigaComposta.dimensionar",
    composta_verificar => "VigaComposta.verificar",
    lajes_dimensionar => "VigaLajes.dimensionar",
    lajes_carga_na_viga => "VigaLajes.cargaNaViga",
    lajes_tabela_armadura => "VigaLajes.tabelaArmadura",
    blocos_dimensionar => "VigaBlocos.dimensionar",
    sapatas_dimensionar => "VigaSapatas.dimensionar",
    estacas_dimensionar => "VigaEstacas.dimensionar",
    estacas_verificar_estrutura => "VigaEstacas.verificarEstrutura",
    estacas_parse_spt => "VigaEstacas.parseSPT",
    estacas_parse_solo => "VigaEstacas.parseSolo",
    estacas_xi => "VigaEstacas.xi",
    fundacoes_do_pilar => "FceFundacoes.doPilar",
    fundacoes_pilar_para_sapata => "FceFundacoes.pilarParaSapata",
    fundacoes_pilar_para_bloco => "FceFundacoes.pilarParaBloco",
    fundacoes_estaca_para_bloco => "FceFundacoes.estacaParaBloco",
    fundacoes_bloco_para_estaca => "FceFundacoes.blocoParaEstaca",
    fundacoes_avaliar_estaca => "FceFundacoes.avaliarEstaca",
    fundacoes_plano_materiais => "FceFundacoes.planoMateriais",
    pun_dimensionar => "VigaPun.dimensionar",
    empuxo_calcular => "VigaEmpuxo.calcular",
    empuxo_verificar_muro => "VigaEmpuxo.verificarMuro",
    empuxo_analisar => "VigaEmpuxo.analisar",
    nucleo_tensao_solo => "FceNucleo.tensaoSolo",
    empuxo_coefs => "VigaEmpuxo.coefs",
    empuxo_coefs_coulomb => "VigaEmpuxo.coefsCoulomb",
    normas_extra_viga => "VigaNormasExtra.verificarViga",
    normas_extra_laje => "VigaNormasExtra.verificarLaje",
    normas_extra_pilar => "VigaNormasExtra.verificarPilar",
    normas_extra_min_furos_spt => "VigaNormasExtra.minFurosSPT",
    nucleo_normas => "FceNucleo.normas",
    nucleo_concreto => "FceNucleo.concreto",
    nucleo_aco => "FceNucleo.aco",
    nucleo_zona_aderencia => "FceNucleo.zonaAderencia",
    nucleo_ancoragem => "FceNucleo.ancoragem",
    nucleo_taxa_minima => "FceNucleo.taxaMinima",
    nucleo_cortante_laje => "FceNucleo.cortanteLaje",
    nucleo_cobrimento => "FceNucleo.cobrimento",
    nucleo_limite_fissura => "FceNucleo.limiteFissura",
    nucleo_gamas => "FceNucleo.gamas",
    nucleo_combinacao => "FceNucleo.combinacao",
    nucleo_psi => "FceNucleo.psi",
    nucleo_combinacao_servico => "FceNucleo.combinacaoServico",
    nucleo_verificacao => "FceNucleo.verificacao",
    nucleo_quantitativo => "FceNucleo.quantitativo",
    nucleo_desenho_svg => "FceNucleo.desenhoSVG",
}

/// Toda função listada em `api::APIS` tem vetores de referência (nenhuma fica sem conferência).
#[test]
fn todas_as_apis_tem_golden() {
    for f in fce_core::api::APIS {
        assert!(referencia::existe(f.nome), "sem vetores de referência para {}", f.nome);
    }
}
