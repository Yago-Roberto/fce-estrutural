//! Despachante único dos motores: chama qualquer função pelo nome (`"VigaFlexao.dimensionar"`, ...) com os
//! argumentos em JSON, na mesma forma dos casos de referência (`args`). A linha de comando e a janela usam
//! só isto; os testes de conformidade (`tests/golden.rs`) também. Assim o que se confere contra a
//! referência é exatamente o que o usuário executa.
//!
//! Uma entrada recusada pela validação NÃO é erro aqui: volta como o JSON da recusa (`{ok:false, erros}` ou
//! `{erro}`). `Err` é só para nome de função desconhecido, argumentos que não
//! têm a forma esperada ou falha interna inesperada.
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, to_value, Value};

use crate::{blocos, cisalhamento, composta, continua, empuxo, estacas, flechas, flexao, js, lajes, normas_extra, nucleo, pilares, pun, sapatas, vigas};

/// Função exposta: nome, argumentos esperados e uma linha de descrição.
pub struct Api {
    pub nome: &'static str,
    /// Descrição dos argumentos, na ordem (o primeiro costuma ser o objeto de entrada).
    pub args: &'static str,
    pub resumo: &'static str,
    /// Funções de uso direto do engenheiro (as demais são auxiliares).
    pub principal: bool,
}

const fn a(nome: &'static str, args: &'static str, resumo: &'static str, principal: bool) -> Api { Api { nome, args, resumo, principal } }

pub const APIS: &[Api] = &[
    a("VigaFlexao.dimensionar", "{entrada}", "Viga: armadura de flexão (dimensionamento) — NBR 6118", true),
    a("VigaFlexao.verificar", "{entrada}", "Viga: verificação da armadura adotada (momento resistente)", true),
    a("VigaCisalhamento.projetar", "{entrada}", "Viga: cisalhamento e torção (estribos) — NBR 6118 item 17", true),
    a("VigaCisalhamento.zonear", "{entrada}, [índices dos diâmetros usados]", "Viga: zonas de estribos a partir do projeto", false),
    a("VigaCisalhamento.zonearAuto", "{entrada}, comprimento mínimo ou null", "Viga: zonas de estribos automáticas", false),
    a("VigaVigas.resumo", "{projeto}", "Viga completa: esforços, flexão, cortante, flecha, fissura, barras e quadro de ferros — NBR 6118", true),
    a("VigaContinua.analisar", "{entrada}", "Viga contínua: esforços e reações (vãos, cargas, apoios)", true),
    a("VigaFlechas.viga", "{entrada}", "Flecha de viga (imediata e diferida) — NBR 6118 item 17.3.2", true),
    a("VigaFlechas.laje", "{entrada}", "Flecha de laje", true),
    a("VigaPilares.calcular", "{entrada}", "Pilar de vários lances: flexão composta oblíqua, 2ª ordem local, estribos, emendas e quantitativo", true),
    a("VigaPilares.opcoes", "{entrada}, lance", "Pilar: menor arranjo de cada bitola em um lance", false),
    a("VigaPilares.diagramas", "{entrada}, lance", "Pilar: envoltórias M × N do arranjo de um lance", false),
    a("VigaComposta.dimensionar", "{entrada}", "Flexão composta (N + M) em seção R/T/circular", true),
    a("VigaComposta.verificar", "{entrada}, As, Asl", "Flexão composta: verificação da armadura dada", false),
    a("VigaLajes.dimensionar", "{entrada}", "Lajes maciças (Marcus/Czerny): momentos e armaduras", true),
    a("VigaLajes.cargaNaViga", "{entrada}, borda", "Lajes: reação da borda (g e q, kN/m) para carregar uma viga; recebe a entrada de dimensionar", false),
    a("VigaLajes.tabelaArmadura", "{par}", "Lajes: tabela de armadura por bitola/espaçamento", false),
    a("VigaBlocos.dimensionar", "{entrada}", "Bloco sobre estacas (bielas e tirantes) — NBR 6118 item 22.7", true),
    a("VigaSapatas.dimensionar", "{entrada}", "Sapata isolada: dimensões, altura e armadura", true),
    a("VigaEstacas.dimensionar", "{entrada}", "Estacas: capacidade de carga por SPT (Aoki-Velloso, Décourt-Quaresma, Teixeira)", true),
    a("VigaEstacas.verificarEstrutura", "{entrada}", "Estaca: verificação estrutural do fuste", false),
    a("VigaEstacas.parseSPT", "texto", "Lê a sondagem digitada (N, PH/PM, golpes/cm)", false),
    a("VigaEstacas.parseSolo", "código", "Reconhece o tipo de solo", false),
    a("VigaEstacas.xi", "n, ...", "Fator ξ do número de furos", false),
    a("FceFundacoes.doPilar", "{entrada de Pilares}, {resultado}", "Fundações: ações na base do pilar para a sapata ou o bloco", false),
    a("FceFundacoes.pilarParaSapata", "{ações}", "Fundações: campos da sapata vindos do pilar", false),
    a("FceFundacoes.pilarParaBloco", "{ações}", "Fundações: campos do bloco vindos do pilar", false),
    a("FceFundacoes.estacaParaBloco", "{adot, forma, d}", "Fundações: carga admissível e diâmetro da estaca para o bloco", false),
    a("FceFundacoes.blocoParaEstaca", "{resultado do bloco}", "Fundações: maior reação do bloco como carga por estaca", false),
    a("FceFundacoes.avaliarEstaca", "{resultado de Estacas}, {entrada}, classe", "Fundações: situação da estaca, com o fuste", false),
    a("FceFundacoes.planoMateriais", "{fck, fyk, caa, c}, {campos dos módulos}", "Fundações: plano de materiais comuns", false),
    a("VigaPun.dimensionar", "{entrada}", "Punção em laje lisa: pilar interno, de borda ou de canto — NBR 6118 item 19.5", true),
    a("VigaEmpuxo.calcular", "{entrada}", "Empuxo de terra (Rankine/Coulomb), ativo/repouso/passivo", true),
    a("VigaEmpuxo.verificarMuro", "{entrada}", "Muro de arrimo: tombamento, deslizamento e tensões", true),
    a("VigaEmpuxo.analisar", "{entrada, muroOn, estrOn, fck, fyk, …}", "Contenções: empuxo, estabilidade e armadura do muro em L", true),
    a("VigaEmpuxo.coefs", "φ, β", "Coeficientes de Rankine", false),
    a("VigaEmpuxo.coefsCoulomb", "φ, δ, α, β", "Coeficientes de Coulomb", false),
    a("VigaNormasExtra.verificarViga", "{entrada}", "Viga em incêndio (NBR 15200): bw e c1 mínimos", true),
    a("VigaNormasExtra.verificarLaje", "{entrada}", "Laje em incêndio (NBR 15200)", true),
    a("VigaNormasExtra.verificarPilar", "{entrada}", "Pilar em incêndio (NBR 15200)", true),
    a("VigaNormasExtra.minFurosSPT", "área em m²", "Número mínimo de furos de sondagem (NBR 8036)", false),
    // núcleo comum (FceNucleo): auxiliares usados por todos os módulos
    a("FceNucleo.normas", "{}", "Núcleo: registro de normas (rótulo e edição)", false),
    a("FceNucleo.concreto", "{fck, gc, alphaE}", "Núcleo: propriedades do concreto (8.2)", false),
    a("FceNucleo.aco", "{fyk, gs}", "Núcleo: propriedades do aço (8.3)", false),
    a("FceNucleo.zonaAderencia", "{h, y, inclinacao, deslizante}", "Núcleo: zona de boa ou má aderência (9.3.1)", false),
    a("FceNucleo.ancoragem", "{phi, fck, fyk, gc, gs, zona, alfa, razaoAs}", "Núcleo: comprimento de ancoragem (9.4)", false),
    a("FceNucleo.taxaMinima", "{fck, Ac}", "Núcleo: taxa mínima de flexão (Tabela 17.3)", false),
    a("FceNucleo.cortanteLaje", "{fck, gc, d, bw, As1, VSd, sigcp, metade, fckMax}", "Núcleo: cortante sem armadura transversal (19.4.1)", false),
    a("FceNucleo.cobrimento", "{elemento, caa, protendido}", "Núcleo: cobrimento nominal (Tabela 7.2)", false),
    a("FceNucleo.limiteFissura", "{caa}", "Núcleo: abertura máxima de fissura (Tabela 13.4)", false),
    a("FceNucleo.gamas", "{combinacao, condicoesDesfavoraveis}", "Núcleo: γc e γs (Tabela 12.1)", false),
    a("FceNucleo.combinacao", "{regra, combinacao, G, Q, favoravel}", "Núcleo: combinação última com ações agrupadas", false),
    a("FceNucleo.psi", "{acao}", "Núcleo: fatores ψ0, ψ1 e ψ2 (NBR 8681, Tabela 6)", false),
    a("FceNucleo.combinacaoServico", "{acao, G, Q}", "Núcleo: combinações frequente e quase permanente", false),
    a("FceNucleo.verificacao", "{id, nome, valor, limite, sentido, item, unidade}", "Núcleo: linha de verificação (Atende, Revisar, Pendente)", false),
    a("FceNucleo.tensaoSolo", "{N, A, B, eA, eB}", "Núcleo: tensão no solo sob base rígida (kN, m)", false),
    a("FceNucleo.quantitativo", "{itens: [{phi, n, comp}], perdas}", "Núcleo: quantitativo de aço por bitola", false),
    a("FceNucleo.desenhoSVG", "{largura, altura, viewBox, tracos}", "Núcleo: desenho em SVG a partir de uma lista de traços", false),
];

/// Unidades de entrada e de saída do módulo da função.
pub fn unidades(api: &str) -> &'static str {
    match api.split('.').next().unwrap_or("") {
        "VigaFlexao" => "Unidades: cm (seção), kN, kN·m (momento de entrada), MPa.",
        "VigaCisalhamento" => "Unidades: kN, kN/m, cm, mm (bitolas), MPa.",
        "VigaContinua" => "Unidades: kN, m, kN·m. Cargas positivas para baixo; momento positivo traciona embaixo.",
        "VigaVigas" => "Unidades: kN, kN/m, kN·m, m (vãos e posições), cm (seções e cobrimento), mm (bitolas e brita), MPa (fck e fyk).",
        "VigaFlechas" => "Unidades: kN, m (vão e carregamento), kN·m, cm (seção), cm² (armadura), MPa.",
        "VigaPilares" => "Unidades: kN, kN·m, cm, mm (bitolas), MPa.",
        "VigaComposta" => "Unidades: kN, kN·m, cm, MPa.",
        "VigaLajes" => "Unidades: m (vãos), kN/m², kN·m/m, cm (espessura e cobrimento), MPa.",
        "VigaPun" => "Unidades: cm (pilar, laje e aberturas), kN, kN·m (momentos), kN/m² (carga da laje), mm (bitolas), MPa.",
        "VigaBlocos" => "Unidades: cm (geometria), kN, kN·m (momentos), MPa.",
        "VigaSapatas" => "Unidades: cm (pilar e sapata), kN, kN·m (momentos), kPa (tensão do solo), MPa.",
        "VigaEstacas" => "Unidades: m (profundidades), cm (seção), kN (capacidades), MPa (tensões).",
        "FceFundacoes" => "Unidades: kN, kN·m, cm, MPa.",
        "VigaEmpuxo" => "Unidades: m (alturas e muro), kN/m³ (pesos), kPa (sobrecarga, coesão, tensão do solo), graus; na armadura, cobrimento e espaçamento em cm, Ø em mm, fck e fyk em MPa.",
        "VigaNormasExtra" => "Unidades: mm (seções e cobrimentos), min (TRRF), m (lajes), m² (área da sondagem).",
        "FceNucleo" => "Unidades: MPa (resistências), mm (bitolas e cobrimentos), cm (seções e ancoragem), kN (forças), m (comprimentos do quantitativo).",
        _ => "",
    }
}

fn ent<T: DeserializeOwned>(a: &[Value], i: usize) -> Result<T, String> {
    let v = a.get(i).ok_or_else(|| format!("falta o argumento {}", i + 1))?;
    serde_json::from_value(v.clone()).map_err(|e| format!("argumento {}: {e}", i + 1))
}

fn num(a: &[Value], i: usize) -> Result<f64, String> {
    a.get(i).and_then(|v| v.as_f64()).ok_or_else(|| format!("o argumento {} deve ser um número", i + 1))
}

fn out<T: Serialize>(v: T) -> Result<Value, String> { to_value(v).map_err(|e| e.to_string()) }

/// Resultado ou recusa, serializados.
fn saida<T: Serialize, E: Serialize>(r: Result<T, E>) -> Result<Value, String> {
    match r { Ok(v) => out(v), Err(e) => out(e) }
}

fn despachar(api: &str, a: &[Value]) -> Result<Value, String> {
    match api {
        "VigaFlexao.dimensionar" => saida(flexao::dimensionar(&ent::<flexao::Entrada>(a, 0)?)),
        "VigaFlexao.verificar" => saida(flexao::verificar(&ent::<flexao::Entrada>(a, 0)?)),
        "VigaCisalhamento.projetar" => saida(cisalhamento::projetar(&ent::<cisalhamento::Entrada>(a, 0)?)),
        "VigaCisalhamento.zonear" => {
            let usadas: Vec<usize> = ent(a, 1)?;
            match cisalhamento::projetar(&ent::<cisalhamento::Entrada>(a, 0)?) {
                Ok(r) => out(cisalhamento::zonear(&r, &usadas)),
                Err(e) => out(e),
            }
        }
        "VigaCisalhamento.zonearAuto" => {
            let min_comp: Option<f64> = ent(a, 1)?;
            match cisalhamento::projetar(&ent::<cisalhamento::Entrada>(a, 0)?) {
                Ok(r) => out(cisalhamento::zonearAuto(&r, min_comp)),
                Err(e) => out(e),
            }
        }
        "VigaContinua.analisar" => saida(continua::analisar(&ent::<continua::Entrada>(a, 0)?)),
        "VigaVigas.resumo" => Ok(vigas::resumo(a.first().ok_or("falta o argumento 1")?)),
        "VigaFlechas.viga" => saida(flechas::viga(&ent::<flechas::EntradaViga>(a, 0)?)),
        "VigaFlechas.laje" => saida(flechas::laje(&ent::<flechas::EntradaLaje>(a, 0)?)),
        "VigaPilares.calcular" => saida(pilares::calcular(&ent::<pilares::Entrada>(a, 0)?)),
        "VigaPilares.opcoes" => {
            let (i, k): (pilares::Entrada, usize) = (ent(a, 0)?, ent(a, 1)?);
            let e = pilares::validar(&i);
            if !e.is_empty() { return Ok(json!({ "erros": e })); }
            if k >= i.lances.len() { return Err("lance inexistente".into()); }
            out(pilares::opcoes(&i, k))
        }
        "VigaPilares.diagramas" => {
            let (i, k): (pilares::Entrada, usize) = (ent(a, 0)?, ent(a, 1)?);
            match pilares::calcular(&i) { Ok(r) => out(pilares::diagramas(r.lances.get(k).ok_or("lance inexistente")?, &r.m, None)), Err(e) => out(e) }
        }
        "VigaComposta.dimensionar" => saida(composta::dimensionar(&ent::<composta::Entrada>(a, 0)?)),
        "VigaComposta.verificar" => {
            let n = |i: usize| a.get(i).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
            saida(composta::verificar(&ent::<composta::Entrada>(a, 0)?, n(1), n(2)))
        }
        "VigaLajes.dimensionar" => saida(lajes::dimensionar(&ent::<lajes::Entrada>(a, 0)?)),
        "VigaLajes.cargaNaViga" => { let r: Value = saida(lajes::dimensionar(&ent::<lajes::Entrada>(a, 0)?))?; if r.get("erros").is_some() { Ok(r) } else { Ok(lajes::cargaNaViga(&r, a.get(1).unwrap_or(&Value::Null))) } }
        "VigaLajes.tabelaArmadura" => out(lajes::tabelaArmadura(&ent::<lajes::ParTabela>(a, 0)?)),
        "VigaPun.dimensionar" => Ok(pun::dimensionar(a.first().ok_or("falta o argumento 1")?)),
        "VigaBlocos.dimensionar" => saida(blocos::dimensionar(a.first().ok_or("falta o argumento 1")?)),
        "VigaSapatas.dimensionar" => saida(sapatas::dimensionar(&ent::<sapatas::Entrada>(a, 0)?)),
        "VigaEstacas.dimensionar" => saida(estacas::dimensionar(&ent::<estacas::Entrada>(a, 0)?)),
        "VigaEstacas.verificarEstrutura" => saida(estacas::verificarEstrutura(&ent::<estacas::EntradaEstrutura>(a, 0)?)),
        "VigaEstacas.parseSPT" => {
            let t = a.first().and_then(|v| v.as_str()).ok_or("o argumento 1 deve ser um texto")?;
            out(estacas::parseSPT(t))
        }
        "VigaEstacas.parseSolo" => out(estacas::parseSolo(a.first().ok_or("falta o argumento 1")?)),
        "VigaEstacas.xi" => {
            let b = a.get(1).and_then(|v| v.as_bool()).ok_or("o argumento 2 deve ser true ou false")?;
            out(estacas::xi(num(a, 0)?, b))
        }
        api if api.starts_with("FceFundacoes.") => {
            let g = |i: usize| a.get(i).ok_or_else(|| format!("falta o argumento {}", i + 1));
            use crate::fundacoes as F;
            Ok(match &api[13..] {
                "doPilar" => F::doPilar(g(0)?, g(1)?),
                "pilarParaSapata" => F::pilarParaSapata(g(0)?),
                "pilarParaBloco" => F::pilarParaBloco(g(0)?),
                "estacaParaBloco" => F::estacaParaBloco(g(0)?),
                "blocoParaEstaca" => F::blocoParaEstaca(g(0)?),
                "avaliarEstaca" => F::avaliarEstaca(g(0)?, g(1)?, g(2)?),
                "planoMateriais" => F::planoMateriais(g(0)?, g(1)?),
                _ => return Err(format!("função desconhecida: {api}")),
            })
        }
        "VigaEmpuxo.calcular" => saida(empuxo::calcular(&ent::<empuxo::Entrada>(a, 0)?)),
        "VigaEmpuxo.verificarMuro" => {
            let e = ent::<empuxo::Entrada>(a, 0)?;
            match empuxo::calcular(&e) {
                Ok(emp) => saida(empuxo::verificarMuro(&e, &emp)),
                Err(er) => Ok(json!({ "erro": er.erro })),
            }
        }
        "VigaEmpuxo.analisar" => saida(empuxo::analisar(&ent::<empuxo::Entrada>(a, 0)?)),
        "VigaEmpuxo.coefs" => out(empuxo::coefs(num(a, 0)?, num(a, 1)?)),
        "VigaEmpuxo.coefsCoulomb" => saida(empuxo::coefsCoulomb(num(a, 0)?, num(a, 1)?, num(a, 2)?, num(a, 3)?)),
        "VigaNormasExtra.verificarViga" => out(normas_extra::verificarViga(&ent::<normas_extra::EntradaViga>(a, 0)?)),
        "VigaNormasExtra.verificarLaje" => out(normas_extra::verificarLaje(&ent::<normas_extra::EntradaLaje>(a, 0)?)),
        "VigaNormasExtra.verificarPilar" => out(normas_extra::verificarPilar(&ent::<normas_extra::EntradaPilar>(a, 0)?)),
        "VigaNormasExtra.minFurosSPT" => out(normas_extra::minFurosSPT(js::number(a.first().ok_or("falta o argumento 1")?))),
        _ => match api.strip_prefix("FceNucleo.") {
            Some(fun) => {
                let o = a.first().cloned().unwrap_or(Value::Null);
                nucleo::chamar(fun, &o).ok_or_else(|| format!("função desconhecida: {api}"))
            }
            None => Err(format!("função desconhecida: {api}")),
        },
    }
}

/// Chama a função `api` com os argumentos `args`. Um pânico inesperado vira `Err` (a janela não fecha).
pub fn chamar(api: &str, args: &[Value]) -> Result<Value, String> {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    match catch_unwind(AssertUnwindSafe(|| despachar(api, args))) {
        Ok(r) => r,
        Err(p) => {
            let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            Err(format!("falha interna ao calcular ({api}): {msg}"))
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn todas_as_funcoes_listadas_existem() {
        for f in APIS {
            // Argumentos vazios: nunca pode ser "função desconhecida" (os demais erros são de argumento).
            let r = chamar(f.nome, &[]);
            if let Err(e) = r { assert!(!e.starts_with("função desconhecida"), "{}: {e}", f.nome); }
        }
    }

    #[test]
    fn funcao_desconhecida() {
        assert!(chamar("Nada.nada", &[]).unwrap_err().starts_with("função desconhecida"));
    }
}
