//! Empuxos de terra (Rankine 1857 e Coulomb 1776), estabilidade de muros de arrimo (gravidade e em L) e armadura do muro em L.
//! Unidades: m, kN, kPa, graus; seções em cm, bitolas em mm, fck e fyk em MPa. Tudo por metro de muro.

use crate::flexao as E;
use crate::js::{de_num, de_num_nulo0, de_texto, de_valor, jmax, jmin, nan, number, ou, to_fixed, truthy};
use crate::nucleo as N;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const GAMA_W: f64 = 10.0; // kN/m³
const PI: f64 = std::f64::consts::PI;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Coefs { pub ka: f64, pub k0: f64, pub kp: f64 }

/// Rankine: Ka, K0 e Kp (com terrapleno inclinado de β, a fórmula de Rankine para β ≠ 0).
pub fn coefs(phiDeg: f64, betaDeg: f64) -> Coefs {
    let phi = phiDeg * PI / 180.0;
    let beta = betaDeg * PI / 180.0;
    let k0 = 1.0 - phi.sin();
    if betaDeg.abs() < 1e-9 {
        let ka = (PI / 4.0 - phi / 2.0).tan().powi(2);
        let kp = (PI / 4.0 + phi / 2.0).tan().powi(2);
        return Coefs { ka, k0, kp };
    }
    let (cb, cp) = (beta.cos(), phi.cos());
    let d = jmax(0.0, cb * cb - cp * cp).sqrt();
    Coefs { ka: cb * (cb - d) / (cb + d), k0, kp: cb * (cb + d) / (cb - d) }
}

/// Recusa do empuxo: `{ erro }` ou `{ erro, erros }`.
#[derive(Debug, Clone, Serialize)]
pub struct Erro {
    pub erro: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub erros: Option<Vec<String>>,
}
fn erro1(m: impl Into<String>) -> Erro { Erro { erro: m.into(), erros: None } }

pub fn coefsCoulomb(phiDeg: f64, betaDeg: f64, alphaDeg: f64, deltaDeg: f64) -> Result<Coefs, Erro> {
    let (phi, beta, alpha, delta) = (phiDeg * PI / 180.0, betaDeg * PI / 180.0, alphaDeg * PI / 180.0, deltaDeg * PI / 180.0);
    let k0 = 1.0 - phi.sin();
    let (sa, sad, sap, sab) = (alpha.sin(), (alpha - delta).sin(), (alpha + delta).sin(), (alpha + beta).sin());
    if sa <= 1e-6 || sad <= 1e-6 || sap <= 1e-6 || sab <= 1e-6 { return Err(erro1("Geometria de Coulomb inválida (α, δ ou β incompatíveis).")); }
    let radA = ((phi + delta).sin() * (phi - beta).sin()) / (sad * sab);
    if radA < 0.0 { return Err(erro1("No estado ativo de Coulomb, φ deve ser ≥ β.")); }
    let ka = (alpha + phi).sin().powi(2) / (sa * sa * sad * (1.0 + radA.sqrt()).powi(2));
    let radP = ((phi + delta).sin() * (phi + beta).sin()) / (sap * sab);
    let denomP = 1.0 - jmax(0.0, radP).sqrt();
    if radP >= 1.0 - 1e-9 { return Err(erro1("Empuxo passivo de Coulomb inválido para esta geometria (sin(φ+δ)·sin(φ+β) ≥ sin(α+δ)·sin(α+β)): reduza δ ou ajuste α/β.")); }
    let kp = if denomP > 1e-6 { (alpha - phi).sin().powi(2) / (sa * sa * sap * denomP.powi(2)) } else { f64::INFINITY };
    Ok(Coefs { ka, k0, kp })
}

/// Entrada do empuxo (`calcular`) e do muro (`verificarMuro`): o mesmo objeto serve às duas.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Entrada {
    #[serde(deserialize_with = "de_num")] pub H: f64,
    #[serde(deserialize_with = "de_num")] pub gamma: f64,
    #[serde(deserialize_with = "de_num_nulo0")] pub phi: f64, // φ = null vale 0 (como `null >= 0` no JavaScript)
    #[serde(deserialize_with = "de_num")] pub beta: f64,
    #[serde(deserialize_with = "de_num")] pub c: f64,
    #[serde(deserialize_with = "de_num")] pub q: f64,
    #[serde(deserialize_with = "de_texto")] pub teoria: Option<String>,
    #[serde(deserialize_with = "de_texto")] pub estado: Option<String>,
    #[serde(deserialize_with = "de_num")] pub alpha: f64,
    #[serde(deserialize_with = "de_valor")] pub delta: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub zNA: Option<Value>,
    #[serde(deserialize_with = "de_num")] pub gammaSat: f64,
    // muro
    #[serde(deserialize_with = "de_num")] pub B: f64,
    #[serde(deserialize_with = "de_num")] pub bTopo: f64,
    #[serde(deserialize_with = "de_num")] pub hBase: f64,
    #[serde(deserialize_with = "de_num")] pub gConc: f64,
    #[serde(deserialize_with = "de_texto")] pub tipoMuro: Option<String>,
    #[serde(deserialize_with = "de_num")] pub hAguaPe: f64,
    #[serde(deserialize_with = "de_valor")] pub subpressao: Option<Value>,
    #[serde(deserialize_with = "de_num")] pub deltaB: f64,
    #[serde(deserialize_with = "de_num")] pub sigAdm: f64,
    #[serde(deserialize_with = "de_num")] pub ponta: f64,
    #[serde(deserialize_with = "de_texto")] pub face: Option<String>,
    // armadura do muro em L: cob e esp em cm, dia em mm, trecho em m
    #[serde(deserialize_with = "de_valor")] pub muroOn: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub estrOn: Option<Value>,
    #[serde(deserialize_with = "de_num")] pub fck: f64, #[serde(deserialize_with = "de_num")] pub fyk: f64,
    #[serde(deserialize_with = "de_num")] pub gc: f64, #[serde(deserialize_with = "de_num")] pub gs: f64,
    #[serde(deserialize_with = "de_num")] pub gg: f64, #[serde(deserialize_with = "de_num")] pub gq: f64,
    pub caa: Value,
    #[serde(deserialize_with = "de_num")] pub cob: f64, #[serde(deserialize_with = "de_num")] pub dia: f64,
    #[serde(deserialize_with = "de_num")] pub esp: f64, #[serde(deserialize_with = "de_num")] pub trecho: f64,
}

impl Default for Entrada {
    fn default() -> Self {
        Entrada { H: nan(), gamma: nan(), phi: nan(), beta: nan(), c: nan(), q: nan(), teoria: None, estado: None, alpha: nan(), delta: None, zNA: None, gammaSat: nan(),
                  B: nan(), bTopo: nan(), hBase: nan(), gConc: nan(), tipoMuro: None, hAguaPe: nan(), subpressao: None, deltaB: nan(), sigAdm: nan(), ponta: nan(), face: None,
                  muroOn: None, estrOn: None, fck: nan(), fyk: nan(), gc: nan(), gs: nan(), gg: nan(), gq: nan(), caa: Value::Null, cob: nan(), dia: nan(), esp: nan(), trecho: nan() }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Calculo {
    pub teoria: String, pub estado: String, pub alpha: f64, pub delta: f64, pub thetaEdeg: f64,
    pub K: f64, pub ka: f64, pub k0: f64, pub kp: f64, pub H: f64, pub q: f64, pub c: f64, pub avisos: Vec<String>,
    pub temNA: bool, pub zNA: f64, pub gSub: f64, pub cTerm: f64, pub p0: f64, pub pNA: f64, pub pH: f64, pub pw: f64,
    pub E_solo_q: f64, pub Eh_solo_q: f64, pub Ew: f64, pub Eh: f64, pub Ev: f64, pub Etot: f64, pub yRes: f64, pub Mbase: f64,
}

/// Trecho de altura h com pressão linear de pA (topo) a pB (base), sem a parte de tração: força e braço acima da base do trecho.
fn trapezio(h: f64, pA: f64, pB: f64) -> (f64, f64) {
    if !(h > 0.0) || (pA <= 0.0 && pB <= 0.0) { return (0.0, 0.0); }
    let (mut h, mut pA) = (h, pA);
    if pA < 0.0 { h = h * pB / (pB - pA); pA = 0.0; }
    else if pB < 0.0 { let hc = h * pA / (pA - pB); return (0.5 * pA * hc, h - hc + 2.0 * hc / 3.0); }
    (0.5 * (pA + pB) * h, h * (2.0 * pA + pB) / (3.0 * (pA + pB)))
}
struct Solo { E: f64, M: f64, p0: f64, pa: f64, pz: f64 }
/// Empuxo do solo e da sobrecarga (na direção da resultante) até a profundidade z, com o momento em relação a z.
fn solo(z: f64, g: f64, gSub: f64, zNA: f64, K: f64, q: f64, cTerm: f64) -> Solo {
    let za = jmin(z, zNA);
    let (p0, pa, pz) = (K * q + cTerm, K * (g * za + q) + cTerm, K * (g * za + gSub * (z - za) + q) + cTerm);
    let (a, b) = (trapezio(za, p0, pa), trapezio(z - za, pa, pz));
    Solo { E: a.0 + b.0, M: a.0 * (z - za + a.1) + b.0 * b.1, p0, pa, pz }
}
/// γsat do dado, ou γnat quando ausente.
fn gama_sat(p: &Entrada) -> f64 { if p.gammaSat.is_nan() { p.gamma } else { p.gammaSat } }

pub fn calcular(p: &Entrada) -> Result<Calculo, Erro> {
    let mut erros: Vec<String> = Vec::new();
    if !(p.H > 0.0) { erros.push("Informe a altura H (> 0).".into()); }
    if !(p.gamma > 0.0) { erros.push("Informe o peso específico γnat (> 0).".into()); }
    if !(p.phi >= 0.0 && p.phi < 60.0) { erros.push("Ângulo de atrito φ deve estar entre 0° e 60° (φ = 0 vale para argila em condição não drenada, com coesão c).".into()); }
    let beta = ou(Some(p.beta), 0.0);
    if beta.abs() > 1e-9 && beta.abs() >= p.phi { erros.push("Inclinação do terrapleno |β| deve ser menor que φ.".into()); }
    if p.c < 0.0 || p.q < 0.0 { erros.push("Sobrecarga e coesão não podem ser negativas.".into()); }
    let teoria = p.teoria.as_deref().filter(|t| !t.is_empty()).unwrap_or("rankine");
    let estado = p.estado.as_deref().filter(|t| !t.is_empty()).unwrap_or("ativo");
    if teoria != "rankine" && teoria != "coulomb" { erros.push("Teoria desconhecida: escolha Rankine ou Coulomb.".into()); }
    if !["ativo", "repouso", "passivo"].contains(&estado) { erros.push("Estado de empuxo desconhecido: escolha ativo, repouso ou passivo.".into()); }
    let alpha = if p.alpha > 0.0 { p.alpha } else { 90.0 };
    let dado = match &p.delta { None | Some(Value::Null) => None, Some(Value::String(s)) if s.is_empty() => None, Some(v) => Some(number(v)) };
    let delta = match dado { Some(d) if d.is_finite() => d, _ => 2.0 * p.phi / 3.0 };
    if teoria == "coulomb" && estado != "repouso" {
        if !(alpha > 30.0 && alpha <= 135.0) { erros.push("Inclinação α da face interna do muro deve estar entre 30° e 135°.".into()); }
        if delta < 0.0 || delta > p.phi { erros.push("Atrito solo-muro δ deve estar entre 0° e φ.".into()); }
    }
    let zna_dado = match &p.zNA { None | Some(Value::Null) => None, Some(Value::String(s)) if s.is_empty() => None, Some(v) => Some(number(v)) };
    if let Some(z) = zna_dado {
        if !(z >= 0.0) { erros.push("A profundidade do nível d'água não pode ser negativa.".into()); }
        else if z < p.H && !(gama_sat(p) > GAMA_W) { erros.push("Com nível d'água, γsat deve ser maior que 10 kN/m³.".into()); }
    }
    if !erros.is_empty() { return Err(Erro { erro: erros[0].clone(), erros: Some(erros) }); }

    let mut cs = coefs(p.phi, beta);
    if teoria == "coulomb" && estado != "repouso" {
        cs = coefsCoulomb(p.phi, beta, alpha, delta).map_err(|e| Erro { erro: e.erro.clone(), erros: Some(vec![e.erro]) })?;
    }
    let K = if estado == "ativo" { cs.ka } else if estado == "repouso" { cs.k0 } else { cs.kp };
    let H = p.H;
    let q = ou(Some(p.q), 0.0);
    let c = ou(Some(p.c), 0.0);
    let temNA = zna_dado.is_some_and(|z| z < H);
    let zNA = if temNA { zna_dado.unwrap() } else { H };
    let gSub = if temNA { gama_sat(p) - GAMA_W } else { 0.0 };

    let mut avisos: Vec<String> = Vec::new();
    if H > 15.0 { avisos.push(format!("H = {} m é incomum para muro de arrimo. Confira o valor e o separador decimal (use vírgula; \"1.500\" é lido como mil e quinhentos).", H)); }
    if p.phi == 0.0 && c <= 0.0 { avisos.push("φ = 0 sem coesão: o solo se comporta como fluido (K = 1). Para argila em condição não drenada informe a coesão c.".into()); }
    let mut cEf = c;
    if teoria == "coulomb" && estado != "repouso" && c > 0.0 {
        cEf = 0.0;
        avisos.push("A teoria clássica de Coulomb assume solo sem coesão (c = 0 foi adotado no cálculo de Coulomb; use Rankine para considerar c).".into());
    }
    if teoria == "coulomb" && estado != "repouso" && (alpha - 90.0).abs() > 1e-9 {
        avisos.push(format!("Face interna inclinada (α = {}°): o empuxo usa α, mas a verificação do muro mantém a face interna vertical e não soma o peso do solo sobre a face inclinada.", alpha));
    }
    if teoria == "coulomb" && estado == "passivo" && delta > p.phi / 2.0 + 1e-9 {
        avisos.push("No empuxo passivo, a superfície plana de Coulomb superestima Kp para δ > φ/2.".into());
    }

    let cTerm = if estado == "ativo" { -2.0 * cEf * K.sqrt() } else if estado == "passivo" { 2.0 * cEf * K.sqrt() } else { 0.0 };
    let t = solo(H, p.gamma, gSub, zNA, K, q, cTerm);
    let h2 = H - zNA;
    let (Ew, yw, E_solo_q) = (if temNA { 0.5 * GAMA_W * h2 * h2 } else { 0.0 }, h2 / 3.0, t.E);
    // Inclinação da resultante em relação à horizontal: Coulomb, (90° − α) + δ no ativo e (90° − α) − δ no passivo, em que o solo sobe e o
    // atrito na parede troca de sentido; Rankine com terrapleno inclinado, θ = β.
    let thetaE = if teoria == "coulomb" && estado != "repouso" { (90.0 - alpha + if estado == "passivo" { -delta } else { delta }) * PI / 180.0 }
                 else if teoria == "rankine" && estado != "repouso" { beta * PI / 180.0 } else { 0.0 };
    let Eh_solo_q = E_solo_q * thetaE.cos();
    let Ev = E_solo_q * thetaE.sin();
    let Eh = Eh_solo_q + Ew;
    let Etot = (Eh * Eh + Ev * Ev).sqrt();
    let Mbase_solo = t.M * thetaE.cos();
    let Mbase = Mbase_solo + Ew * yw;
    let yRes = if Eh > 0.0 { Mbase / Eh } else { 0.0 };
    Ok(Calculo { teoria: teoria.into(), estado: estado.into(), alpha, delta, thetaEdeg: thetaE * 180.0 / PI, K, ka: cs.ka, k0: cs.k0, kp: cs.kp, H, q, c, avisos, temNA, zNA, gSub, cTerm, p0: jmax(0.0, t.p0), pNA: jmax(0.0, t.pa), pH: jmax(0.0, t.pz),
                 pw: if temNA { GAMA_W * h2 } else { 0.0 }, E_solo_q, Eh_solo_q, Ew, Eh, Ev, Etot, yRes, Mbase })
}

/// Resultante na base de uma situação (sem ou com a sobrecarga sobre o talão).
#[derive(Debug, Clone, Serialize)]
pub struct Apoio { pub W: f64, pub xR: f64, pub e: f64, pub tercoOk: bool, pub sigMax: f64, pub sigMin: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Muro {
    pub tipo: String, pub face: &'static str, pub B: f64, pub bTopo: f64, pub hBase: f64, pub H: f64, pub ponta: f64, pub talao: f64, pub dh: f64, pub deltaDeg: f64,
    pub Eh: f64, pub Ev: f64, pub yRes: f64, pub Wconc: f64, pub Wsolo: f64, pub qTalao: f64, pub EvEst: f64, pub Wtot: f64, pub Wef: f64, pub U: f64, pub xU: f64, pub uPe: f64, pub uCalc: f64,
    pub Efw: f64, pub hAguaPe: f64, pub flutua: bool, pub Mest: f64, pub Mtomb: f64, pub FStomb: f64, pub FSdesl: f64, pub xR: f64, pub e: f64, pub eLim: f64,
    pub tercoOk: bool, pub sigMax: f64, pub sigMin: f64, pub sigAdm: Option<f64>, pub FScap: Option<f64>, pub tombOk: bool, pub deslOk: bool,
    /// `None` sem σadm: a tensão no solo fica sem conferência.
    pub capOk: Option<bool>, pub sem: Apoio, pub com: Option<Apoio>, pub ok: bool,
}
/// Com empuxo passivo não há verificação de muro: ele é resistência, não ação.
#[derive(Debug, Clone, Serialize)]
pub struct MuroPendente { pub pendente: bool, pub ok: bool, pub tipo: String, pub B: f64, pub bTopo: f64, pub hBase: f64, pub H: f64, pub ponta: f64, pub face: &'static str, pub motivo: &'static str }
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum SituacaoMuro { Pendente(MuroPendente), Calculado(Box<Muro>) }

/// Resultante W com momento M em relação ao pé: posição, excentricidade e tensões. Base toda comprimida: a conta das sapatas
/// (`nucleo::tensao_solo`). Fora do terço central, o triângulo sobre 3 vezes a distância da resultante à borda mais próxima.
fn apoio(W: f64, M: f64, B: f64) -> Apoio {
    if W <= 1e-9 { return Apoio { W, xR: 0.0, e: B / 2.0, tercoOk: false, sigMax: f64::INFINITY, sigMin: 0.0 }; }
    let xR = M / W;
    let e = B / 2.0 - xR;
    let t = N::tensao_solo(W, B, 1.0, e.abs(), 0.0);
    let ok = e.abs() <= B / 6.0 + 1e-9;
    let borda = jmin(xR, B - xR);
    Apoio { W, xR, e, tercoOk: ok, sigMax: if ok { t.sigMax } else if borda > 1e-9 { 2.0 * W / (3.0 * borda) } else { f64::INFINITY }, sigMin: if ok { t.sigMin } else { 0.0 } }
}

/// Muro em L: x a partir do pé; ponta, fuste e talão. O empuxo vai para o plano vertical no fim do talão, onde o terrapleno inclinado
/// está talão·tgβ mais alto. A sobrecarga sobre o talão fica fora do tombamento e do deslizamento.
pub fn verificarMuro(p: &Entrada, emp: &Calculo) -> Result<SituacaoMuro, Erro> {
    let (H, B, bTopo) = (emp.H, p.B, p.bTopo);
    let hBase = ou(Some(p.hBase), 0.4);
    let gConc = ou(Some(p.gConc), 25.0);
    let mut ponta = if p.ponta.is_nan() { 0.0 } else { p.ponta };
    if !(B > 0.0) { return Err(erro1("Informe a largura da base B (> 0).")); }
    if !(bTopo > 0.0 && bTopo <= B) { return Err(erro1("Espessura do topo/fuste deve ser > 0 e ≤ B.")); }
    let tipo = p.tipoMuro.as_deref().filter(|t| !t.is_empty()).unwrap_or("gravidade");
    let face = if p.face.as_deref() == Some("pe") { "pe" } else { "solo" };
    let L = tipo == "L";
    if !L && tipo != "gravidade" { return Err(erro1("Tipo de muro desconhecido: escolha gravidade ou em L.")); }
    if L && !(hBase > 0.0 && hBase < H) { return Err(erro1("Espessura da sapata h_base deve ser > 0 e < H.")); }
    if L && !(ponta >= 0.0 && ponta + bTopo <= B + 1e-9) { return Err(erro1("A ponta não pode ser negativa, e ponta mais fuste não podem passar de B.")); }
    if !(gConc > 0.0) { return Err(erro1("O peso específico do concreto deve ser maior que zero.")); }
    let deltaDeg = if p.deltaB.is_finite() { p.deltaB } else { 2.0 * p.phi / 3.0 };
    if deltaDeg < 0.0 || deltaDeg > p.phi { return Err(erro1("O atrito na base δb deve estar entre 0° e φ.")); }
    if emp.estado == "passivo" {
        return Ok(SituacaoMuro::Pendente(MuroPendente { pendente: true, ok: false, tipo: tipo.into(), B, bTopo, hBase, H, ponta: if L { ponta } else { 0.0 }, face,
            motivo: "O empuxo passivo é resistência, não ação: a estabilidade do muro usa o empuxo ativo ou o de repouso." }));
    }
    let (mut Wsolo, mut talao, mut xi, mut dh, mut qTalao) = (0.0, 0.0, B, 0.0, 0.0);
    let (Wconc, mut Mest);
    let mut ev = emp.clone();
    if !L {
        let Wret = bTopo * H * gConc;
        let Wtri = 0.5 * (B - bTopo) * H * gConc;
        ponta = 0.0;
        Wconc = Wret + Wtri;
        Mest = if face == "pe" { Wret * (bTopo / 2.0) + Wtri * (bTopo + (B - bTopo) / 3.0) } else { Wret * (B - bTopo / 2.0) + Wtri * (2.0 * (B - bTopo) / 3.0) };
    } else {
        let Wbase = B * hBase * gConc;
        let Hf = H - hBase;
        let Wfuste = bTopo * Hf * gConc;
        xi = jmin(B, ponta + bTopo);
        talao = B - xi;
        if talao < 1e-9 { talao = 0.0; xi = B; }
        dh = jmax(0.0, talao * (ou(Some(p.beta), 0.0) * PI / 180.0).tan());
        if dh > 1e-12 {
            let mut o = p.clone();
            o.H = H + dh;
            o.zNA = if emp.temNA { Some(json!(emp.zNA + dh)) } else { None };
            ev = calcular(&o).map_err(|e| erro1(e.erro))?;
        } else { dh = 0.0; }
        let gSolo = if emp.temNA { (p.gamma * jmin(emp.zNA, Hf) + gama_sat(p) * jmax(0.0, Hf - emp.zNA)) / Hf } else { p.gamma };
        let Wcunha = 0.5 * talao * dh * p.gamma;
        Wsolo = talao * Hf * gSolo;
        Wconc = Wbase + Wfuste;
        Mest = Wbase * (B / 2.0) + Wfuste * (ponta + bTopo / 2.0) + Wsolo * (xi + talao / 2.0) + Wcunha * (xi + 2.0 * talao / 3.0);
        Wsolo += Wcunha;
        qTalao = emp.q * talao;
    }
    let EvEst = if emp.estado == "ativo" && ev.Ev.abs() > 1e-12 { ev.Ev } else { 0.0 }; // componente vertical (age a B do pé)
    let Wtot = Wconc + Wsolo + EvEst;
    Mest += EvEst * B;
    // Água: subpressão na base (trapézio entre o pé e o calcanhar) e empuxo da água do lado do pé.
    let gw = GAMA_W;
    let hPe = jmin(jmax(if p.hAguaPe > 0.0 { p.hAguaPe } else { 0.0 }, 0.0), H);
    let mut uCalc = if emp.temNA { gw * jmax(H - emp.zNA, 0.0) } else { 0.0 };
    let mut uPe = gw * hPe;
    let usaSub = !matches!(&p.subpressao, Some(Value::Bool(false))) && (uCalc > 0.0 || uPe > 0.0);
    if !usaSub { uCalc = 0.0; uPe = 0.0; }
    let U = if usaSub { 0.5 * (uCalc + uPe) * B } else { 0.0 };
    let xU = if usaSub { B * (uPe + 2.0 * uCalc) / (3.0 * (uPe + uCalc)) } else { 0.0 };
    let Efw = if hPe > 0.0 { 0.5 * gw * hPe * hPe } else { 0.0 };
    Mest = Mest - U * xU + Efw * hPe / 3.0;
    let (Wef, Mtomb) = (Wtot - U, ev.Mbase);
    let FStomb = if Mtomb > 1e-9 { Mest / Mtomb } else { f64::INFINITY };
    let mu = (deltaDeg * PI / 180.0).tan();
    let flutua = Wef <= 1e-9;
    let FSdesl = if ev.Eh > 1e-9 { (jmax(Wef, 0.0) * mu + Efw) / ev.Eh } else { f64::INFINITY };
    let a = apoio(Wef, Mest - Mtomb, B);
    let c = if qTalao > 0.0 && !flutua { Some(apoio(Wef + qTalao, Mest + qTalao * (xi + talao / 2.0) - Mtomb, B)) } else { None };
    let tercoOk = a.tercoOk && c.as_ref().is_none_or(|c| c.tercoOk);
    let sigMax = c.as_ref().map_or(a.sigMax, |c| jmax(a.sigMax, c.sigMax));
    let sigMin = c.as_ref().map_or(a.sigMin, |c| jmin(a.sigMin, c.sigMin));
    let sigAdm = if p.sigAdm > 0.0 { Some(p.sigAdm) } else { None };
    let capOk = sigAdm.map(|s| sigMax <= s + 1e-9);
    let (tombOk, deslOk) = (FStomb >= 2.0 - 1e-9, FSdesl >= 1.5 - 1e-9);
    Ok(SituacaoMuro::Calculado(Box::new(Muro { tipo: tipo.into(), face, B, bTopo, hBase, H, ponta, talao, dh, deltaDeg, Eh: ev.Eh, Ev: ev.Ev, yRes: ev.yRes, Wconc, Wsolo, qTalao, EvEst, Wtot, Wef, U, xU, uPe, uCalc,
        Efw, hAguaPe: hPe, flutua, Mest, Mtomb, FStomb, FSdesl, xR: a.xR, e: a.e, eLim: B / 6.0, tercoOk, sigMax, sigMin, sigAdm, FScap: sigAdm.map(|s| s / sigMax), tombOk, deslOk, capOk,
        ok: tombOk && deslOk && tercoOk && capOk != Some(false) && !flutua, sem: a, com: c })))
}

// ---------- armadura do muro em L ----------
/// Força e momento (em relação a um ponto) de uma carga distribuída.
#[derive(Clone, Copy)]
struct VM { V: f64, M: f64 }
const NADA: VM = VM { V: 0.0, M: 0.0 };
/// Carga linear de pa (em x0) a pb (em x1): força e momento em relação a xr.
fn linear(x0: f64, x1: f64, pa: f64, pb: f64, xr: f64) -> VM {
    let (L, a, b) = (x1 - x0, x0 - xr, x1 - xr);
    if L > 0.0 { VM { V: 0.5 * (pa + pb) * L, M: L / 6.0 * (pa * (2.0 * a + b) + pb * (a + 2.0 * b)) } } else { NADA }
}
fn contato(a: &Apoio, B: f64, x0: f64, x1: f64, xr: f64) -> VM {
    if a.tercoOk { let f = |x: f64| a.W / B * (1.0 + 6.0 * a.e / B * (1.0 - 2.0 * x / B)); return linear(x0, x1, f(x0), f(x1), xr); }
    let pe_cheio = a.xR <= B / 2.0;
    let lc = 3.0 * jmin(a.xR, B - a.xR);
    let g = |x: f64| a.sigMax * (1.0 - (if pe_cheio { x } else { B - x }) / lc);
    if pe_cheio { let x1 = jmin(x1, lc); linear(x0, x1, g(x0), g(x1), xr) } else { let x0 = jmax(x0, B - lc); linear(x0, x1, g(x0), g(x1), xr) }
}
const BITOLAS_DIST: [f64; 5] = [6.3, 8.0, 10.0, 12.5, 16.0];

#[derive(Debug, Clone, Serialize)]
pub struct SecaoMuro { pub h: f64, pub d: f64, pub Md: f64, pub xi: f64, pub dupla: bool, pub asCalc: f64, pub asMin: f64, pub asNec: f64, pub ok: bool }
fn secao(p: &Entrada, m: &E::Materiais, Md: f64, hcm: f64, asProv: f64, phi: f64) -> SecaoMuro {
    let d = hcm - p.cob - phi / 20.0;
    let asMin = N::rho_min_tab(p.fck) / 100.0 * 100.0 * hcm;
    let g = E::geometria(&E::Entrada { secao: "R".into(), bw: 100.0, h: hcm, dl: hcm - d, ..Default::default() });
    let Md = jmax(0.0, Md);
    let f = E::flexao(m, &g, Md * 100.0);
    let asCalc = if f.dupla { f64::INFINITY } else { f.As };
    let asNec = jmax(asCalc, asMin);
    SecaoMuro { h: hcm, d, Md, xi: f.xi, dupla: f.dupla, asCalc, asMin, asNec, ok: !f.dupla && asProv >= asNec - 1e-9 }
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifMuro { pub nome: String, pub item: &'static str, pub valor: f64, pub limite: f64, pub unid: &'static str, pub tipo: &'static str, pub pendente: bool, pub ok: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Posicao { pub pos: &'static str, pub nome: String, pub phi: f64, pub n: f64, pub s: f64, pub reto: f64, pub gancho: f64, pub ganchos: f64, pub comp: f64, pub massa: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Distribuicao { pub phi: f64, pub s: f64, pub As: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Estrutura {
    pub pendente: bool, pub tipo: &'static str, pub ok: bool, pub status: &'static str, pub gf: f64, pub asProv: f64, pub Vfuste: f64, pub Mfuste: f64, pub VdFuste: f64, pub MdFuste: f64,
    pub Mtalao: f64, pub MtalaoMin: f64, pub Vtalao: f64, pub Mponta: f64, pub Vponta: f64, pub Msup: f64, pub Minf: f64, pub Vbase: f64,
    pub secFuste: SecaoMuro, pub secSup: SecaoMuro, pub secInf: Option<SecaoMuro>, pub corFuste: N::CortanteLaje, pub corBase: N::CortanteLaje,
    pub asDist: f64, pub dist: Option<Distribuicao>, pub verifs: Vec<VerifMuro>, pub pendencias: Vec<String>, pub posicoes: Vec<Posicao>, pub quant: Value,
    pub pesoAco: f64, pub pesoAcoPerdas: f64, pub volConc: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct EstruturaPendente { pub pendente: bool, pub tipo: &'static str, pub ok: bool, pub status: &'static str, pub verifs: Vec<VerifMuro>, pub posicoes: Vec<Posicao>, pub pesoAco: f64, pub volConc: Option<f64>, pub pendencias: Vec<String> }
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum SituacaoEstrutura { Pendente(EstruturaPendente), Calculada(Box<Estrutura>) }

/// Armadura do muro em L, por metro. `p` traz, além dos dados do muro, fck, fyk, γc, γs, γg, γq, CAA, cobrimento, Ø, espaçamento e trecho.
pub fn verificarEstrutura(p: &Entrada, emp: &Calculo, muro: &Muro) -> Result<SituacaoEstrutura, Erro> {
    if muro.tipo != "L" {
        return Ok(SituacaoEstrutura::Pendente(EstruturaPendente { pendente: true, tipo: "gravidade", ok: true, status: "Pendente", verifs: vec![], posicoes: vec![], pesoAco: 0.0, volConc: None,
            pendencias: vec!["Muro de gravidade é concreto sem armadura: tensões na seção, juntas e retração não são verificadas aqui.".into()] }));
    }
    let recusa = |m: &str| Err(erro1(m));
    if muro.flutua { return recusa("O muro flutua: corrija a estabilidade antes da armadura."); }
    let cob = N::cobrimento("solo", &p.caa, false);
    if !(p.fck >= 20.0 && p.fck <= 90.0) { return recusa("fck deve estar entre 20 e 90 MPa."); }
    if ![250.0, 500.0, 600.0].contains(&p.fyk) { return recusa("fyk deve ser 250, 500 ou 600 MPa."); }
    let Some(cnom) = cob["cnom"].as_f64() else { return recusa("A classe de agressividade deve ser de I a IV."); };
    if !(p.gc > 0.0 && p.gs > 0.0 && p.gg > 0.0 && p.gq > 0.0) { return recusa("Os coeficientes de ponderação devem ser maiores que zero."); }
    if !(p.cob > 0.0 && p.cob <= 10.0) { return recusa("O cobrimento deve ficar entre 0 e 10 cm."); }
    if !(p.dia >= 5.0 && p.dia <= 32.0) { return recusa("O Ø principal deve ficar entre 5 e 32 mm."); }
    if !(p.esp >= 5.0 && p.esp <= 33.0) { return recusa("O espaçamento deve ficar entre 5 e 33 cm."); }
    if !(p.trecho > 0.0) { return recusa("O comprimento do trecho deve ser maior que zero."); }
    let (B, xi, talao, hb) = (muro.B, muro.ponta + muro.bTopo, muro.talao, muro.hBase);
    let Hf = muro.H - hb;
    let (hfcm, hbcm, gConc) = (muro.bTopo * 100.0, hb * 100.0, ou(Some(p.gConc), 25.0));
    let hmin = jmin(hfcm, hbcm);
    if !(hmin - p.cob - p.dia / 20.0 > hmin / 2.0) { return recusa("Fuste ou sapata fino demais para o cobrimento e a bitola informados."); }
    let asProv = N::area_barra(p.dia) * 100.0 / p.esp;
    let m = E::materiais(&E::Entrada { fck: p.fck, fyk: p.fyk, gc: p.gc, gs: p.gs, ..Default::default() });
    let gf = jmax(p.gg, p.gq);

    // fuste: balanço engastado na sapata; γg no solo e na água, γq no que a sobrecarga acrescenta
    let ct = (emp.thetaEdeg * PI / 180.0).cos();
    let t0 = solo(Hf, p.gamma, emp.gSub, emp.zNA, emp.K, 0.0, emp.cTerm);
    let t1 = solo(Hf, p.gamma, emp.gSub, emp.zNA, emp.K, emp.q, emp.cTerm);
    let ha = if emp.temNA { jmax(0.0, Hf - emp.zNA) } else { 0.0 };
    let (VG, MG) = (t0.E * ct + GAMA_W * ha * ha / 2.0, t0.M * ct + GAMA_W * ha * ha * ha / 6.0);
    let (VQ, MQ) = ((t1.E - t0.E) * ct, (t1.M - t0.M) * ct);
    let (VdF, MdF) = (p.gg * VG + p.gq * VQ, p.gg * MG + p.gq * MQ);

    // sapata: equilíbrio de cada balanço na face do fuste, sem e com a sobrecarga sobre o talão. Positivo: talão tracionado em cima, ponta embaixo
    let u = |x: f64| muro.uPe + (muro.uCalc - muro.uPe) * x / B;
    let solT = if talao > 0.0 { (muro.Wsolo - 0.5 * talao * muro.dh * p.gamma) / talao } else { 0.0 };
    let pp = hb * gConc;
    let caso = |a: &Apoio, q: f64| -> [f64; 4] {
        let dn = if talao > 0.0 { linear(xi, B, solT + pp + q, solT + pp + q + p.gamma * muro.dh, xi) } else { NADA };
        let up = if talao > 0.0 { contato(a, B, xi, B, xi) } else { NADA };
        let su = linear(xi, B, u(xi), u(B), xi);
        let ev = if talao > 0.0 { muro.EvEst } else { 0.0 };
        let pc = contato(a, B, 0.0, muro.ponta, muro.ponta);
        let ps = linear(0.0, muro.ponta, u(0.0) - pp, u(muro.ponta) - pp, muro.ponta);
        [dn.V + ev - up.V - su.V, dn.M + ev * talao - up.M - su.M, pc.V + ps.V, -(pc.M + ps.M)]
    };
    let c0 = caso(&muro.sem, 0.0);
    let c1 = muro.com.as_ref().map_or(c0, |a| caso(a, emp.q));
    let mx = |k: usize| jmax(c0[k], c1[k]);
    let mn = |k: usize| jmin(c0[k], c1[k]);
    let (Vt, Mt, Vp, Mp) = (0, 1, 2, 3);
    let Msup = jmax(0.0, jmax(mx(Mt), -mn(Mp)));
    let Minf = jmax(0.0, jmax(mx(Mp), -mn(Mt)));
    let Vb = jmax(jmax(mx(Vt), -mn(Vt)), jmax(mx(Vp), -mn(Vp)));
    let temInf = muro.ponta > 1e-9 || Minf > 1e-6;
    let secFuste = secao(p, &m, MdF, hfcm, asProv, p.dia);
    let secSup = secao(p, &m, gf * Msup, hbcm, asProv, p.dia);
    let secInf = if temInf { Some(secao(p, &m, gf * Minf, hbcm, asProv, p.dia)) } else { None };
    let cor = |d: f64, V: f64| N::cortante_laje(&N::ParCortanteLaje { fck: p.fck, gc: p.gc, d, As1: Some(asProv), VSd: Some(V), ..Default::default() });
    let (corFuste, corBase) = (cor(secFuste.d, VdF), cor(secSup.d, gf * Vb));

    // armadura secundária (Tabela 19.1): 20 % da principal, metade da mínima e 0,9 cm²/m; espaçamento até 33 cm
    let nec = jmax(jmax(secFuste.asNec, secSup.asNec), secInf.as_ref().map_or(0.0, |s| s.asNec));
    let asDist = jmax(jmax(0.2 * nec, 0.5 * jmax(secFuste.asMin, secSup.asMin)), 0.9);
    let dist = if asDist.is_finite() {
        BITOLAS_DIST.iter().map(|&f| { let s = jmin(33.0, (N::area_barra(f) * 100.0 / asDist + 1e-9).floor()); Distribuicao { phi: f, s, As: N::area_barra(f) * 100.0 / s } }).find(|d| d.s >= 10.0)
    } else { None };

    // ancoragem com gancho (α = 0,7) nas pontas em que o comprimento reto é o menor
    let anc = |sec: &SecaoMuro, zona: &str| if sec.dupla { f64::INFINITY } else { N::ancoragem(p.dia, p.fck, p.fyk, p.gc, p.gs, zona, Some(0.7), Some(jmin(1.0, sec.asCalc / asProv))).lbnec };
    let mut ancs: Vec<(&str, f64, f64)> = vec![("N1 na sapata", anc(&secFuste, "boa"), hbcm - p.cob)];
    if talao > 0.0 { ancs.push(("N2 além da face do fuste", anc(&secSup, if hbcm - p.cob > 30.0 { "ma" } else { "boa" }), jmin(xi, talao) * 100.0 - p.cob)); }
    if let Some(s) = &secInf { ancs.push(("N3 além da face do fuste", anc(s, "boa"), (if muro.ponta > 1e-9 { jmin(muro.ponta, B - muro.ponta) } else { jmin(xi, talao) }) * 100.0 - p.cob)); }

    let mut V: Vec<VerifMuro> = Vec::new();
    let mut v = |nome: String, item: &'static str, valor: f64, limite: f64, unid: &'static str, tipo: &'static str, pend: bool| {
        let ok = if tipo == "min" { valor >= limite - 1e-9 } else { valor <= limite + 1e-9 };
        V.push(VerifMuro { nome, item, valor, limite, unid, tipo, pendente: pend && !ok, ok });
    };
    const FLEX: &str = "NBR 6118:2026, 17.2 e Tabela 17.3";
    v("Armadura do fuste (N1)".into(), FLEX, asProv, secFuste.asNec, "cm²/m", "min", false);
    if talao > 0.0 || Msup > 1e-6 { v("Armadura superior da sapata (N2)".into(), FLEX, asProv, secSup.asNec, "cm²/m", "min", false); }
    if let Some(s) = &secInf { v("Armadura inferior da sapata (N3)".into(), FLEX, asProv, s.asNec, "cm²/m", "min", false); }
    v("Cortante no fuste, sem estribo".into(), "NBR 6118:2026, 19.4.1", VdF, corFuste.VRd1, "kN/m", "max", false);
    v("Cortante na sapata, sem estribo".into(), "NBR 6118:2026, 19.4.1", gf * Vb, corBase.VRd1, "kN/m", "max", false);
    v("Espaçamento das barras principais".into(), "NBR 6118:2026, 20.1", p.esp, jmin(20.0, 2.0 * hmin), "cm", "max", false);
    v("Bitola até 1/8 da espessura".into(), "NBR 6118:2026, 20.1", p.dia, hmin * 10.0 / 8.0, "mm", "max", false);
    v("Cobrimento nominal".into(), "NBR 6118:2026, Tabela 7.2", p.cob, cnom / 10.0, "cm", "min", false);
    for (nome, nec, disp) in &ancs { v(format!("Ancoragem de {nome}, com gancho"), "NBR 6118:2026, 9.4.2.5", *disp, *nec, "cm", "min", true); }

    let n = |L: f64, s: f64| jmax(2.0, (L * 100.0 / s + 1e-9).floor() + 1.0);
    let (nT, gn) = (n(p.trecho, p.esp), jmin(p.dia, hbcm - 2.0 * p.cob));
    let mut pos: Vec<Posicao> = Vec::new();
    let mut por = |pos_: &'static str, nome: String, phi: f64, n: f64, s: f64, reto: f64, gancho: f64, ganchos: f64| {
        let comp = (reto + ganchos * gancho - 1e-9).ceil();
        pos.push(Posicao { pos: pos_, nome, phi, n, s, reto, gancho, ganchos, comp, massa: n * comp / 100.0 * N::massa_linear(phi) });
    };
    por("N1", "Vertical do fuste, na face do solo, com gancho na sapata".into(), p.dia, nT, p.esp, muro.H * 100.0 - 2.0 * p.cob, p.dia, 1.0);
    por("N2", "Superior da sapata, de face a face".into(), p.dia, nT, p.esp, B * 100.0 - 2.0 * p.cob, gn, 2.0);
    if temInf { por("N3", "Inferior da sapata, de face a face".into(), p.dia, nT, p.esp, B * 100.0 - 2.0 * p.cob, gn, 2.0); }
    if let Some(d) = &dist {
        por("N4", format!("Distribuição ao longo do muro, sobre N1, N2{}", if temInf { " e N3" } else { "" }), d.phi, n(Hf, d.s) + (if temInf { 2.0 } else { 1.0 }) * n(B, d.s), d.s, p.trecho * 100.0 - 2.0 * p.cob, 0.0, 0.0);
    }
    let quant = N::quantitativo(&pos.iter().map(|x| N::ItemQuant { phi: x.phi, n: x.n, comp: x.comp / 100.0 }).collect::<Vec<_>>(), None);
    let mut pend: Vec<String> = vec!["Não verificados aqui: abertura de fissura, armadura da face externa e de retração, juntas e drenagem.".into()];
    for x in V.iter().filter(|x| x.pendente) {
        let falta = x.limite - x.valor;
        let falta = if falta.is_finite() { to_fixed(falta, 1).replace('.', ",") } else { "Infinity".into() };
        pend.push(format!("{}: faltam {falta} cm. Prolongue a barra com detalhe próprio, reduza a bitola ou aumente a peça.", x.nome));
    }
    if p.trecho * 100.0 - 2.0 * p.cob > 1200.0 { pend.push("Trecho maior que a barra de 12 m: a emenda da distribuição não está no quantitativo.".into()); }
    if dist.is_none() { pend.push("A armadura de distribuição não cabe até Ø 16: aumente as espessuras.".into()); }
    let ok = V.iter().all(|x| x.ok || x.pendente);
    let massa = |k: &str| quant[k].as_f64().unwrap_or(f64::NAN);
    Ok(SituacaoEstrutura::Calculada(Box::new(Estrutura { pendente: false, tipo: "L", ok, status: if ok { "Pendente" } else { "Revisar" }, gf, asProv, Vfuste: VG + VQ, Mfuste: MG + MQ, VdFuste: VdF, MdFuste: MdF,
        Mtalao: mx(Mt), MtalaoMin: mn(Mt), Vtalao: mx(Vt), Mponta: mx(Mp), Vponta: mx(Vp), Msup, Minf, Vbase: Vb, secFuste, secSup, secInf, corFuste, corBase, asDist, dist,
        verifs: V, pendencias: pend, posicoes: pos, pesoAco: massa("massa"), pesoAcoPerdas: massa("massaComPerdas"), quant, volConc: (B * hb + muro.bTopo * Hf) * p.trecho })))
}

// ---------- tudo junto: o que a tela mostra ----------
#[derive(Debug, Clone, Serialize)]
pub struct Analise { pub emp: Calculo, pub muro: Option<SituacaoMuro>, pub est: Option<SituacaoEstrutura>, pub status: &'static str, pub falhas: Vec<String>, pub pendencias: Vec<String> }
/// Recusa da análise; `onde` diz em que parte: "empuxo", "muro" ou "armadura".
#[derive(Debug, Clone, Serialize)]
pub struct ErroAnalise { pub erro: String, pub erros: Vec<String>, pub onde: &'static str }

/// `muroOn` liga a estabilidade e `estrOn` a armadura do muro em L.
pub fn analisar(p: &Entrada) -> Result<Analise, ErroAnalise> {
    let de = |onde: &'static str| move |e: Erro| ErroAnalise { erros: e.erros.unwrap_or_else(|| vec![e.erro.clone()]), erro: e.erro, onde };
    let emp = calcular(p).map_err(de("empuxo"))?;
    if !truthy(&p.muroOn) { return Ok(Analise { emp, muro: None, est: None, status: "Calculado", falhas: vec![], pendencias: vec![] }); }
    let m = match verificarMuro(p, &emp).map_err(de("muro"))? {
        SituacaoMuro::Pendente(m) => { let motivo = m.motivo.to_string(); return Ok(Analise { emp, muro: Some(SituacaoMuro::Pendente(m)), est: None, status: "Pendente", falhas: vec![], pendencias: vec![motivo] }); }
        SituacaoMuro::Calculado(m) => m,
    };
    let (mut falhas, mut pend, mut est): (Vec<String>, Vec<String>, _) = (vec![], vec![], None);
    for (falhou, nome) in [(m.flutua, "Flutuação: a subpressão iguala ou supera o peso."), (!m.tombOk, "Tombamento"), (!m.deslOk, "Deslizamento"), (!m.tercoOk, "Terço central"), (m.capOk == Some(false), "Tensão no solo")] {
        if falhou { falhas.push(nome.into()); }
    }
    if m.sigAdm.is_none() { pend.push("Sem σadm, a tensão no solo fica sem conferência.".into()); }
    if truthy(&p.estrOn) && !(m.flutua && m.tipo == "L") {
        let e = verificarEstrutura(p, &emp, &m).map_err(de("armadura"))?;
        let (vs, ps) = match &e { SituacaoEstrutura::Pendente(x) => (&x.verifs, &x.pendencias), SituacaoEstrutura::Calculada(x) => (&x.verifs, &x.pendencias) };
        falhas.extend(vs.iter().filter(|v| !v.ok && !v.pendente).map(|v| v.nome.clone()));
        pend.extend(ps.iter().cloned());
        est = Some(e);
    }
    Ok(Analise { emp, status: if !falhas.is_empty() { "Não atende" } else if !pend.is_empty() { "Pendente" } else { "Atende" }, muro: Some(SituacaoMuro::Calculado(m)), est, falhas, pendencias: pend })
}
