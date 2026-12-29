//! Flechas de vigas e lajes (Branson, ELS-DEF) e abertura de fissuras (ELS-W).
//! NBR 6118:2026, itens 17.3.2.1.1, 17.3.2.1.2 e 17.3.3.2, Tabela 13.3.
//! Unidades de entrada: kN, m, kN·m, cm (seção), cm² (armadura), MPa. Internamente: kN e cm.
//! Flecha para baixo positiva; momento positivo = tração embaixo.

use crate::continua::{CargaP, CargaQ};
use crate::js::{de_num, ff, jmax, jmin, nan, ou};
use crate::nucleo as N;
use serde::{Deserialize, Serialize};

pub const ES: f64 = 210000.0; // MPa
pub const NU: f64 = 0.2; // coeficiente de Poisson do concreto (NBR 6118, 8.2.9)
fn isnum(v: f64) -> bool { v.is_finite() }
fn pos(v: f64) -> bool { v.is_finite() && v > 0.0 }
fn isnum_o(v: Option<f64>) -> bool { v.is_some_and(|x| x.is_finite()) }

/// Coeficiente do tipo de agregado graúdo (αE): granito 1,0; basalto 1,2; calcário 0,9; arenito 0,7.
pub const AGREGADO: [(&str, f64); 4] = [("granito", 1.0), ("basalto", 1.2), ("calcario", 0.9), ("arenito", 0.7)];

// ---------- concreto ----------
#[derive(Debug, Clone, Serialize)]
pub struct Concreto { pub fck: f64, pub alphaE: f64, pub Eci: f64, pub alphai: f64, pub Ecs: f64, pub fctm: f64, pub ae: f64 }

pub fn concreto(fck: f64, aE: f64) -> Concreto {
    let (Eci, ai, fctm) = (N::eci(fck, aE), N::alphai(fck), N::fctm(fck)); // 8.2.8 e 8.2.5 (núcleo comum)
    Concreto { fck, alphaE: aE, Eci, alphai: ai, Ecs: ai * Eci, fctm, ae: ES / (ai * Eci) }
}

/// Coeficiente ξ(t), t em meses (Tabela 17.1 / 17.3.2.1.2).
pub fn xi(t: f64) -> f64 { if t >= 70.0 { 2.0 } else { 0.68 * 0.996f64.powf(t) * t.powf(0.32) } }

// ---------- seção ----------
#[derive(Debug, Clone)]
pub struct Sec { pub bw: f64, pub h: f64, pub bf: f64, pub hf: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Geom { pub T: bool, pub yg: f64, pub Ic: f64, pub alpha: f64 }

pub fn geom(s: &Sec) -> Geom {
    let T = s.bf > s.bw + 1e-9 && s.hf > 0.0;
    if !T { return Geom { T: false, yg: s.h / 2.0, Ic: s.bw * s.h.powf(3.0) / 12.0, alpha: 1.5 }; }
    let Af = s.bf * s.hf;
    let Aw = s.bw * (s.h - s.hf);
    let yg = (Af * s.hf / 2.0 + Aw * (s.hf + (s.h - s.hf) / 2.0)) / (Af + Aw);
    let Ic = s.bf * s.hf.powf(3.0) / 12.0 + Af * (yg - s.hf / 2.0).powf(2.0)
        + s.bw * (s.h - s.hf).powf(3.0) / 12.0 + Aw * (s.hf + (s.h - s.hf) / 2.0 - yg).powf(2.0);
    Geom { T: true, yg, Ic, alpha: 1.2 }
}

#[derive(Debug, Clone, Serialize)]
pub struct EstadoII { pub x: f64, pub I: f64, pub tipo: String }

/// Estádio II: linha neutra e inércia (αe = Es/Ecs também para A's).
pub fn estadoII(s: &Sec, n: f64, As: f64, Asl: f64, d: f64, dl: f64, mesaComp: bool) -> EstadoII {
    let T = geom(s).T && mesaComp;
    let b = if T { s.bf } else { s.bw };
    let k = n * (As + Asl);
    let mut x = (-k + (k * k + 2.0 * b * n * (As * d + Asl * dl)).sqrt()) / b;
    if T && x > s.hf {
        let a2 = s.bw / 2.0;
        let a1 = (s.bf - s.bw) * s.hf + k;
        let a0 = -((s.bf - s.bw) * s.hf * s.hf / 2.0 + n * (As * d + Asl * dl));
        x = (-a1 + (a1 * a1 - 4.0 * a2 * a0).sqrt()) / (2.0 * a2);
        let I = (s.bf * x.powf(3.0) - (s.bf - s.bw) * (x - s.hf).powf(3.0)) / 3.0 + n * As * (d - x).powf(2.0) + n * Asl * (x - dl).powf(2.0);
        return EstadoII { x, I, tipo: "T".into() };
    }
    let I = b * x.powf(3.0) / 3.0 + n * As * (d - x).powf(2.0) + n * Asl * (x - dl).powf(2.0);
    EstadoII { x, I, tipo: "retangular".into() }
}

#[derive(Debug, Clone, Serialize)]
pub struct Rigidez {
    pub EI: f64, pub EIc: f64, pub EIII: f64, pub Mr: f64, pub Ma: f64, pub Ic: f64, pub III: f64, pub x: f64, pub yt: f64,
    pub alpha: f64, pub regime: String, pub geom: Geom, pub ii: EstadoII,
}

/// Rigidez equivalente (17.3.2.1.1). Ma em kN·cm; `mesaComp` = a mesa fica do lado comprimido.
pub fn rigidez(s: &Sec, mat: &Concreto, Ma: f64, As: f64, Asl: f64, d: f64, dl: f64, mesaComp: bool) -> Rigidez {
    let g = geom(s);
    let yt = if mesaComp { s.h - g.yg } else { g.yg };
    let Ecs = mat.Ecs / 10.0;
    let fct = mat.fctm / 10.0; // kN/cm²
    let Mr = g.alpha * fct * g.Ic / yt;
    let II = estadoII(s, mat.ae, As, Asl, d, dl, mesaComp);
    let EIc = Ecs * g.Ic;
    let r = Mr / jmax(Ma, 1e-12);
    let (mut EI, regime);
    if Ma <= Mr { EI = EIc; regime = "I"; } else {
        let r3 = r.powf(3.0);
        EI = Ecs * (r3 * g.Ic + (1.0 - r3) * II.I);
        if EI > EIc { EI = EIc; }
        regime = "II";
    }
    Rigidez { EI, EIc, EIII: Ecs * II.I, Mr, Ma, Ic: g.Ic, III: II.I, x: II.x, yt, alpha: g.alpha, regime: regime.to_string(), geom: g, ii: II }
}

/// Abertura de fissuras (NBR 6118:2026, 17.3.3.2 e Tabela 13.4).
fn lim_wk(caa: &str) -> f64 { match caa { "I" => N::lim_wk(1), "II" => N::lim_wk(2), "III" => N::lim_wk(3), "IV" => N::lim_wk(4), _ => 0.3 } } // Tabela 13.4

#[derive(Debug, Clone, Serialize)]
pub struct Fissuracao {
    pub fissura: bool, pub MaFreq: f64, pub Mr: f64, pub wk: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub wk1: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub wk2: Option<f64>,
    pub lim: f64, pub caa: String, pub ok: bool, pub sigsi: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub rhor: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Acr: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub eta1: Option<f64>,
}

pub fn fissuracao(sec: &Sec, mat: &Concreto, MaFreq: f64, As: f64, Asl: f64, d: f64, dl: f64, _cob: f64, phi: f64, fyk: f64, caa: &str, mesaComp: bool) -> Fissuracao {
    let rigF = rigidez(sec, mat, MaFreq, As, Asl, d, dl, mesaComp);
    let caa_s = if caa.is_empty() { "II".to_string() } else { caa.to_string() };
    let lim = lim_wk(caa);
    if MaFreq <= rigF.Mr + 1e-9 {
        return Fissuracao { fissura: false, MaFreq, Mr: rigF.Mr, wk: 0.0, wk1: None, wk2: None, lim, caa: caa_s, ok: true, sigsi: 0.0, rhor: None, Acr: None, eta1: None };
    }
    let II = &rigF.ii;
    let sigsi = mat.ae * (MaFreq / II.I) * (d - II.x) * 10.0; // MPa
    let hEnv = jmin(sec.h - II.x, (sec.h - d) + 7.5 * (phi / 10.0));
    let Acr = sec.bw * jmax(hEnv, 1e-6);
    let rhor = As / Acr;
    let eta1 = N::eta1_fissura(fyk);
    let base = (phi / (12.5 * eta1)) * (sigsi / ES);
    let wk1 = base * (3.0 * sigsi / mat.fctm);
    let wk2 = base * (4.0 / rhor + 45.0);
    let wk = jmin(wk1, wk2);
    Fissuracao { fissura: true, MaFreq, Mr: rigF.Mr, wk, wk1: Some(wk1), wk2: Some(wk2), lim, caa: caa_s, ok: wk <= lim + 1e-9, sigsi, rhor: Some(rhor), Acr: Some(Acr), eta1: Some(eta1) }
}

// ---------- esforços e deflexão exatos (trechos parabólicos, EI constante) ----------
#[derive(Debug, Clone, Serialize)]
pub struct Peca { pub x0: f64, pub x1: f64, pub M0: f64, pub V0: f64, pub q: f64, pub d0: f64, pub t0: f64 }

/// Cargas em cm / kN: P: (P, a), Q: (q em kN/cm, a, c).
pub struct CP { pub P: f64, pub a: f64 }
pub struct CQ { pub q: f64, pub a: f64, pub c: f64 }

pub fn pecas(L: f64, P: &[CP], Q: &[CQ], M0: f64, V0: f64) -> Vec<Peca> {
    let mut br: Vec<f64> = vec![0.0, L];
    for p in P { br.push(jmin(L, jmax(0.0, p.a))); }
    for q in Q { br.push(jmax(0.0, q.a)); br.push(jmin(L, q.a + q.c)); }
    br.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut bk: Vec<f64> = vec![br[0]];
    for &x in &br { if x - bk[bk.len() - 1] > 1e-9 * L { bk.push(x); } }
    let n = bk.len();
    bk[n - 1] = L;
    let mut out: Vec<Peca> = Vec::new();
    let (mut V, mut M) = (V0, M0);
    for i in 0..bk.len() - 1 {
        let (x0, x1) = (bk[i], bk[i + 1]);
        let len = x1 - x0;
        let mid = (x0 + x1) / 2.0;
        let mut q = 0.0;
        for p in P { if (p.a - x0).abs() <= 1e-9 * L { V -= p.P; } }
        for c in Q { if c.a <= mid && c.a + c.c >= mid { q += c.q; } }
        out.push(Peca { x0, x1, M0: M, V0: V, q, d0: 0.0, t0: 0.0 });
        M = M + V * len - q * len * len / 2.0;
        V -= q * len;
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct MX { pub M: f64, pub x: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Extremos { pub max: MX, pub min: MX }

pub fn momentosExtremos(pcs: &[Peca]) -> Extremos {
    let mut mx = MX { M: f64::NEG_INFINITY, x: 0.0 };
    let mut mn = MX { M: f64::INFINITY, x: 0.0 };
    let mut cand = |x: f64, M: f64| {
        if M > mx.M { mx = MX { M, x }; }
        if M < mn.M { mn = MX { M, x }; }
    };
    for p in pcs {
        let len = p.x1 - p.x0;
        cand(p.x0, p.M0);
        cand(p.x1, p.M0 + p.V0 * len - p.q * len * len / 2.0);
        if p.q.abs() > 1e-15 {
            let u = p.V0 / p.q;
            if u > 0.0 && u < len { cand(p.x0 + u, p.M0 + p.V0 * u - p.q * u * u / 2.0); }
        }
    }
    Extremos { max: mx, min: mn }
}

#[derive(Debug, Clone, Serialize)]
pub struct XW { pub x: f64, pub w: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Deflexao { pub pts: Vec<[f64; 2]>, pub max: XW, pub min: XW, pub th0: f64, pub wL: f64, pub tL: f64 }

/// EI δ'' = −M(x); viga: δ(0) = δ(L) = 0; balanço: δ(0) = δ'(0) = 0 (engaste em x = 0).
pub fn deflexao(pcs: &mut [Peca], EI: f64, L: f64, balanco: bool) -> Deflexao {
    let (mut d, mut t) = (0.0, 0.0);
    for p in pcs.iter_mut() {
        let len = p.x1 - p.x0;
        p.d0 = d; p.t0 = t;
        d = d + t * len - (p.M0 * len * len / 2.0 + p.V0 * len.powf(3.0) / 6.0 - p.q * len.powf(4.0) / 24.0) / EI;
        t -= (p.M0 * len + p.V0 * len * len / 2.0 - p.q * len.powf(3.0) / 6.0) / EI;
    }
    let th0 = if balanco { 0.0 } else { -d / L };
    let pcs: &[Peca] = pcs;
    let w = |x: f64| -> f64 {
        let mut p = &pcs[pcs.len() - 1];
        for q in pcs.iter() { if x <= q.x1 + 1e-12 { p = q; break; } }
        let u = x - p.x0;
        p.d0 + p.t0 * u - (p.M0 * u * u / 2.0 + p.V0 * u.powf(3.0) / 6.0 - p.q * u.powf(4.0) / 24.0) / EI + th0 * x
    };
    // amostras e extremos (refino por seção áurea na vizinhança do melhor ponto)
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let N = 400;
    let mut best = (f64::NEG_INFINITY, 0.0);
    let mut low = (f64::INFINITY, 0.0);
    for k in 0..=N {
        let x = L * k as f64 / N as f64;
        let v = w(x);
        pts.push([x, v]);
        if v > best.0 { best = (v, x); }
        if v < low.0 { low = (v, x); }
    }
    let refina = |sinal: f64, x0: f64| -> (f64, f64) {
        let mut a = jmax(0.0, x0 - L / N as f64);
        let mut b = jmin(L, x0 + L / N as f64);
        let g = (5f64.sqrt() - 1.0) / 2.0;
        for _ in 0..80 {
            let c = b - g * (b - a);
            let e = a + g * (b - a);
            if sinal * w(c) > sinal * w(e) { b = e; } else { a = c; }
        }
        let xm = (a + b) / 2.0;
        let vm = w(xm);
        let mut r = (xm, vm);
        for q in [(0.0, w(0.0)), (L, w(L)), (x0, w(x0))] { if sinal * q.1 > sinal * r.1 { r = q; } }
        r
    };
    let rb = refina(1.0, best.1);
    let rl = refina(-1.0, low.1);
    Deflexao { pts, max: XW { x: rb.0, w: rb.1 }, min: XW { x: rl.0, w: rl.1 }, th0, wL: w(L), tL: t + th0 }
}

// ---------- viga ----------
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SecaoViga {
    #[serde(deserialize_with = "de_num")] pub bw: f64,
    #[serde(deserialize_with = "de_num")] pub h: f64,
    #[serde(deserialize_with = "de_num")] pub d: f64,
    #[serde(deserialize_with = "de_num")] pub dl: f64,
    #[serde(deserialize_with = "de_num")] pub As: f64,
    #[serde(deserialize_with = "de_num")] pub Asl: f64,
    pub bf: Option<f64>,
    pub hf: Option<f64>,
}
impl Default for SecaoViga {
    fn default() -> Self { SecaoViga { bw: nan(), h: nan(), d: nan(), dl: nan(), As: nan(), Asl: nan(), bf: None, hf: None } }
}

/// Verificação de fissuração (ELS-W) na combinação frequente.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Elsw {
    pub P: Vec<CargaP>, pub Q: Vec<CargaQ>,
    #[serde(deserialize_with = "de_num")] pub phi: f64,
    pub cob: Option<f64>, pub fyk: Option<f64>, pub caa: Option<String>,
}
impl Default for Elsw {
    fn default() -> Self { Elsw { P: vec![], Q: vec![], phi: nan(), cob: None, fyk: None, caa: None } }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct EntradaViga {
    pub tipo: String,
    #[serde(deserialize_with = "de_num")] pub L: f64,
    #[serde(deserialize_with = "de_num")] pub fck: f64,
    #[serde(deserialize_with = "de_num")] pub alphaE: f64,
    pub sec: Option<SecaoViga>,
    pub P: Vec<CargaP>, pub Q: Vec<CargaQ>,
    #[serde(deserialize_with = "de_num")] pub MA: f64,
    #[serde(deserialize_with = "de_num")] pub MB: f64,
    pub ponderar: Option<bool>,
    pub AsNegA: Option<f64>, pub AsNegB: Option<f64>,
    #[serde(deserialize_with = "de_num")] pub t0: f64,
    #[serde(deserialize_with = "de_num")] pub t: f64,
    #[serde(deserialize_with = "de_num")] pub limiteN: f64,
    pub limiteMm: Option<f64>,
    pub elsw: Option<Elsw>,
}
impl Default for EntradaViga {
    fn default() -> Self {
        EntradaViga { tipo: String::new(), L: nan(), fck: nan(), alphaE: nan(), sec: None, P: vec![], Q: vec![], MA: nan(), MB: nan(),
                      ponderar: None, AsNegA: None, AsNegB: None, t0: nan(), t: nan(), limiteN: nan(), limiteMm: None, elsw: None }
    }
}

pub fn validarViga(i: &EntradaViga) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    if i.tipo != "vao" && i.tipo != "balanco" { e.push("Escolha vão ou balanço.".into()); }
    if !pos(i.L) { e.push("O comprimento deve ser maior que zero.".into()); }
    if !pos(i.fck) || i.fck < 20.0 || i.fck > 90.0 { e.push("fck deve estar entre 20 e 90 MPa.".into()); }
    if !pos(i.alphaE) { e.push("Escolha o tipo de agregado graúdo.".into()); }
    let s = i.sec.clone().unwrap_or_default();
    if !pos(s.bw) { e.push("bw deve ser maior que zero.".into()); }
    if !pos(s.h) { e.push("h deve ser maior que zero.".into()); }
    if !pos(s.d) || (isnum(s.h) && s.d >= s.h) { e.push("d deve ser maior que zero e menor que h.".into()); }
    if !isnum(s.dl) || s.dl < 0.0 || (isnum(s.d) && s.dl >= s.d) { e.push("d' deve ser maior ou igual a zero e menor que d.".into()); }
    if !pos(s.As) { e.push("As deve ser maior que zero.".into()); }
    if !isnum(s.Asl) || s.Asl < 0.0 { e.push("A's deve ser zero ou maior.".into()); }
    if isnum_o(s.bf) && isnum(s.bw) && s.bf.unwrap() > s.bw && !pos(s.hf.unwrap_or(f64::NAN)) { e.push("Seção T: informe hf.".into()); }
    if isnum_o(s.bf) && isnum_o(s.hf) && s.bf.unwrap() > s.bw && s.hf.unwrap() >= s.h { e.push("hf deve ser menor que h.".into()); }
    if !isnum(i.t0) || i.t0 < 0.0 { e.push("t0 (idade de aplicação da carga, em meses) deve ser zero ou maior.".into()); }
    if !isnum(i.t) || i.t <= i.t0 { e.push("t (tempo para a flecha diferida) deve ser maior que t0.".into()); }
    for (j, p) in i.P.iter().enumerate() {
        if !isnum(p.P) || !isnum(p.a) { e.push(format!("Carga concentrada {} incompleta.", j + 1)); }
        else if p.a < 0.0 || (pos(i.L) && p.a > i.L + 1e-9) { e.push(format!("Carga concentrada {}: a deve estar entre 0 e o comprimento.", j + 1)); }
    }
    for (j, q) in i.Q.iter().enumerate() {
        if !isnum(q.q) || !isnum(q.a) || !isnum(q.c) { e.push(format!("Carga distribuída {} incompleta.", j + 1)); }
        else if q.a < 0.0 || q.c <= 0.0 || (pos(i.L) && q.a + q.c > i.L + 1e-9) { e.push(format!("Carga distribuída {} fora do comprimento.", j + 1)); }
    }
    if i.tipo == "vao" {
        if !isnum(i.MA) || !isnum(i.MB) { e.push("Momentos de extremidade inválidos (use 0 se não houver).".into()); }
        if i.ponderar.unwrap_or(false) {
            let (a, b) = (i.AsNegA, i.AsNegB);
            if !isnum_o(a) || a.unwrap() < 0.0 || !isnum_o(b) || b.unwrap() < 0.0 { e.push("Armaduras negativas dos apoios inválidas.".into()); }
        }
    }
    if !pos(i.limiteN) { e.push("O limite de flecha (ℓ/n) deve ser maior que zero.".into()); }
    e
}

#[derive(Debug, Clone, Serialize)]
pub struct Ponder { pub r1: Rigidez, pub rv: Rigidez, pub r2: Rigidez, pub a1: f64, pub av: f64, pub a2: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Contra { pub w: f64, pub x: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct ResViga {
    pub ok: bool, pub tipo: String, pub mat: Concreto, pub rig: Rigidez, pub ponder: Option<Ponder>, pub EI: f64, pub Ma: f64, pub ext: Extremos,
    pub ai: f64, pub xai: f64, pub alphaF: f64, pub xi0: f64, pub xiT: f64, pub at: f64, pub lim: f64, pub ell: f64, pub razao: f64, pub passa: bool,
    pub contra: Option<Contra>, pub pcs: Vec<Peca>, pub dflx: Deflexao, pub L: f64, pub passos: Vec<String>, pub elsw: Option<Fissuracao>,
    pub curva: Vec<[f64; 2]>, pub curvaImediata: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecusaF { pub ok: bool, pub erros: Vec<String> }

fn cps(P: &[CargaP]) -> Vec<CP> { P.iter().map(|p| CP { P: p.P, a: p.a * 100.0 }).collect() }
fn cqs(Q: &[CargaQ]) -> Vec<CQ> { Q.iter().map(|q| CQ { q: q.q / 100.0, a: q.a * 100.0, c: q.c * 100.0 }).collect() }

pub fn viga(inp: &EntradaViga) -> Result<ResViga, crate::Recusa> {
    let erros = validarViga(inp);
    if !erros.is_empty() { return Err(crate::Recusa::nova(erros)); }
    let bal = inp.tipo == "balanco";
    let mat = concreto(inp.fck, inp.alphaE);
    let s = inp.sec.clone().unwrap();
    let sec = Sec { bw: s.bw, h: s.h, bf: if isnum_o(s.bf) && s.bf.unwrap() > s.bw { s.bf.unwrap() } else { s.bw }, hf: if isnum_o(s.hf) { s.hf.unwrap() } else { 0.0 } };
    let L = inp.L * 100.0;
    let P = cps(&inp.P);
    let Q = cqs(&inp.Q);
    // esforços
    let (M0, V0);
    let (mut MA, mut MB) = (0.0, 0.0);
    let (mut sumP, mut momP) = (0.0, 0.0);
    for p in &P { sumP += p.P; momP += p.P * (L - p.a); }
    for q in &Q { sumP += q.q * q.c; momP += q.q * q.c * (L - (q.a + q.c / 2.0)); }
    if bal {
        // x medido a partir do engaste; momento no engaste = −Σ (carga × distância ao engaste)
        let mut mom = 0.0;
        for p in &P { mom += p.P * p.a; }
        for q in &Q { mom += q.q * q.c * (q.a + q.c / 2.0); }
        M0 = -mom; V0 = sumP;
    } else {
        MA = inp.MA * 100.0; MB = inp.MB * 100.0;
        V0 = (MB - MA) / L + momP / L; M0 = MA;
    }
    let mut pcs = pecas(L, &P, &Q, M0, V0);
    let ext = momentosExtremos(&pcs);
    let mut passos: Vec<String> = Vec::new();
    let (d, dl, As, Asl) = (s.d, s.dl, s.As, s.Asl);
    let (Ma, rig, mut EI);
    let mut ponder: Option<Ponder> = None;
    passos.push("MATERIAIS  (NBR 6118:2026, 8.2.8)".into());
    passos.push(format!("  fck = {} MPa, αE = {} → Eci = {} MPa; αi = {} → Ecs = {} MPa", ff(mat.fck, 0), ff(mat.alphaE, 1), ff(mat.Eci, 0), ff(mat.alphai, 3), ff(mat.Ecs, 0)));
    passos.push(format!("  fct,m = {} MPa; αe = Es/Ecs = {} MPa / {} MPa = {}", ff(mat.fctm, 2), ff(ES, 0), ff(mat.Ecs, 0), ff(mat.ae, 2)));
    passos.push(String::new());
    passos.push("ESFORÇOS DO CARREGAMENTO INFORMADO".into());
    if bal {
        Ma = M0.abs();
        passos.push(format!("  balanço de {} m: momento no engaste = {} kN·m; vão equivalente para o limite = 2ℓ = {} m", ff(inp.L, 2), ff(M0 / 100.0, 2), ff(2.0 * inp.L, 2)));
        rig = rigidez(&sec, &mat, Ma, As, Asl, d, dl, false);
        EI = rig.EI;
    } else {
        let mut ma = jmax(0.0, ext.max.M);
        let MaAbs = jmax(ext.max.M.abs(), ext.min.M.abs());
        if ma == 0.0 && MaAbs > 0.0 { ma = MaAbs; }
        Ma = ma;
        passos.push(format!("  momento máximo positivo no vão = {} kN·m em x = {} m{}", ff(jmax(0.0, ext.max.M) / 100.0, 2), ff(ext.max.x / 100.0, 2),
            if ext.max.M <= 0.0 { format!(" (só momento negativo: usando |M| = {} kN·m para rigidez)", ff(Ma / 100.0, 2)) } else { String::new() }));
        rig = rigidez(&sec, &mat, Ma, As, Asl, d, dl, true);
        EI = rig.EI;
        if inp.ponderar.unwrap_or(false) {
            let a1 = 0.15 * L;
            let a2 = 0.15 * L;
            let av = L - a1 - a2;
            let ponta = |Mend: f64, AsNeg: f64| -> Rigidez {
                let m = Mend.abs();
                if Mend > 0.0 { return rigidez(&sec, &mat, m, As, Asl, d, dl, true); }
                let dNeg = s.h - dl;
                let dlNeg = s.h - d;
                rigidez(&sec, &mat, m, AsNeg, As, dNeg, dlNeg, false) // tração em cima: d e d' espelhados
            };
            let r1 = ponta(MA, inp.AsNegA.unwrap_or(f64::NAN) * 1.0);
            let r2 = ponta(MB, inp.AsNegB.unwrap_or(f64::NAN) * 1.0);
            EI = (r1.EI * a1 + rig.EI * av + r2.EI * a2) / L;
            ponder = Some(Ponder { r1, rv: rig.clone(), r2, a1, av, a2 });
            passos.push("  rigidez ponderada de vão de viga contínua (Figura 17.3 da NBR 6118:2026): a1 = a2 = 0,15ℓ".into());
        }
    }
    passos.push(String::new());
    passos.push("RIGIDEZ EQUIVALENTE  (EI)eq = Ecs·[(Mr/Ma)³·Ic + (1 − (Mr/Ma)³)·III] ≤ Ecs·Ic   (17.3.2.1.1)".into());
    let descreve = |passos: &mut Vec<String>, nome: &str, r: &Rigidez| {
        passos.push(format!("  {}: Ic = {} cm⁴, III = {} cm⁴ (x = {} cm), Mr = {} kN·m (α = {}, yt = {} cm), Ma = {} kN·m → {}, EI = {} kN·m²",
            nome, ff(r.Ic, 0), ff(r.III, 0), ff(r.x, 2), ff(r.Mr / 100.0, 2), ff(r.alpha, 1), ff(r.yt, 2), ff(r.Ma / 100.0, 2),
            if r.regime == "I" { "estádio I (Ma ≤ Mr)" } else { "fissurada" }, ff(r.EI / 1e4, 1)));
    };
    if let Some(p) = &ponder {
        descreve(&mut passos, "apoio esquerdo", &p.r1);
        descreve(&mut passos, "trecho positivo", &p.rv);
        descreve(&mut passos, "apoio direito", &p.r2);
    } else {
        descreve(&mut passos, if bal { "seção do engaste" } else { "seção do vão" }, &rig);
    }
    passos.push(format!("  (EI)eq usado = {} kN·m²  (Ecs·Ic = {} kN·m²)", ff(EI / 1e4, 1), ff(rig.EIc / 1e4, 1)));

    let dflx = deflexao(&mut pcs, EI, L, bal);
    let usa_min = dflx.min.w.abs() > dflx.max.w.abs();
    let ai = if bal { dflx.wL } else if usa_min { dflx.min.w.abs() } else { dflx.max.w };
    let xai = if bal { L } else if usa_min { dflx.min.x } else { dflx.max.x };
    let rhoL = Asl / (s.bw * s.d);
    let x0 = xi(inp.t0);
    let xt = xi(inp.t);
    let alphaF = (xt - x0) / (1.0 + 50.0 * rhoL);
    let at = ai * (1.0 + alphaF);
    let ell = if bal { 2.0 * inp.L } else { inp.L };
    let mut lim = ell * 1000.0 / inp.limiteN; // mm
    if let Some(lm) = inp.limiteMm { if isnum(lm) && lm != 0.0 && lm > 0.0 { lim = jmin(lim, lm); } }
    let atmm = at * 10.0;
    let aimm = ai * 10.0;
    passos.push(String::new());
    passos.push("FLECHA IMEDIATA (integração exata de M/EI; carregamento da combinação considerada)".into());
    passos.push(format!("  ai = {} mm{}", ff(aimm, 2), if bal { " (na extremidade livre)".to_string() } else { format!(" em x = {} m", ff(xai / 100.0, 2)) }));
    if !bal && dflx.min.w < -1e-9 { passos.push(format!("  contraflecha (para cima) máxima = {} mm em x = {} m", ff(-dflx.min.w * 10.0, 2), ff(dflx.min.x / 100.0, 2))); }
    passos.push("FLECHA DIFERIDA NO TEMPO  (17.3.2.1.2)".into());
    passos.push(format!("  ρ' = A's/(bw·d) = {}; ξ(t0 = {}) = {}; ξ(t = {}) = {}", ff(rhoL, 5), ff(inp.t0, 1), ff(x0, 3), ff(inp.t, 1), ff(xt, 3)));
    passos.push(format!("  αf = Δξ/(1 + 50ρ') = {}/{} = {}", ff(xt - x0, 3), ff(1.0 + 50.0 * rhoL, 3), ff(alphaF, 3)));
    passos.push(format!("  flecha total = ai·(1 + αf) = {} × {} = {} mm", ff(aimm, 2), ff(1.0 + alphaF, 3), ff(atmm, 2)));
    passos.push("LIMITE (Tabela 13.3)".into());
    let lmm = inp.limiteMm.filter(|v| *v != 0.0 && !v.is_nan());
    passos.push(format!("  ℓ = {} m{} → limite = ℓ/{}{} = {} mm", ff(ell, 2), if bal { " (balanço: o dobro do comprimento, nota 1)" } else { "" }, ff(inp.limiteN, 0),
        match lmm { Some(v) => format!(" ou {} mm (o menor)", ff(v, 0)), None => String::new() }, ff(lim, 2)));
    let mut elsw: Option<Fissuracao> = None;
    if let Some(ew) = &inp.elsw {
        if ew.phi > 0.0 {
            let Pf = cps(&ew.P);
            let Qf = cqs(&ew.Q);
            let (mut M0f, mut V0f) = (M0, V0);
            if !Pf.is_empty() || !Qf.is_empty() {
                let (mut spf, mut mpf) = (0.0, 0.0);
                for p in &Pf { spf += p.P; mpf += p.P * (L - p.a); }
                for q in &Qf { spf += q.q * q.c; mpf += q.q * q.c * (L - (q.a + q.c / 2.0)); }
                if bal {
                    let mut mf0 = 0.0;
                    for p in &Pf { mf0 += p.P * p.a; }
                    for q in &Qf { mf0 += q.q * q.c * (q.a + q.c / 2.0); }
                    M0f = -mf0; V0f = spf;
                } else { V0f = (MB - MA) / L + mpf / L; M0f = MA; }
            }
            let extF = momentosExtremos(&pecas(L, &Pf, &Qf, M0f, V0f));
            let MaFreq = if bal { M0f.abs() } else { jmax(0.0, extF.max.M) };
            let caa = ew.caa.clone().filter(|c| !c.is_empty()).unwrap_or_else(|| "II".to_string());
            let f = fissuracao(&sec, &mat, MaFreq, As, Asl, d, dl, ou(ew.cob, 3.0), ew.phi, ou(ew.fyk, 500.0), &caa, !bal);
            passos.push("FISSURAÇÃO (ELS-W, 17.3.3.2, combinação frequente):".into());
            passos.push(format!("  Ma,freq = {} kN·m · Mr = {} kN·m{}", ff(MaFreq / 100.0, 2), ff(f.Mr / 100.0, 2),
                if f.fissura { format!(" → σsi = {} MPa · wk = {} mm (limite {} mm, CAA {})", ff(f.sigsi, 1), ff(f.wk, 3), ff(f.lim, 1), f.caa) }
                else { " → seção não fissura na combinação frequente (wk = 0)".to_string() }));
            elsw = Some(f);
        }
    }
    let razao = if atmm > 1e-9 { ell * 1000.0 / atmm } else { f64::INFINITY };
    let curva = dflx.pts.iter().map(|p| [p[0] / 100.0, p[1] * 10.0 * (1.0 + alphaF)]).collect();
    let curvaImediata = dflx.pts.iter().map(|p| [p[0] / 100.0, p[1] * 10.0]).collect();
    let contra = if dflx.min.w < -1e-9 { Some(Contra { w: -dflx.min.w * 10.0, x: dflx.min.x / 100.0 }) } else { None };
    Ok(ResViga {
        ok: true, tipo: inp.tipo.clone(), mat, rig, ponder, EI, Ma, ext,
        ai: aimm, xai: xai / 100.0, alphaF, xi0: x0, xiT: xt, at: atmm, lim, ell, razao, passa: atmm <= lim + 1e-9,
        contra, pcs, dflx, L, passos, elsw, curva, curvaImediata,
    })
}

// ---------- laje (Marcus) ----------
#[derive(Debug, Clone, Serialize)]
pub struct Marcus {
    pub KF: f64, pub KX: f64, pub VX: f64, pub VY: f64, pub MX: f64, pub MY: f64, pub Cmx: f64, pub Cmy: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub girado: Option<bool>,
}

/// Casos: 1 = 4 bordas apoiadas; 2 = engaste na borda direita; 3 = engaste na borda superior; 4 = engaste esq. e dir.;
/// 5 = engaste esq., dir. e superior; 6 = 4 bordas engastadas. x na horizontal (Lx), y na vertical (Ly); LA = Ly/Lx.
fn marcus_base(caso: i32, LA: f64) -> Marcus {
    let LA4 = LA.powf(4.0);
    let (MX, MY, KX);
    match caso {
        1 => { MX = 8.0; MY = 8.0; KX = LA4 / (LA4 + 1.0); }
        2 => { MX = 14.22; MY = 8.0; KX = 5.0 * LA4 / (5.0 * LA4 + 2.0); }
        4 => { MX = 24.0; MY = 8.0; KX = 5.0 * LA4 / (5.0 * LA4 + 1.0); }
        5 => { MX = 24.0; MY = 14.22; KX = 2.0 * LA4 / (2.0 * LA4 + 1.0); }
        6 => { MX = 24.0; MY = 24.0; KX = LA4 / (LA4 + 1.0); }
        _ => { MX = f64::NAN; MY = f64::NAN; KX = f64::NAN; }
    }
    let VX = 1.0 - 20.0 * KX / (3.0 * MX * LA * LA);
    let VY = 1.0 - 20.0 * (1.0 - KX) * LA * LA / (3.0 * MY);
    let KF = match caso {
        1 => KX * VX / 72.0,
        2 => KX * (1.064 + 2.815 * VX) / 720.0,
        4 => KX * VY / 360.0,
        5 => KX / 192.0 * VY / (1.0 + VX),
        _ => KX / 192.0 * VX / (1.0 + VX * VX),
    };
    Marcus { KF, KX, VX, VY, MX, MY, Cmx: KX * VX / MX, Cmy: (1.0 - KX) * VY / MY, girado: None }
}

/// KF (w = KF·q·Lx⁴/D) e coeficientes de momento (Mx = Cmx·q·Lx², My = Cmy·q·Ly²).
pub fn marcus(caso: i32, lx: f64, ly: f64) -> Marcus {
    let LA = ly / lx;
    if caso != 3 { return marcus_base(caso, LA); }
    // caso 3 = caso 2 girado de 90°: engaste na borda superior, logo a faixa em y é a engastada-apoiada
    let r = marcus_base(2, 1.0 / LA);
    Marcus { KF: r.KF * LA.powf(4.0), KX: 1.0 - r.KX, VX: r.VY, VY: r.VX, MX: r.MY, MY: r.MX, Cmx: r.Cmy, Cmy: r.Cmx, girado: Some(true) }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct EntradaLaje {
    #[serde(deserialize_with = "de_num")] pub fck: f64,
    #[serde(deserialize_with = "de_num")] pub alphaE: f64,
    #[serde(deserialize_with = "de_num")] pub Lx: f64,
    #[serde(deserialize_with = "de_num")] pub Ly: f64,
    #[serde(deserialize_with = "de_num")] pub caso: f64,
    #[serde(deserialize_with = "de_num")] pub h: f64,
    #[serde(deserialize_with = "de_num")] pub g: f64,
    #[serde(deserialize_with = "de_num")] pub q: f64,
    #[serde(deserialize_with = "de_num")] pub psi2: f64,
    #[serde(deserialize_with = "de_num")] pub t0: f64,
    #[serde(deserialize_with = "de_num")] pub t: f64,
    pub As: Option<f64>, pub dl: Option<f64>,
    #[serde(deserialize_with = "de_num")] pub limiteN: f64,
}
impl Default for EntradaLaje {
    fn default() -> Self {
        EntradaLaje { fck: nan(), alphaE: nan(), Lx: nan(), Ly: nan(), caso: nan(), h: nan(), g: nan(), q: nan(), psi2: nan(), t0: nan(), t: nan(), As: None, dl: None, limiteN: nan() }
    }
}

struct LajeCalc { mat: Concreto, c: Marcus, qd: f64, Mx: f64, My: f64, Ma: f64, rig: Rigidez, EIstrip: f64, D: f64, wi: f64, alphaF: f64, wt: f64 }

fn laje_calc(inp: &EntradaLaje, h: f64) -> LajeCalc {
    let mat = concreto(inp.fck, inp.alphaE);
    let c = marcus(inp.caso as i32, inp.Lx, inp.Ly);
    let qd = inp.g + inp.psi2 * inp.q; // combinação quase permanente, kN/m²
    let Mx = c.Cmx * qd * inp.Lx * inp.Lx * 100.0;
    let My = c.Cmy * qd * inp.Ly * inp.Ly * 100.0; // kN·cm por m
    let Ma = jmax(jmax(Mx, My), 0.0);
    let sec = Sec { bw: 100.0, h, bf: 100.0, hf: 0.0 };
    let (rig, EIstrip);
    if isnum_o(inp.As) && inp.As.unwrap() > 0.0 {
        let d = h - inp.dl.unwrap_or(f64::NAN);
        rig = rigidez(&sec, &mat, Ma, inp.As.unwrap(), 0.0, d, 0.0, true);
        EIstrip = rig.EI;
    } else {
        rig = rigidez(&sec, &mat, 0.0, 1.0, 0.0, h - 3.0, 0.0, true); // estádio I (Ma = 0)
        EIstrip = rig.EIc;
    }
    let D = (EIstrip / 100.0) / (1.0 - NU * NU); // kN·cm por cm de largura
    let qcm = qd / 1e4; // kN/cm²
    let wi = c.KF * qcm * (inp.Lx * 100.0).powf(4.0) / D; // cm
    let rhoL = 0.0;
    let aF = (xi(inp.t) - xi(inp.t0)) / (1.0 + 50.0 * rhoL);
    LajeCalc { mat, c, qd, Mx, My, Ma, rig, EIstrip, D, wi: wi * 10.0, alphaF: aF, wt: wi * 10.0 * (1.0 + aF) }
}

pub fn validarLaje(i: &EntradaLaje) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    if !pos(i.fck) || i.fck < 20.0 || i.fck > 90.0 { e.push("fck deve estar entre 20 e 90 MPa.".into()); }
    if !pos(i.alphaE) { e.push("Escolha o tipo de agregado graúdo.".into()); }
    if !pos(i.Lx) { e.push("Lx deve ser maior que zero.".into()); }
    if !pos(i.Ly) { e.push("Ly deve ser maior que zero.".into()); }
    if !(i.caso >= 1.0 && i.caso <= 6.0 && i.caso.floor() == i.caso) { e.push("Escolha o caso de apoio (1 a 6).".into()); }
    if !pos(i.h) { e.push("h deve ser maior que zero.".into()); }
    if !isnum(i.g) || i.g < 0.0 { e.push("Carga permanente g inválida.".into()); }
    if !isnum(i.q) || i.q < 0.0 { e.push("Carga acidental q inválida.".into()); }
    if !isnum(i.psi2) || i.psi2 < 0.0 || i.psi2 > 1.0 { e.push("ψ2 deve estar entre 0 e 1.".into()); }
    if isnum(i.g) && isnum(i.q) && i.g + i.q <= 0.0 { e.push("Informe alguma carga.".into()); }
    if !isnum(i.t0) || i.t0 < 0.0 { e.push("t0 deve ser zero ou maior.".into()); }
    if !isnum(i.t) || i.t <= i.t0 { e.push("t deve ser maior que t0.".into()); }
    if isnum_o(i.As) && i.As.unwrap() > 0.0 {
        let dl = i.dl.unwrap_or(f64::NAN);
        if !isnum(dl) || dl <= 0.0 || (pos(i.h) && dl >= i.h) { e.push("Com As informada, d' (do CG da armadura à face tracionada) deve ser positivo e menor que h.".into()); }
    }
    if !pos(i.limiteN) { e.push("O limite de flecha (ℓ/n) deve ser maior que zero.".into()); }
    e
}

#[derive(Debug, Clone, Serialize)]
pub struct ResLaje {
    pub ok: bool, pub mat: Concreto, pub c: Marcus, pub qd: f64, pub Mx: f64, pub My: f64, pub rig: Rigidez, pub D: f64, pub wi: f64, pub alphaF: f64, pub wt: f64,
    pub ell: f64, pub lim: f64, pub razao: f64, pub passa: bool, pub hmin: Option<f64>, pub passos: Vec<String>, pub fissurada: bool,
}

pub fn laje(inp: &EntradaLaje) -> Result<ResLaje, crate::Recusa> {
    let erros = validarLaje(inp);
    if !erros.is_empty() { return Err(crate::Recusa::nova(erros)); }
    let r = laje_calc(inp, inp.h);
    let ell = jmin(inp.Lx, inp.Ly);
    let lim = ell * 1000.0 / inp.limiteN;
    // espessura mínima (bisseção; a flecha cai com h)
    let mut hmin: Option<f64> = None;
    let (mut lo, mut hi) = (3.0, 200.0);
    if laje_calc(inp, hi).wt <= lim {
        if laje_calc(inp, lo).wt <= lim { hmin = Some(lo); }
        else {
            for _ in 0..60 { let m = (lo + hi) / 2.0; if laje_calc(inp, m).wt <= lim { hi = m; } else { lo = m; } }
            hmin = Some(hi);
        }
    }
    let mut passos: Vec<String> = Vec::new();
    let (c, mat) = (&r.c, &r.mat);
    passos.push(format!("MATERIAL: fck = {} MPa, αE = {} → Ecs = {} MPa; fct,m = {} MPa", ff(mat.fck, 0), ff(mat.alphaE, 1), ff(mat.Ecs, 0), ff(mat.fctm, 2)));
    passos.push(format!("CARGA QUASE PERMANENTE: g + ψ2·q = {} kN/m² + {} × {} kN/m² = {} kN/m²", ff(inp.g, 2), ff(inp.psi2, 2), ff(inp.q, 2), ff(r.qd, 2)));
    passos.push(format!("LAJE: caso {}, Lx = {} m, Ly = {} m, λ = Ly/Lx = {}{}", inp.caso, ff(inp.Lx, 2), ff(inp.Ly, 2), ff(inp.Ly / inp.Lx, 3),
        if c.girado.is_some() { " (caso 3 calculado como o caso 2 girado de 90°)" } else { "" }));
    passos.push(format!("  kx = {}; coeficiente de flecha KF = {}  (w = KF·q·Lx⁴/D)", ff(c.KX, 4), ff(c.KF, 5)));
    passos.push(format!("  momentos positivos por metro: Mx = {} kN·m/m, My = {} kN·m/m", ff(r.Mx / 100.0, 2), ff(r.My / 100.0, 2)));
    if isnum_o(inp.As) && inp.As.unwrap() > 0.0 {
        passos.push(format!("RIGIDEZ (faixa de 1 m): Mr = {} kN·m, Ma = {} kN·m → {}; Ic = {} cm⁴, III = {} cm⁴; (EI)eq = {} kN·m²/m",
            ff(r.rig.Mr / 100.0, 2), ff(r.Ma / 100.0, 2), if r.rig.regime == "I" { "estádio I" } else { "fissurada" }, ff(r.rig.Ic, 0), ff(r.rig.III, 0), ff(r.EIstrip / 1e4, 1)));
    } else {
        passos.push(format!("RIGIDEZ: estádio I (seção bruta), (EI) = {} kN·m² por metro", ff(r.EIstrip / 1e4, 1)));
        passos.push("  (sem As informada não há como avaliar a fissuração; a flecha fica subestimada)".into());
    }
    passos.push(format!("  D = (EI)eq/(1 − ν²) = {} kN·m  (ν = 0,2)", ff(r.D / 100.0, 1)));
    passos.push(format!("FLECHA IMEDIATA: wi = KF·q·Lx⁴/D = {} mm", ff(r.wi, 2)));
    passos.push(format!("FLECHA DIFERIDA: αf = ξ({}) − ξ({}) = {} − {} = {} (ρ' = 0)", ff(inp.t, 0), ff(inp.t0, 1), ff(xi(inp.t), 3), ff(xi(inp.t0), 3), ff(r.alphaF, 3)));
    passos.push(format!("FLECHA TOTAL: wi·(1 + αf) = {} × {} = {} mm", ff(r.wi, 2), ff(1.0 + r.alphaF, 3), ff(r.wt, 2)));
    passos.push(format!("LIMITE: ℓ = menor vão = {} m (Tabela 13.3, nota 2) → ℓ/{} = {} mm", ff(ell, 2), ff(inp.limiteN, 0), ff(lim, 2)));
    let fissurada = r.rig.regime == "II";
    Ok(ResLaje {
        ok: true, mat: r.mat.clone(), c: r.c.clone(), qd: r.qd, Mx: r.Mx, My: r.My, rig: r.rig.clone(), D: r.D, wi: r.wi, alphaF: r.alphaF, wt: r.wt,
        ell, lim, razao: if r.wt > 1e-9 { ell * 1000.0 / r.wt } else { f64::INFINITY }, passa: r.wt <= lim + 1e-9, hmin, passos, fissurada,
    })
}
