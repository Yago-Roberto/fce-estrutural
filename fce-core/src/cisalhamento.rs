//! Cisalhamento de vigas (força cortante e torção).
//! NBR 6118:2026, item 17.4 (modelos I e II) e 17.7. Unidades de entrada: kN, kN/m, cm, mm, MPa; internas: kN e cm.

use crate::js::{jmax, jmin, jround, to_fixed};
use crate::nucleo as N;
use serde::{Deserialize, Serialize};

const RAD: f64 = std::f64::consts::PI / 180.0;
fn cot(g: f64) -> f64 { (g * RAD).cos() / (g * RAD).sin() }
fn sen(g: f64) -> f64 { (g * RAD).sin() }
fn isnum(v: f64) -> bool { v.is_finite() }
fn isnum_o(v: Option<f64>) -> bool { v.is_some_and(|x| x.is_finite()) }

/// As 13 opções do CIS: (índice da bitola 0..2, espaçamento em cm).
pub const OPCOES: [(usize, f64); 13] = [(0, 20.0), (0, 15.0), (0, 10.0), (1, 25.0), (1, 20.0), (1, 15.0), (1, 10.0), (2, 25.0), (2, 20.0), (2, 15.0), (2, 10.0), (2, 8.0), (2, 6.0)];

/// Entrada de `projetar`. Campos opcionais `None` = ausentes (no JavaScript, `undefined`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Entrada {
    #[serde(serialize_with = "ser_f64")] pub fck: f64,
    #[serde(serialize_with = "ser_f64")] pub fywk: f64,
    #[serde(serialize_with = "ser_f64")] pub gc: f64,
    #[serde(serialize_with = "ser_f64")] pub gs: f64,
    #[serde(serialize_with = "ser_f64")] pub gf: f64,
    #[serde(serialize_with = "ser_f64")] pub bw: f64,
    #[serde(serialize_with = "ser_f64")] pub d: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub cob: Option<f64>,
    #[serde(serialize_with = "ser_f64")] pub V: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub T: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub comoLaje: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub apoio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub apoioDireto: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub q: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub lap: Option<f64>,
    pub modelo: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub theta: Option<f64>,
    #[serde(serialize_with = "ser_f64")] pub alpha: f64,
    #[serde(serialize_with = "ser_f64")] pub nr: f64,
    pub diam: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub h: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub As: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub z: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Msd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Msdmax: Option<f64>,
}

impl Default for Entrada {
    fn default() -> Self {
        let n = f64::NAN;
        Entrada { fck: n, fywk: n, gc: n, gs: n, gf: n, bw: n, d: n, cob: None, V: n, T: None, comoLaje: None, apoio: None, apoioDireto: None,
                  q: None, lap: None, modelo: String::new(), theta: None, alpha: n, nr: n, diam: Vec::new(), h: None, As: None, z: None, Msd: None, Msdmax: None }
    }
}

/// Campos numéricos obrigatórios ausentes valem NaN (como `undefined`); ao serializar, saem como `null`.
fn ser_f64<S: serde::Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> { s.serialize_f64(*v) }

pub use crate::Recusa;

#[derive(Debug, Clone, Serialize)]
pub struct Materiais {
    pub fck: f64, pub fywk: f64, pub gc: f64, pub gs: f64,
    pub fcd: f64, pub fctm: f64, pub fctkinf: f64, pub fctd: f64, pub av2: f64,
    pub fywd: f64, pub fywdBruto: f64, pub limitado: bool,
}

pub fn materiais(fck: f64, fywk: f64, gc: f64, gs: f64) -> Materiais {
    let fctm = N::fctm(fck); // 8.2.5 (núcleo comum)
    let fctkinf = 0.7 * fctm;
    let fywdBruto = fywk / gs;
    Materiais { fck, fywk, gc, gs, fcd: fck / gc, fctm, fctkinf, fctd: fctkinf / gc, av2: 1.0 - fck / 250.0,
                fywd: jmin(fywdBruto, 435.0), fywdBruto, limitado: fywdBruto > 435.0 }
}

/// "direto" (reação comprime a face oposta: valem as reduções de 17.4.1.2.1), "indireto" ou "livre" (fora de apoio).
fn tipo_apoio(inp: &Entrada) -> String {
    match &inp.apoio {
        Some(a) => a.clone(),
        None => if inp.apoioDireto.unwrap_or(false) { "direto".into() } else { "livre".into() },
    }
}

pub fn validar(inp: &Entrada) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    crate::flexao::conferir_limites(&mut e, inp.gc, inp.gs, inp.bw, inp.d);
    let mut pos = |v: f64, n: &str| { if !isnum(v) || v <= 0.0 { e.push(format!("{n} deve ser maior que zero.")); } };
    pos(inp.fck, "fck"); pos(inp.fywk, "fywk"); pos(inp.gc, "γc"); pos(inp.gs, "γs"); pos(inp.bw, "bw"); pos(inp.d, "d");
    pos(inp.gf, "γf");
    if isnum(inp.fck) && (inp.fck < 20.0 || inp.fck > 90.0) { e.push("fck deve estar entre 20 e 90 MPa (NBR 6118).".into()); }
    if isnum(inp.bw) && isnum(inp.d) && inp.d < 5.0 { e.push("d muito pequeno (menor que 5 cm).".into()); }
    if !isnum(inp.V) || inp.V < 0.0 { e.push("O cortante V deve ser um número maior ou igual a zero.".into()); }
    if let Some(t) = inp.T { if !isnum(t) || t < 0.0 { e.push("O momento torçor T deve ser maior ou igual a zero.".into()); } }
    if inp.modelo != "I" && inp.modelo != "II" { e.push("Modelo de cálculo deve ser I ou II.".into()); }
    if !isnum(inp.alpha) || inp.alpha < 45.0 || inp.alpha > 90.0 { e.push("Inclinação dos estribos α deve estar entre 45° e 90°.".into()); }
    if inp.modelo == "II" && !(isnum_o(inp.theta) && inp.theta.unwrap() >= 30.0 && inp.theta.unwrap() <= 45.0) {
        e.push("No modelo II, θ deve estar entre 30° e 45°.".into());
    }
    if !isnum(inp.nr) || inp.nr < 2.0 || inp.nr != jround(inp.nr) || inp.nr > 8.0 { e.push("Número de ramos do estribo deve ser inteiro entre 2 e 8.".into()); }
    let tipo = tipo_apoio(inp);
    if !["direto", "indireto", "livre"].contains(&tipo.as_str()) { e.push("Tipo de apoio deve ser direto, indireto ou livre.".into()); }
    if let Some(q) = inp.q { if !isnum(q) || q < 0.0 { e.push("A carga distribuída q deve ser maior ou igual a zero.".into()); } }
    if tipo != "livre" && !(isnum_o(inp.lap) && inp.lap.unwrap() >= 0.0) { e.push("A largura do apoio deve ser maior ou igual a zero.".into()); }
    for (i, &x) in inp.diam.iter().enumerate() {
        if !isnum(x) || x < 4.0 || x > 25.0 { e.push(format!("Bitola do estribo {} deve estar entre 4 e 25 mm.", i + 1)); }
    }
    if inp.diam.len() != 3 { e.push("Informe as três bitolas de estribo.".into()); }
    e
}

#[derive(Debug, Clone, Copy)]
pub struct Biela { pub th: f64, pub Vc0: f64, pub VRd2: f64 }

/// Resistência da diagonal comprimida (17.4.2.2 e 17.4.2.3) e Vc0.
pub fn biela(m: &Materiais, modelo: &str, bw: f64, d: f64, theta: f64, alpha: f64) -> Biela {
    let th = if modelo == "I" { 45.0 } else { theta };
    let Vc0 = 0.6 * (m.fctd / 10.0) * bw * d;
    let VRd2 = if modelo == "I" {
        0.27 * m.av2 * (m.fcd / 10.0) * bw * d
    } else {
        0.54 * m.av2 * (m.fcd / 10.0) * bw * d * sen(th).powf(2.0) * (cot(alpha) + cot(th))
    };
    Biela { th, Vc0, VRd2 }
}

/// Vc em função de Vsd (modelo II interpola; modelo I constante).
pub fn Vc(modelo: &str, Vsd: f64, Vc0: f64, VRd2: f64) -> f64 {
    if modelo == "I" { return Vc0; }
    if Vsd <= Vc0 { return Vc0; }
    if Vsd >= VRd2 { return 0.0; }
    Vc0 * (VRd2 - Vsd) / (VRd2 - Vc0)
}

/// Fator que multiplica (Asw/s)·0,9·d·fywd para dar Vsw.
pub fn fatorSw(modelo: &str, th: f64, alpha: f64) -> f64 {
    if modelo == "I" { sen(alpha) + cot(alpha) * sen(alpha) } else { sen(alpha) * (cot(alpha) + cot(th)) }
}

/// Capacidade (V_Rd3 = Vc + Vsw) de uma armadura; limitada a V_Rd2.
pub fn capacidade(modelo: &str, Vsw: f64, Vc0: f64, VRd2: f64) -> f64 {
    let c = if modelo == "I" { Vc0 + Vsw } else { Vc0 + Vsw * (1.0 - Vc0 / VRd2) };
    jmin(c, VRd2)
}

#[derive(Debug, Clone, Serialize)]
pub struct Decalagem {
    pub al: f64, pub regra: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub F: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Fmax: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Flim: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub limitada: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Fsemcor: Option<f64>,
}

/// Decalagem do diagrama de força no banzo tracionado e força corrigida (17.4.2.2-c e 17.4.2.3-c).
pub fn decalagem(modelo: &str, Vsdmax: f64, Vc0val: f64, d: f64, alpha: f64, th: f64,
                 Msd: Option<f64>, Msdmax: Option<f64>, z: f64, zmax: f64, Vsd: f64) -> Decalagem {
    let ca = cot(alpha);
    let ct = if modelo == "II" { cot(th) } else { 1.0 };
    let den = Vsdmax - Vc0val;
    let al = if den <= 0.0 { d } else {
        let a = 0.5 * d * (Vsdmax / den * (ct + ca) - ca);
        let a = jmin(a, d);
        jmax(a, if (alpha - 45.0).abs() < 1e-9 { 0.2 * d } else { 0.5 * d })
    };
    let mut out = Decalagem { al, regra: modelo.to_string(), F: None, Fmax: None, Flim: None, limitada: None, Fsemcor: None };
    if isnum_o(Msd) && isnum_o(Msdmax) && Msd.unwrap() >= 0.0 && Msdmax.unwrap() > 0.0 {
        let (msd, msdmax) = (Msd.unwrap(), Msdmax.unwrap());
        let F = msd * 100.0 / z + Vsd * al / d; // kN (M em kN·cm)
        let Fmax = msdmax * 100.0 / zmax;
        out.F = Some(F); out.Fmax = Some(Fmax); out.Flim = Some(jmin(F, Fmax)); out.limitada = Some(F > Fmax);
        out.Fsemcor = Some(msd * 100.0 / z);
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct Verifs {
    pub v: bool, pub min: bool, pub s: bool, pub fi: bool, pub st: bool,
    /// estribo fechado e com ramo para a torção; só aparece quando há torção
    #[serde(skip_serializing_if = "Option::is_none")] pub t: Option<bool>,
}
impl Verifs {
    /// Tudo menos o cortante: o que a armadura precisa atender em qualquer trecho da viga.
    fn detalhe(&self) -> bool { self.min && self.s && self.fi && self.st && self.t != Some(false) }
}

#[derive(Debug, Clone, Serialize)]
pub struct Opcao {
    pub i: usize, pub ib: usize, pub D: f64, pub s: f64, pub aswS: f64, pub Vsw: f64, pub cap: f64, pub capK: f64, pub st: f64,
    pub f: Verifs, pub ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TabTheta { pub theta: f64, pub VRd2: f64, pub ok: bool, pub Vc: f64, pub aswS: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Torcao {
    pub T: f64, pub Tsd: f64, pub h: f64, pub c1: f64, pub he: f64, pub bnuc: f64, pub hnuc: f64, pub Ae: f64, pub ue: f64,
    pub TRd2: f64, pub A90s: f64, pub as90Min1R: f64, pub as90Min2R: f64,
    pub AslNec: f64, pub AslMin: f64, pub AslAdot: f64, pub AslHor: f64, pub AslVer: f64,
    pub aswTot90: f64, pub razV: f64, pub razT: f64, pub razVT: f64, pub passaVT: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LajeVRd1 { pub tauRd: f64, pub k: f64, pub rho1: f64, pub VRd1: f64, pub dispensaEstribo: bool, pub razLaje: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Projeto {
    pub ok: bool, pub inp: Entrada, pub m: Materiais, pub modelo: String, pub theta: f64, pub alpha: f64,
    pub tipo: String, pub q: f64, pub lap: f64,
    pub Vk: f64, pub Vsd: f64, pub Vsd0: f64, pub Vface: f64, pub VsdFace: f64, pub red: f64, pub redFace: f64, pub redD: f64, pub redSd: f64,
    pub aviso5d: bool,
    pub Vc0: f64, pub VRd2: f64, pub Vc: f64, pub Vsw: f64, pub passaBiela: bool, pub razBiela: f64,
    pub tauSd: f64, pub tauFace: f64, pub tauRd2: f64,
    pub aswsReq: f64, pub aswsMin: f64, pub asws: f64, pub governa: String, pub rhoMin: f64,
    pub aswsPorRamo: f64,
    pub sMax: f64, pub stMax: f64, pub fiMax: f64, pub fiMin: f64, pub fator: f64,
    pub opcoes: Vec<Opcao>, pub tabTheta: Vec<TabTheta>, pub dec: Decalagem,
    pub tor: Option<Torcao>, pub laje: Option<LajeVRd1>,
}

pub fn projetar(inp: &Entrada) -> Result<Projeto, Recusa> {
    let erros = validar(inp);
    if !erros.is_empty() { return Err(Recusa::nova(erros)); }
    let m = materiais(inp.fck, inp.fywk, inp.gc, inp.gs);
    let (bw, d, al, modelo) = (inp.bw, inp.d, inp.alpha, inp.modelo.as_str());
    let B = biela(&m, modelo, bw, d, inp.theta.unwrap_or(f64::NAN), al);
    let fywd = m.fywd / 10.0; // kN/cm²
    let fator = fatorSw(modelo, B.th, al);

    // Cortante junto ao apoio (17.4.1.2.1 e 17.4.2.1): V é dado no eixo do apoio; os cálculos usam a face do apoio e,
    // no apoio direto, a seção a d/2 da face. As reduções não valem para a biela, nem em apoio indireto.
    let tipo = tipo_apoio(inp);
    let q = if isnum_o(inp.q) { inp.q.unwrap() } else { 0.0 };
    let lap = if isnum_o(inp.lap) { inp.lap.unwrap() } else { 0.0 };
    let V = inp.V;
    let (mut redFace, mut redD) = (0.0, 0.0);
    if tipo != "livre" { redFace = q * lap / 200.0; } // eixo → face do apoio (kN)
    if tipo == "direto" { redD = q * d / 200.0; } // face → d/2 (kN)
    let red = redFace + redD;
    let Vface = V - redFace;
    let Vk = V - red;
    if Vface <= 0.0 || Vk <= 0.0 {
        return Err(Recusa::nova(vec![format!("O cortante junto ao apoio resultou em valor menor ou igual a zero (V − q·lap/2{} ≤ 0). Confira V, q e a largura do apoio.",
                                              if tipo == "direto" { " − q·d/2" } else { "" })]));
    }
    let Vsd0 = inp.gf * V;
    let Vsd = inp.gf * Vk;
    let VsdFace = inp.gf * Vface;

    let passaBiela = VsdFace <= B.VRd2 * (1.0 + 1e-12);
    let Vc_ = Vc(modelo, jmin(Vsd, B.VRd2), B.Vc0, B.VRd2);
    let Vsw = jmax(0.0, Vsd - Vc_);
    let denom = 0.9 * d * fywd * fator; // kN/cm por (cm²/cm)
    let aswsReq = Vsw / denom * 100.0; // cm²/m (total dos ramos)
    let rhoMin = 0.2 * m.fctm / m.fywk;
    let aswsMin = rhoMin * bw * sen(al) * 100.0; // cm²/m
    let asws = jmax(aswsReq, aswsMin);
    let governa = if aswsReq >= aswsMin { "cálculo" } else { "mínima" }.to_string();

    // espaçamentos máximos (18.3.3.2)
    let sMax = if VsdFace <= 0.67 * B.VRd2 { jmin(0.6 * d, 30.0) } else { jmin(0.3 * d, 20.0) };
    let stMax = if VsdFace <= 0.20 * B.VRd2 { jmin(d, 80.0) } else { jmin(0.6 * d, 35.0) };
    let lisa = m.fywk <= 250.0; // barra lisa (CA-25): φt ≤ 12 mm
    let fiMax = if lisa { jmin(bw, 12.0) } else { bw };
    let fiMin = 5.0;

    // ---------- Torção (NBR 6118:2026, 17.5; com o cortante, 17.7) ----------
    let T = if isnum_o(inp.T) { inp.T.unwrap() } else { 0.0 };
    let Tsd = inp.gf * T;
    let hSec = if isnum_o(inp.h) && inp.h.unwrap() > d { inp.h.unwrap() } else { d + 5.0 };
    let mut tor: Option<Torcao> = None;
    if T > 0.0 {
        // eixo da barra de canto: cobrimento, o estribo mais grosso da lista e meia barra de 10 mm
        let c1 = (if isnum_o(inp.cob) { inp.cob.unwrap() } else { 3.0 }) + inp.diam.iter().copied().filter(|x| x.is_finite()).fold(0.0, jmax) / 10.0 + 0.5;
        let (he, bnuc, hnuc) = crate::nucleo::secao_vazada(bw, hSec, c1);
        let Ae = bnuc * hnuc;
        let ue = 2.0 * (bnuc + hnuc);
        let TRd2 = 0.5 * m.av2 * (m.fcd / 10.0) * Ae * he * (2.0 * B.th * RAD).sin() / 100.0; // kN·m
        let A90s = (Tsd * 100.0) / (2.0 * Ae * fywd * cot(B.th)) * 100.0; // cm²/m (1 ramo)
        let AslNec = (Tsd * 100.0 * ue * cot(B.th)) / (2.0 * Ae * fywd); // cm²
        let as90Min2R = rhoMin * bw * 100.0; // cm²/m (2 ramos)
        let as90Min1R = as90Min2R / 2.0;
        let AslMin = 0.5 * rhoMin * ue * he; // cm², taxa a confirmar
        let razV = VsdFace / B.VRd2;
        let razT = if TRd2 > 0.0 { Tsd / TRd2 } else { f64::INFINITY };
        let razVT = razV + razT;
        let aswTot90 = asws + inp.nr * A90s; // cm²/m, todos os ramos: a do cortante (ou a mínima) mais A90/s em cada ramo, como na viga completa
        let AslAdot = jmax(AslNec, AslMin);
        let AslHor = AslAdot * (bnuc / ue);
        let AslVer = AslAdot * (hnuc / ue);
        tor = Some(Torcao { T, Tsd, h: hSec, c1, he, bnuc, hnuc, Ae, ue, TRd2, A90s, as90Min1R, as90Min2R, AslNec, AslMin, AslAdot, AslHor, AslVer,
                            aswTot90, razV, razT, razVT, passaVT: razVT <= 1.0 + 1e-12 });
    }

    // opções (as 13 do CIS)
    let nr = inp.nr;
    let opcoes: Vec<Opcao> = OPCOES.iter().enumerate().map(|(i, &(ib, s))| {
        let D = inp.diam[ib];
        let Asw1 = nr * std::f64::consts::PI * (D / 10.0).powf(2.0) / 4.0; // cm² (todos os ramos)
        let aswS = Asw1 / s * 100.0; // cm²/m
        // com torção, cada ramo leva primeiro A90/s; o que sobra resiste ao cortante e cobre a mínima
        let livre = aswS - tor.as_ref().map_or(0.0, |t| nr * t.A90s);
        let Vsw_i = jmax(0.0, livre) / 100.0 * 0.9 * d * fywd * fator;
        let cap = capacidade(modelo, Vsw_i, B.Vc0, B.VRd2);
        let cobr = if isnum_o(inp.cob) { inp.cob.unwrap() } else { 3.0 };
        let st = if nr > 1.0 { (bw - 2.0 * cobr - D / 10.0) / (nr - 1.0) } else { 0.0 };
        let f = Verifs {
            v: cap >= Vsd * (1.0 - 1e-12),
            min: livre >= aswsMin * (1.0 - 1e-12),
            s: s <= sMax + 1e-9,
            fi: D >= fiMin && D <= fiMax,
            st: st <= stMax + 1e-9,
            t: tor.as_ref().map(|_| nr >= 2.0 && livre >= 0.0),
        };
        let ok = f.v && f.detalhe();
        Opcao { i: i + 1, ib, D, s, aswS, Vsw: Vsw_i, cap, capK: cap / inp.gf, st, f, ok }
    }).collect();

    // modelo II: efeito de θ
    let mut tab: Vec<TabTheta> = Vec::new();
    if modelo == "II" {
        for t in [30.0, 35.0, 40.0, 45.0] {
            let Bt = biela(&m, "II", bw, d, t, al);
            let Vct = Vc("II", jmin(Vsd, Bt.VRd2), Bt.Vc0, Bt.VRd2);
            let Vswt = jmax(0.0, Vsd - Vct);
            tab.push(TabTheta { theta: t, VRd2: Bt.VRd2, ok: Vsd <= Bt.VRd2, Vc: Vct, aswS: Vswt / (0.9 * d * fywd * fatorSw("II", t, al)) * 100.0 });
        }
    }

    // V_Sd,max = cortante de cálculo da seção dimensionada (já reduzido junto ao apoio)
    let z = if isnum_o(inp.z) && inp.z.unwrap() > 0.0 { inp.z.unwrap() } else { 0.9 * d };
    let dec = decalagem(modelo, Vsd, Vc_, d, al, B.th, inp.Msd, inp.Msdmax, z, z, Vsd);

    // ---------- Modo Laje (VRd1, 19.4.1) ----------
    let mut laje: Option<LajeVRd1> = None;
    if inp.comoLaje.unwrap_or(false) {
        let AsL = if isnum_o(inp.As) && inp.As.unwrap() > 0.0 { inp.As.unwrap() } else { 0.0 };
        let cl = N::cortante_laje(&N::ParCortanteLaje { fck: inp.fck, gc: inp.gc, d, bw: Some(bw), As1: Some(AsL), ..Default::default() }); // 19.4.1 (núcleo comum)
        let VRd1 = cl.VRd1;
        laje = Some(LajeVRd1 { tauRd: cl.tauRd, k: cl.k, rho1: cl.rho1, VRd1, dispensaEstribo: Vsd <= VRd1 + 1e-12,
                               razLaje: if VRd1 > 0.0 { Vsd / VRd1 } else { f64::INFINITY } });
    }

    Ok(Projeto {
        ok: true, inp: inp.clone(), m, modelo: modelo.to_string(), theta: B.th, alpha: al, tipo, q, lap,
        Vk, Vsd, Vsd0, Vface, VsdFace, red, redFace, redD, redSd: inp.gf * red,
        aviso5d: bw > 5.0 * d,
        Vc0: B.Vc0, VRd2: B.VRd2, Vc: Vc_, Vsw, passaBiela, razBiela: VsdFace / B.VRd2,
        tauSd: Vsd / (bw * d) * 10.0, tauFace: VsdFace / (bw * d) * 10.0, tauRd2: B.VRd2 / (bw * d) * 10.0,
        aswsReq, aswsMin, asws, governa, rhoMin,
        aswsPorRamo: asws / inp.nr,
        sMax, stMax, fiMax, fiMin, fator,
        opcoes, tabTheta: tab, dec, tor, laje,
    })
}

// ---------- zoneamento ----------

#[derive(Debug, Clone, Serialize)]
pub struct Zona { pub o: Opcao, pub ini: f64, pub fim: Option<f64>, pub comp: Option<f64> }

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Zoneamento {
    Falha { ok: bool, motivo: String },
    Zonas { ok: bool, zonas: Vec<Zona>, x0: f64, qd: f64 },
}

/// `r` = resultado de `projetar`; `usadas` = números (1..13) das opções que o usuário aceita usar.
/// Cortante de cálculo ao longo da viga a partir do eixo do apoio: Vsd(x) = Vsd0 − qd·x.
pub fn zonear(r: &Projeto, usadas: &[usize]) -> Zoneamento {
    let qd = r.inp.gf * r.inp.q.unwrap_or(0.0);
    if !(qd > 0.0) {
        return Zoneamento::Falha { ok: false, motivo: "Informe a carga distribuída q (maior que zero) para obter o zoneamento.".into() };
    }
    let mut lista: Vec<&Opcao> = r.opcoes.iter().filter(|o| usadas.contains(&o.i) && o.f.detalhe()).collect();
    lista.sort_by(|a, b| b.cap.partial_cmp(&a.cap).unwrap_or(std::cmp::Ordering::Equal));
    // remove capacidades repetidas (mantém a de menor armadura)
    let mut u: Vec<&Opcao> = Vec::new();
    for o in lista {
        if let Some(ult) = u.last().copied() {
            if (ult.cap - o.cap).abs() < 1e-9 { if o.aswS < ult.aswS { let n = u.len(); u[n - 1] = o; } continue; }
        }
        u.push(o);
    }
    // primeira zona: a de MENOR capacidade que ainda atende a V_Sd reduzida
    let mut primeira: isize = -1;
    for (k, o) in u.iter().enumerate() { if o.cap >= r.Vsd * (1.0 - 1e-12) { primeira = k as isize; } }
    if primeira < 0 {
        return Zoneamento::Falha { ok: false, motivo: format!("Nenhuma das opções marcadas atende ao cortante de cálculo (V_Sd = {} kN). Marque opções mais fortes ou mude a seção.", to_fixed(r.Vsd, 1)) };
    }
    let seq = &u[primeira as usize..];
    let x0 = if r.tipo != "livre" { r.lap / 2.0 } else { 0.0 }; // cm, da face do apoio ao eixo
    let zonas: Vec<Zona> = seq.iter().enumerate().map(|(j, &o)| {
        let xi = if j == 0 { 0.0 } else { jmax(x0, (r.Vsd0 - o.cap) / qd * 100.0) };
        let xf = seq.get(j + 1).map(|p| (r.Vsd0 - p.cap) / qd * 100.0);
        Zona { o: o.clone(), ini: xi, fim: xf, comp: xf.map(|f| f - xi) }
    }).collect();
    Zoneamento::Zonas { ok: true, zonas, x0, qd }
}

/// Escolha automática das opções do zoneamento: primeira = a mais fraca que atende; depois, a mais próxima abaixo
/// cuja diferença de capacidade dê um trecho de pelo menos `minComp` cm; a última é a mais fraca válida.
pub fn zonearAuto(r: &Projeto, minComp: Option<f64>) -> Vec<usize> {
    let minComp = if isnum_o(minComp) { minComp.unwrap() } else { 40.0 };
    let qd = r.inp.gf * r.inp.q.unwrap_or(0.0);
    if !(qd > 0.0) { return Vec::new(); }
    let mut u: Vec<&Opcao> = Vec::new();
    let mut cand: Vec<&Opcao> = r.opcoes.iter().filter(|o| o.f.detalhe()).collect();
    cand.sort_by(|a, b| {
        let c = b.cap.partial_cmp(&a.cap).unwrap_or(std::cmp::Ordering::Equal);
        if c != std::cmp::Ordering::Equal { c } else { a.aswS.partial_cmp(&b.aswS).unwrap_or(std::cmp::Ordering::Equal) }
    });
    for o in cand { if u.last().is_none_or(|ult| (ult.cap - o.cap).abs() > 1e-9) { u.push(o); } }
    let mut cur: isize = -1;
    for (k, o) in u.iter().enumerate() { if o.cap >= r.Vsd * (1.0 - 1e-12) { cur = k as isize; } }
    if cur < 0 { return Vec::new(); }
    let mut cur = cur as usize;
    let mut sel = vec![u[cur].i];
    loop {
        let mut prox: Option<usize> = None;
        for k in cur + 1..u.len() {
            if (u[cur].cap - u[k].cap) / qd * 100.0 >= minComp { prox = Some(k); break; }
        }
        match prox { Some(k) => { sel.push(u[k].i); cur = k; } None => break }
    }
    sel
}
