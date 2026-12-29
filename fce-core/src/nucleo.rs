//! Núcleo comum de cálculo (`FceNucleo`).
//!
//! Registro de normas, materiais (concreto e aço), aderência e ancoragem, taxa mínima de flexão, cortante de laje sem
//! armadura transversal (19.4.1), cobrimento, abertura de fissura, coeficientes de ponderação e combinações, linha de
//! verificação, quantitativo de aço e desenho em SVG. Os motores usam estas funções em vez de ter a sua cópia; a
//! conformidade é conferida pelos vetores de referência (`FceNucleo.*`), como nos demais motores.
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::js::{jmax, jmin, to_fixed};

pub const ES: f64 = 210000.0; // MPa
pub const MASSA_ACO: f64 = 7850.0; // kg/m³
pub const PERDA_PADRAO: f64 = 0.10;

// ---------- registro de normas ----------
pub struct Norma { pub chave: &'static str, pub sigla: &'static str, pub ano: u32, pub edicao: &'static str, pub data: &'static str, pub titulo: &'static str }

pub const NORMAS: &[Norma] = &[
    Norma { chave: "nbr6118", sigla: "ABNT NBR 6118", ano: 2026, edicao: "5ª edição", data: "2026-03-11", titulo: "Projeto de estruturas de concreto" },
    Norma { chave: "nbr6122", sigla: "ABNT NBR 6122", ano: 2022, edicao: "", data: "", titulo: "Projeto e execução de fundações" },
    Norma { chave: "nbr6484", sigla: "ABNT NBR 6484", ano: 2020, edicao: "", data: "", titulo: "Solo: sondagem de simples reconhecimento com SPT" },
    Norma { chave: "nbr8681", sigla: "ABNT NBR 8681", ano: 2025, edicao: "", data: "", titulo: "Ações e segurança nas estruturas" },
    Norma { chave: "nbr6120", sigla: "ABNT NBR 6120", ano: 2019, edicao: "", data: "", titulo: "Ações para o cálculo de estruturas de edificações" },
    Norma { chave: "nbr15200", sigla: "ABNT NBR 15200", ano: 2024, edicao: "", data: "", titulo: "Projeto de estruturas de concreto em situação de incêndio" },
];

fn norma(chave: &str) -> Option<&'static Norma> { NORMAS.iter().find(|n| n.chave == chave) }
fn data_br(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() == 3 && p[0].len() == 4 && p[1].len() == 2 && p[2].len() == 2 { format!("{}/{}/{}", p[2], p[1], p[0]) } else { String::new() }
}
/// `rotulo("nbr6118")` → "ABNT NBR 6118:2026"
pub fn rotulo(chave: &str) -> String { norma(chave).map_or_else(|| chave.to_string(), |n| format!("{}:{}", n.sigla, n.ano)) }
/// `rotulo_completo("nbr6118")` → "ABNT NBR 6118:2026, 5ª edição, de 11/03/2026"
pub fn rotulo_completo(chave: &str) -> String {
    match norma(chave) {
        None => chave.to_string(),
        Some(n) => format!("{}{}{}", rotulo(chave), if n.edicao.is_empty() { String::new() } else { format!(", {}", n.edicao) },
                           if n.data.is_empty() { String::new() } else { format!(", de {}", data_br(n.data)) }),
    }
}
pub fn normas() -> Value {
    let mut o = Map::new();
    for n in NORMAS {
        o.insert(n.chave.into(), json!({ "rotulo": rotulo(n.chave), "completo": rotulo_completo(n.chave), "sigla": n.sigla, "ano": n.ano,
                                          "edicao": n.edicao, "data": n.data, "titulo": n.titulo }));
    }
    Value::Object(o)
}

// ---------- concreto (8.2) ----------
pub fn fctm(fck: f64) -> f64 { if fck <= 50.0 { 0.3 * fck.powf(2.0 / 3.0) } else { 2.12 * (1.0 + 0.1 * (fck + 8.0)).ln() } }
pub fn etac(fck: f64) -> f64 { if fck <= 40.0 { 1.0 } else { (40.0 / fck).powf(1.0 / 3.0) } }
pub fn lambda(fck: f64) -> f64 { if fck <= 50.0 { 0.8 } else { 0.8 - (fck - 50.0) / 400.0 } }
pub fn alphac(fck: f64) -> f64 { if fck <= 50.0 { 0.85 } else { 0.85 * (1.0 - (fck - 50.0) / 200.0) } }
pub fn ec2(fck: f64) -> f64 { if fck <= 50.0 { 2.0 } else { 2.0 + 0.085 * (fck - 50.0).powf(0.53) } }
pub fn ecu(fck: f64) -> f64 { if fck <= 50.0 { 3.5 } else { 2.6 + 35.0 * ((90.0 - fck) / 100.0).powf(4.0) } }
pub fn n_parabola(fck: f64) -> f64 { if fck <= 50.0 { 2.0 } else { 1.4 + 23.4 * ((90.0 - fck) / 100.0).powf(4.0) } }
pub fn eci(fck: f64, aE: f64) -> f64 { if fck <= 50.0 { aE * 5600.0 * fck.sqrt() } else { 21500.0 * aE * (fck / 10.0 + 1.25).powf(1.0 / 3.0) } }
pub fn alphai(fck: f64) -> f64 { jmin(1.0, 0.8 + 0.2 * fck / 80.0) }
pub fn xi_limite(fck: f64) -> f64 { if fck <= 50.0 { 0.45 } else { 0.35 } }

#[derive(Debug, Clone, Serialize)]
pub struct Concreto {
    pub fck: f64, pub gc: f64, pub alphaE: f64, pub fcd: f64, pub etac: f64, pub alphac: f64, pub lambda: f64, pub sigcd: f64,
    pub ec2: f64, pub ecu: f64, pub n: f64, pub fctm: f64, pub fctkinf: f64, pub fctksup: f64, pub fctd: f64,
    pub Eci: f64, pub alphai: f64, pub Ecs: f64, pub xiLim: f64, pub av2: f64,
}
pub fn concreto(fck: f64, gc: f64, aE: f64) -> Concreto {
    let ft = fctm(fck);
    let Ei = eci(fck, aE);
    let ai = alphai(fck);
    Concreto {
        fck, gc, alphaE: aE, fcd: fck / gc, etac: etac(fck), alphac: alphac(fck), lambda: lambda(fck), sigcd: alphac(fck) * etac(fck) * (fck / gc),
        ec2: ec2(fck), ecu: ecu(fck), n: n_parabola(fck), fctm: ft, fctkinf: 0.7 * ft, fctksup: 1.3 * ft, fctd: 0.7 * ft / gc,
        Eci: Ei, alphai: ai, Ecs: ai * Ei, xiLim: xi_limite(fck), av2: 1.0 - fck / 250.0,
    }
}

// ---------- aço (8.3) ----------
pub fn eta1(fyk: f64) -> f64 { if fyk >= 400.0 && fyk <= 550.0 { 2.25 } else { 1.0 } }
/// Seção vazada equivalente da torção: (he, largura e altura do contorno médio), em cm. `c1`: do eixo da barra de canto à face.
/// Com A/u < 2·c1 a parede fica na barra: o contorno médio passa pelos eixos das barras de canto e he ≤ bw − 2·c1.
/// O piso de 1 cm só evita divisão por zero em viga sem largura para as barras; a biela reprova antes.
pub fn secao_vazada(bw: f64, h: f64, c1: f64) -> (f64, f64, f64) {
    let he = bw * h / (2.0 * (bw + h));
    if he >= 2.0 * c1 { return (he, bw - he, h - he); }
    let (b, a) = ((bw - 2.0 * c1).max(1.0), (h - 2.0 * c1).max(1.0));
    (he.min(b), b, a)
}
pub fn eta1_fissura(fyk: f64) -> f64 { if fyk >= 400.0 && fyk <= 550.0 { 2.25 } else if fyk > 550.0 { 1.4 } else { 1.0 } }
pub fn categoria_aco(fyk: f64) -> &'static str { if fyk <= 300.0 { "CA-25" } else if fyk <= 550.0 { "CA-50" } else { "CA-60" } }

#[derive(Debug, Clone, Serialize)]
pub struct Aco { pub fyk: f64, pub gs: f64, pub fyd: f64, pub Es: f64, pub eyd: f64, pub categoria: &'static str, pub eta1: f64, pub eta1Fissura: f64 }
pub fn aco(fyk: f64, gs: f64) -> Aco {
    let fyd = fyk / gs;
    Aco { fyk, gs, fyd, Es: ES, eyd: fyd / ES, categoria: categoria_aco(fyk), eta1: eta1(fyk), eta1Fissura: eta1_fissura(fyk) }
}

// ---------- aderência e ancoragem (9.3 e 9.4) ----------
/// 9.3.1: h altura da peça (ou da camada até a junta), y distância da barra à face inferior (cm).
pub fn zona_aderencia(h: Option<f64>, y: Option<f64>, inclinacao: Option<f64>, deslizante: bool) -> &'static str {
    if deslizante { return "ma"; }
    if let Some(i) = inclinacao { if i.is_finite() && i > 45.0 { return "boa"; } }
    let (h, y) = match (h.filter(|v| v.is_finite()), y.filter(|v| v.is_finite())) { (Some(h), Some(y)) => (h, y), _ => return "ma" };
    if h < 60.0 { if y <= 30.0 + 1e-9 { "boa" } else { "ma" } } else if h - y >= 30.0 - 1e-9 { "boa" } else { "ma" }
}
pub fn eta2(zona: &str) -> f64 { if zona == "ma" { 0.7 } else { 1.0 } }
pub fn eta3(phi: f64) -> f64 { if phi < 32.0 { 1.0 } else { (132.0 - phi) / 100.0 } }

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Ancoragem { pub eta1: f64, pub eta2: f64, pub eta3: f64, pub fctd: f64, pub fbd: f64, pub fyd: f64, pub lb: f64, pub alfa: f64, pub lbmin: f64, pub lbnec: f64 }
/// φ em mm; comprimentos em cm. `alfa` e `razao_as` ausentes valem 1.
pub fn ancoragem(phi: f64, fck: f64, fyk: f64, gc: f64, gs: f64, zona: &str, alfa: Option<f64>, razao_as: Option<f64>) -> Ancoragem {
    let (e1, e2, e3) = (eta1(fyk), eta2(zona), eta3(phi));
    let fctd = 0.7 * fctm(fck) / gc;
    let fbd = e1 * e2 * e3 * fctd;
    let fyd = fyk / gs;
    let lb = jmax((phi / 10.0) / 4.0 * fyd / fbd, 2.5 * phi); // 9.4.2.4: não menos que 25φ
    let alfa = alfa.filter(|v| v.is_finite()).unwrap_or(1.0);
    let razao = razao_as.filter(|v| v.is_finite()).unwrap_or(1.0);
    let lbmin = jmax(jmax(0.3 * lb, phi / 10.0 * 10.0), 10.0);
    Ancoragem { eta1: e1, eta2: e2, eta3: e3, fctd, fbd, fyd, lb, alfa, lbmin, lbnec: jmax(alfa * lb * razao, lbmin) }
}

// ---------- taxa mínima (Tabela 17.3) ----------
pub const FCK_TAB: [f64; 15] = [20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0, 60.0, 65.0, 70.0, 75.0, 80.0, 85.0, 90.0];
pub const RHO_TAB: [f64; 15] = [0.150, 0.150, 0.150, 0.164, 0.179, 0.194, 0.208, 0.211, 0.219, 0.226, 0.233, 0.239, 0.245, 0.251, 0.256];
pub const TAXA_MIN_ABS: f64 = 0.15;
/// ρmín da Tabela 17.3 (%), com interpolação linear entre classes; fora da faixa, o extremo; NaN se fck não for número.
pub fn rho_min_tab(fck: f64) -> f64 {
    if let Some(i) = FCK_TAB.iter().position(|&k| k == fck) { return RHO_TAB[i]; }
    let n = FCK_TAB.len();
    if fck < FCK_TAB[0] { return RHO_TAB[0]; }
    if fck > FCK_TAB[n - 1] { return RHO_TAB[n - 1]; }
    for i in 0..n - 1 {
        if fck > FCK_TAB[i] && fck < FCK_TAB[i + 1] {
            let t = (fck - FCK_TAB[i]) / (FCK_TAB[i + 1] - FCK_TAB[i]);
            return RHO_TAB[i] + t * (RHO_TAB[i + 1] - RHO_TAB[i]);
        }
    }
    f64::NAN
}

// ---------- cortante de laje sem armadura transversal (19.4.1) ----------
#[derive(Debug, Clone, Default)]
pub struct ParCortanteLaje { pub fck: f64, pub gc: f64, pub d: f64, pub bw: Option<f64>, pub As1: Option<f64>, pub VSd: Option<f64>, pub sigcp: Option<f64>, pub metade: bool, pub fckMax: Option<f64> }
#[derive(Debug, Clone, Serialize)]
pub struct CortanteLaje { pub fctd: f64, pub tauRd: f64, pub k: f64, pub rho1: f64, pub sigcp: f64, pub VRd1: f64, pub VSd: Option<f64>, pub ok: Option<bool>, pub razao: Option<f64> }
pub fn cortante_laje(o: &ParCortanteLaje) -> CortanteLaje {
    let fin = |v: Option<f64>| v.filter(|x| x.is_finite());
    let fck = match fin(o.fckMax) { Some(m) => jmin(o.fck, m), None => o.fck };
    let bw = fin(o.bw).unwrap_or(100.0);
    let d = o.d;
    let fctd = 0.7 * fctm(fck) / o.gc;
    let tauRd = 0.25 * fctd;
    let k = if o.metade { 1.0 } else { jmax((1.6 - d / 100.0).abs(), 1.0) };
    let rho1 = jmin(o.As1.unwrap_or(0.0) / (bw * d), 0.02);
    let sigcp = fin(o.sigcp).unwrap_or(0.0);
    let VRd1 = (tauRd / 10.0) * k * (1.2 + 40.0 * rho1) * bw * d + if sigcp != 0.0 { 0.15 * (sigcp / 10.0) * bw * d } else { 0.0 };
    let VSd = fin(o.VSd);
    CortanteLaje { fctd, tauRd, k, rho1, sigcp, VRd1, VSd, ok: VSd.map(|v| v <= VRd1 + 1e-9),
                   razao: VSd.map(|v| if VRd1 > 0.0 { v / VRd1 } else { f64::INFINITY }) }
}

// ---------- tensão no solo sob base rígida ----------
#[derive(Debug, Clone, Copy, Serialize)]
pub struct TensaoSolo { pub sigMed: f64, pub sigMax: f64, pub sigMin: f64, pub eA: f64, pub eB: f64, pub k: f64 }
/// N em kN; A, B, eA e eB em m (excentricidades em módulo). A base fica toda comprimida com k ≤ 1. Vale para sapatas e contenções.
pub fn tensao_solo(N: f64, A: f64, B: f64, eA: f64, eB: f64) -> TensaoSolo {
    let sigMed = N / (A * B);
    let k = 6.0 * eA / A + 6.0 * eB / B;
    TensaoSolo { sigMed, sigMax: sigMed * (1.0 + k), sigMin: sigMed * (1.0 - k), eA, eB, k }
}

// ---------- cobrimento (Tabela 7.2) e fissura (Tabela 13.4) ----------
/// Classe de agressividade: 1 a 4, ou "I" a "IV".
pub fn caa_num(v: &Value) -> Option<u32> {
    let n = match v {
        Value::String(s) => match s.to_uppercase().as_str() { "I" => 1.0, "II" => 2.0, "III" => 3.0, "IV" => 4.0, _ => crate::js::number(v) },
        _ => crate::js::number(v),
    };
    if n >= 1.0 && n <= 4.0 && n.floor() == n { Some(n as u32) } else { None }
}
fn tabela_cobrimento(protendido: bool, elemento: &str) -> Option<[f64; 4]> {
    match (protendido, elemento) {
        (false, "laje") => Some([20.0, 25.0, 35.0, 45.0]),
        (false, "viga") | (false, "pilar") => Some([25.0, 30.0, 40.0, 50.0]),
        (false, "solo") => Some([30.0, 30.0, 40.0, 50.0]),
        (true, "laje") => Some([25.0, 30.0, 40.0, 50.0]),
        (true, "viga") | (true, "pilar") => Some([30.0, 35.0, 45.0, 55.0]),
        _ => None,
    }
}
pub fn cobrimento(elemento: &str, caa: &Value, protendido: bool) -> Value {
    match (caa_num(caa), tabela_cobrimento(protendido, elemento)) {
        (Some(n), Some(lin)) => {
            let c = lin[(n - 1) as usize];
            json!({ "caa": n, "elemento": elemento, "protendido": protendido, "cnom": c, "dc": 10, "dmaxAgregado": 1.2 * c,
                    "pilarJuntoFundacao": if !protendido && elemento == "pilar" { json!(jmax(c, 45.0)) } else { Value::Null },
                    "faceRevestidaMin": if elemento == "laje" || elemento == "viga" { json!(15) } else { Value::Null }, "reducaoClasseMaior": 5 })
        }
        _ => json!({ "erro": "Elemento ou classe de agressividade inválidos (elemento: laje, viga, pilar ou solo; CAA de I a IV)." }),
    }
}
pub fn lim_wk(caa: u32) -> f64 { match caa { 1 => 0.4, 4 => 0.2, _ => 0.3 } }
pub fn limite_fissura(caa: &Value) -> Value {
    match caa_num(caa) { Some(n) => json!({ "caa": n, "wk": lim_wk(n) }), None => json!({ "erro": "Classe de agressividade inválida (I a IV)." }) }
}

// ---------- ponderação dos materiais (Tabela 12.1) e das ações ----------
pub fn gamas(combinacao: Option<&str>, condicoes_desfavoraveis: bool) -> Value {
    let c = combinacao.unwrap_or("normal");
    let g = match c { "normal" => (1.4, 1.15), "especial" | "construcao" => (1.2, 1.15), "excepcional" => (1.2, 1.0),
                      _ => return json!({ "erro": "Combinação desconhecida (normal, especial, construcao ou excepcional)." }) };
    let f = if condicoes_desfavoraveis { 1.1 } else { 1.0 };
    json!({ "combinacao": c, "gc": g.0 * f, "gs": g.1, "condicoesDesfavoraveis": f != 1.0 })
}
pub const REGRA_PADRAO: &str = "nbr6118";
/// Coeficientes (γg, γq) das ações agrupadas: NBR 8681:2025 (Tabelas 2 e 5) ou NBR 6118 (Tabela 11.1).
pub fn coef_agrupada(regra: &str, combinacao: &str) -> Option<(f64, f64)> {
    match (regra, combinacao) {
        ("nbr8681", "normal") => Some((1.35, 1.5)), ("nbr8681", "especial") | ("nbr8681", "construcao") => Some((1.25, 1.3)), ("nbr8681", "excepcional") => Some((1.15, 1.0)),
        ("nbr6118", "normal") => Some((1.4, 1.4)), ("nbr6118", "especial") | ("nbr6118", "construcao") => Some((1.3, 1.2)), ("nbr6118", "excepcional") => Some((1.2, 1.0)),
        _ => None,
    }
}
pub fn combinacao(regra: Option<&str>, comb: Option<&str>, G: Option<f64>, Q: Option<f64>, favoravel: bool) -> Value {
    let (regra, comb) = (regra.unwrap_or(REGRA_PADRAO), comb.unwrap_or("normal"));
    match coef_agrupada(regra, comb) {
        None => json!({ "erro": "Regra (nbr6118 ou nbr8681) ou combinação (normal, especial, construcao, excepcional) desconhecida." }),
        Some((gg0, gq)) => {
            let gg = if favoravel { 1.0 } else { gg0 };
            let (G, Q) = (G.filter(|v| v.is_finite()).unwrap_or(0.0), Q.filter(|v| v.is_finite()).unwrap_or(0.0));
            json!({ "regra": regra, "combinacao": comb, "gg": gg, "gq": gq, "G": G, "Q": Q, "Fd": gg * G + gq * Q })
        }
    }
}
/// (nome, ψ0, ψ1, ψ2) da NBR 8681:2025, Tabela 6.
pub fn psi_tab(acao: &str) -> Option<(&'static str, f64, f64, f64)> {
    match acao {
        "residencial" => Some(("Edifícios sem predominância de pesos e equipamentos fixos nem de elevadas concentrações de pessoas (residenciais, de acesso restrito)", 0.5, 0.4, 0.3)),
        "comercial" => Some(("Edifícios com predominância de equipamentos fixos ou de elevadas concentrações de pessoas (comerciais, de escritórios e de acesso público)", 0.7, 0.6, 0.4)),
        "biblioteca" => Some(("Bibliotecas, arquivos, depósitos, oficinas, garagens e coberturas", 0.8, 0.7, 0.6)),
        "silo" => Some(("Silos e reservatórios", 1.0, 1.0, 1.0)),
        "vento" => Some(("Pressão dinâmica do vento", 0.6, 0.3, 0.0)),
        "temperatura" => Some(("Variações uniformes de temperatura", 0.6, 0.5, 0.3)),
        _ => None,
    }
}
pub fn psi(acao: &str) -> Value {
    match psi_tab(acao) { Some((nome, p0, p1, p2)) => json!({ "acao": acao, "nome": nome, "psi0": p0, "psi1": p1, "psi2": p2 }), None => json!({ "erro": "Ação desconhecida." }) }
}
pub fn combinacao_servico(acao: &str, G: Option<f64>, Q: Option<f64>) -> Value {
    match psi_tab(acao) {
        None => json!({ "erro": "Ação desconhecida." }),
        Some((_, _, p1, p2)) => {
            let (G, Q) = (G.filter(|v| v.is_finite()).unwrap_or(0.0), Q.filter(|v| v.is_finite()).unwrap_or(0.0));
            json!({ "acao": acao, "psi1": p1, "psi2": p2, "frequente": G + p1 * Q, "quasePermanente": G + p2 * Q })
        }
    }
}

// ---------- linha de verificação ----------
#[derive(Debug, Clone, Serialize)]
pub struct Verificacao { pub id: String, pub nome: String, pub valor: Option<f64>, pub limite: Option<f64>, pub sentido: &'static str, pub razao: Option<f64>, pub status: &'static str, pub item: String, pub unidade: String }
pub fn verificacao(id: &str, nome: &str, valor: Option<f64>, limite: Option<f64>, sentido: &str, item: &str, unidade: &str) -> Verificacao {
    let s = if sentido == ">=" { ">=" } else { "<=" };
    let (v, l) = (valor.filter(|x| x.is_finite()), limite.filter(|x| x.is_finite()));
    let (st, raz) = match (v, l) {
        (Some(v), Some(l)) => {
            let tol = 1e-9 * jmax(1.0, l.abs());
            let ok = if s == "<=" { v <= l + tol } else { v >= l - tol };
            let raz = if s == "<=" { if l != 0.0 { v / l } else if v <= 0.0 { 0.0 } else { f64::INFINITY } }
                      else if v != 0.0 { l / v } else if l <= 0.0 { 0.0 } else { f64::INFINITY };
            (if ok { "Atende" } else { "Revisar" }, Some(raz))
        }
        _ => ("Pendente", None),
    };
    Verificacao { id: id.into(), nome: nome.into(), valor: v, limite: l, sentido: s, razao: raz, status: st, item: item.into(), unidade: unidade.into() }
}
pub fn resumo_verificacoes(lista: &[Verificacao]) -> Value {
    let c = |s: &str| lista.iter().filter(|x| x.status == s).count();
    let (a, r, p) = (c("Atende"), c("Revisar"), c("Pendente"));
    json!({ "Atende": a, "Revisar": r, "Pendente": p, "total": lista.len(), "status": if r > 0 { "Revisar" } else if p > 0 { "Pendente" } else { "Atende" } })
}

// ---------- bitolas e quantitativo ----------
pub const BITOLAS: [f64; 10] = [5.0, 6.3, 8.0, 10.0, 12.5, 16.0, 20.0, 25.0, 32.0, 40.0];
pub fn area_barra(phi: f64) -> f64 { std::f64::consts::PI * phi * phi / 400.0 }
pub fn massa_linear(phi: f64) -> f64 { area_barra(phi) / 1e4 * MASSA_ACO }
#[derive(Debug, Clone)]
pub struct ItemQuant { pub phi: f64, pub n: f64, pub comp: f64 }
pub fn quantitativo(itens: &[ItemQuant], perdas: Option<f64>) -> Value {
    let perdas = perdas.filter(|v| v.is_finite()).unwrap_or(PERDA_PADRAO);
    let mut por: Vec<(f64, f64)> = Vec::new();
    for it in itens {
        if !(it.phi.is_finite() && it.n.is_finite() && it.comp.is_finite()) { continue; }
        match por.iter_mut().find(|p| p.0 == it.phi) { Some(p) => p.1 += it.n * it.comp, None => por.push((it.phi, it.n * it.comp)) }
    }
    por.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut tot = 0.0;
    let linhas: Vec<Value> = por.iter().map(|&(phi, comp)| {
        let m = comp * massa_linear(phi);
        tot += m;
        json!({ "phi": phi, "comp": comp, "massaLinear": massa_linear(phi), "massa": m, "massaComPerdas": m * (1.0 + perdas) })
    }).collect();
    json!({ "perdas": perdas, "linhas": linhas, "massa": tot, "massaComPerdas": tot * (1.0 + perdas) })
}

// ---------- desenho: lista de traços -> SVG ----------
/// Número com 2 casas, sem zeros à direita.
pub fn n2(v: f64) -> String {
    let s = to_fixed(if v.is_finite() { v } else { 0.0 }, 2);
    let t = if let Some(p) = s.find('.') {
        let (ip, fp) = s.split_at(p);
        let f = fp[1..].trim_end_matches('0');
        if f.is_empty() { ip.to_string() } else { format!("{ip}.{f}") }
    } else { s };
    if t == "-0" { "0".into() } else { t }
}
fn esc_xml(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
fn num(v: &Value, k: &str) -> f64 { v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) }
fn texto_js(v: Option<&Value>) -> String {
    match v { None | Some(Value::Null) => String::new(), Some(Value::String(s)) => s.clone(), Some(x) => x.to_string() }
}
pub fn desenho_svg(o: &Value) -> String {
    let (lg, al) = (num(o, "largura"), num(o, "altura"));
    let vb: Vec<f64> = match o.get("viewBox").and_then(|v| v.as_array()) {
        Some(a) => a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect(),
        None => vec![0.0, 0.0, lg, al],
    };
    let mut out = vec![format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"{}\">", n2(lg), n2(al),
                               vb.iter().map(|x| n2(*x)).collect::<Vec<_>>().join(" "))];
    let vazio = vec![];
    for t in o.get("tracos").and_then(|v| v.as_array()).unwrap_or(&vazio) {
        let cls = match t.get("classe") { Some(c) if crate::js::truthy(&Some(c.clone())) => format!(" class=\"{}\"", esc_xml(&texto_js(Some(c)))), _ => String::new() };
        match t.get("t").and_then(|v| v.as_str()).unwrap_or("") {
            "linha" => out.push(format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{cls}/>", n2(num(t, "x1")), n2(num(t, "y1")), n2(num(t, "x2")), n2(num(t, "y2")))),
            "ret" => out.push(format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{cls}/>", n2(num(t, "x")), n2(num(t, "y")), n2(num(t, "w")), n2(num(t, "h")))),
            "circ" => out.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{cls}/>", n2(num(t, "cx")), n2(num(t, "cy")), n2(num(t, "r")))),
            "poli" => {
                let pts = t.get("pts").and_then(|v| v.as_array()).map(|a| a.iter().map(|p| {
                    let x = p.get(0).and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = p.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0);
                    format!("{},{}", n2(x), n2(y))
                }).collect::<Vec<_>>().join(" ")).unwrap_or_default();
                let tag = if crate::js::truthy(&t.get("fechado").cloned()) { "polygon" } else { "polyline" };
                out.push(format!("<{tag} points=\"{pts}\"{cls}/>"));
            }
            "texto" => {
                let anc = match t.get("ancora").and_then(|v| v.as_str()) { Some(a) if !a.is_empty() && a != "start" => format!(" text-anchor=\"{}\"", esc_xml(a)), _ => String::new() };
                let tam = match t.get("tam").and_then(|v| v.as_f64()) { Some(x) if x.is_finite() => format!(" font-size=\"{}\"", n2(x)), _ => String::new() };
                out.push(format!("<text x=\"{}\" y=\"{}\"{anc}{tam}{cls}>{}</text>", n2(num(t, "x")), n2(num(t, "y")), esc_xml(&texto_js(t.get("texto")))));
            }
            _ => {}
        }
    }
    out.push("</svg>".into());
    out.concat()
}

// ---------- chamadas pelo nome (api.rs) ----------
fn f(o: &Value, k: &str) -> f64 { o.get(k).map_or(f64::NAN, |v| v.as_f64().unwrap_or(f64::NAN)) }
fn fo(o: &Value, k: &str) -> Option<f64> { o.get(k).and_then(|v| v.as_f64()).filter(|x| x.is_finite()) }
fn s<'a>(o: &'a Value, k: &str) -> Option<&'a str> { o.get(k).and_then(|v| v.as_str()) }
fn b(o: &Value, k: &str) -> bool { crate::js::truthy(&o.get(k).cloned()) }
fn ser<T: Serialize>(v: T) -> Value { serde_json::to_value(v).unwrap_or(Value::Null) }

/// Despacha `FceNucleo.<funcao>` com o objeto de entrada `o`.
pub fn chamar(funcao: &str, o: &Value) -> Option<Value> {
    Some(match funcao {
        "normas" => normas(),
        "concreto" => ser(concreto(f(o, "fck"), fo(o, "gc").unwrap_or(1.4), fo(o, "alphaE").unwrap_or(1.0))),
        "aco" => ser(aco(f(o, "fyk"), fo(o, "gs").unwrap_or(1.15))),
        "zonaAderencia" => json!(zona_aderencia(o.get("h").and_then(|v| v.as_f64()), o.get("y").and_then(|v| v.as_f64()), o.get("inclinacao").and_then(|v| v.as_f64()), b(o, "deslizante"))),
        "ancoragem" => ser(ancoragem(f(o, "phi"), f(o, "fck"), f(o, "fyk"), f(o, "gc"), f(o, "gs"), s(o, "zona").unwrap_or(""), fo(o, "alfa"), fo(o, "razaoAs"))),
        "taxaMinima" => { let r = rho_min_tab(f(o, "fck")); json!({ "rho": r, "rhoAbs": TAXA_MIN_ABS, "AsMin": fo(o, "Ac").map(|ac| r / 100.0 * ac) }) }
        "cortanteLaje" => ser(cortante_laje(&ParCortanteLaje {
            fck: f(o, "fck"), gc: f(o, "gc"), d: f(o, "d"), bw: fo(o, "bw"),
            As1: match o.get("As1") { None | Some(Value::Null) => None, Some(v) => Some(v.as_f64().unwrap_or(f64::NAN)) },
            VSd: fo(o, "VSd"), sigcp: fo(o, "sigcp"), metade: b(o, "metade"), fckMax: fo(o, "fckMax") })),
        "tensaoSolo" => ser(tensao_solo(f(o, "N"), f(o, "A"), f(o, "B"), f(o, "eA"), f(o, "eB"))),
        "cobrimento" => cobrimento(s(o, "elemento").unwrap_or(""), o.get("caa").unwrap_or(&Value::Null), b(o, "protendido")),
        "limiteFissura" => limite_fissura(o.get("caa").unwrap_or(&Value::Null)),
        "gamas" => gamas(s(o, "combinacao").filter(|x| !x.is_empty()), b(o, "condicoesDesfavoraveis")),
        "combinacao" => combinacao(s(o, "regra").filter(|x| !x.is_empty()), s(o, "combinacao").filter(|x| !x.is_empty()), fo(o, "G"), fo(o, "Q"), b(o, "favoravel")),
        "psi" => psi(s(o, "acao").unwrap_or("")),
        "combinacaoServico" => combinacao_servico(s(o, "acao").unwrap_or(""), fo(o, "G"), fo(o, "Q")),
        "verificacao" => ser(verificacao(s(o, "id").unwrap_or(""), s(o, "nome").unwrap_or(""), fo(o, "valor"), fo(o, "limite"), s(o, "sentido").unwrap_or("<="), s(o, "item").unwrap_or(""), s(o, "unidade").unwrap_or(""))),
        "quantitativo" => {
            let vazio = vec![];
            let itens: Vec<ItemQuant> = o.get("itens").and_then(|v| v.as_array()).unwrap_or(&vazio).iter()
                .map(|it| ItemQuant { phi: f(it, "phi"), n: f(it, "n"), comp: f(it, "comp") }).collect();
            quantitativo(&itens, fo(o, "perdas"))
        }
        "desenhoSVG" => json!(desenho_svg(o)),
        _ => return None,
    })
}
