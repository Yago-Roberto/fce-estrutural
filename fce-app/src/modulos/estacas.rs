//! Estacas (id `est`, grupo Fundações). Capacidade de carga por SPT (Aoki-Velloso, Décourt-Quaresma,
//! Teixeira), até 12 sondagens, comprimento mínimo para uma carga dada e seção da estaca (Tabela 4 da NBR 6122:2022).
use super::fundacao::tom;
use super::{base_normativa, erros, fm, jb, jlista, jn, js, memoria, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use serde_json::{json, Value};

pub struct Estacas;

pub const NFUROS: usize = 12;
const N_EXEMPLO: [&str; 12] = ["3", "4", "6", "8", "10", "13", "16", "19", "23", "27", "31", "38"];
const S_EXEMPLO: [&str; 12] = ["12", "12", "12", "9", "9", "9", "7", "7", "7", "2", "2", "2"];

fn nome_furo(i: usize) -> String { format!("SP-{}", i + 1) }
pub fn id_furo(i: usize) -> String { format!("spt{}", i + 1) }

impl Modulo for Estacas {
    fn id(&self) -> &'static str { "est" }
    fn titulo(&self) -> &'static str { "Estacas (SPT)" }
    fn grupo(&self) -> &'static str { "Fundações" }

    fn formulario(&self, kgf: bool) -> Formulario {
        let ut = |t: &str| crate::unid::converter_texto(t, kgf);
        let tipos: Vec<Opcao> = fce_core::estacas::TIPOS.iter().map(|t| op(&t.cod.to_string(), &format!("{}{}", t.nome, if t.f1.is_some() { "" } else { " (sem F1 e F2)" }))).collect();
        let solos: Vec<Opcao> = fce_core::estacas::SOLOS.iter().map(|s| op(&s.cod.to_string(), s.nome)).collect();
        let cols = || vec![coluna("z", "prof. m", None), coluna("N", "N", None), coluna_lista("solo", "solo", solos.clone())];
        let ini: Vec<Vec<&str>> = (0..12).map(|i| vec![["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"][i], N_EXEMPLO[i], S_EXEMPLO[i]]).collect();
        let sem_dq_tx = |c: Campo| c.se_nao("metodo", "dq").se_nao("metodo", "tx");
        let mut secoes = vec![
            secao("Estaca", vec![
                lista("tipo", "Tipo de estaca", tipos, "3"),
                alterna("forma", vec![op("circ", "Circular"), op("quad", "Quadrada"), op("ret", "Barrete")], "circ"),
                num("d", "Diâmetro", Some("cm"), "40").se("forma", "circ"),
                num("lado", "Lado", Some("cm"), "40").se("forma", "quad"),
                num("b", "Lado b", Some("cm"), "40").se("forma", "ret"), num("h", "Lado h", Some("cm"), "120").se("forma", "ret"),
                num_opc("Pa", "Carga por estaca", Some("kN"), "opcional"),
            ], "Com a carga, sai o menor comprimento que atende."),
            secao("Sondagem 1", vec![
                grade(&id_furo(0), "Perfil da sondagem SP-1", cols(), ini, 1, 60).linha("Camada"),
            ], "N da NBR 6484:2020 (2ª e 3ª etapas de 15 cm); aceita 3/15 – 4/15 – 5/15, PH e PM. Cada linha é a camada de 1 m que termina na profundidade indicada."),
        ];
        for i in 1..NFUROS {
            secoes.push(secao_fechada(&format!("Sondagem {}", i + 1), vec![
                grade(&id_furo(i), &format!("Perfil da sondagem {}", nome_furo(i)), cols(), vec![], 0, 60).linha("Camada").linha_nova_vazia(),
            ], "Sem linhas, a sondagem não conta.").com_linhas(&[&id_furo(i - 1), &id_furo(i)]));
        }
        secoes.push(secao_fechada("Segurança e métodos", vec![
            alterna("metodo", vec![op("todos", "Todos"), op("av", "Aoki"), op("dq", "Décourt"), op("tx", "Teixeira")], "todos"),
            alterna("criterio", vec![op("fs", "FS global"), op("xi", "ξ1 e ξ2")], "fs"),
            num("fsL", "FS do atrito", None, "2").se("criterio", "fs"), num("fsP", "FS da ponta", None, "2").se("criterio", "fs"),
            marca("compl", "Há ensaios complementares à sondagem a percussão (ξ × 0,9)", false).se("criterio", "xi"),
            sem_dq_tx(lista("tabAV", "Parâmetros Aoki-Velloso", vec![op("padrao", "Aoki-Velloso, 1975"), op("monteiro", "Monteiro, 1997 (raiz e lama)")], "padrao")),
            sem_dq_tx(num_opc("f1", "F1, Aoki-Velloso", None, "da tabela do tipo")), sem_dq_tx(num_opc("f2", "F2, Aoki-Velloso", None, "da tabela do tipo")),
            sem_dq_tx(marca("limNAV", "Aoki-Velloso: limitar N a 50", true)),
            marca("limN", "Décourt-Quaresma: limitar N entre 3 e 50", true).se_nao("metodo", "av").se_nao("metodo", "tx"),
            marca("limTX", "Teixeira (1996): limitar N entre 4 e 40", true).se_nao("metodo", "av").se_nao("metodo", "dq"),
            num("pct", "Ponta considerada", Some("%"), "100"), num("desp", "Desprezar o topo", Some("m"), "0"),
            marca("rpRl", "Limitar a ponta ao atrito lateral (Rp ≤ Rl)", true),
            marca("pp", &ut("Descontar o peso próprio da estaca (25 kN/m³)"), true),
        ], "Com todos os métodos vale o menor. FS global: a NBR 6122:2022 pede 2,0 (6.2.1.2.1); ξ1 e ξ2 são o critério estatístico. Hélice contínua e escavada com fluido: ponta limitada ao atrito lateral (8.2.1.2). Atrito e peso próprio só contam abaixo do topo desprezado. F1 e F2 em branco: tabela do tipo de estaca.")
            .com_resumo(|v| { let m = match v.txt("metodo") { "av" => "Aoki", "dq" => "Décourt", "tx" => "Teixeira", _ => "todos" }; if v.txt("criterio") == "xi" { format!("{m}, ξ") } else { format!("{m}, FS {} e {}", v.txt("fsL"), v.txt("fsP")) } }));
        secoes.push(secao_fechada("Obra e memória", vec![
            num_opc("area", "Área em planta", Some("m²"), "opcional"), num_opc("zMem", "Ponta na memória", Some("m"), "automática"),
            lista("caa", "Agressividade", vec![op("12", "I ou II"), op("34", "III ou IV")], "12"),
        ], "Com a área em planta da obra, sai o número mínimo de furos (NBR 8036:1983). A ponta de referência escolhe a cota detalhada na memória e levada ao bloco.")
            .com_resumo(|v| if vazio(v, "area") { "área não informada".into() } else { super::com_unidade(v, "area", "m²") }));
        Formulario { secoes }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular(v) }
}

pub fn entrada(v: &Valores) -> Result<Value, Vec<String>> {
    let mut er: Vec<String> = Vec::new();
    let mut furos = Vec::new();
    for fi in 0..NFUROS {
        let id = id_furo(fi);
        let nome = nome_furo(fi);
        let mut cam = Vec::new();
        let mut zant = 0.0;
        for i in 0..v.linhas(&id) {
            let (zt, nt, st) = (v.cel(&id, i, 0).trim().to_string(), v.cel(&id, i, 1).trim().to_string(), v.cel(&id, i, 2).trim().to_string());
            if zt.is_empty() && nt.is_empty() && st.is_empty() { continue; }
            let rot = format!("{nome}, linha {}: ", i + 1);
            let z = if zt.is_empty() { zant + 1.0 } else { v.cel_num(&id, i, 0) };
            if !z.is_finite() || z <= 0.0 { er.push(format!("{rot}profundidade inválida")); continue; }
            let p = fce_core::api::chamar("VigaEstacas.parseSPT", &[json!(nt)]).unwrap_or(Value::Null);
            if !jb(&p, "ok") { er.push(format!("{rot}N: {}", js(&p, "erro"))); continue; }
            let solo = st.parse::<u32>().ok();
            let Some(solo) = solo else { er.push(format!("{rot}escolha o solo")); continue };
            cam.push(json!({ "z": z, "N": jn(&p, "N"), "solo": solo }));
            zant = z;
        }
        if fi == 0 || !cam.is_empty() { furos.push(json!({ "nome": nome, "camadas": cam })); }
    }
    let o = |id: &str| if vazio(v, id) { None } else { Some(v.num(id)) };
    let xi = v.txt("criterio") == "xi";
    let (f1, f2) = (o("f1"), o("f2"));
    if f1.is_some() != f2.is_some() { er.push("Informe F1 e F2 juntos (ou deixe os dois em branco)".into()); }
    if !er.is_empty() { return Err(er); }
    let mut m = json!({
        "forma": v.txt("forma"), "d": v.num("d"), "lado": v.num("lado"), "b": v.num("b"), "h": v.num("h"), "tipo": v.num("tipo"), "furos": furos,
        "desp": o("desp").unwrap_or(0.0), "pct": o("pct").unwrap_or(100.0), "pp": v.marcado("pp"), "criterio": v.txt("criterio"), "compl": v.marcado("compl"),
        "metodo": v.txt("metodo"), "tabAV": v.txt("tabAV"), "fsL": if xi { 2.0 } else { v.num("fsL") }, "fsP": if xi { 2.0 } else { v.num("fsP") },
        "limN": v.marcado("limN"), "limNAV": v.marcado("limNAV"), "limTX": v.marcado("limTX"), "rpRl": v.marcado("rpRl"),
    });
    if let (Some(a), Some(b)) = (f1, f2) { m["f1"] = json!(a); m["f2"] = json!(b); }
    if let Some(p) = o("Pa") { m["Pa"] = json!(p); }
    Ok(m)
}

fn arr<'a>(r: &'a Value, k: &str) -> Vec<&'a Value> { r.get(k).and_then(|x| x.as_array()).map(|a| a.iter().collect()).unwrap_or_default() }
fn dec0(z: f64) -> usize { if (z % 1.0).abs() > 1e-12 { 1 } else { 0 } }
fn nul(x: &Value) -> bool { x.is_null() }

/// Linha da ponta de referência: a escolhida, a do menor comprimento que atende ou a última.
pub fn linha_ref(v: &Valores, r: &Value) -> Value {
    let linhas = arr(r, "linhas");
    let zs = if vazio(v, "zMem") { f64::NAN } else { v.num("zMem") };
    let em = |z: f64| linhas.iter().find(|l| (jn(l, "z") - z).abs() < 1e-9).map(|l| (*l).clone());
    em(zs).or_else(|| r["Lmin"]["adot"].as_f64().and_then(em)).or_else(|| linhas.last().map(|l| (*l).clone())).unwrap_or(Value::Null)
}

fn calcular(v: &Valores) -> Resultado {
    let inp = match entrada(v) { Ok(i) => i, Err(e) => return erros(&e) };
    let r = match fce_core::api::chamar("VigaEstacas.dimensionar", std::slice::from_ref(&inp)) { Ok(r) => r, Err(e) => return erros(&[e]) };
    if r.get("erro").is_some_and(|e| !e.is_null()) { return erros(&[js(&r, "erro")]); }
    let linhas = arr(&r, "linhas");
    if linhas.is_empty() { return erros(&["Sem linhas de resultado.".to_string()]); }
    let kgf = v.kgf;
    let pa = r.get("Pa").filter(|x| !x.is_null()).map(|x| x.as_f64().unwrap_or(0.0));
    let lmin = r.get("Lmin").cloned().unwrap_or(Value::Null);
    let lmin_adot = lmin.get("adot").and_then(|x| x.as_f64());
    let lsel = &linha_ref(v, &r);
    let z_sel = jn(lsel, "z");
    let aval = fce_core::fundacoes::avaliarEstaca(&r, &inp, &json!(v.txt("caa")));
    let status = js(&aval, "status");
    let (tem_av, usa_dq, usa_tx) = (jb(&r, "temAV"), jb(&r, "usaDQ"), jb(&r, "usaTX"));
    let metodo = js(&r, "metodo");
    let mut blocos: Vec<Bloco> = Vec::new();

    let ok = pa.is_none() || lmin_adot.is_some();
    blocos.push(match pa {
        Some(p) if ok => Bloco::Status { chips: vec![chip(tom(&status), status.as_str())], texto: format!("Comprimento mínimo com a ponta em {} m para {} kN por estaca.", fm(lmin_adot.unwrap_or(f64::NAN), dec0(lmin_adot.unwrap_or(0.0))), fm(p, 0)) },
        Some(p) => Bloco::Status { chips: vec![chip(Tom::Ruim, "Não atende")], texto: format!("Nenhuma profundidade da sondagem chega a {} kN por estaca.", fm(p, 0)) },
        None => {
            let (a, b) = (linhas[0], linhas[linhas.len() - 1]);
            Bloco::Status { chips: vec![chip(tom(&status), status.as_str())], texto: format!("Carga admissível de {} kN com a ponta em {} m a {} kN em {} m.", fm(jn(a, "adot"), 0), fm(jn(a, "z"), 0), fm(jn(b, "adot"), 0), fm(jn(b, "z"), 0)) }
        }
    });

    let fs_ef = ["dq", "av", "tx"].iter().filter_map(|k| lsel.get(*k).filter(|x| !x.is_null()).map(|x| jn(x, "fsEf"))).fold(f64::INFINITY, f64::min);
    let mut lm: Vec<String> = Vec::new();
    let lm_v = |k: &str| match lmin.get(k).and_then(|x| x.as_f64()) { Some(x) => fm(x, 0), None => "—".into() };
    if tem_av { lm.push(format!("AV {}", lm_v("av"))); }
    if usa_dq { lm.push(format!("DQ {}", lm_v("dq"))); }
    if usa_tx { lm.push(format!("TX {}", lm_v("tx"))); }
    let mut ks: Vec<Kpi> = vec![kpi(&format!("Adotada em {} m", fm(z_sel, dec0(z_sel))), fm(jn(lsel, "adot"), 0), Some("kN"), js(lsel, "adotMetodo"))];
    if matches!(metodo.as_str(), "todos" | "ambos" | "av") {
        ks.push(if tem_av { let m = &lsel["av"]; kpi("Aoki-Velloso", fm(jn(m, "PadmLiq"), 0), Some("kN"), "") } else { kpi("Aoki-Velloso", "—", None, "sem F1 e F2") });
    }
    if usa_dq { let m = &lsel["dq"]; ks.push(kpi("Décourt-Quaresma", fm(jn(m, "PadmLiq"), 0), Some("kN"), "")); }
    if usa_tx { let m = &lsel["tx"]; ks.push(kpi("Teixeira", fm(jn(m, "PadmLiq"), 0), Some("kN"), "")); }
    ks.push(match pa {
        Some(_) => kpi("Comprimento mínimo", lmin_adot.map_or("—".into(), |x| fm(x, dec0(x))), Some("m"), if lm.len() > 1 { format!("{} m", lm.join(", ")) } else { String::new() }),
        None => kpi("FS global efetivo", fm(fs_ef, 2), None, ""),
    });
    blocos.push(Bloco::Kpis(ks));

    let mut ck: Vec<Check> = Vec::new();
    for a in jlista(&aval, "falhas") { ck.push(check(Tom::Ruim, a)); }
    for a in jlista(&aval, "pendencias") { ck.push(check(Tom::Aviso, a)); }
    for a in jlista(&r, "avisos") { ck.push(check(if a.starts_with("O efeito de grupo") { Tom::Info } else { Tom::Aviso }, a)); }
    if !vazio(v, "area") {
        if let Ok(s) = fce_core::api::chamar("VigaNormasExtra.minFurosSPT", &[json!(v.num("area"))]) {
            if !s.is_null() {
                let nf = inp["furos"].as_array().map_or(0, |a| a.len());
                let min = jn(&s, "min") as usize;
                let okf = nf >= min;
                ck.push(check(if okf { Tom::Ok } else { Tom::Aviso }, format!("Sondagens: {} furo(s) lançado(s) para {} m² — mínimo {} ({}).", nf, fm(v.num("area"), 0), min, js(&s, "regra"))));
            }
        }
    }
    if !ck.is_empty() { blocos.push(Bloco::Checks(ck)); }
    blocos.push(Bloco::Figura(Figura { svg: figura(&r, &inp, pa, z_sel, kgf), legenda: "Esquerda: N de cada sondagem (a primeira, mais grossa). Direita: carga admissível líquida do peso próprio em função da profundidade da ponta; o círculo marca a ponta de referência.".into() }));
    if let Some(p) = pa { estrutural(&r, v, p, &mut blocos); }

    // tabela por profundidade da ponta
    let fa = arr(&r, "furos").first().copied();
    let mut cab = vec![col("Ponta (m)", None, true), col("N", None, true)];
    for (usa, s) in [(tem_av, "AV"), (usa_dq, "DQ"), (usa_tx, "TX")] {
        if usa { cab.push(col(&format!("Ql {s}"), Some("kN"), true)); cab.push(col(&format!("Qp {s}"), Some("kN"), true)); cab.push(col(&format!("Padm {s}"), Some("kN"), true)); }
    }
    cab.push(col("PP", Some("kN"), true)); cab.push(col("Adotada", Some("kN"), true));
    let mut lt: Vec<Vec<String>> = Vec::new();
    for l in &linhas {
        let z = jn(l, "z");
        let sel = (z - z_sel).abs() < 1e-9;
        let nn = fa.and_then(|f| arr(f, "camadas").into_iter().find(|c| (jn(c, "z") - z).abs() < 1e-6)).map(|c| fm(jn(c, "N"), dec0(jn(c, "N")))).unwrap_or_else(|| "—".into());
        let mut row = vec![format!("{}{}", if sel { "**" } else { "" }, fm(z, dec0(z))), nn];
        for (usa, k) in [(tem_av, "av"), (usa_dq, "dq"), (usa_tx, "tx")] {
            if usa { let m = &l[k]; row.push(fm(jn(m, "Ql"), 0)); row.push(fm(jn(m, "Qp"), 0)); row.push(fm(jn(m, "PadmLiq"), 0)); }
        }
        row.push(fm(jn(l, "PP"), 0)); row.push(format!("**{}", fm(jn(l, "adot"), 0)));
        lt.push(row);
    }
    blocos.push(Bloco::Titulo("Capacidade por profundidade da ponta".into()));
    blocos.push(Bloco::Tabela(Tabela { cab, linhas: lt }));
    let n = jn(&r, "n") as usize;
    blocos.push(Bloco::Nota(format!("Valores em kN. Ql e Qp são as parcelas de ruptura (atrito lateral e ponta); Padm é a carga admissível já descontado o peso próprio ({}); \"Adotada\" é a menor dos métodos. {}Na última linha de cada sondagem o N de baixo não existe e o Np de Décourt-Quaresma usa só os dois valores disponíveis. Em destaque, a ponta de referência ({} m).",
        if jb(&r, "pp") { "descontado" } else { "não descontado" },
        if n > 1 { if js(&r, "criterio") == "xi" { "Com várias sondagens, Ql e Qp são médias e Padm vem de Rk/1,4. " } else { "Com várias sondagens, vale a sondagem de menor carga em cada profundidade. " } } else { "" },
        fm(z_sel, dec0(z_sel)))));
    blocos.push(Bloco::Nota("\"Levar ao bloco\" passa a carga adotada na ponta de referência e, em seção circular, o diâmetro.".into()));

    let mem = |kgf: bool| memoria("est", &memoria_linhas(&r, z_sel, lsel, kgf));
    let nota_base = [
        "Os coeficientes de Aoki-Velloso (1975 / Monteiro 1997), Décourt-Quaresma (1978/1996) e Teixeira (1996) dependem da classificação tátil-visual do solo na sondagem SPT.",
        "Não calcula efeito de grupo, atrito negativo, recalque, esforços horizontais nem estacas tracionadas; a sondagem deve representar bem o terreno sob todo o grupo.",
        "Esta versão não cola a sondagem de uma planilha.",
    ];
    Resultado { blocos, memoria: mem(false), memoria_kgf: Some(mem(true)), base: base_normativa("estacas", &nota_base, None), json: r, entrada: { let mut e = inp; e["adotZ"] = aval["adotZ"].clone(); e["aval"] = aval; e }, ..Default::default() }
}

fn estrutural(r: &Value, v: &Valores, pa: f64, blocos: &mut Vec<Bloco>) {
    let t = &r["tipo"];
    if nul(&t["estr"]) {
        blocos.push(Bloco::Titulo("Seção da estaca".into()));
        blocos.push(Bloco::Nota(format!("Sem linha na Tabela 4 da NBR 6122:2022 para \"{}\" (pré-moldada: NBR 16258; injetada: projeto específico).", js(t, "nome"))));
        return;
    }
    let e = fce_core::api::chamar("VigaEstacas.verificarEstrutura", &[json!({ "chave": js(t, "estr"), "caa": v.txt("caa"), "Ac": jn(&r["geo"], "Ap"), "Nk": pa })]);
    let e = match e { Ok(e) => e, Err(m) => json!({ "erro": m }) };
    blocos.push(Bloco::Titulo("Seção da estaca (Tabela 4)".into()));
    if e.get("erro").is_some_and(|x| !x.is_null()) { blocos.push(Bloco::Checks(vec![check(Tom::Aviso, js(&e, "erro"))])); return; }
    let mut c = vec![
        check(if jb(&e, "ok") { Tom::Ok } else { Tom::Ruim }, format!("Compressão do concreto: σd = γf·Nk/Ac = {} MPa (limite fck/γc = {} MPa / {} = {} MPa) · NBR 6122:2022, 8.6.3 e Tabela 4", fm(jn(&e, "sigD"), 2), fm(jn(&e, "fck"), 0), fm(jn(&e, "gc"), 1), fm(jn(&e, "fcd"), 2))),
        check(Tom::Info, format!("Carga máxima da seção com fck {} MPa: {} kN por estaca. A Tabela 4 pede no mínimo C{} para este tipo de estaca nesta classe de agressividade.", fm(jn(&e, "fck"), 0), fm(jn(&e, "NkMax"), 0), fm(jn(&e, "fck"), 0))),
    ];
    if !nul(&e["sigSem"]) {
        let sem = jb(&e, "semArmadura");
        c.push(if sem {
            check(Tom::Ok, format!("σk = {} MPa ≤ {} MPa: pode ser não armada, exceto a armadura de ligação com o bloco (Tabela 4 refere-se à tensão atuante).", fm(jn(&e, "sigK"), 2), fm(jn(&e, "sigSem"), 1)))
        } else {
            check(Tom::Aviso, format!("σk = {} MPa > {} MPa: precisa de armadura, com no mínimo 0,4 % de Ac ({} cm²) em {} de comprimento a partir do topo, dimensionada pela NBR 6118 sem excentricidade.", fm(jn(&e, "sigK"), 2), fm(jn(&e, "sigSem"), 1), fm(jn(&e, "As"), 1), js(&e, "comp")))
        });
    } else {
        c.push(check(Tom::Aviso, format!("Este tipo é sempre armado: mínimo de 0,4 % de Ac ({} cm²) em todo o comprimento.", fm(jn(&e, "As"), 1))));
    }
    blocos.push(Bloco::Checks(c));
}

fn passo(max: f64) -> f64 {
    for b in [1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 5000.0] { if max / b <= 6.0 { return b; } }
    10000.0
}

/// N × profundidade (esquerda) e carga admissível líquida × profundidade da ponta (direita).
fn figura(r: &Value, inp: &Value, pa: Option<f64>, z_sel: f64, kgf: bool) -> String {
    let linhas = arr(r, "linhas");
    let zmax = jn(linhas[linhas.len() - 1], "z");
    let fk = if kgf { crate::unid::fat("kN").unwrap_or(1.0) } else { 1.0 };
    let (w, h) = (640.0, (70.0 + 16.0 * zmax).clamp(280.0, 520.0));
    let (y0, y1, xa) = (26.0, h - 38.0, 48.0);
    let (xb, xc) = (xa + 100.0, xa + 100.0 + 62.0);
    let xd = w - 24.0;
    let y = |z: f64| y0 + (y1 - y0) * z / zmax;
    let mut max_n = 10.0_f64;
    for f in arr(inp, "furos") { for c in arr(f, "camadas") { max_n = max_n.max(jn(c, "N")); } }
    let pn = passo(max_n);
    max_n = (max_n / pn).ceil() * pn;
    let mut max_p = pa.unwrap_or(1.0).max(1.0);
    for l in &linhas { for k in ["dq", "av", "tx"] { if let Some(m) = l.get(k).filter(|x| !x.is_null()) { max_p = max_p.max(jn(m, "PadmLiq")); } } max_p = max_p.max(jn(l, "adot")); }
    let pp = passo(max_p);
    max_p = (max_p / pp).ceil() * pp;
    let xn = |n: f64| xa + (xb - xa) * n / max_n;
    let xp = |p: f64| xc + (xd - xc) * p.max(0.0) / max_p;
    let mut s = format!("<svg viewBox=\"0 0 {w} {h}\" width=\"{w}\">");
    let tick = |x: f64, yy: f64, anc: &str, t: String| format!("<text class=\"dt\" x=\"{x:.1}\" y=\"{yy:.1}\" text-anchor=\"{anc}\" style=\"fill:var(--muted)\">{t}</text>");
    let ztk = passo(zmax);
    let mut vv = 0.0;
    while vv <= zmax + 1e-9 { s += &format!("<line class=\"gd\" x1=\"{xa}\" x2=\"{xd}\" y1=\"{:.1}\" y2=\"{:.1}\" stroke-width=\"1\"/>", y(vv), y(vv)); s += &tick(xa - 6.0, y(vv) + 4.0, "end", fm(vv, 0)); vv += ztk; }
    vv = 0.0;
    while vv <= max_n + 1e-9 { s += &format!("<line class=\"gd\" x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{y0}\" y2=\"{y1}\" stroke-width=\"1\"/>", xn(vv), xn(vv)); s += &tick(xn(vv), y1 + 15.0, "middle", fm(vv, 0)); vv += pn; }
    vv = 0.0;
    while vv <= max_p + 1e-9 { s += &format!("<line class=\"gd\" x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{y0}\" y2=\"{y1}\" stroke-width=\"1\"/>", xp(vv), xp(vv)); s += &tick(xp(vv), y1 + 15.0, "middle", fm(vv * fk, 0)); vv += pp; }
    s += &format!("<text class=\"dt\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">N (SPT)</text><text class=\"dt\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">Carga admissível líquida (kN)</text><text class=\"dt\" x=\"10\" y=\"{}\">Prof. (m)</text>",
        (xa + xb) / 2.0, h - 6.0, (xc + xd) / 2.0, h - 6.0, y0 - 10.0);
    for (fi, f) in arr(inp, "furos").iter().enumerate() {
        let cam = arr(f, "camadas");
        let mut d = String::new();
        for (i, c) in cam.iter().enumerate() {
            let zt = if i > 0 { jn(cam[i - 1], "z") } else { 0.0 };
            d += &format!("{}{:.1} {:.1}", if i > 0 { "L" } else { "M" }, xn(jn(c, "N")), y(zt + (jn(c, "z") - zt) / 2.0));
        }
        s += &format!("<path d=\"{d}\" style=\"fill:none;stroke:var(--muted);stroke-width:{}\"/>", if fi == 0 { 2.0 } else { 1.2 });
    }
    let linha = |get: &dyn Fn(&Value) -> Option<f64>, cor: &str, larg: f64, dash: &str| -> String {
        let mut d = String::new();
        let mut n = 0;
        for l in &linhas { if let Some(p) = get(l) { d += &format!("{}{:.1} {:.1}", if n > 0 { "L" } else { "M" }, xp(p), y(jn(l, "z"))); n += 1; } }
        if n == 0 { String::new() } else { format!("<path d=\"{d}\" style=\"fill:none;stroke:{cor};stroke-width:{larg};stroke-linejoin:round{}\"/>", if dash.is_empty() { String::new() } else { format!(";stroke-dasharray:{dash}") }) }
    };
    let (tem_av, usa_dq, usa_tx) = (jb(r, "temAV"), jb(r, "usaDQ"), jb(r, "usaTX"));
    let g = |k: &'static str| move |l: &Value| l.get(k).filter(|x| !x.is_null()).map(|m| jn(m, "PadmLiq"));
    if tem_av { s += &linha(&g("av"), "var(--accent)", 2.0, ""); }
    if usa_dq { s += &linha(&g("dq"), "var(--warn)", 2.0, "6 3"); }
    if usa_tx { s += &linha(&g("tx"), "var(--ok)", 2.0, "3 3"); }
    s += &linha(&|l: &Value| Some(jn(l, "adot")), "var(--ink)", 3.0, "");
    if let Some(p) = pa { s += &format!("<line x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{y0}\" y2=\"{y1}\" style=\"stroke:var(--bad);stroke-width:1.5;stroke-dasharray:2 3\"/>", xp(p), xp(p)); }
    if let Some(l) = linhas.iter().find(|l| (jn(l, "z") - z_sel).abs() < 1e-9) {
        s += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"5\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:2\"/>", xp(jn(l, "adot")), y(jn(l, "z")));
    }
    let n_met = tem_av as usize + usa_dq as usize + usa_tx as usize;
    let (lx, ly) = (xd - 140.0, y0 + 20.0);
    let n_leg = 1 + n_met.min(3) + pa.is_some() as usize;
    s += &format!("<rect x=\"{}\" y=\"{}\" width=\"146\" height=\"{}\" rx=\"4\" style=\"fill:var(--surface);opacity:.92\"/>", lx - 6.0, ly - 14.0, 8.0 + n_leg as f64 * 18.0);
    let mut yl = ly;
    let mut leg = |cor: &str, larg: f64, dash: &str, txt: String, first: bool| {
        if !first { yl += 18.0; }
        s += &format!("<line x1=\"{lx}\" x2=\"{}\" y1=\"{yl}\" y2=\"{yl}\" style=\"stroke:{cor};stroke-width:{larg}{}\"/><text class=\"dt\" x=\"{}\" y=\"{}\">{txt}</text>", lx + 22.0, if dash.is_empty() { String::new() } else { format!(";stroke-dasharray:{dash}") }, lx + 28.0, yl + 4.0);
    };
    leg("var(--ink)", 3.0, "", (if n_met > 1 { "adotada (menor)" } else { "adotada" }).into(), true);
    if tem_av { leg("var(--accent)", 2.0, "", "Aoki-Velloso".into(), false); }
    if usa_dq { leg("var(--warn)", 2.0, "6 3", "Décourt-Quaresma".into(), false); }
    if usa_tx { leg("var(--ok)", 2.0, "3 3", "Teixeira (1996)".into(), false); }
    if let Some(p) = pa { leg("var(--bad)", 1.5, "2 3", format!("carga {} kN", fm(p, 0)), false); }
    s + "</svg>"
}

fn memoria_linhas(r: &Value, z: f64, lin: &Value, kgf: bool) -> Vec<String> {
    let f = fm;
    // colunas em kPa e kN: o número muda aqui, porque na tabela a unidade só aparece no título
    let ten = |x: f64, c: usize| if kgf { f(x * crate::unid::KGFCM2_KPA, if c == 0 { 1 } else { 3 }) } else { f(x, c) };
    let car = |x: f64| if kgf { f(x * crate::unid::KGF_KN, 0) } else { f(x, 1) };
    let (uk, uc) = (crate::unid::rotulo("kPa", kgf), crate::unid::rotulo("kN", kgf));
    let (tipo, geo) = (&r["tipo"], &r["geo"]);
    let (tem_av, usa_dq, usa_tx) = (jb(r, "temAV"), jb(r, "usaDQ"), jb(r, "usaTX"));
    let desp = jn(r, "desp");
    let mut l: Vec<String> = vec!["=== CÁLCULO ===".into()];
    l.push(format!("{} · seção {} · U = {} m · Ap = {} m²{}", js(tipo, "nome"), js(geo, "desc"), f(jn(geo, "U"), 3), f(jn(geo, "Ap"), 4),
        if desp > 0.0 { format!(" · desprezados os primeiros {} m", f(desp, 1)) } else { String::new() }));
    l.push(format!("Ponta em {} m (comprimento {} m) · critério: {} · ponta considerada: {} %{}", f(z, 1), f(z - desp, 1),
        if js(r, "criterio") == "xi" { format!("estatístico ξ1/ξ2 com n = {}", f(jn(r, "n"), 0)) } else { format!("FS {} (atrito) e {} (ponta)", f(jn(r, "fsL"), 2), f(jn(r, "fsP"), 2)) },
        f(jn(r, "pct"), 0), if jb(r, "rpRl") { " · Rp ≤ Rl" } else { "" }));
    let furos = arr(r, "furos");
    let perfis = arr(r, "perfis");
    for (fi, fz) in furos.iter().enumerate() {
        let cams = arr(fz, "camadas");
        let Some(k) = cams.iter().position(|c| (jn(c, "z") - z).abs() < 1e-9) else { continue };
        let (Some(pf), true) = (perfis.get(fi), true) else { continue };
        let pcam = arr(pf, "camadas");
        let pt = arr(pf, "pontas").get(k).copied().cloned().unwrap_or(Value::Null);
        l.push(String::new());
        l.push(format!("Sondagem {}:", js(fz, "nome")));
        if tem_av {
            l.push(format!("  Aoki-Velloso ({}F1 = {}, F2 = {}{}): rl = α·K·N/F2 por camada; Ql = Σ rl·U·comprimento", if js(r, "tabAV") == "monteiro" { "Monteiro 1997, " } else { "" }, f(jn(r, "f1"), 2), f(jn(r, "f2"), 2), if jb(r, "limNAV") { ", N ≤ 50" } else { "" }));
            l.push(format!(" {:<5}{:>4}  {:<22}{:>10}{:>6}{:>11}{:>7}{:>9}", "prof", "N", "solo", format!("K {uk}"), "α %", format!("rl {uk}"), "comp m", format!("ΔQl {uc}")));
            for c in pcam.iter().take(k + 1) { if jn(c, "len") > 0.0 {
                l.push(format!(" {:<5}{:>4}  {:<22}{:>10}{:>6}{:>11}{:>7}{:>9}", f(jn(c, "z"), 1), f(jn(c, "Nav"), 0), js(c, "nomeSolo"), ten(jn(c, "K"), 0), f(jn(c, "aAV"), 1), ten(jn(c, "rlAV"), 2), f(jn(c, "len"), 2), car(jn(c, "dQlAV"))));
            } }
            let m = &pt["av"];
            l.push(format!("  Ql = {} kN · rp = K·N/F1 = {} kPa → Qp = {} kN{}", f(jn(m, "Ql"), 1), f(jn(m, "rp"), 1), f(jn(m, "QpCalc"), 1),
                if (jn(m, "Qp") - jn(m, "QpCalc")).abs() > 1e-9 { format!(" → usado {} kN (fração/limite Rp ≤ Rl)", f(jn(m, "Qp"), 1)) } else { String::new() }));
        }
        if usa_dq {
            l.push(format!("  Décourt-Quaresma: rl = β·10·(N/3 + 1), em quilopascal, por camada{}", if jb(r, "limN") { " (N entre 3 e 50)" } else { "" }));
            l.push(format!(" {:<5}{:>4}  {:<22}{:>6}{:>11}{:>7}{:>9}", "prof", "N", "solo", "β", format!("rl {uk}"), "comp m", format!("ΔQl {uc}")));
            for c in pcam.iter().take(k + 1) { if jn(c, "len") > 0.0 {
                l.push(format!(" {:<5}{:>4}  {:<22}{:>6}{:>11}{:>7}{:>9}", f(jn(c, "z"), 1), f(jn(c, "Nc"), 0), js(c, "nomeSolo"), f(jn(c, "beta"), 2), ten(jn(c, "rlDQ"), 2), f(jn(c, "len"), 2), car(jn(c, "dQlDQ"))));
            } }
            let m = &pt["dq"];
            l.push(format!("  Ql = {} kN · Np = {} · α = {} · K = {} kPa → Qp = α·K·Np·Ap = {} kN{}", f(jn(m, "Ql"), 1), f(jn(m, "Np"), 2), f(jn(m, "alfa"), 2), f(jn(m, "Kdq"), 0), f(jn(m, "QpCalc"), 1),
                if (jn(m, "Qp") - jn(m, "QpCalc")).abs() > 1e-9 { format!(" → usado {} kN", f(jn(m, "Qp"), 1)) } else { String::new() }));
        }
        if usa_tx {
            l.push(format!("  Teixeira (1996): rl = β·N por camada{}", if jb(r, "limTX") { " (N entre 4 e 40)" } else { "" }));
            l.push(format!(" {:<5}{:>4}  {:<22}{:>10}{:>11}{:>7}{:>9}", "prof", "N", "solo", format!("β {uk}"), format!("rl {uk}"), "comp m", format!("ΔQl {uc}")));
            for c in pcam.iter().take(k + 1) { if jn(c, "len") > 0.0 {
                l.push(format!(" {:<5}{:>4}  {:<22}{:>10}{:>11}{:>7}{:>9}", f(jn(c, "z"), 1), f(jn(c, "Ntx"), 0), js(c, "nomeSolo"), ten(jn(c, "betaTX"), 1), ten(jn(c, "rlTX"), 2), f(jn(c, "len"), 2), car(jn(c, "dQlTX"))));
            } }
            let m = &pt["tx"];
            l.push(format!("  Ql = {} kN · Np = {} · α = {} kPa → Qp = α·Np·Ap = {} kN{}", f(jn(m, "Ql"), 1), f(jn(m, "Np"), 2), f(jn(m, "alfa"), 0), f(jn(m, "QpCalc"), 1),
                if (jn(m, "Qp") - jn(m, "QpCalc")).abs() > 1e-9 { format!(" → usado {} kN", f(jn(m, "Qp"), 1)) } else { String::new() }));
        }
    }
    l.push(String::new());
    l.push("Resultado:".into());
    for (nome, k) in [("Aoki-Velloso", "av"), ("Décourt-Quaresma", "dq"), ("Teixeira (1996)", "tx")] {
        let Some(m) = lin.get(k).filter(|x| !x.is_null()) else { continue };
        let corpo = if js(r, "criterio") == "xi" {
            format!("Rméd = {} kN, Rmín = {} kN, ξ1 = {}, ξ2 = {} → Rk = {} kN → Padm = Rk/1,4 = ", f(jn(m, "Rmed"), 1), f(jn(m, "Rmin"), 1), f(jn(m, "xi1"), 3), f(jn(m, "xi2"), 3), f(jn(m, "Rk"), 1))
        } else { "Ql/FSl + Qp/FSp = ".into() };
        l.push(format!("  {nome}: {corpo}{} kN · peso próprio {} kN → líquida {} kN · FS global efetivo {}", f(jn(m, "Padm"), 1), f(jn(lin, "PP"), 1), f(jn(m, "PadmLiq"), 1), f(jn(m, "fsEf"), 2)));
    }
    l.push(format!("  Adotada (menor): {} kN ({})", f(jn(lin, "adot"), 1), js(lin, "adotMetodo")));
    l
}
