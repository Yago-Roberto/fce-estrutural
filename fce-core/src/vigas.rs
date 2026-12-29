//! Viga contínua completa (módulo "Viga completa").
//! Esforços com carga variável alternada, flexão simples e dupla, cortante, flecha com fissuração e fluência, abertura de
//! fissura, corte e ancoragem das barras, armadura de pele, quadro de ferros e reações. Usa o núcleo comum (`nucleo.rs`).
//! A função pública é `resumo(projeto)`: a projeção conferida pelos vetores de referência
//! `VigaVigas.resumo`. Unidades: kN, kN·m, m (vãos), cm (seções), kN/cm² (tensões
//! internas); fck e fyk em MPa. M > 0 traciona embaixo; carga positiva para baixo; momento aplicado positivo é horário.

use crate::js::{de_num, jmax, jmin, nan, to_fixed};
use crate::composta;
use crate::nucleo;
use serde::Deserialize;
use serde_json::{json, Value};
use std::f64::consts::PI;

#[path = "vigas_local.rs"]
mod local;

const ES: f64 = 21000.0; // kN/cm²
const PHI_LONG: [f64; 7] = [8.0, 10.0, 12.5, 16.0, 20.0, 25.0, 32.0];
const PHI_EST: [f64; 5] = [5.0, 6.3, 8.0, 10.0, 12.5];
const PASSOS: [f64; 16] = [8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 20.0, 22.0, 25.0, 28.0, 30.0];
const NDIV: usize = 100;
const NFLECHA: usize = 48;
const EPSM: f64 = 1e-6;

fn massa(phi: f64) -> f64 {
    match (phi * 10.0).round() as i64 { 50 => 0.154, 63 => 0.245, 80 => 0.395, 100 => 0.617, 125 => 0.963, 160 => 1.578, 200 => 2.466, 250 => 3.853, 320 => 6.313, _ => f64::NAN }
}
fn area(phi: f64) -> f64 { PI * phi * phi / 400.0 }
fn arred5(cm: f64) -> f64 { (cm / 5.0 - 1e-6).ceil() * 5.0 }
/// `String(v)` do JavaScript para os números das mensagens.
fn num_js(v: f64) -> String { if v == 0.0 { "0".into() } else { format!("{}", v) } }
fn txt_num(v: f64) -> String { num_js(v).replace('.', ",") }
fn maxv(l: &[f64]) -> f64 { l.iter().fold(f64::NEG_INFINITY, |a, &b| jmax(a, b)) }
fn minv(l: &[f64]) -> f64 { l.iter().fold(f64::INFINITY, |a, &b| jmin(a, b)) }

// ---------------------------------------------------------------- projeto (entrada)
fn txt_vazio() -> String { String::new() }
#[derive(Debug, Clone, Deserialize)]
pub struct CargaP { #[serde(default = "nan", deserialize_with = "de_num")] pub x: f64, #[serde(default = "nan", deserialize_with = "de_num")] pub g: f64, #[serde(default = "nan", deserialize_with = "de_num")] pub q: f64 }
#[derive(Debug, Clone, Deserialize)]
pub struct CargaM { #[serde(default = "nan", deserialize_with = "de_num")] pub x: f64, #[serde(default = "nan", deserialize_with = "de_num")] pub Mg: f64, #[serde(default = "nan", deserialize_with = "de_num")] pub Mq: f64 }
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Arm { #[serde(default = "txt_vazio")] pub inf: String, #[serde(default = "txt_vazio")] pub est: String }
#[derive(Debug, Clone, Deserialize)]
pub struct Vao {
    #[serde(default = "nan", deserialize_with = "de_num")] pub L: f64,
    #[serde(default = "secao_r")] pub secao: String,
    #[serde(default = "nan", deserialize_with = "de_num")] pub bw: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub h: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub bf: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub hf: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub g: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub q: f64,
    /// topo do vão em relação ao da laje (cm): positivo sobe (semi-invertida), negativo desce (rebaixo)
    #[serde(default, deserialize_with = "de_num")] pub topo: f64,
    #[serde(default, deserialize_with = "de_num")] pub Tg: f64,
    #[serde(default, deserialize_with = "de_num")] pub Tq: f64,
    #[serde(default, deserialize_with = "de_num")] pub Ng: f64,
    #[serde(default, deserialize_with = "de_num")] pub Nq: f64,
    #[serde(default)] pub ps: Vec<CargaP>,
    #[serde(default)] pub ms: Vec<CargaM>,
    #[serde(default)] pub furos: Option<Vec<Furo>>,
    #[serde(default)] pub alav: Option<Alav>,
    #[serde(default)] pub arm: Arm,
}
/// Furo na alma: centro a x (m) do início do vão e a y (cm) da face de baixo.
#[derive(Debug, Clone, Deserialize)]
pub struct Furo {
    #[serde(default)] pub tipo: String,
    #[serde(default = "nan", deserialize_with = "de_num")] pub x: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub b: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub h: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub y: f64,
}
/// Viga alavanca no vão em balanço: pilar da divisa (kN, cm), sapata A × B (cm) e tensão admissível (kPa).
#[derive(Debug, Clone, Deserialize)]
pub struct Alav {
    #[serde(default = "nan", deserialize_with = "de_num")] pub g: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub q: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub ap: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub bp: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub A: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub B: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub sadm: f64,
    /// a ponta livre é a da esquerda (posto por `montar`)
    #[serde(skip)] pub esq: bool,
}
fn x_divisa(v: &Vao) -> f64 { v.alav.as_ref().map_or(0.0, |a| if a.esq { a.ap / 200.0 } else { v.L - a.ap / 200.0 }) }
fn secao_r() -> String { "R".into() }
#[derive(Debug, Clone, Deserialize)]
pub struct Apoio { #[serde(default = "simples")] pub tipo: String, #[serde(default = "nan", deserialize_with = "de_num")] pub larg: f64, #[serde(default = "txt_vazio")] pub arm: String }
fn simples() -> String { "simples".into() }
#[derive(Debug, Clone, Deserialize)]
pub struct Comb {
    #[serde(default = "nan", deserialize_with = "de_num")] pub gpp: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub gg: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub gq: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub gfav: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub psi1: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub psi2: f64,
}
fn verdade() -> bool { true }
#[derive(Debug, Clone, Deserialize)]
pub struct Projeto {
    #[serde(default)] pub fora: Vec<String>,
    #[serde(default = "nan", deserialize_with = "de_num")] pub fck: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub fyk: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub gc: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub gs: f64,
    #[serde(default)] pub caa: String,
    #[serde(default = "nan", deserialize_with = "de_num")] pub cob: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub modelo: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub theta: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub t0: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub alfaE: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub dmax: f64,
    #[serde(default = "nan", deserialize_with = "de_num")] pub kr: f64,
    #[serde(default = "verdade")] pub pp: bool,
    #[serde(default = "verdade")] pub min1466: bool,
    pub comb: Comb,
    pub vaos: Vec<Vao>,
    pub apoios: Vec<Apoio>,
}

// ---------------------------------------------------------------- materiais (núcleo, em kN/cm²)
#[derive(Debug, Clone)]
pub struct Mat {
    pub fck: f64, pub fyk: f64, pub gc: f64, pub gs: f64, pub fcd: f64, pub fyd: f64, pub fywd: f64, pub fctm: f64, pub fctkinf: f64, pub fctksup: f64, pub fctd: f64,
    pub lambda: f64, pub alfac: f64, pub etac: f64, pub sigma: f64, pub ecu: f64, pub xiLim: f64, pub Eci: f64, pub alfai: f64, pub Ecs: f64, pub av2: f64,
    pub eta1: f64, pub eta1Fiss: f64, pub categoria: &'static str,
}
pub fn materiais(p: &Projeto) -> Mat {
    let c = nucleo::concreto(p.fck, p.gc, p.alfaE);
    let a = nucleo::aco(p.fyk, p.gs);
    let fyd = a.fyd / 10.0;
    Mat {
        fck: p.fck, fyk: p.fyk, gc: p.gc, gs: p.gs, fcd: c.fcd / 10.0, fyd, fywd: jmin(fyd, 43.5), fctm: c.fctm / 10.0, fctkinf: c.fctkinf / 10.0, fctksup: c.fctksup / 10.0,
        fctd: c.fctd / 10.0, lambda: c.lambda, alfac: c.alphac, etac: c.etac, sigma: c.sigcd / 10.0, ecu: c.ecu / 1000.0, xiLim: c.xiLim, Eci: c.Eci / 10.0, alfai: c.alphai,
        Ecs: c.Ecs / 10.0, av2: c.av2, eta1: a.eta1, eta1Fiss: a.eta1Fissura, categoria: a.categoria,
    }
}
fn wk_tab(caa: &str) -> f64 { match caa { "I" => 0.4, "IV" => 0.2, _ => 0.3 } }

// ---------------------------------------------------------------- seção
#[derive(Debug, Clone, Copy)]
pub struct Sec { pub bw: f64, pub h: f64, pub bf: f64, pub hf: f64, pub A: f64, pub yg: f64, pub I: f64, pub mesa: i32 }
fn secao(v: &Vao, bf_util: Option<f64>) -> Sec {
    let (bw, h, tem) = (v.bw, v.h, v.secao != "R");
    let bf = if tem { jmax(bw, bf_util.unwrap_or(v.bf)) } else { bw };
    let hf = if tem { v.hf } else { 0.0 };
    let A1 = bw * h; let A2 = (bf - bw) * hf;
    let y1 = h / 2.0; let y2 = if v.secao == "LI" { h - hf / 2.0 } else { hf / 2.0 };
    let A = A1 + A2; let yg = (A1 * y1 + A2 * y2) / A;
    let I = bw * h * h * h / 12.0 + A1 * (yg - y1) * (yg - y1) + (bf - bw) * hf * hf * hf / 12.0 + A2 * (yg - y2) * (yg - y2);
    Sec { bw, h, bf, hf, A, yg, I, mesa: if !tem { 0 } else if v.secao == "LI" { -1 } else { 1 } }
}
fn larg_comp(sec: &Sec, s: i32) -> (f64, f64) { if sec.mesa == s { (sec.bf, sec.hf) } else { (sec.bw, 0.0) } }

fn continuo(p: &Projeto, no: usize) -> bool { let t = p.apoios[no].tipo.as_str(); t == "engaste" || t == "mola" || (no > 0 && no < p.vaos.len()) }
fn em_balanco(p: &Projeto, i: usize) -> bool { p.apoios[i].tipo == "livre" || p.apoios[i + 1].tipo == "livre" }
#[derive(Debug, Clone, Copy)]
struct Mesa { coef: f64, limite: f64, bf: f64 }
fn mesa_colaborante(p: &Projeto, i: usize) -> Mesa {
    let v = &p.vaos[i];
    let c = if em_balanco(p, i) { 2.0 } else { [1.0, 0.75, 0.6][(continuo(p, i) as usize) + (continuo(p, i + 1) as usize)] };
    let lim = v.bw + (if v.secao == "T" { 2.0 } else { 1.0 }) * 0.10 * c * v.L * 100.0;
    Mesa { coef: c, limite: lim, bf: if v.secao == "R" { v.bw } else { jmin(v.bf, lim) } }
}

// ---------------------------------------------------------------- flexão simples
#[derive(Debug, Clone, Default)]
pub struct Flex { pub As: f64, pub Asl: f64, pub x: f64, pub xi: f64, pub dominio: i32, pub z: f64, pub dupla: bool, pub T: bool, pub K: Option<f64>, pub Klim: Option<f64>, pub balma: f64, pub Maba: f64, pub dM: f64, pub sigl: f64, pub erro: bool }
fn flexao(m: &Mat, sec: &Sec, s: i32, Md: f64, d: f64, dl: f64) -> Flex {
    let Mo = Md.abs() * 100.0; let (fb, fhf) = larg_comp(sec, s); let bw = sec.bw;
    let mut r = Flex { z: d, ..Default::default() };
    if Mo < 1e-6 { return r; }
    let (mut Maba, mut Raba, mut b) = (0.0, 0.0, fb);
    let Mmesa = if fhf > 0.0 { m.sigma * fb * fhf * (d - fhf / 2.0) } else { f64::INFINITY };
    if Mo > Mmesa { r.T = true; b = bw; Raba = m.sigma * (fb - bw) * fhf; Maba = Raba * (d - fhf / 2.0); }
    let Malma = Mo - Maba; let K = Malma / (m.sigma * b * d * d);
    let yLim = m.lambda * m.xiLim * d; let Klim = (yLim / d) * (1.0 - yLim / (2.0 * d));
    r.K = Some(K); r.Klim = Some(Klim); r.balma = b; r.Maba = Maba / 100.0;
    if K <= Klim {
        let y = d * (1.0 - (1.0 - 2.0 * K).sqrt());
        r.x = y / m.lambda; r.As = (m.sigma * b * y + Raba) / m.fyd;
    } else {
        r.dupla = true; r.x = m.xiLim * d;
        let dM = Malma - Klim * m.sigma * b * d * d;
        let es = m.ecu * (r.x - dl) / r.x;
        r.sigl = jmin(m.fyd, ES * es);
        if !(r.sigl > 0.0) || d - dl <= 0.0 { r.erro = true; r.As = f64::INFINITY; return r; }
        r.dM = dM / 100.0;
        r.Asl = dM / ((d - dl) * r.sigl);
        r.As = (m.sigma * b * yLim + Raba + dM / (d - dl)) / m.fyd;
    }
    r.xi = r.x / d; r.z = Mo / (r.As * m.fyd);
    r.dominio = if r.xi <= m.ecu / (m.ecu + 0.010) { 2 } else { 3 };
    r
}
fn resistente(m: &Mat, sec: &Sec, s: i32, As: f64, d: f64, Asl: f64, dl: f64) -> f64 {
    let (fb, fhf) = larg_comp(sec, s);
    let bloco = |x: f64| -> (f64, f64) {
        let y = jmin(m.lambda * x, sec.h); let y1 = jmin(y, fhf);
        let mut R = m.sigma * sec.bw * y; let mut Mo = R * (d - y / 2.0);
        if fhf > 0.0 { let ra = m.sigma * (fb - sec.bw) * y1; R += ra; Mo += ra * (d - y1 / 2.0); }
        let ecc = jmin(m.ecu, 0.010 * x / jmax(1e-9, d - x));
        let sl = jmax(0.0, jmin(m.fyd, ES * ecc * (x - dl) / x));
        (R + Asl * sl, Mo + Asl * sl * (d - dl))
    };
    let mut a = 1e-6; let mut b = m.xiLim * d; let xb = bloco(b);
    let tracao = As * m.fyd;
    if xb.0 <= tracao { return xb.1 / 100.0; }
    for _ in 0..60 { let c = (a + b) / 2.0; if bloco(c).0 < tracao { a = c; } else { b = c; } }
    bloco((a + b) / 2.0).1 / 100.0
}
#[derive(Debug, Clone, Copy)]
pub struct Minima { pub Md: f64, pub porMomento: f64, pub porTaxa: f64, pub As: f64 }
fn armadura_minima(m: &Mat, sec: &Sec, s: i32, d: f64, dl: f64) -> Minima {
    let yt = if s > 0 { sec.h - sec.yg } else { sec.yg };
    let Md = 0.8 * (sec.I / yt) * m.fctksup / 100.0;
    let a = flexao(m, sec, s, Md, d, dl).As; let b = 0.0015 * sec.A;
    Minima { Md, porMomento: a, porTaxa: b, As: jmax(a, b) }
}

// ---------------------------------------------------------------- análise estrutural
fn resolver_banda(K: &mut [[f64; 4]], F: &mut [f64]) -> Option<Vec<f64>> {
    let n = F.len();
    for i in 0..n {
        let piv = K[i][0];
        if !(piv.abs() > 1e-9) { return None; }
        let mut k = 1;
        while k <= 3 && i + k < n {
            let c = K[i][k] / piv;
            if c != 0.0 && !c.is_nan() {
                for j in k..=3 { K[i + k][j - k] -= c * K[i][j]; }
                F[i + k] -= c * F[i];
            }
            k += 1;
        }
    }
    let mut u = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = F[i];
        let mut k = 1;
        while k <= 3 && i + k < n { s -= K[i][k] * u[i + k]; k += 1; }
        u[i] = s / K[i][0];
    }
    Some(u)
}
#[derive(Debug, Clone)]
struct PtP { x: f64, P: f64 }
#[derive(Debug, Clone)]
struct PtM { x: f64, M: f64 }
#[derive(Debug, Clone)]
struct El { L: f64, EI: f64, w: f64, P: Vec<PtP>, M: Vec<PtM> }
#[derive(Debug, Clone, Copy)]
struct No { v: bool, t: bool, kr: f64 }
struct Sol { u: Vec<f64>, pontas: Vec<[f64; 4]> }
fn resolver_portico(els: &[El], nos: &[No]) -> Option<Sol> {
    let n = 2 * nos.len();
    let mut K = vec![[0.0f64; 4]; n]; let mut F = vec![0.0f64; n];
    let mut loc: Vec<([[f64; 4]; 4], [f64; 4])> = Vec::with_capacity(els.len());
    for (q, e) in els.iter().enumerate() {
        let L = e.L; let L2 = L * L; let L3 = L2 * L; let c = e.EI / L3;
        let ke = [[12.0 * c, 6.0 * L * c, -12.0 * c, 6.0 * L * c], [6.0 * L * c, 4.0 * L2 * c, -6.0 * L * c, 2.0 * L2 * c],
            [-12.0 * c, -6.0 * L * c, 12.0 * c, -6.0 * L * c], [6.0 * L * c, 2.0 * L2 * c, -6.0 * L * c, 4.0 * L2 * c]];
        let mut f = [-e.w * L / 2.0, -e.w * L2 / 12.0, -e.w * L / 2.0, e.w * L2 / 12.0];
        for p in &e.P {
            let a = p.x; let b = L - a;
            f[0] -= p.P * b * b * (3.0 * a + b) / L3; f[1] -= p.P * a * b * b / L2;
            f[2] -= p.P * a * a * (a + 3.0 * b) / L3; f[3] += p.P * a * a * b / L2;
        }
        for p in &e.M {
            let a = p.x;
            f[0] -= p.M * (-6.0 * a / L2 + 6.0 * a * a / L3); f[1] -= p.M * (1.0 - 4.0 * a / L + 3.0 * a * a / L2);
            f[2] -= p.M * (6.0 * a / L2 - 6.0 * a * a / L3); f[3] -= p.M * (-2.0 * a / L + 3.0 * a * a / L2);
        }
        for j in 0..4 { F[2 * q + j] += f[j]; for k in j..4 { K[2 * q + j][k - j] += ke[j][k]; } }
        loc.push((ke, f));
    }
    let prender = |K: &mut Vec<[f64; 4]>, F: &mut Vec<f64>, g: usize| {
        for a in 1..=3 { K[g][a] = 0.0; if g >= a { K[g - a][a] = 0.0; } }
        K[g][0] = 1.0; F[g] = 0.0;
    };
    for (q, no) in nos.iter().enumerate() {
        if no.kr != 0.0 { K[2 * q + 1][0] += no.kr; }
        if no.v { prender(&mut K, &mut F, 2 * q); }
        if no.t { prender(&mut K, &mut F, 2 * q + 1); }
    }
    let u = resolver_banda(&mut K, &mut F)?;
    let pontas = loc.iter().enumerate().map(|(q, l)| {
        let mut o = [0.0; 4];
        for a in 0..4 { o[a] = l.0[a][0] * u[2 * q] + l.0[a][1] * u[2 * q + 1] + l.0[a][2] * u[2 * q + 2] + l.0[a][3] * u[2 * q + 3] - l.1[a]; }
        o
    }).collect();
    Some(Sol { u, pontas })
}
fn vinculo(tipo: &str, kr: f64) -> No { No { v: tipo != "livre", t: tipo == "engaste", kr: if tipo == "mola" { kr } else { 0.0 } } }
fn no_ponto(e: &El, pt: &[f64; 4], x: f64, lado: i32) -> (f64, f64) {
    let mut M = -pt[1] + pt[0] * x - e.w * x * x / 2.0; let mut V = pt[0] - e.w * x;
    for p in &e.P { if p.x < x - 1e-9 || (lado > 0 && p.x <= x + 1e-9) { V -= p.P; M -= p.P * (x - p.x); } }
    for p in &e.M { if p.x < x - 1e-9 || (lado > 0 && p.x <= x + 1e-9) { M += p.M; } }
    (M, V)
}
struct Carga { w: f64, P: Vec<PtP>, M: Vec<PtM> }
fn carga(v: &Vao, sec: &Sec, tipo: &str, com_pp: bool) -> Carga {
    if tipo == "pp" { return Carga { w: if com_pp { 25.0 * sec.A / 1e4 } else { 0.0 }, P: vec![], M: vec![] }; }
    let g = tipo == "g";
    Carga { w: if g { v.g } else { v.q },
        P: v.ps.iter().map(|p| PtP { x: p.x, P: if g { p.g } else { p.q } }).chain(v.alav.iter().map(|a| PtP { x: x_divisa(v), P: if g { a.g } else { a.q } })).collect(),
        M: v.ms.iter().map(|p| PtM { x: p.x, M: if g { p.Mg } else { p.Mq } }).collect() }
}
fn nula(c: &Carga) -> bool { c.w == 0.0 && c.P.iter().all(|p| p.P == 0.0) && c.M.iter().all(|p| p.M == 0.0) }

#[derive(Debug, Clone, Copy)]
struct Xs { x: f64, lado: i32 }
#[derive(Debug, Clone, Copy)]
pub struct PtEnv { pub x: f64, pub Mmax: f64, pub Mmin: f64, pub Vmax: f64, pub Vmin: f64 }
#[derive(Debug, Clone, Copy)]
pub struct Reacao { pub max: f64, pub min: f64, pub Mmax: f64, pub Mmin: f64, pub Gk: f64, pub Qkmax: f64, pub Qkmin: f64 }
struct Caso { R: Vec<f64>, Me: Vec<f64>, pts: Vec<Vec<(f64, f64)>> }
struct Esf { elu: Vec<Vec<PtEnv>>, freq: Vec<Vec<PtEnv>>, EI: Vec<f64>, reacoes: Vec<Reacao>, minimo1466: Vec<f64> }
#[derive(Clone, Copy)]
struct Co { gpp: f64, gg: f64, gq: f64, gfav: f64 }

struct Recusa(String);

fn esforcos(p: &Projeto, m: &Mat, secs: &[Sec], secs_peso: &[Sec]) -> Result<Esf, Recusa> {
    let n = p.vaos.len();
    let EI: Vec<f64> = secs.iter().map(|s| m.Ecs * s.I / 1e4).collect();
    let nos: Vec<No> = p.apoios.iter().map(|a| vinculo(&a.tipo, p.kr)).collect();
    let xs: Vec<Vec<Xs>> = p.vaos.iter().map(|v| {
        let mut l: Vec<Xs> = (0..=NDIV).map(|k| Xs { x: v.L * k as f64 / NDIV as f64, lado: if k == NDIV { -1 } else { 1 } }).collect();
        for c in v.ps.iter().map(|c| c.x).chain(v.ms.iter().map(|c| c.x)).chain(v.alav.iter().map(|_| x_divisa(v))) {
            if c > 1e-9 { l.push(Xs { x: c, lado: -1 }); }
            if c < v.L - 1e-9 { l.push(Xs { x: c, lado: 1 }); }
        }
        for f in v.furos.iter().flatten() { for x in [f.x - f.b / 200.0, f.x, f.x + f.b / 200.0] { l.push(Xs { x, lado: 1 }); } }
        l.sort_by(|a, b| { let d = a.x - b.x; if d != 0.0 { d.partial_cmp(&0.0).unwrap() } else { (a.lado - b.lado).cmp(&0) } });
        l
    }).collect();
    let caso = |j: usize, tipo: &str| -> Result<Option<Caso>, Recusa> {
        let c = carga(&p.vaos[j], &secs_peso[j], tipo, p.pp);
        if nula(&c) { return Ok(None); }
        let els: Vec<El> = p.vaos.iter().enumerate().map(|(i, v)| {
            if i == j { El { L: v.L, EI: EI[i], w: c.w, P: c.P.clone(), M: c.M.clone() } } else { El { L: v.L, EI: EI[i], w: 0.0, P: vec![], M: vec![] } }
        }).collect();
        let s = resolver_portico(&els, &nos).ok_or_else(|| Recusa("A viga está solta: faltam apoios para equilibrar as cargas.".into()))?;
        let R = (0..nos.len()).map(|k| (if k < n { s.pontas[k][0] } else { 0.0 }) + (if k > 0 { s.pontas[k - 1][2] } else { 0.0 })).collect();
        let Me = (0..nos.len()).map(|k| (if k < n { s.pontas[k][1] } else { 0.0 }) + (if k > 0 { s.pontas[k - 1][3] } else { 0.0 })).collect();
        let pts = xs.iter().enumerate().map(|(i, l)| l.iter().map(|q| no_ponto(&els[i], &s.pontas[i], q.x, q.lado)).collect()).collect();
        Ok(Some(Caso { R, Me, pts }))
    };
    let mut casos: Vec<[Option<Caso>; 3]> = Vec::with_capacity(n);
    for j in 0..n { casos.push([caso(j, "pp")?, caso(j, "g")?, caso(j, "q")?]); }
    let envolver = |co: &Co, get: &dyn Fn(&Caso) -> f64| -> (f64, f64) {
        let (mut mx, mut mn) = (0.0, 0.0);
        for c in &casos {
            let val = |o: &Option<Caso>| o.as_ref().map_or(0.0, get);
            let (pp, g, q) = (val(&c[0]), val(&c[1]), val(&c[2]));
            let D = co.gpp * pp + co.gg * g; let F = co.gfav * (pp + g); let Q = co.gq * q;
            mx += jmax(D, F) + jmax(0.0, Q); mn += jmin(D, F) + jmin(0.0, Q);
        }
        (mx, mn)
    };
    let envoltoria = |co: &Co| -> Vec<Vec<PtEnv>> {
        xs.iter().enumerate().map(|(i, l)| l.iter().enumerate().map(|(k, q)| {
            let Mo = envolver(co, &|c: &Caso| c.pts[i][k].0); let V = envolver(co, &|c: &Caso| c.pts[i][k].1);
            PtEnv { x: q.x, Mmax: Mo.0, Mmin: Mo.1, Vmax: V.0, Vmin: V.1 }
        }).collect()).collect()
    };
    let elu = Co { gpp: p.comb.gpp, gg: p.comb.gg, gq: p.comb.gq, gfav: p.comb.gfav };
    let els_co = |psi: f64| Co { gpp: 1.0, gg: 1.0, gfav: 1.0, gq: psi };
    let mut env_elu = envoltoria(&elu);
    let freq = envoltoria(&els_co(p.comb.psi1));
    let reacoes = (0..p.apoios.len()).map(|k| {
        let d = envolver(&elu, &|c: &Caso| c.R[k]); let md = envolver(&elu, &|c: &Caso| c.Me[k]);
        let (mut G, mut qmx, mut qmn) = (0.0, 0.0, 0.0);
        for c in &casos {
            G += c[0].as_ref().map_or(0.0, |z| z.R[k]) + c[1].as_ref().map_or(0.0, |z| z.R[k]);
            let q = c[2].as_ref().map_or(0.0, |z| z.R[k]); qmx += jmax(0.0, q); qmn += jmin(0.0, q);
        }
        Reacao { max: d.0, min: d.1, Mmax: md.0, Mmin: md.1, Gk: G, Qkmax: qmx, Qkmin: qmn }
    }).collect();
    let mut minimo1466 = vec![0.0; n];
    if p.min1466 && n > 1 {
        for (i, v) in p.vaos.iter().enumerate() {
            if em_balanco(p, i) { continue; }
            let dois: Vec<No> = [i, i + 1].iter().map(|&k| {
                let viz = if k == i { i as i64 - 1 } else { i as i64 + 1 };
                let a = &p.apoios[k];
                if k > 0 && k < n && a.tipo == "simples" && !em_balanco(p, viz as usize) { No { v: true, t: true, kr: 0.0 } } else { vinculo(&a.tipo, p.kr) }
            }).collect();
            if !dois.iter().any(|a| a.t && a.kr == 0.0) { continue; }
            let (mut w, mut P, mut M) = (0.0, vec![], vec![]);
            for (t, f) in [("pp", elu.gpp), ("g", elu.gg), ("q", elu.gq)] {
                let c = carga(v, &secs_peso[i], t, p.pp); w += f * c.w;
                for z in c.P { P.push(PtP { x: z.x, P: f * z.P }); }
                for z in c.M { M.push(PtM { x: z.x, M: f * z.M }); }
            }
            let e = El { L: v.L, EI: EI[i], w, P, M };
            let s = match resolver_portico(std::slice::from_ref(&e), &dois) { Some(s) => s, None => continue };
            let mut mx = 0.0;
            for (k, q) in env_elu[i].iter_mut().enumerate() {
                let z = no_ponto(&e, &s.pontas[0], q.x, xs[i][k].lado).0;
                if z > q.Mmax { if z > mx { mx = z; } q.Mmax = z; }
            }
            let pico = maxv(&env_elu[i].iter().map(|q| q.Mmax).collect::<Vec<_>>());
            if mx > EPSM && mx >= pico - 1e-9 { minimo1466[i] = mx; }
        }
    }
    Ok(Esf { elu: env_elu, freq, EI, reacoes, minimo1466 })
}

// ---------------------------------------------------------------- escolha de barras
#[derive(Debug, Clone)]
pub struct Arr { pub n: f64, pub phi: f64, pub As: f64, pub camadas: Vec<f64>, pub cg: f64, pub livre: f64, pub ahmin: f64, pub av: f64, pub y1: f64, pub nota: f64, pub nao_cabe: bool }
fn arranjo(n: f64, phi: f64, bw: f64, cob: f64, phit: f64, dmax: f64) -> Option<Arr> {
    let f = phi / 10.0; let util = bw - 2.0 * cob - 2.0 * phit / 10.0;
    let ah = jmax(jmax(2.0, f), 1.2 * dmax / 10.0); let av = jmax(jmax(2.0, f), 0.5 * dmax / 10.0);
    if util < f { return None; }
    let por_camada = jmax(1.0, ((util + ah) / (f + ah) + 1e-9).floor());
    if n > 1.0 && por_camada < 2.0 { return None; }
    let camadas = (n / por_camada).ceil();
    if camadas > 3.0 { return None; }
    let mut lista: Vec<f64> = vec![]; let mut resto = n;
    for _ in 0..(camadas as usize) { let c = jmin(por_camada, resto); lista.push(c); resto -= c; }
    let nc = lista.len();
    if nc > 1 && lista[nc - 1] == 1.0 && n > 2.0 && lista[nc - 2] > 2.0 { lista[nc - 2] -= 1.0; lista[nc - 1] += 1.0; }
    let mut sy = 0.0;
    for (k, &c) in lista.iter().enumerate() { sy += c * (cob + phit / 10.0 + f / 2.0 + k as f64 * (f + av)); }
    let livre = if lista[0] > 1.0 { (util - lista[0] * f) / (lista[0] - 1.0) } else { util };
    Some(Arr { n, phi, As: n * area(phi), camadas: lista, cg: sy / n, livre, ahmin: ah, av, y1: cob + phit / 10.0 + f / 2.0, nota: 0.0, nao_cabe: false })
}
fn candidatas(As: f64, bw: f64, cob: f64, phit: f64, dmax: f64, nmin: f64, phimin: f64) -> Vec<Arr> {
    let mut l = vec![];
    for &phi in PHI_LONG.iter() {
        if phi < phimin { continue; }
        if let Some(mut a) = arranjo(jmax(nmin, (As / area(phi) - 1e-6).ceil()), phi, bw, cob, phit, dmax) {
            a.nota = a.As + 0.12 * a.n + 4.0 * (a.camadas.len() as f64 - 1.0); l.push(a);
        }
    }
    l.sort_by(|a, b| a.nota.partial_cmp(&b.nota).unwrap_or(std::cmp::Ordering::Equal));
    l
}
/// "4ø16", "4x16", "4 16": barras longitudinais. None = vazio; Some(Err) = mal escrito.
pub fn ler_barras(t: &str) -> Option<Result<(f64, f64), ()>> {
    let s = t.trim(); if s.is_empty() { return None; }
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0; let mut a = String::new();
    while i < cs.len() && cs[i].is_ascii_digit() { a.push(cs[i]); i += 1; }
    if a.is_empty() || a.len() > 2 { return Some(Err(())); }
    let ini = i;
    while i < cs.len() && cs[i].is_whitespace() { i += 1; }
    let mut sep = i > ini;
    if i < cs.len() && "øφØxXfF".contains(cs[i]) { if sep && i > ini { /* espaço e símbolo */ } i += 1; sep = true; }
    if !sep { return Some(Err(())); }
    while i < cs.len() && cs[i].is_whitespace() { i += 1; }
    let mut b = String::new(); let mut k = 0;
    while i < cs.len() && cs[i].is_ascii_digit() && k < 2 { b.push(cs[i]); i += 1; k += 1; }
    if b.is_empty() { return Some(Err(())); }
    if i < cs.len() && (cs[i] == '.' || cs[i] == ',') && i + 1 < cs.len() && cs[i + 1].is_ascii_digit() { b.push('.'); b.push(cs[i + 1]); i += 2; }
    while i < cs.len() && cs[i].is_whitespace() { i += 1; }
    if i != cs.len() { return Some(Err(())); }
    let phi: f64 = b.parse().unwrap_or(f64::NAN); let n: f64 = a.parse().unwrap_or(0.0);
    if !PHI_LONG.contains(&phi) || n < 2.0 { Some(Err(())) } else { Some(Ok((n, phi))) }
}
/// "5c/15", "2r ø6.3 c/12", "8/20": estribo (ramos, φ, s). None = vazio; Some(Err) = mal escrito.
pub fn ler_estribo(t: &str) -> Option<Result<(f64, f64, f64), ()>> {
    let s = t.trim(); if s.is_empty() { return None; }
    let low = s.to_lowercase(); let cs: Vec<char> = low.chars().collect();
    let mut i = 0; let mut ramos = 2.0;
    // (\d)\s*r(amos)?\s+
    let salva = i;
    if i < cs.len() && cs[i].is_ascii_digit() {
        let d = cs[i]; let mut j = i + 1;
        while j < cs.len() && cs[j].is_whitespace() { j += 1; }
        if j < cs.len() && cs[j] == 'r' {
            let mut k = j + 1;
            if cs[k..].starts_with(&['a', 'm', 'o', 's']) { k += 4; }
            let w0 = k; while k < cs.len() && cs[k].is_whitespace() { k += 1; }
            if k > w0 { ramos = d.to_digit(10).unwrap() as f64; i = k; } else { i = salva; }
        }
    }
    if i < cs.len() && "øφ".contains(cs[i]) { i += 1; }
    while i < cs.len() && cs[i].is_whitespace() { i += 1; }
    let mut b = String::new(); let mut k = 0;
    while i < cs.len() && cs[i].is_ascii_digit() && k < 2 { b.push(cs[i]); i += 1; k += 1; }
    if b.is_empty() { return Some(Err(())); }
    if i < cs.len() && (cs[i] == '.' || cs[i] == ',') && i + 1 < cs.len() && cs[i + 1].is_ascii_digit() { b.push('.'); b.push(cs[i + 1]); i += 2; }
    while i < cs.len() && cs[i].is_whitespace() { i += 1; }
    if i < cs.len() && cs[i] == 'c' { i += 1; while i < cs.len() && cs[i].is_whitespace() { i += 1; } if i < cs.len() && cs[i] == '/' { i += 1; } }
    else if i < cs.len() && cs[i] == '/' { i += 1; } else { return Some(Err(())); }
    while i < cs.len() && cs[i].is_whitespace() { i += 1; }
    let mut sp = String::new(); let mut k2 = 0;
    while i < cs.len() && cs[i].is_ascii_digit() && k2 < 2 { sp.push(cs[i]); i += 1; k2 += 1; }
    if sp.is_empty() { return Some(Err(())); }
    while i < cs.len() && cs[i].is_whitespace() { i += 1; }
    if i != cs.len() { return Some(Err(())); }
    let phi: f64 = b.parse().unwrap_or(f64::NAN); let sv: f64 = sp.parse().unwrap_or(0.0);
    if !PHI_EST.contains(&phi) || sv < 5.0 { Some(Err(())) } else { Some(Ok((ramos, phi, sv))) }
}

// ---------------------------------------------------------------- serviço
fn estadio2(sec: &Sec, s: i32, As: f64, d: f64, ae: f64) -> (f64, f64) {
    let (fb, fhf) = larg_comp(sec, s);
    let raiz = |b: f64, ea: f64, es: f64| -> f64 { let B = ae * As + ea; let C = -(ae * As * d + es); (-B + (B * B - 2.0 * b * C).sqrt()) / b };
    let mut x = raiz(fb, 0.0, 0.0); let I;
    if fhf > 0.0 && x > fhf {
        x = raiz(sec.bw, (fb - sec.bw) * fhf, (fb - sec.bw) * fhf * fhf / 2.0);
        I = sec.bw * x * x * x / 3.0 + (fb - sec.bw) * fhf * (fhf * fhf / 12.0 + (x - fhf / 2.0).powf(2.0));
    } else { I = fb * x * x * x / 3.0; }
    (x, I + ae * As * (d - x) * (d - x))
}
fn momento_fissuracao(m: &Mat, sec: &Sec, s: i32) -> f64 {
    let yt = if s > 0 { sec.h - sec.yg } else { sec.yg };
    (if sec.mesa != 0 { 1.2 } else { 1.5 }) * m.fctm * sec.I / yt / 100.0
}
fn inercia_ef(m: &Mat, sec: &Sec, s: i32, Ma: f64, I2: f64) -> f64 {
    let Mr = momento_fissuracao(m, sec, s);
    if Ma.abs() <= Mr { return sec.I; }
    let r = (Mr / Ma.abs()).powf(3.0);
    jmin(sec.I, r * sec.I + (1.0 - r) * I2)
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Fiss { pub wk: f64, pub w1: f64, pub w2: f64, pub sig: f64, pub rho: f64, pub Acr: f64 }
fn fissura(m: &Mat, sec: &Sec, s: i32, M: f64, arr: &Arr, d: f64) -> Fiss {
    if M.abs() < 0.01 { return Fiss::default(); }
    let e2 = estadio2(sec, s, arr.As, d, 15.0);
    let sig = 15.0 * M.abs() * 100.0 * (d - e2.0) / e2.1;
    let f = arr.phi / 10.0; let nc = arr.camadas.len() as f64; let passo = arr.livre + f;
    let alt = jmin(arr.y1 + (nc - 1.0) * (f + arr.av) + 7.5 * f, sec.h - e2.0);
    let larg = jmin(sec.bw, (arr.camadas[0] - 1.0) * jmin(passo, 15.0 * f) + 2.0 * jmin(arr.y1, 7.5 * f));
    let rho = arr.As / (alt * larg);
    let base = arr.phi / (12.5 * m.eta1Fiss) * sig / ES;
    let w1 = base * 3.0 * sig / m.fctm; let w2 = base * (4.0 / rho + 45.0);
    Fiss { wk: jmin(w1, w2), w1, w2, sig, rho, Acr: alt * larg }
}
fn lb(m: &Mat, phi: f64, zona: &str) -> f64 { nucleo::ancoragem(phi, m.fck, m.fyk, m.gc, m.gs, zona, None, None).lb }
fn zona(h: f64, y: f64) -> &'static str { nucleo::zona_aderencia(Some(h), Some(y), None, false) }

// ---------------------------------------------------------------- cortante de uma seção
fn cot_theta(modelo: f64, theta: f64) -> f64 { if modelo == 2.0 { 1.0 / (theta * PI / 180.0).tan() } else { 1.0 } }
struct CortB { VRd2: f64, Vc0: f64, Vc: f64, min: f64, den: f64 }
fn cortante_secao(m: &Mat, bw: f64, d: f64, Vsd: f64, modelo: f64, theta: f64) -> CortB {
    let cot = cot_theta(modelo, theta);
    let sen2cot = if modelo == 2.0 { (theta * PI / 180.0).sin().powf(2.0) * cot } else { 0.5 };
    let VRd2 = 0.54 * m.av2 * m.fcd * bw * d * sen2cot;
    let Vc0 = 0.6 * m.fctd * bw * d;
    let Vc = if modelo == 2.0 { jmin(Vc0, Vc0 * jmax(0.0, (VRd2 - Vsd) / (VRd2 - Vc0))) } else { Vc0 };
    let min = 0.2 * m.fctm / (m.fyk / 10.0) * bw;
    CortB { VRd2, Vc0, Vc, min, den: 0.9 * d * m.fywd * cot }
}
/// Torção de cálculo no vão (17.7), com a mesma seção vazada do módulo Cisalhamento, sem contar as abas.
#[derive(Clone, Copy)]
struct Torcao { Td: f64, c1: f64, he: f64, Ae: f64, ue: f64, TRd2: f64, A90: f64, Asl: f64, AslMin: f64, aH: f64, aV: f64 }
fn torcao(p: &Projeto, m: &Mat, v: &Vao, c1: f64) -> Option<Torcao> {
    let Td = p.comb.gg * v.Tg.abs() + p.comb.gq * v.Tq.abs();
    if !(Td > 0.0) { return None; }
    let (h, bw) = (v.h, v.bw); let (he, bn, hn) = nucleo::secao_vazada(bw, h, c1);
    let (Ae, ue) = (bn * hn, 2.0 * (bn + hn));
    let cot = cot_theta(p.modelo, p.theta); let th = if p.modelo == 2.0 { p.theta * PI / 180.0 } else { PI / 4.0 };
    let Asl = Td * 100.0 * ue * cot / (2.0 * Ae * m.fywd); let AslMin = 0.1 * m.fctm / (p.fyk / 10.0) * ue * he; let adot = jmax(Asl, AslMin);
    Some(Torcao { Td, c1, he, Ae, ue, TRd2: 0.5 * m.av2 * m.fcd * Ae * he * (2.0 * th).sin() / 100.0, A90: Td * 100.0 / (2.0 * Ae * m.fywd * cot), Asl, AslMin, aH: adot * bn / ue, aV: adot * hn / ue })
}
/// Força normal de cálculo no vão (compressão positiva): os dois extremos da combinação.
#[derive(Clone, Copy)]
struct Normal { min: f64, max: f64, tracao: f64 }
fn normal(p: &Projeto, v: &Vao) -> Option<Normal> {
    let (g, q, c) = (v.Ng, v.Nq, &p.comb);
    if g == 0.0 && q == 0.0 { return None; }
    let lo = jmin(c.gg * g, c.gfav * g) + jmin(0.0, c.gq * q); let hi = jmax(c.gg * g, c.gfav * g) + jmax(0.0, c.gq * q); let t = jmax(0.0, -lo);
    Some(Normal { min: lo, max: hi, tracao: t })
}
/// Aço (cm²) de cada face que equilibra a tração T no centroide e o braço entre as barras: (embaixo, em cima, z).
fn repartir(m: &Mat, sec: &Sec, T: f64, ci: f64, cs: f64) -> (f64, f64, f64) {
    let (zi, zs) = (sec.h - sec.yg - ci, sec.yg - cs);
    (T * zs / (zi + zs) / m.fyd, T * zi / (zi + zs) / m.fyd, zi + zs)
}
/// Pior caso da flexão com a normal, pelo motor da flexão composta, com as barras adotadas menos as da torção.
struct ComNormal { uso: f64, M: f64, MRd: f64, nota: String, no: Option<usize> }
fn com_normal(p: &Projeto, m: &Mat, s: &Sec, nor: &Normal, Mpos: f64, negs: &[Neg], inf: &Arr, porta: &Arr, corridas: f64, aH: f64) -> ComNormal {
    let li = s.mesa == -1; let T = s.mesa != 0 && s.bf > s.bw + 1e-9;
    let (aB, aT) = (jmax(0.0, corridas * area(inf.phi) - aH), jmax(0.0, porta.As - aH));
    let mut pior: Option<ComNormal> = None;
    let mut ver = |M: f64, N: f64, Ai: f64, As: f64, ci: f64, cs: f64, no: Option<usize>| {
        let inp = composta::Entrada { secao: if T { "T" } else { "R" }.into(), fck: p.fck, fyk: p.fyk, gc: p.gc, gs: p.gs, gf: 1.0, esf: Some("d".into()), bw: s.bw, h: s.h, bf: Some(s.bf), hf: Some(s.hf),
            dl: if li { ci } else { cs }, dls: Some(if li { cs } else { ci }), N, M: if li { -M } else { M }, elem: Some("viga".into()), diag: Some("ret".into()) };
        let (a, b) = if M > 0.0 { (Ai, As) } else { (As, Ai) };
        let mut o = ComNormal { uso: 9.99, M, MRd: 0.0, nota: format!("com N = {} kN", to_fixed(N, 1).replace('.', ",")), no };
        match composta::verificar(&inp, a, b) {
            Err(e) => o.nota += if matches!(&e, composta::ErroVerif::Falha(f) if f.motivo == "tracao") { ": as barras não resistem à tração" } else { ": a seção não resiste à compressão" },
            Ok(q) => {
                let uM = if q.MRd > 0.0 { q.Md / q.MRd } else { 9.99 }; let uX = if q.dut == Some(false) { q.xd / m.xiLim } else { 0.0 };
                o.MRd = (if M > 0.0 { 1.0 } else { -1.0 }) * q.MRd; o.uso = jmin(9.99, jmax(uM, uX)); if uX > uM { o.nota += ": a linha neutra passa do limite x/d"; }
            }
        }
        if pior.as_ref().is_none_or(|b| o.uso > b.uso) { pior = Some(o); }
        pior.as_ref().map_or(0.0, |b| b.uso)
    };
    let mut nulo: Option<ComNormal> = None;
    let ns = if nor.max - nor.min > 1e-9 { vec![nor.min, nor.max] } else { vec![nor.min] };
    for N in ns {
        if N == 0.0 { continue; }
        let mut u0 = ver(jmax(Mpos, 0.01), N, jmax(0.0, inf.As - aH), aT, inf.cg, porta.cg, None);
        for q in negs { if q.M < -0.05 { u0 = ver(q.M, N, aB, jmax(0.0, q.arr.As - aH), inf.cg, q.arr.cg, Some(q.no)); } }
        if N < 0.0 {
            let e = repartir(m, s, -N, inf.cg, porta.cg); let u = jmax(e.0 / jmax(1e-9, aB), e.1 / jmax(1e-9, aT));
            if u > jmax(u0, nulo.as_ref().map_or(0.0, |z| z.uso)) { nulo = Some(ComNormal { uso: jmin(9.99, u), M: 0.0, MRd: 0.0, no: None, nota: format!("onde o momento se anula, a tração de {} kN fica toda nas barras corridas", to_fixed(-N, 1).replace('.', ",")) }); }
        }
    }
    let pior = pior.unwrap_or(ComNormal { uso: 0.0, M: 0.0, MRd: 0.0, nota: String::new(), no: None });
    match nulo { Some(z) if z.uso > pior.uso || pior.nota.is_empty() => z, _ => pior }
}
fn fluencia(t0: f64, rhol: f64) -> (f64, f64) {
    let xi0 = if t0 >= 70.0 { 2.0 } else { 0.68 * 0.996f64.powf(t0) * t0.powf(0.32) };
    (xi0, (2.0 - xi0) / (1.0 + 50.0 * rhol))
}

// ---------------------------------------------------------------- validação
struct Erro { campo: String, texto: String, vao: Option<usize> }
fn topo(p: &Projeto, i: usize) -> f64 { p.vaos[i].topo }
/// Diferença de topo no apoio k, em cm (0 se as faces de cima se alinham). Com degrau, cada vão tem as suas barras de cima.
fn degrau(p: &Projeto, k: usize) -> f64 { let d = if k > 0 && k < p.vaos.len() { (topo(p, k) - topo(p, k - 1)).abs() } else { 0.0 }; if d > 0.1 { d } else { 0.0 } }
/// Altura (cm) em que os dois vãos do apoio k se encontram
fn encontro(p: &Projeto, k: usize) -> f64 { let (a, b, ta, tb) = (&p.vaos[k - 1], &p.vaos[k], topo(p, k - 1), topo(p, k)); jmin(ta, tb) - jmax(ta - a.h, tb - b.h) }
/// Barras de cima do apoio k que servem ao vão i
fn sup_em<'a>(sup: &'a [Escolha], sup_dir: &'a [Option<Escolha>], k: usize, i: usize) -> &'a Escolha { match &sup_dir[k] { Some(d) if i == k => d, _ => &sup[k] } }

fn validar(p: &Projeto) -> Vec<Erro> {
    let mut e: Vec<Erro> = vec![];
    let mut nota = |campo: &str, txt: String, vao: Option<usize>| e.push(Erro { campo: campo.into(), texto: txt, vao });
    fn fx(v: f64, k: &str, min: f64, max: f64, nome: &str, vao: Option<usize>, un: &str, nota: &mut dyn FnMut(&str, String, Option<usize>)) {
        if !v.is_finite() { nota(k, format!("{nome}: falta um número."), vao); }
        else if v < min || v > max { nota(k, format!("{nome}: use de {} a {}{}.", txt_num(min), txt_num(max), if un.is_empty() { String::new() } else { format!(" {un}") }), vao); }
    }
    fx(p.fck, "fck", 20.0, 90.0, "fck", None, "MPa", &mut nota); fx(p.fyk, "fyk", 250.0, 600.0, "fyk", None, "MPa", &mut nota);
    fx(p.gc, "gc", 1.0, 2.0, "γc", None, "", &mut nota); fx(p.gs, "gs", 1.0, 2.0, "γs", None, "", &mut nota); fx(p.cob, "cob", 1.5, 10.0, "Cobrimento", None, "cm", &mut nota);
    fx(p.t0, "t0", 0.0, 70.0, "Idade t₀", None, "meses", &mut nota); fx(p.alfaE, "alfaE", 0.5, 1.5, "αE", None, "", &mut nota); fx(p.dmax, "dmax", 9.5, 38.0, "Brita", None, "mm", &mut nota);
    fx(p.kr, "kr", 1.0, 1e8, "Rigidez da mola", None, "kN·m/rad", &mut nota); fx(p.theta, "theta", 30.0, 45.0, "Ângulo θ", None, "graus", &mut nota);
    fx(p.comb.gpp, "gpp", 1.0, 2.0, "Coeficiente γ", None, "", &mut nota); fx(p.comb.gg, "gg", 1.0, 2.0, "Coeficiente γ", None, "", &mut nota); fx(p.comb.gq, "gq", 1.0, 2.0, "Coeficiente γ", None, "", &mut nota);
    fx(p.comb.gfav, "gfav", 0.0, 1.0, "γ favorável", None, "", &mut nota);
    fx(p.comb.psi1, "psi1", 0.0, 1.0, "Fator ψ", None, "", &mut nota); fx(p.comb.psi2, "psi2", 0.0, 1.0, "Fator ψ", None, "", &mut nota);
    if p.vaos.is_empty() || p.vaos.len() > 10 { nota("vaos", "A viga precisa ter de 1 a 10 vãos.".into(), None); }
    for (i, v) in p.vaos.iter().enumerate() {
        let vi = Some(i);
        fx(v.L, "L", 0.3, 30.0, "Comprimento", vi, "m", &mut nota); fx(v.bw, "bw", 12.0, 200.0, "bw", vi, "cm", &mut nota); fx(v.h, "h", 20.0, 300.0, "h", vi, "cm", &mut nota);
        fx(v.g, "g", -1000.0, 5000.0, "Carga g", vi, "kN/m", &mut nota); fx(v.q, "q", -1000.0, 5000.0, "Carga q", vi, "kN/m", &mut nota);
        if v.secao != "R" {
            let bwmin = if v.bw != 0.0 && !v.bw.is_nan() { v.bw } else { 12.0 };
            fx(v.bf, "bf", bwmin, 1000.0, "bf", vi, "cm", &mut nota); fx(v.hf, "hf", 5.0, 100.0, "hf", vi, "cm", &mut nota);
            if v.hf >= v.h { nota("hf", "hf precisa ser menor que h.".into(), vi); }
        }
        fx(v.Tg, "Tg", -1e5, 1e5, "Torção permanente", vi, "kN·m", &mut nota); fx(v.Tq, "Tq", -1e5, 1e5, "Torção variável", vi, "kN·m", &mut nota);
        fx(v.Ng, "Ng", -1e5, 1e5, "Normal permanente", vi, "kN", &mut nota); fx(v.Nq, "Nq", -1e5, 1e5, "Normal variável", vi, "kN", &mut nota);
        fx(v.topo, "topo", -300.0, 300.0, "Topo", vi, "cm", &mut nota);
        if v.topo > 0.0 && (v.secao == "T" || v.secao == "L") { nota("topo", "Topo acima da laje com mesa em cima: use a seção retangular, porque a laje fica no meio da alma.".into(), vi); }
        if i > 0 && encontro(p, i) <= 0.0 { nota("topo", format!("V{} e V{} não se encontram em P{}: um passa por cima do outro. Calcule como duas vigas.", i, i + 1, i + 1), vi); }
        for (k, c) in v.ps.iter().enumerate() {
            fx(c.x, "x", 0.0, v.L, &format!("Posição da carga {}", k + 1), vi, "m", &mut nota);
            fx(c.g, "g", -1e5, 1e5, &format!("G da carga {}", k + 1), vi, "kN", &mut nota); fx(c.q, "q", -1e5, 1e5, &format!("Q da carga {}", k + 1), vi, "kN", &mut nota);
        }
        for (k, c) in v.ms.iter().enumerate() {
            fx(c.x, "x", 0.0, v.L, &format!("Posição do momento {}", k + 1), vi, "m", &mut nota);
            fx(c.Mg, "Mg", -1e5, 1e5, &format!("Mg do momento {}", k + 1), vi, "kN·m", &mut nota); fx(c.Mq, "Mq", -1e5, 1e5, &format!("Mq do momento {}", k + 1), vi, "kN·m", &mut nota);
        }
        for (k, f) in v.furos.iter().flatten().enumerate() {
            let nome = format!("furo {}", k + 1); let mut ruim = false;
            { let mut nota2 = |a: &str, b: String, c: Option<usize>| { ruim = true; nota(&format!("furos.{k}.{a}"), b, c) };
              if f.tipo != "circ" && f.tipo != "ret" { nota2("tipo", format!("Forma do {nome}: use retangular ou circular."), vi); }
              fx(f.x, "x", 0.0, v.L, &format!("Posição do {nome}"), vi, "m", &mut nota2); fx(f.b, "b", 2.0, 1000.0, &format!("{} do {nome}", if f.tipo == "circ" { "Diâmetro" } else { "Largura" }), vi, "cm", &mut nota2);
              if f.tipo != "circ" { fx(f.h, "h", 2.0, 300.0, &format!("Altura do {nome}"), vi, "cm", &mut nota2); }
              fx(f.y, "y", 0.0, v.h, &format!("Centro do {nome}"), vi, "cm", &mut nota2); }
            if ruim { continue; }
            let hf = local::altura_furo(f); let cima = if v.secao == "T" || v.secao == "L" { v.h - v.hf } else { v.h }; let baixo = if v.secao == "LI" { v.hf } else { 0.0 };
            if f.x * 100.0 - f.b / 2.0 <= 0.0 || f.x * 100.0 + f.b / 2.0 >= v.L * 100.0 { nota(&format!("furos.{k}.x"), format!("Posição do {nome}: ele sai do vão."), vi); }
            if f.y - hf / 2.0 <= baixo || f.y + hf / 2.0 >= cima { nota(&format!("furos.{k}.y"), format!("Centro do {nome}: ele sai da alma da viga."), vi); }
        }
        if let Some(al) = &v.alav {
            let mut ruim = false; let nv = p.vaos.len();
            { let mut nota2 = |a: &str, b: String, c: Option<usize>| { ruim = true; nota(&format!("alav.{a}"), b, c) };
              fx(al.g, "g", 0.0, 1e5, "G do pilar da divisa", vi, "kN", &mut nota2); fx(al.q, "q", 0.0, 1e5, "Q do pilar da divisa", vi, "kN", &mut nota2);
              fx(al.ap, "ap", 10.0, 300.0, "ap do pilar da divisa", vi, "cm", &mut nota2); fx(al.bp, "bp", 10.0, 300.0, "bp do pilar da divisa", vi, "cm", &mut nota2);
              fx(al.A, "A", 40.0, 1000.0, "Lado A da sapata", vi, "cm", &mut nota2); fx(al.B, "B", 40.0, 1000.0, "Lado B da sapata", vi, "cm", &mut nota2); fx(al.sadm, "sadm", 20.0, 5000.0, "Tensão admissível do solo", vi, "kPa", &mut nota2); }
            if !(nv > 1 && ((i == 0 && p.apoios[0].tipo == "livre") || (i == nv - 1 && p.apoios[i + 1].tipo == "livre"))) { nota("alav.alav", "Viga alavanca: o vão precisa ser um balanço, com a ponta livre na divisa e outro vão do lado de dentro.".into(), vi); }
            else if !ruim && al.ap >= v.L * 100.0 { nota("alav.ap", "ap do pilar da divisa: ele não cabe no balanço.".into(), vi); }
        }
        if matches!(ler_barras(&v.arm.inf), Some(Err(_))) { nota("arm.inf", "Barras embaixo: escreva como 4ø16, com bitola comercial.".into(), vi); }
        if matches!(ler_estribo(&v.arm.est), Some(Err(_))) { nota("arm.est", "Estribo: escreva como 5c/15, com bitola comercial.".into(), vi); }
    }
    for (k, a) in p.apoios.iter().enumerate() {
        fx(a.larg, "larg", 8.0, 300.0, &format!("Largura do apoio P{}", k + 1), None, "cm", &mut nota);
        if a.tipo == "livre" && k > 0 && k < p.vaos.len() { nota("apoio", format!("P{} é interno e não pode ficar livre. Junte os dois vãos em um só.", k + 1), None); }
        if matches!(ler_barras(&a.arm), Some(Err(_))) { nota("arm.sup", format!("Barras em cima de P{}: escreva como 4ø16, com bitola comercial.", k + 1), None); }
    }
    e
}

// ---------------------------------------------------------------- viga completa
struct Escolha { req: f64, calc: f64, x: f64, minimo: Option<Minima>, dada: bool, por_fissura: bool, cabe: bool, arr: Option<Arr>, positivo: bool, vao: usize }
struct PtSec { x: f64, inf: f64, sup: f64, sup_comp: f64, fp: Option<Flex>, fn_: Option<Flex> }
struct Zona { x0: f64, x1: f64, s: f64, Asws: f64, VRd3: f64, V: f64, req: f64, smax: f64, uso: f64, n: f64 }
struct Cort { d: f64, Vsd: f64, VRd2: f64, Vc0: f64, Vc: f64, min: f64, req: f64, al: f64, smax: f64, ramos: f64, phi: f64, cabe: bool, dado: bool, zonas: Vec<Zona>, Asw: f64, uso: f64, nTotal: Option<f64>, pos: Option<String>, susp: f64 }
struct Grampo { n: f64, phi: f64, comp: f64, pos: Option<String> }
struct ApCorte { no: usize, extremo: bool, V: f64, Rs: f64, Asb: f64, Asc: f64, frac: f64, Asap: f64, disp: f64, uso: f64, lb: Option<f64>, lbmin: f64, lbnec: f64, nec: Option<f64>, cabe: Option<bool>, falta: f64, grampo: Option<Grampo> }
struct CorteInf { ap: Vec<Option<ApCorte>>, corridas: f64, cortadas: f64, x0: Option<f64>, x1: Option<f64> }
struct CorteSup { longas: f64, curtas: f64, L1: (f64, f64), L2: Option<(f64, f64)>, lb: f64, zona: &'static str, disp: Option<f64>, nec: Option<f64>, gancho: bool, divisa: bool, alca: bool, degrau: f64, vao: usize }
struct Flecha { imed: f64, x: Option<f64>, total: f64, lim: f64, contraMax: f64, alfaf: f64, xi0: f64, rhol: f64, Ma: f64, Mr: f64, Ief: f64, I2: f64, converge: bool, curva: Vec<(f64, f64)> }
struct Neg { no: usize, M: f64, f: Flex, arr: Arr, MRd: f64, Mfreq: f64, fiss: Fiss }
struct Pele { n: f64, phi: f64, req: f64, As: f64, esp: f64, smax: f64, torcao: bool }
struct Verif { id: &'static str, nome: &'static str, uso: f64, sol: f64, res: f64, un: &'static str, estado: &'static str, nota: Option<String>, no: Option<usize>, contra: Option<f64> }
struct ItemF { pos: String, onde: &'static str, vao: usize, n: f64, phi: f64, cm: f64, desc: String, kg: f64, forma: Value }

/// Maior da lista; em empate (viga simétrica, por exemplo) fica o primeiro, sem depender do último dígito.
fn pico<T>(l: &[T], get: impl Fn(&T) -> f64) -> &T { let mut b = &l[0]; for x in l.iter() { if get(x) > get(b) + 1e-9 * get(b).abs() { b = x; } } b }

/// `VigaVigas.resumo(projeto)`: resultado ou recusa.
pub fn resumo(proj: &Value) -> Value { resultado(proj, false) }

/// O resumo com o que o desenho das barras precisa: a posição de cada grupo de barras e o traçado (`forma`) de cada item do quadro de ferros, como em `VigaVigas.calcular`.
pub fn detalhe(proj: &Value) -> Value { resultado(proj, true) }

fn resultado(proj: &Value, detalhe: bool) -> Value {
    let erro = |campo: &str, texto: &str| json!({ "ok": false, "erros": [{ "campo": campo, "texto": texto, "vao": Value::Null }] });
    if !forma_ok(proj) { return erro("projeto", "O projeto está incompleto."); }
    let p: Projeto = match serde_json::from_value(proj.clone()) { Ok(p) => p, Err(_) => return erro("projeto", "O projeto está incompleto.") };
    if !p.vaos.is_empty() && p.apoios.len() != p.vaos.len() + 1 { return erro("apoio", "A viga precisa ter um apoio a mais que o número de vãos."); }
    let erros = validar(&p);
    if !erros.is_empty() { return json!({ "ok": false, "erros": erros.iter().map(|e| json!({ "campo": e.campo, "texto": e.texto, "vao": e.vao })).collect::<Vec<_>>() }); }
    match montar(&p, detalhe) { Ok(v) => v, Err(Recusa(t)) => erro("apoio", &t) }
}

/// Mesma conferência de forma que o início de `validar`.
fn forma_ok(p: &Value) -> bool {
    let obj = |o: &Value| o.is_object();
    let arr = |o: &Value| o.as_array().cloned();
    if !obj(p) || !obj(&p["comb"]) { return false; }
    let (Some(vaos), Some(apoios)) = (arr(&p["vaos"]), arr(&p["apoios"])) else { return false };
    for v in &vaos {
        if !obj(v) || !obj(&v["arm"]) { return false; }
        let (Some(ps), Some(ms)) = (arr(&v["ps"]), arr(&v["ms"])) else { return false };
        if ps.iter().chain(ms.iter()).any(|c| !obj(c)) { return false; }
        if !v["furos"].is_null() && !arr(&v["furos"]).is_some_and(|l| l.iter().all(obj)) { return false; }
        if !v["alav"].is_null() && !obj(&v["alav"]) { return false; }
    }
    apoios.iter().all(obj)
}

fn montar(p: &Projeto, detalhe: bool) -> Result<Value, Recusa> {
    let mut copia = p.clone();
    for (i, v) in copia.vaos.iter_mut().enumerate() { if let Some(a) = &mut v.alav { a.esq = p.apoios[i].tipo == "livre"; } }
    let p = &copia;
    let m = materiais(p); let n = p.vaos.len();
    let mesas: Vec<Mesa> = (0..n).map(|i| mesa_colaborante(p, i)).collect();
    let secs: Vec<Sec> = p.vaos.iter().enumerate().map(|(i, v)| secao(v, Some(mesas[i].bf))).collect();
    let peso: Vec<Sec> = p.vaos.iter().map(|v| secao(v, None)).collect();
    let E = esforcos(p, &m, &secs, &peso)?;
    let ae = ES / m.Ecs;
    let wlim = wk_tab(&p.caa);
    let cot = cot_theta(p.modelo, p.theta);
    // eixo da barra de canto de cada vão; acompanha as barras escolhidas a cada volta
    let mut c1: Vec<f64> = vec![p.cob + 0.5 + 0.8; n];
    let mut tor: Vec<Option<Torcao>> = p.vaos.iter().map(|v| torcao(p, &m, v, p.cob + 0.5 + 0.8)).collect();
    let nor: Vec<Option<Normal>> = p.vaos.iter().map(|v| normal(p, v)).collect();
    let tracao: Vec<f64> = nor.iter().map(|x| x.map_or(0.0, |x| x.tracao)).collect();
    let mut a_h: Vec<f64> = tor.iter().map(|t| t.map_or(0.0, |t| t.aH)).collect();

    let no_do_ponto = |i: usize, x: f64| -> usize {
        if p.apoios[i].tipo == "livre" { return i + 1; }
        if p.apoios[i + 1].tipo == "livre" { return i; }
        if x <= p.vaos[i].L / 2.0 { i } else { i + 1 }
    };
    let fora_da_secao = |nb: f64, phi: f64| -> Arr {
        let y = p.cob + 0.5 + phi / 20.0;
        Arr { n: nb, phi, As: nb * area(phi), camadas: vec![nb], cg: y + 3.0, livre: 0.0, ahmin: 2.0, av: 2.0, y1: y, nota: 0.0, nao_cabe: true }
    };

    let mut phit: Vec<f64> = vec![5.0; n];
    let mut cg_inf: Vec<f64> = vec![p.cob + 0.5 + 0.8; n]; let mut cg_sup: Vec<f64> = vec![p.cob + 0.5 + 0.8; n + 1]; let mut cg_dir = cg_sup.clone();
    let deg: Vec<f64> = (0..=n).map(|k| degrau(p, k)).collect();
    // Vão acima da laje: a carga distribuída entra na altura da laje e sobe por estribos (toda ela, a favor da segurança), cm²/cm.
    let susp: Vec<f64> = p.vaos.iter().enumerate().map(|(i, v)| if topo(p, i) > 0.1 { jmax(0.0, p.comb.gg * v.g + p.comb.gq * v.q) / 100.0 / m.fywd } else { 0.0 }).collect();
    let mut vs: Vec<Vec<PtSec>> = vec![]; let mut cort: Vec<Cort> = vec![]; let mut inf: Vec<Escolha> = vec![]; let mut sup: Vec<Escolha> = vec![]; let mut sup_dir: Vec<Option<Escolha>> = vec![];
    let mut cg_por: Vec<f64> = vec![p.cob + 0.5 + 0.8; n];
    let escolher_porta = |vs: &[Vec<PtSec>], phit: &[f64], i: usize| -> Arr {
        let v = &p.vaos[i]; let c = pico(&vs[i], |z| z.sup_comp).sup_comp;
        if c > 0.0 { let l = candidatas(c, v.bw, p.cob, phit[i], p.dmax, 2.0, 8.0); if !l.is_empty() { return l[0].clone(); } }
        arranjo(2.0, jmax(8.0, phit[i]), v.bw, p.cob, phit[i], p.dmax).unwrap_or_else(|| fora_da_secao(2.0, 8.0))
    };
    for volta in 0..8 {
        let cg_s = |k: usize, i: usize| if deg[k] > 0.0 && i == k { cg_dir[k] } else { cg_sup[k] };
        // armadura exigida ponto a ponto, nas duas faces
        vs = Vec::with_capacity(n);
        for i in 0..n {
            let sec = &secs[i]; let di = cg_inf[i];
            let mut l = Vec::with_capacity(E.elu[i].len());
            for q in &E.elu[i] {
                let ds = cg_s(no_do_ponto(i, q.x), i);
                let a = if q.Mmax > 0.0 { Some(flexao(&m, sec, 1, q.Mmax, sec.h - di, ds)) } else { None };
                let b = if q.Mmin < 0.0 { Some(flexao(&m, sec, -1, q.Mmin, sec.h - ds, di)) } else { None };
                if a.as_ref().is_some_and(|f| f.erro) || b.as_ref().is_some_and(|f| f.erro) { return Err(Recusa(format!("V{}: seção sem altura para armadura dupla. Aumente h.", i + 1))); }
                // a torção e a tração somam em cada face
                let t = tracao[i]; let (mut Ai, mut As) = (a.as_ref().map_or(0.0, |f| f.As), b.as_ref().map_or(0.0, |f| f.As));
                let (mut ra, mut rb) = ((0.0, 0.0, 1.0), (0.0, 0.0, 1.0));
                if t > 0.0 {
                    ra = repartir(&m, sec, t, di, cg_por[i]); rb = repartir(&m, sec, t, di, ds);
                    Ai = jmax(Ai, jmax(0.0, q.Mmax) * 100.0 / (ra.2 * m.fyd)); As = jmax(As, jmax(0.0, -q.Mmin) * 100.0 / (rb.2 * m.fyd));
                }
                l.push(PtSec { x: q.x, inf: jmax(Ai, b.as_ref().map_or(0.0, |f| f.Asl)) + a_h[i] + ra.0, sup: if b.is_some() { As + a_h[i] + rb.1 } else { 0.0 }, sup_comp: a.as_ref().map_or(0.0, |f| f.Asl) + a_h[i] + ra.1, fp: a, fn_: b });
            }
            vs.push(l);
        }
        cort = (0..n).map(|i| cortante(p, &m, &secs, &E, &cg_inf, &cg_s, i, cot, tor[i].map_or(0.0, |t| t.A90), susp[i], tracao[i] > 0.0)).collect();
        let escolher = |req: f64, txt: &str, i: usize, s: i32, Mfreq: f64, minimo: Minima| -> Escolha {
            let v = &p.vaos[i]; let sec = &secs[i];
            let mut r = Escolha { req, calc: 0.0, x: 0.0, minimo: Some(minimo), dada: false, por_fissura: false, cabe: false, arr: None, positivo: false, vao: i };
            if let Some(Ok((nb, phi))) = ler_barras(txt) {
                r.dada = true; r.arr = arranjo(nb, phi, v.bw, p.cob, phit[i], p.dmax); r.cabe = r.arr.is_some(); if r.arr.is_none() { r.arr = Some(fora_da_secao(nb, phi)); } return r;
            }
            for k in 0..9 {
                let l = candidatas(req * (1.0 + 0.1 * k as f64), v.bw, p.cob, phit[i], p.dmax, 2.0, jmax(8.0, phit[i]));
                if k == 0 {
                    if l.is_empty() { r.cabe = false; r.arr = Some(fora_da_secao(jmax(2.0, (req / area(25.0)).ceil()), 25.0)); return r; }
                    r.cabe = true; r.arr = Some(l[0].clone());
                }
                for (z, a) in l.iter().enumerate() {
                    if fissura(&m, sec, s, Mfreq, a, sec.h - a.cg).wk <= wlim { r.por_fissura = k > 0 || z > 0; r.arr = Some(a.clone()); return r; }
                }
            }
            r
        };
        inf = (0..n).map(|i| {
            let mn = armadura_minima(&m, &secs[i], 1, secs[i].h - cg_inf[i], p.cob + 1.3); let q = pico(&vs[i], |z| z.inf);
            let tem_pos = pico(&E.elu[i], |z| z.Mmax).Mmax > 0.05;
            let exig = jmax(q.inf, if tem_pos { mn.As + a_h[i] } else { 0.0 });
            let mut r = escolher(exig, &p.vaos[i].arm.inf, i, 1, pico(&E.freq[i], |z| z.Mmax).Mmax, mn);
            r.calc = q.inf; r.x = q.x; r.positivo = tem_pos;
            r
        }).collect();
        let escolher_sup = |k: usize, so: Option<usize>| -> Escolha {
            if p.apoios[k].tipo == "livre" { return Escolha { req: 0.0, calc: 0.0, x: 0.0, minimo: None, dada: false, por_fissura: false, cabe: true, arr: None, positivo: false, vao: if k > 0 { k - 1 } else { 0 } }; }
            let lados: Vec<usize> = match so { Some(i) => vec![i], None => (k.saturating_sub(1)..=k).filter(|&i| i < n).collect() };
            struct Cand { i: usize, calc: f64, x: f64, mn: Minima, Mf: f64, tem: bool, exig: f64 }
            let mut melhor: Option<Cand> = None;
            for &i in &lados {
                let perto: Vec<&PtSec> = vs[i].iter().filter(|q| no_do_ponto(i, q.x) == k).collect();
                let q = *pico(&perto, |z| z.sup);
                let mn = armadura_minima(&m, &secs[i], -1, secs[i].h - cg_s(k, i), p.cob + 1.3);
                let Mf = minv(&E.freq[i].iter().filter(|z| no_do_ponto(i, z.x) == k).map(|z| z.Mmin).collect::<Vec<_>>());
                let tem_neg = q.fn_.is_some() && minv(&E.elu[i].iter().filter(|z| no_do_ponto(i, z.x) == k).map(|z| z.Mmin).collect::<Vec<_>>()) < -0.05;
                let mut c = Cand { i, calc: q.sup, x: q.x, mn, Mf, tem: tem_neg, exig: if tem_neg { jmax(q.sup, mn.As + a_h[i]) } else { 0.0 } };
                if c.tem { if let Some(t) = local::tirante(p, &m, i, secs[i].h - cg_s(k, i)) { if t.0 > c.exig { c.exig = t.0; c.calc = t.0; } } }
                let troca = match &melhor { None => true, Some(b) => c.exig > b.exig || (c.exig == b.exig && secs[c.i].bw < secs[b.i].bw) };
                if troca { melhor = Some(c); }
            }
            let b = melhor.unwrap();
            if !b.tem { return Escolha { req: 0.0, calc: 0.0, x: 0.0, minimo: Some(b.mn), dada: false, por_fissura: false, cabe: true, arr: None, positivo: false, vao: b.i }; }
            let mut r = escolher(b.exig, &p.apoios[k].arm, b.i, -1, b.Mf, b.mn);
            r.calc = b.calc; r.vao = b.i; let _ = b.x;
            r
        };
        sup = (0..=n).map(|k| escolher_sup(k, if deg[k] > 0.0 { Some(k - 1) } else { None })).collect();
        sup_dir = (0..=n).map(|k| if deg[k] > 0.0 { Some(escolher_sup(k, Some(k))) } else { None }).collect();
        let mut dif: f64 = 0.0;
        for (i, a) in inf.iter().enumerate() { let c = a.arr.as_ref().map_or(cg_inf[i], |x| x.cg); dif = jmax(dif, (c - cg_inf[i]).abs()); cg_inf[i] = if volta < 5 { c } else { jmax(c, cg_inf[i]) }; }
        for (k, a) in sup.iter().enumerate() { let c = a.arr.as_ref().map_or(cg_sup[k], |x| x.cg); dif = jmax(dif, (c - cg_sup[k]).abs()); cg_sup[k] = if volta < 5 { c } else { jmax(c, cg_sup[k]) }; }
        for (k, a) in sup_dir.iter().enumerate() { if let Some(a) = a { let c = a.arr.as_ref().map_or(cg_dir[k], |x| x.cg); dif = jmax(dif, (c - cg_dir[k]).abs()); cg_dir[k] = if volta < 5 { c } else { jmax(c, cg_dir[k]) }; } }
        for (i, c) in cort.iter().enumerate() { dif = jmax(dif, (c.phi - phit[i]).abs()); phit[i] = c.phi; }
        for i in 0..n { if tracao[i] > 0.0 { let c = escolher_porta(&vs, &phit, i).cg; dif = jmax(dif, (c - cg_por[i]).abs()); cg_por[i] = if volta < 5 { c } else { jmax(c, cg_por[i]) }; } }
        for i in 0..n {
            if tor[i].is_none() { continue; }
            let c = [Some(&inf[i]), Some(sup_em(&sup, &sup_dir, i, i)), Some(sup_em(&sup, &sup_dir, i + 1, i))].into_iter().flatten().filter_map(|e| e.arr.as_ref()).map(|a| p.cob + phit[i] / 10.0 + a.phi / 20.0).fold(0.0, jmax);
            let c = if volta < 5 { c } else { jmax(c, c1[i]) };
            dif = jmax(dif, (c - c1[i]).abs()); c1[i] = c; tor[i] = torcao(p, &m, &p.vaos[i], c); a_h[i] = tor[i].map_or(0.0, |t| t.aH);
        }
        if dif < 1e-6 { break; }
    }

    // ------------------------------------------------ flecha
    let porta: Vec<Arr> = (0..n).map(|i| escolher_porta(&vs, &phit, i)).collect();
    let mut cortes: Vec<CorteInf> = (0..n).map(|i| cortar_inf(p, &m, &E, &vs, &inf, &cort, i, tracao[i])).collect();
    let F = flechas(p, &m, &E, &secs, &peso, &inf, &sup, &sup_dir, &porta, &cortes, ae, &no_do_ponto)?;

    let mut cortes_sup: Vec<Option<CorteSup>> = (0..=n).map(|k| cortar_sup(p, &m, &E, &secs, &vs, Some(&sup[k]), &cort, k, if deg[k] > 0.0 { Some(k - 1) } else { None }, &no_do_ponto)).collect();
    let mut cortes_dir: Vec<Option<CorteSup>> = (0..=n).map(|k| cortar_sup(p, &m, &E, &secs, &vs, sup_dir[k].as_ref(), &cort, k, Some(k), &no_do_ponto)).collect();

    // ------------------------------------------------ resultado por vão
    struct VaoR { Mpos: f64, xpos: f64, Mneg: f64, xneg: f64, minimo1466: bool, fp: Flex, MRdPos: f64, negs: Vec<Neg>, Mfreq: f64, fiss: Fiss, pele: Option<Pele>, furos: Vec<local::FuroR>, alav: Option<local::AlavR>, taxa: (f64, f64), verif: Vec<Verif>, estado: &'static str }
    // 18.3.1: no balanço conta o dobro do comprimento; o da viga alavanca é tratado como consolo
    let lim_parede = |i: usize| -> f64 { if em_balanco(p, i) { 1.0 } else if n == 1 { 2.0 } else { 3.0 } };
    let parede = |i: usize| -> bool { !(p.vaos[i].alav.is_some() && em_balanco(p, i)) && p.vaos[i].L * 100.0 / p.vaos[i].h < lim_parede(i) };
    let mut vaos: Vec<VaoR> = Vec::with_capacity(n);
    for i in 0..n {
        let v = &p.vaos[i]; let sec = &secs[i]; let a = inf[i].arr.as_ref().unwrap(); let c = &cort[i];
        let pp = pico(&E.elu[i], |q| q.Mmax);
        let mut pn = &E.elu[i][0]; for y in &E.elu[i] { if y.Mmin < pn.Mmin { pn = y; } }
        let Mpos = jmax(0.0, pp.Mmax); let xpos = pp.x; let Mneg = jmin(0.0, pn.Mmin); let xneg = pn.x;
        let minimo1466 = E.minimo1466[i] > 0.0;
        let fp = flexao(&m, sec, 1, Mpos, sec.h - a.cg, porta[i].cg);
        let MRdPos = resistente(&m, sec, 1, jmax(0.0, a.As - a_h[i]), sec.h - a.cg, if fp.dupla { porta[i].As } else { 0.0 }, porta[i].cg);
        let mut negs = vec![];
        for k in [i, i + 1] {
            if p.apoios[k].tipo == "livre" || sup_em(&sup, &sup_dir, k, i).arr.is_none() { continue; }
            let l: Vec<&PtEnv> = E.elu[i].iter().filter(|q| no_do_ponto(i, q.x) == k).collect();
            let M = jmin(0.0, minv(&l.iter().map(|q| q.Mmin).collect::<Vec<_>>()));
            let s = sup_em(&sup, &sup_dir, k, i).arr.as_ref().unwrap().clone(); let f = flexao(&m, sec, -1, M, sec.h - s.cg, a.cg);
            let lf: Vec<f64> = E.freq[i].iter().filter(|q| no_do_ponto(i, q.x) == k).map(|q| q.Mmin).collect();
            let MRd = resistente(&m, sec, -1, jmax(0.0, s.As - a_h[i]), sec.h - s.cg, if f.dupla { cortes[i].corridas * area(a.phi) } else { 0.0 }, a.cg);
            let Mfreq = jmin(0.0, minv(&lf));
            let fiss = fissura(&m, sec, -1, Mfreq, &s, sec.h - s.cg);
            negs.push(Neg { no: k, M, f, arr: s, MRd, Mfreq, fiss });
        }
        let Mfreq = jmax(0.0, pico(&E.freq[i], |q| q.Mmax).Mmax);
        let fiss = fissura(&m, sec, 1, Mfreq, a, sec.h - a.cg);
        let mut pele = None;
        if v.h > 60.0 {
            let As = jmin(0.001 * v.bw * v.h, 5.0 * v.h / 100.0); let alt = v.h - a.cg - porta[i].cg; let e = jmin(20.0, c.d / 3.0);
            let (mut np, mut ph, mut nota) = (0.0, 0.0, f64::INFINITY);
            for f in [6.3, 8.0, 10.0] {
                let k = jmax(jmax(1.0, (As / area(f) - 1e-6).ceil()), (alt / jmin(e, 1.5 * f) - 1e-6).ceil() - 1.0);
                let z = k * area(f) + 0.12 * k; if z < nota { nota = z; ph = f; np = k; }
            }
            pele = Some(Pele { n: np, phi: ph, req: As, As: np * area(ph), esp: alt / (np + 1.0), smax: jmin(e, 1.5 * ph), torcao: tor[i].is_some() });
        }
        if let Some(t) = &tor[i] {
            if pele.as_ref().is_none_or(|x| x.As < t.aV) {       // barras laterais da torção; em viga alta, as mesmas servem de pele
                let alt = v.h - a.cg - porta[i].cg; let mut melhor = f64::INFINITY; let e = if v.h > 60.0 { jmin(20.0, c.d / 3.0) } else { 35.0 };
                for f in [8.0, 10.0, 12.5, 16.0, 20.0] {
                    let sm = if v.h > 60.0 { jmin(e, 1.5 * f) } else { e };
                    let k = jmax(jmax(1.0, (t.aV / area(f) - 1e-6).ceil()), (alt / sm - 1e-6).ceil() - 1.0); let z = k * area(f) + 0.12 * k;
                    if z < melhor { melhor = z; pele = Some(Pele { n: k, phi: f, req: t.aV, As: k * area(f), esp: alt / (k + 1.0), smax: sm, torcao: true }); }
                }
            }
        }
        let mut asT = a.As + maxv(&std::iter::once(porta[i].As).chain(negs.iter().map(|q| q.arr.As)).collect::<Vec<_>>());
        if tor[i].is_some() { asT += 2.0 * pele.as_ref().map_or(0.0, |x| x.As); }
        let sup_de = |k: usize| -> Option<(&Arr, &CorteSup)> {
            let ct = if deg[k] > 0.0 && k == i { &cortes_dir[k] } else { &cortes_sup[k] };
            Some((sup_em(&sup, &sup_dir, k, i).arr.as_ref()?, ct.as_ref()?))
        };
        let ctx = local::Ctx { p, m: &m, E: &E, sec, i, vs: &vs[i], inf: a, porta: &porta[i], corte: &cortes[i], cort: c, sup: [sup_de(i), sup_de(i + 1)], nor: nor[i], tor: tor[i].is_some() };
        let furos = local::furos(&ctx); let alav = local::alavanca(&ctx);
        if let Some(a) = &alav { let k = a.no; let ct = if deg[k] > 0.0 && k == i { &mut cortes_dir[k] } else { &mut cortes_sup[k] }; if let Some(ct) = ct { ct.divisa = true; ct.alca = a.tir.is_some(); } }
        vaos.push(VaoR { furos, alav, Mpos, xpos, Mneg, xneg, minimo1466, fp, MRdPos, negs, Mfreq, fiss, pele, taxa: (asT, 0.04 * sec.A), verif: vec![], estado: "ok" });
    }
    // verificações
    for i in 0..n {
        let v = &p.vaos[i]; let r = &vaos[i]; let mut l: Vec<Verif> = vec![];
        let ia = inf[i].arr.as_ref().unwrap(); let imn = inf[i].minimo.unwrap();
        if r.Mpos > 0.05 {
            let k = por(&mut l, "mpos", "Momento positivo", jmax(r.Mpos / r.MRdPos, if inf[i].positivo { (imn.As + a_h[i]) / ia.As } else { 0.0 }), r.Mpos, r.MRdPos, "kN·m");
            if r.Mpos / r.MRdPos < (imn.As + a_h[i]) / ia.As { l[k].nota = Some("governa a armadura mínima".into()); }
        }
        if !r.negs.is_empty() {
            let mut g: Vec<(f64, &Neg, bool)> = r.negs.iter().map(|q| {
                let mn = (armadura_minima(&m, &secs[i], -1, secs[i].h - q.arr.cg, p.cob + 1.3).As + a_h[i]) / q.arr.As; let tem = q.M < -0.05;
                (if tem { jmax(-q.M / q.MRd, mn) } else { 0.0 }, q, mn > -q.M / q.MRd)
            }).collect();
            g.sort_by(|a, b| (b.0 - a.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
            let g = &g[0];
            if g.0 > 0.0 { let k = por(&mut l, "mneg", "Momento negativo", g.0, g.1.M, -g.1.MRd, "kN·m"); l[k].no = Some(g.1.no); l[k].nota = if g.2 { Some("governa a armadura mínima".into()) } else { None }; }
        }
        let c = &cort[i];
        if let Some(x) = &nor[i] {
            let w = com_normal(p, &m, &secs[i], x, r.Mpos, &r.negs, ia, &porta[i], cortes[i].corridas, a_h[i]);
            let k = por(&mut l, "normal", "Flexão com normal", w.uso, w.M, w.MRd, "kN·m"); l[k].no = w.no; l[k].nota = Some(w.nota);
        }
        por(&mut l, "biela", "Biela de concreto", c.Vsd / c.VRd2, c.Vsd, c.VRd2, "kN");
        let mut zz: Vec<&Zona> = c.zonas.iter().collect();
        zz.sort_by(|a, b| (b.uso - a.uso).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        let z = zz[0];
        if let Some(t) = &tor[i] {
            let (uV, uT, aI) = (c.Vsd / c.VRd2, t.Td / t.TRd2, cortes[i].corridas * area(ia.phi)); let pa = r.pele.as_ref().map_or(1e-9, |x| x.As);
            let k = por(&mut l, "biela_vt", "Biela com torção", uV + uT, uV + uT, 1.0, ""); l[k].nota = Some(format!("cortante {}% + torção {}%", num_js(crate::js::jround(uV * 100.0)), num_js(crate::js::jround(uT * 100.0))));
            let mut tl = (t.aH, aI, "embaixo"); for b in [(t.aH, porta[i].As, "em cima"), (t.aV, pa, "em cada lateral")] { if b.0 / b.1 > tl.0 / tl.1 { tl = b; } }
            let k = por(&mut l, "tlong", "Barras da torção", tl.0 / tl.1, tl.0, tl.1, "cm²"); l[k].nota = Some(format!("{}, dentro dos estribos fechados", tl.2));
            let k = por(&mut l, "estribo", "Estribos", z.uso, z.req * 100.0, z.Asws * 100.0, "cm²/m"); l[k].nota = Some(if z.req / z.Asws < z.uso - 1e-9 { "governa o espaçamento máximo" } else if c.susp > 0.0 { "cortante, torção e suspensão somados" } else { "cortante e torção somados" }.into());
        } else if c.susp > 0.0 {
            let k = por(&mut l, "estribo", "Estribos", z.uso, z.req * 100.0, z.Asws * 100.0, "cm²/m"); l[k].nota = Some(if z.req / z.Asws < z.uso - 1e-9 { "governa o espaçamento máximo" } else { "cortante e suspensão somados" }.into());
        } else {
        let k = por(&mut l, "estribo", "Estribos", z.uso, z.V, z.VRd3, "kN");
        if z.V / z.VRd3 < z.uso - 1e-9 { l[k].nota = Some(if c.min / z.Asws >= z.s / z.smax { "governa a armadura mínima" } else { "governa o espaçamento máximo" }.into()); }
        }
        if !r.furos.is_empty() {
            let nv = |e: &str| match e { "falha" => 2, "atencao" => 1, _ => 0 };
            let mut b = &r.furos[0]; for q in &r.furos { if nv(q.estado) > nv(b.estado) || (q.estado == b.estado && q.uso > b.uso) { b = q; } }
            let k = por(&mut l, "furo", "Furos", b.uso, b.uso, 1.0, ""); l[k].estado = b.estado; l[k].nota = Some(format!("furo {}: {}", b.n, b.motivo));
        }
        if let Some(w) = &r.alav {
            let k = por(&mut l, "solo", "Tensão no solo", w.sig / w.sadm, w.sig, w.sadm, "kPa");
            if w.passa > 0.5 { l[k].estado = "falha"; l[k].nota = Some(format!("a sapata passa {} cm da divisa: aumente o balanço ou reduza A", to_fixed(w.passa, 0))); }
            else if w.fora { l[k].estado = "falha"; l[k].nota = Some("o eixo do pilar fica fora da sapata: aumente A ou reduza o balanço".into()); }
            por(&mut l, "contato", "Pilar na viga", w.sno / w.fno, w.sno * 10.0, w.fno * 10.0, "MPa");
            let k = por(&mut l, "ancdiv", "Ancoragem na divisa", w.nec / w.disp, w.nec, w.disp, "cm"); if w.nec / w.disp > 1.0005 { l[k].nota = Some("o pilar é curto para ancorar as barras de cima: aumente ap ou use mais barras, mais finas".into()); }
            if let (Some(t), Some(c)) = (w.tir, &w.cost) {
                por(&mut l, "tirante", "Tirante do balanço", t.0 / w.As, t.0, w.As, "cm²");
                let k = por(&mut l, "costura", "Costura do balanço", if c.n > 0.0 { c.req / c.As } else { 9.99 }, c.req, c.As, "cm²"); if c.n == 0.0 { l[k].nota = Some("os estribos horizontais não cabem: aumente a altura da viga".into()); }
            }
        }
        let f = &F[i]; let ft = f.total.abs();
        let k = por(&mut l, "flecha", "Flecha", ft / f.lim, ft, f.lim, "cm");
        if ft > f.lim && f.total > 0.0 && ft - f.contraMax <= f.lim {
            let o = &mut l[k]; o.estado = "atencao"; let mut contra = ((ft - f.lim) * 2.0 - 1e-9).ceil() / 2.0; if contra > f.contraMax { contra = ft - f.lim; }
            o.contra = Some(contra); o.nota = Some(format!("passa com contraflecha de {} cm", to_fixed(contra, 1).replace('.', ",")));
        }
        if !f.converge { l[k].estado = "falha"; l[k].nota = Some("a rigidez fissurada não convergiu".into()); }
        if r.Mfreq > 0.05 { por(&mut l, "wpos", "Fissura embaixo", r.fiss.wk / wlim, r.fiss.wk, wlim, "mm"); }
        if !r.negs.is_empty() {
            let mut w: Vec<&Neg> = r.negs.iter().collect();
            w.sort_by(|a, b| (b.fiss.wk - a.fiss.wk).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
            let w = w[0];
            if w.Mfreq < -0.05 { let k = por(&mut l, "wneg", "Fissura em cima", w.fiss.wk / wlim, w.fiss.wk, wlim, "mm"); l[k].no = Some(w.no); }
        }
        struct Pior { no: usize, uso: f64, sol: f64, res: f64, un: &'static str, estado: &'static str, nota: Option<String> }
        let mut pior: Option<Pior> = None;
        for q in cortes[i].ap.iter().flatten() {
            if q.Rs == 0.0 && q.Asc < 1e-6 { continue; }
            let mut o = Pior { no: q.no, uso: q.uso, sol: jmax(q.Asb, q.Asc), res: q.Asap, un: "cm²", estado: if q.uso > 1.0005 { "falha" } else { "ok" }, nota: None };
            if q.extremo && q.Rs > 0.0 {
                let u = q.nec.unwrap() / q.disp;
                if u > o.uso { o.uso = u; o.sol = q.nec.unwrap(); o.res = q.disp; o.un = "cm"; }
                if q.cabe == Some(false) {
                    if o.estado != "falha" { o.estado = if q.grampo.is_some() { "atencao" } else { "falha" }; }
                    o.nota = Some(match &q.grampo { Some(g) => format!("passa com {} grampo{} ø{}", num_js(g.n), if g.n > 1.0 { "s" } else { "" }, num_js(g.phi).replace('.', ",")), None => "apoio curto para ancorar a barra".into() });
                }
            }
            let ordem = |e: &str| match e { "falha" => 2, "atencao" => 1, _ => 0 };
            let troca = match &pior { None => true, Some(b) => ordem(o.estado) > ordem(b.estado) || (o.estado == b.estado && o.uso > b.uso) };
            if troca { pior = Some(o); }
        }
        if let Some(b) = pior { let k = por(&mut l, "ancora", "Ancoragem no apoio", b.uso, b.sol, b.res, b.un); l[k].no = Some(b.no); l[k].nota = b.nota; l[k].estado = b.estado; }
        for k in [i, i + 1] {
            let q = match if deg[k] > 0.0 && k == i { &cortes_dir[k] } else { &cortes_sup[k] } { Some(q) => q, None => continue };
            if !q.gancho { continue; }
            let u = q.nec.unwrap() / q.disp.unwrap();
            if u > 1.0005 { let j = por(&mut l, "ancsup", "Ancoragem em cima", u, q.nec.unwrap(), q.disp.unwrap(), "cm"); l[j].no = Some(k); l[j].estado = "atencao"; l[j].nota = Some(if q.degrau > 0.0 { "a barra dobra para baixo no degrau: conferir o nó" } else { "dobrar a barra para dentro do pilar e conferir o nó" }.into()); }
        }
        let cabe = inf[i].cabe && cort[i].cabe && r.negs.iter().all(|q| sup_em(&sup, &sup_dir, q.no, i).cabe);
        if !cabe { let k = por(&mut l, "aloja", "Barras na seção", 1.01, 0.0, 0.0, ""); l[k].estado = "falha"; l[k].nota = Some(if cort[i].cabe { "as barras não cabem em 3 camadas" } else { "nenhum estribo até ø12,5 resolve" }.into()); }
        if parede(i) {
            let lim = lim_parede(i); let lh = v.L * 100.0 / v.h;
            let k = por(&mut l, "parede", "Viga-parede", lim / lh, lh, lim, ""); l[k].estado = "falha"; l[k].nota = Some(format!("L/h abaixo de {}: este cálculo não vale para {}", num_js(lim), if em_balanco(p, i) { "balanço tão alto" } else { "viga-parede" }));
        }
        if r.taxa.0 > r.taxa.1 { por(&mut l, "taxa", "Aço demais", r.taxa.0 / r.taxa.1, r.taxa.0, r.taxa.1, "cm²"); }
        vaos[i].verif = l;
    }
    let mut estado = "ok"; let mut pior: Option<(f64, &'static str, usize, &'static str)> = None;
    for (i, r) in vaos.iter_mut().enumerate() {
        r.estado = "ok";
        for q in &r.verif {
            if q.estado == "falha" { r.estado = "falha"; } else if q.estado == "atencao" && r.estado == "ok" { r.estado = "atencao"; }
            if pior.is_none_or(|b| q.uso > b.0) { pior = Some((q.uso, q.nome, i, q.id)); }
        }
    }
    if vaos.iter().any(|r| r.estado == "falha") { estado = "falha"; } else if vaos.iter().any(|r| r.estado == "atencao") { estado = "atencao"; }
    let mut avisos: Vec<String> = vec![];
    for (k, q) in E.reacoes.iter().enumerate() { if q.min < -0.05 { avisos.push(format!("P{} pode levantar: a reação mínima é {} kN. Confira a ligação com o pilar.", k + 1, to_fixed(q.min, 1).replace('.', ","))); } }
    let uma = |x: f64| num_js(crate::js::jround(x * 10.0) / 10.0).replace('.', ",");
    for (k, a) in p.apoios.iter().enumerate() {
        if k > 0 && k < n && a.tipo == "simples" && a.larg > 70.0 && !em_balanco(p, k - 1) && !em_balanco(p, k) {
            avisos.push(format!("P{}: apoio largo. Se o pilar tiver menos de {} m de altura, o momento negativo não pode ser menor que o de engaste perfeito (14.6.6.1).", k + 1, to_fixed(a.larg / 25.0, 2).replace('.', ",")));
        }
    }
    for (k, &d) in deg.iter().enumerate() {
        if d == 0.0 { continue; }
        let (ia, ib) = if topo(p, k) > topo(p, k - 1) { (k, k - 1) } else { (k - 1, k) }; let e = encontro(p, k);
        avisos.push(format!("P{}: degrau de {} cm em cima. As barras de cima de V{} dobram no apoio e as de V{} entram retas em V{}. Confira o nó.", k + 1, uma(d), ia + 1, ib + 1, ia + 1));
        if e < 0.5 * jmin(p.vaos[k - 1].h, p.vaos[k].h) { avisos.push(format!("P{}: os dois vãos se encontram em só {} cm de altura. O momento negativo pode não passar de um para o outro.", k + 1, uma(e))); }
        if nor[k].is_some() || nor[k - 1].is_some() { avisos.push(format!("P{}: o momento que a força normal causa por mudar de eixo no degrau não é calculado.", k + 1)); }
    }
    for (i, v) in p.vaos.iter().enumerate() {
        if susp[i] > 0.0 && !v.ps.is_empty() { avisos.push(format!("V{}: a suspensão nos estribos conta só a carga distribuída. Confira a das cargas concentradas que chegam abaixo do topo.", i + 1)); }
        if v.secao != "R" && v.bf > mesas[i].limite + 0.05 { avisos.push(format!("V{}: a mesa de {} cm foi limitada a {} cm (largura colaborante).", i + 1, num_js(v.bf), to_fixed(mesas[i].bf, 0))); }
        if let Some(x) = &nor[i] { avisos.push(format!("V{}: a flecha e a abertura de fissura não levam a força normal em conta{}{}.", i + 1, if x.tracao > 0.0 { " e ficam contra a segurança com tração" } else { "" }, if x.max > 0.0 { ". O efeito de 2ª ordem da compressão também não entra" } else { "" })); }
        if susp[i] > 0.0 { if v.secao == "LI" { avisos.push(format!("V{}: seção L invertida: se a carga chega pela aba, informe a torção do vão. A flexão da aba não é calculada.", i + 1)); } }
        else if tor[i].is_some() && secs[i].mesa != 0 { avisos.push(format!("V{}: a torção usa só a alma, e a suspensão da carga na aba não é calculada.", i + 1)); }
        else if v.secao == "L" || v.secao == "LI" { avisos.push(format!("V{}: seção {}: se a carga chega pela aba, informe a torção do vão. A suspensão dessa carga não é calculada.", i + 1, if v.secao == "L" { "L" } else { "L invertida" })); }
        if !vaos[i].furos.is_empty() { avisos.push(format!("V{}: a flecha não leva os furos em conta. Desvie os estribos e as barras laterais que cruzam cada furo.{}", i + 1, if vaos[i].furos.iter().any(|f| f.quadro.is_some() && f.tipo != "circ") { " Nos cantos do furo retangular com reforço, acrescente barras inclinadas (21.3.1): a norma não dá a quantidade e ela não está no quadro de ferros." } else { "" })); }
        if let Some(a) = &vaos[i].alav { avisos.push(format!("P{} é a sapata da divisa: calcule a base em Sapatas com as reações dele. O pilar da divisa alivia P{} em {} kN; na fundação dele, desconte só metade, somando todas as vigas alavanca que chegam nele. Se o alívio total passar da carga do pilar, dimensione a fundação para a tração total ou para pelo menos 50% da compressão sem o alívio (NBR 6122:2022, 5.7).", a.no + 1, a.viz + 1, to_fixed(a.alivio, 1).replace('.', ",")));
            if let Some(t) = a.tir { avisos.push(format!("V{}: balanço curto, calculado como consolo{}. Na divisa, feche as barras de cima duas a duas em alça horizontal ou solde uma barra transversal nas pontas. Gancho vertical não é permitido (22.5.1.4.1).", i + 1, if t.1 { " muito curto" } else { "" })); }
        }
        if parede(i) { avisos.push(format!("V{}: L/h de {}{}", i + 1, to_fixed(v.L * 100.0 / v.h, 1).replace('.', ","), if em_balanco(p, i) { " é de balanço muito alto, que pede cálculo como viga-parede ou consolo (18.3.1)." } else { " é de viga-parede. Este cálculo não vale para ela." })); }
    }

    if p.vaos.iter().enumerate().any(|(i, v)| !(susp[i] > 0.0) && !v.ps.is_empty()) { avisos.push("Se alguma carga concentrada vem de outra viga, falta a armadura de suspensão no cruzamento (18.3.6), que o programa não calcula.".into()); }

    // ------------------------------------------------ quadro de ferros
    let gancho_cm = |phi: f64| -> f64 { let r = if phi < 20.0 { 2.5 } else { 4.0 }; (PI / 2.0 * (r + 0.5) - (r + 1.0) + 8.0) * phi / 10.0 };
    let mut itens: Vec<ItemF> = vec![];
    let por_f = |itens: &mut Vec<ItemF>, onde: &'static str, vao: usize, nq: f64, phi: f64, cm: f64, desc: String, forma: Value| -> String {
        let pos = format!("N{}", itens.len() + 1); let cmr = cm.round_ties_even_js();
        itens.push(ItemF { pos: pos.clone(), onde, vao, n: nq, phi, cm: cmr, desc, kg: nq * cm / 100.0 * massa(phi), forma }); pos
    };
    let mut nTotal: Vec<f64> = vec![0.0; n];
    let mut posicoes: Vec<[String; 5]> = vec![Default::default(); n];   // corridas, 2ª faixa, porta-estribo, pele e estribo de cada vão
    let mut pos_sup: Vec<[String; 2]> = vec![Default::default(); 2 * (n + 1)];
    for i in 0..n {
        let v = &p.vaos[i]; let a = inf[i].arr.as_ref().unwrap(); let L = v.L * 100.0; let mut e = 0.0; let (mut fx, mut fg) = ([0.0, v.L], [false; 2]);
        for (z, k) in [i, i + 1].into_iter().enumerate() {
            let ap = &p.apoios[k];
            let sinal = if z == 0 { -1.0 } else { 1.0 };
            if ap.tipo == "livre" { e -= p.cob; fx[z] -= sinal * p.cob / 100.0; continue; }
            let ext = k == 0 || k == n; let dentro = if ext { ap.larg / 2.0 - p.cob } else { jmax(10.0 * a.phi / 10.0, ap.larg / 2.0) };
            e += dentro + if ext { gancho_cm(a.phi) } else { 0.0 }; fx[z] += sinal * dentro / 100.0; fg[z] = ext;
        }
        let forma = json!({ "x0": fx[0], "x1": fx[1], "g0": fg[0], "g1": fg[1] });
        posicoes[i][0] = por_f(&mut itens, "inf", i, cortes[i].corridas, a.phi, L + e, "embaixo, corrida".into(), forma);
        if cortes[i].cortadas > 0.0 { let (x0, x1) = (cortes[i].x0.unwrap(), cortes[i].x1.unwrap()); posicoes[i][1] = por_f(&mut itens, "inf", i, cortes[i].cortadas, a.phi, (x1 - x0) * 100.0, "embaixo, 2ª faixa".into(), json!({ "x0": x0, "x1": x1 })); }
        let dupla = vaos[i].fp.dupla;
        let c0 = if p.apoios[i].tipo == "livre" { p.cob } else { 0.0 }; let c1 = if p.apoios[i + 1].tipo == "livre" { p.cob } else { 0.0 };   // na ponta livre a barra para no cobrimento
        let forma = json!({ "x0": c0 / 100.0, "x1": v.L - c1 / 100.0 });
        posicoes[i][2] = por_f(&mut itens, "porta", i, porta[i].n, porta[i].phi, L - c0 - c1, if porta[i].n * area(porta[i].phi) > 1.1 && dupla { "em cima, comprimida" } else { "em cima, porta-estribo" }.into(), forma.clone());
        for q in cortes[i].ap.iter_mut().flatten() { if let Some(g) = &mut q.grampo { g.pos = Some(por_f(&mut itens, "grampo", i, g.n, g.phi, g.comp, format!("grampo em P{}", q.no + 1), Value::Null)); } }
        if let Some(pl) = &vaos[i].pele { posicoes[i][3] = por_f(&mut itens, "pele", i, 2.0 * pl.n, pl.phi, L - c0 - c1, format!("{}{} por face", if pl.torcao { "lateral, torção, " } else { "pele, " }, num_js(pl.n)), forma.clone()); }
        let c = &mut cort[i]; let nEst: f64 = c.zonas.iter().map(|z| z.n).sum::<f64>() + 1.0;
        let mut compE = 2.0 * (v.bw - 2.0 * p.cob) + 2.0 * (v.h - 2.0 * p.cob) + 2.0 * jmax(5.0 * c.phi / 10.0, 5.0) + 3.0 * c.phi / 10.0;
        if c.ramos == 4.0 { compE = compE * 2.0 - (v.bw - 2.0 * p.cob) * 4.0 / 3.0; }      // dois estribos com 2/3 da largura cada
        c.nTotal = Some(nEst); nTotal[i] = nEst;
        c.pos = Some(por_f(&mut itens, "est", i, nEst, c.phi, compE, if c.ramos == 4.0 { "estribo duplo (4 ramos)" } else { "estribo" }.into(), Value::Null)); posicoes[i][4] = c.pos.clone().unwrap();
    }
    for (z, c) in cortes_sup.iter().chain(cortes_dir.iter()).enumerate() {
        let c = match c { Some(c) => c, None => continue };
        let k = z % (n + 1); let a = if z > n { sup_dir[k].as_ref().unwrap() } else { &sup[k] }.arr.as_ref().unwrap();
        let mut onde = format!("em cima de P{}{}", k + 1, if c.degrau > 0.0 { format!(", de V{}", c.vao + 1) } else { String::new() });
        let x = if c.gancho && c.degrau > 0.0 { gancho_cm(a.phi) + c.degrau } else if c.gancho { jmax(gancho_cm(a.phi), 0.0) + p.apoios[k].larg / 2.0 - p.cob } else { 0.0 } + if c.alca { onde += ", alça horizontal na divisa"; (p.vaos[(0..n).rev().find(|&i| vaos[i].alav.as_ref().is_some_and(|a| a.no == k)).unwrap_or(0)].bw - 2.0 * p.cob) / 2.0 } else if c.divisa { gancho_cm(a.phi) } else { 0.0 };
        let forma = |l: (f64, f64)| -> Value {
            let mut f = json!({ "no": k, "esq": l.0, "dir": l.1 });
            // a divisa fica na ponta livre, do lado do vão em balanço
            if c.divisa { let esq = vaos[0].alav.as_ref().is_some_and(|a| a.no == k); f[match (c.alca, esq) { (true, true) => "a0", (true, false) => "a1", (false, true) => "g0", _ => "g1" }] = json!(true); }
            if c.gancho && c.degrau > 0.0 { f[if c.vao == k { "g0" } else { "g1" }] = json!(true); }
            f
        };
        pos_sup[z][0] = por_f(&mut itens, "sup", k, c.longas, a.phi, (c.L1.0 + c.L1.1) * 100.0 + x, onde.clone(), forma(c.L1));
        if c.curtas > 0.0 { let l2 = c.L2.unwrap(); pos_sup[z][1] = por_f(&mut itens, "sup", k, c.curtas, a.phi, (l2.0 + l2.1) * 100.0 + x, format!("{onde}, 2ª faixa"), forma(l2)); }
    }
    for (i, r) in vaos.iter().enumerate() {
        if let Some(c) = r.alav.as_ref().and_then(|a| a.cost.as_ref()) {
            if c.n > 0.0 { por_f(&mut itens, "costura", i, c.n, c.phi, 2.0 * c.comp + 2.0 * (p.vaos[i].bw - 2.0 * p.cob) + 2.0 * jmax(5.0 * c.phi / 10.0, 5.0) + 3.0 * c.phi / 10.0, "costura do balanço, estribo horizontal".into(), Value::Null); }
        }
        for f in &r.furos {
            let Some(q) = &f.quadro else { continue };
            let nome = format!("furo {}, ", f.n); let bw = p.vaos[i].bw - 2.0 * p.cob;
            for (b, rot) in [(&q.sup, "cima"), (&q.inf, "baixo")] {
                let Some(a) = &b.arr else { continue }; let comp = b.comp.unwrap_or(0.0);
                por_f(&mut itens, "furo", i, a.n, a.phi, comp, format!("{nome}banzo de {rot}, junto do furo"), Value::Null);
                if b.extra > 0.0 { por_f(&mut itens, "furo", i, b.extra, a.phi, comp, format!("{nome}banzo de {rot}, somadas às da viga"), Value::Null); }
                if let Some(e) = &b.est { por_f(&mut itens, "furo", i, e.n, e.phi, 2.0 * bw + 2.0 * (b.h - 2.0 * p.cob) + 2.0 * jmax(5.0 * e.phi / 10.0, 5.0) + 3.0 * e.phi / 10.0, format!("{nome}estribo do banzo de {rot}"), Value::Null); }
            }
            if let Some((nc, phi)) = q.cost { por_f(&mut itens, "furo", i, 2.0 * nc, phi, 2.0 * bw + 2.0 * (p.vaos[i].h - 2.0 * p.cob) + 2.0 * jmax(5.0 * phi / 10.0, 5.0) + 3.0 * phi / 10.0, format!("{nome}estribo de suspensão, {} de cada lado", num_js(nc)), Value::Null); }
        }
    }
    let vol: f64 = p.vaos.iter().map(|v| secao(v, None).A / 1e4 * v.L).sum();
    let kg: f64 = itens.iter().map(|q| q.kg).sum();
    let forma: f64 = p.vaos.iter().map(|v| (v.bw + 2.0 * v.h + if v.secao == "R" { 0.0 } else { v.bf - v.bw }) / 100.0 * v.L).sum();
    let _ = &mut cortes;

    // ------------------------------------------------ resumo
    let arr_j = |a: &Option<Arr>| -> Value { match a { Some(a) => json!({ "n": a.n, "phi": a.phi, "As": a.As, "camadas": a.camadas, "cg": a.cg, "naoCabe": a.nao_cabe }), None => Value::Null } };
    let arr1 = |a: &Arr| arr_j(&Some(a.clone()));
    let flex_j = |f: &Flex| json!({ "As": f.As, "Asl": f.Asl, "x": f.x, "xi": f.xi, "dominio": f.dominio, "z": f.z, "dupla": f.dupla, "T": f.T, "K": f.K, "Klim": f.Klim });
    let fiss_j = |w: &Fiss| json!({ "wk": w.wk, "w1": w.w1, "w2": w.w2, "sig": w.sig, "rho": w.rho });
    let mn_j = |o: &Option<Minima>| match o { Some(o) => json!({ "Md": o.Md, "porMomento": o.porMomento, "porTaxa": o.porTaxa, "As": o.As }), None => Value::Null };
    let opt = |v: Option<f64>| v.map_or(Value::Null, |x| json!(x));
    let sup_j = |s: &Escolha| -> Value { json!({ "req": s.req, "calc": s.calc, "cabe": s.cabe, "vao": s.vao, "arr": arr_j(&s.arr), "porFissura": s.por_fissura, "minimo": mn_j(&s.minimo) }) };
    let corte_j = |c: &Option<CorteSup>| -> Value { match c { Some(c) => json!({ "longas": c.longas, "curtas": c.curtas, "L1": { "esq": c.L1.0, "dir": c.L1.1 }, "L2": c.L2.map_or(Value::Null, |l| json!({ "esq": l.0, "dir": l.1 })), "lb": c.lb, "zona": c.zona, "nec": opt(c.nec), "disp": opt(c.disp), "gancho": c.gancho, "divisa": c.divisa, "alca": c.alca, "degrau": c.degrau, "vao": if c.degrau > 0.0 { json!(c.vao) } else { Value::Null } }), None => Value::Null } };
    let pior = pior.unwrap();
    let mut saida = json!({
        "ok": true, "estado": estado, "pior": { "uso": pior.0, "nome": pior.1, "vao": pior.2, "id": pior.3 }, "avisos": avisos, "wlim": wlim,
        "m": { "fcd": m.fcd, "fyd": m.fyd, "fywd": m.fywd, "fctm": m.fctm, "fctd": m.fctd, "sigma": m.sigma, "Eci": m.Eci, "Ecs": m.Ecs, "alfai": m.alfai, "av2": m.av2, "eta1": m.eta1, "eta1Fiss": m.eta1Fiss, "categoria": m.categoria },
        "reacoes": E.reacoes.iter().map(|q| json!({ "max": q.max, "min": q.min, "Mmax": q.Mmax, "Mmin": q.Mmin, "Gk": q.Gk, "Qkmax": q.Qkmax, "Qkmin": q.Qkmin })).collect::<Vec<_>>(),
        "elu": E.elu.iter().map(|l| l.iter().map(|q| json!({ "x": q.x, "Mmax": q.Mmax, "Mmin": q.Mmin, "Vmax": q.Vmax, "Vmin": q.Vmin })).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "supDir": sup_dir.iter().map(|s| s.as_ref().map_or(Value::Null, sup_j)).collect::<Vec<_>>(),
        "cortesDir": cortes_dir.iter().map(corte_j).collect::<Vec<_>>(),
        "sup": sup.iter().map(sup_j).collect::<Vec<_>>(),
        "cortesSup": cortes_sup.iter().map(corte_j).collect::<Vec<_>>(),
        "vaos": (0..n).map(|i| {
            let r = &vaos[i]; let c = &cort[i]; let f = &F[i]; let s = &secs[i];
            json!({
                "sec": { "A": s.A, "yg": s.yg, "I": s.I, "bf": s.bf }, "mesa": { "coef": mesas[i].coef, "limite": mesas[i].limite, "bf": mesas[i].bf },
                "Mpos": r.Mpos, "xpos": r.xpos, "Mneg": r.Mneg, "xneg": r.xneg, "MRdPos": r.MRdPos, "minimo1466": r.minimo1466, "fp": flex_j(&r.fp), "Mfreq": r.Mfreq, "fiss": fiss_j(&r.fiss),
                "inf": { "req": inf[i].req, "calc": inf[i].calc, "x": inf[i].x, "cabe": inf[i].cabe, "dada": inf[i].dada, "porFissura": inf[i].por_fissura, "positivo": inf[i].positivo, "arr": arr_j(&inf[i].arr), "minimo": mn_j(&inf[i].minimo) },
                "porta": arr1(&porta[i]),
                "cort": { "d": c.d, "Vsd": c.Vsd, "VRd2": c.VRd2, "Vc0": c.Vc0, "Vc": c.Vc, "min": c.min, "req": c.req, "al": c.al, "smax": c.smax, "ramos": c.ramos, "phi": c.phi, "cabe": c.cabe, "dado": c.dado, "Asw": c.Asw, "uso": c.uso, "susp": c.susp, "nTotal": opt(c.nTotal),
                    "zonas": c.zonas.iter().map(|z| json!({ "x0": z.x0, "x1": z.x1, "s": z.s, "Asws": z.Asws, "VRd3": z.VRd3, "V": z.V, "req": z.req, "smax": z.smax, "uso": z.uso, "n": z.n })).collect::<Vec<_>>() },
                "flecha": { "imed": f.imed, "x": opt(f.x), "total": f.total, "lim": f.lim, "contraMax": f.contraMax, "alfaf": f.alfaf, "xi0": f.xi0, "rhol": f.rhol, "Ma": f.Ma, "Mr": f.Mr, "Ief": f.Ief, "I2": f.I2, "converge": f.converge,
                    "curva": f.curva.iter().map(|q| json!({ "x": q.0, "y": q.1 })).collect::<Vec<_>>() },
                "negs": r.negs.iter().map(|q| json!({ "no": q.no, "M": q.M, "MRd": q.MRd, "Mfreq": q.Mfreq, "f": flex_j(&q.f), "fiss": fiss_j(&q.fiss), "arr": arr1(&q.arr) })).collect::<Vec<_>>(),
                "corte": { "corridas": cortes[i].corridas, "cortadas": cortes[i].cortadas, "x0": opt(cortes[i].x0), "x1": opt(cortes[i].x1),
                    "ap": cortes[i].ap.iter().map(|a| match a { Some(a) => json!({ "no": a.no, "extremo": a.extremo, "V": a.V, "Rs": a.Rs, "Asb": a.Asb, "Asc": a.Asc, "frac": a.frac, "Asap": a.Asap, "disp": a.disp, "uso": a.uso, "lb": opt(a.lb), "nec": opt(a.nec), "cabe": a.cabe.map_or(Value::Null, |b| json!(b)),
                        "grampo": a.grampo.as_ref().map_or(Value::Null, |g| json!({ "n": g.n, "phi": g.phi, "comp": g.comp })) }), None => Value::Null }).collect::<Vec<_>>() },
                "pele": r.pele.as_ref().map_or(Value::Null, |pl| json!({ "n": pl.n, "phi": pl.phi, "req": pl.req, "As": pl.As, "esp": pl.esp, "smax": pl.smax, "torcao": pl.torcao })),
                "tor": tor[i].map_or(Value::Null, |t| json!({ "Td": t.Td, "c1": t.c1, "he": t.he, "Ae": t.Ae, "ue": t.ue, "TRd2": t.TRd2, "A90": t.A90, "Asl": t.Asl, "AslMin": t.AslMin, "aH": t.aH, "aV": t.aV })),
                "nor": nor[i].map_or(Value::Null, |x| json!({ "min": x.min, "max": x.max, "tracao": x.tracao })),
                "furos": r.furos.iter().map(local::furo_json).collect::<Vec<_>>(), "alav": r.alav.as_ref().map_or(Value::Null, local::alav_json),
                "taxa": { "As": r.taxa.0, "max": r.taxa.1 }, "estado": r.estado,
                "verif": r.verif.iter().map(|q| json!({ "id": q.id, "nome": q.nome, "uso": q.uso, "sol": q.sol, "res": q.res, "un": q.un, "estado": q.estado, "nota": q.nota, "no": q.no, "contra": opt(q.contra) })).collect::<Vec<_>>()
            })
        }).collect::<Vec<_>>(),
        "ferros": { "itens": itens.iter().map(|q| json!({ "pos": q.pos, "onde": q.onde, "vao": q.vao, "n": q.n, "phi": q.phi, "cm": q.cm, "desc": q.desc, "kg": q.kg })).collect::<Vec<_>>(), "kg": kg, "vol": vol, "taxa": kg / vol, "forma": forma }
    });
    if detalhe {
        for (i, [corridas, cortadas, port, pele, est]) in posicoes.iter().enumerate() {
            let v = &mut saida["vaos"][i];
            v["corte"]["pos"] = json!(corridas); v["corte"]["pos2"] = json!(cortadas); v["portaPos"] = json!(port); v["cort"]["pos"] = json!(est);
            if v["pele"].is_object() { v["pele"]["pos"] = json!(pele); }
        }
        for (z, [longas, curtas]) in pos_sup.iter().enumerate() {
            let c = &mut saida[if z > n { "cortesDir" } else { "cortesSup" }][z % (n + 1)];
            if c.is_object() { c["pos"] = json!(longas); c["pos2"] = json!(curtas); }
        }
        for (i, q) in itens.iter().enumerate() { saida["ferros"]["itens"][i]["forma"] = q.forma.clone(); }
    }
    Ok(saida)
}

trait JsRound { fn round_ties_even_js(self) -> f64; }
impl JsRound for f64 { fn round_ties_even_js(self) -> f64 { crate::js::jround(self) } }

fn cortante(p: &Projeto, m: &Mat, secs: &[Sec], E: &Esf, cg_inf: &[f64], cg_s: &dyn Fn(usize, usize) -> f64, i: usize, cot: f64, a90: f64, susp: f64, tracao: bool) -> Cort {
    let v = &p.vaos[i]; let sec = &secs[i];
    let ks: Vec<usize> = [i, i + 1].into_iter().filter(|&k| p.apoios[k].tipo != "livre").collect();
    let d = sec.h - jmax(cg_inf[i], maxv(&ks.iter().map(|&k| cg_s(k, i)).collect::<Vec<_>>()));
    let pts: Vec<(f64, f64)> = E.elu[i].iter().map(|q| (q.x, jmax(q.Vmax.abs(), q.Vmin.abs()))).collect();
    let Vsd = pico(&pts, |q| q.1).1;
    let cb = cortante_secao(m, v.bw, d, Vsd, p.modelo, p.theta);
    let (VRd2, Vc0, Vc, min, den) = (cb.VRd2, cb.Vc0, if tracao { 0.0 } else { cb.Vc }, cb.min, cb.den);
    let exig = |V: f64, ramos: f64| jmax(min, (V - Vc) / den) + (ramos * a90 + susp);   // além do cortante: torção e suspensão
    let smaxf = |V: f64| if V <= 0.67 * VRd2 { jmin(0.6 * d, 30.0) } else { jmin(0.3 * d, 20.0) };
    let al = jmin(d, jmax(0.5 * d, if Vsd > Vc { 0.5 * d * cot * Vsd / (Vsd - Vc) } else { d }));
    let st = if Vsd <= 0.2 * VRd2 { jmin(d, 80.0) } else { jmin(0.6 * d, 35.0) };
    let ramos_min = if v.bw - 2.0 * p.cob - 0.5 > st { 4.0 } else { 2.0 };
    let smax = smaxf(Vsd);
    let passo = |asw: f64, need: f64, sm: f64| -> f64 { let t = jmin(sm, asw / need); let mut k: i64 = -1; for (z, &q) in PASSOS.iter().enumerate() { if q <= t + 1e-9 { k = z as i64; } } if k < 0 { 0.0 } else { PASSOS[k as usize] } };
    let dado = ler_estribo(&v.arm.est);
    let mut cabe = true; let mut ramos = 0.0; let mut phi = 0.0; let mut zonas: Option<Vec<(f64, f64, f64)>> = None;
    let L = v.L;
    let dividir = |asw: f64, s_base: f64, ramos: f64| -> Vec<(f64, f64, f64)> {
        let cheio = |V: f64| exig(V, ramos) > asw / s_base + 1e-9 || V > 0.67 * VRd2;
        let fora: Vec<f64> = pts.iter().filter(|q| cheio(q.1)).map(|q| q.0).collect();
        if fora.is_empty() { return vec![(0.0, L, s_base)]; }
        let mut lim = vec![0.0]; lim.extend(fora.iter()); lim.push(L);
        let (mut a, mut b) = (0.0, 0.0);
        for z in 1..lim.len() { if lim[z] - lim[z - 1] > b - a + 1e-9 { a = lim[z - 1]; b = lim[z]; } }
        if a > 0.0 { a = (a * 20.0 - 1e-6).ceil() / 20.0; }
        if b < L { b = (b * 20.0 + 1e-6).floor() / 20.0; }
        let s = |x0: f64, x1: f64| -> f64 {
            let l: Vec<&(f64, f64)> = pts.iter().filter(|q| q.0 >= x0 - 1e-9 && q.0 <= x1 + 1e-9).collect();
            let mut V = 0.0; if !l.is_empty() { let mut bb = l[0]; for q in &l { if q.1 > bb.1 { bb = q; } } V = bb.1; }
            passo(asw, exig(V, ramos), smaxf(V))
        };
        if b - a < 0.2 * L || b - a < 0.5 { return vec![(0.0, L, s(0.0, L))]; }
        let mut o = vec![];
        if a > 0.0 { o.push((0.0, a, s(0.0, a))); }
        o.push((a, b, s(a, b)));
        if b < L { o.push((b, L, s(b, L))); }
        o
    };
    let eh_dado = matches!(dado, Some(Ok(_)));
    if let Some(Ok((r, f, s))) = dado { ramos = r; phi = f; zonas = Some(vec![(0.0, L, s)]); }
    else {
        let mut op: Vec<(f64, f64)> = vec![];
        for r in [2.0, 4.0] { if r < ramos_min || (r == 4.0 && v.bw < 30.0) { continue; } for &f in PHI_EST.iter() { if f <= v.bw + 1e-9 { op.push((r, f)); } } }
        for o in &op {
            if zonas.is_some() { break; }
            let asw = o.0 * area(o.1);
            let s_base = passo(asw, min + (o.0 * a90 + susp), jmin(0.6 * d, 30.0)); let s_pico = passo(asw, exig(Vsd, o.0), smax);
            if s_base == 0.0 || s_pico == 0.0 { continue; }
            ramos = o.0; phi = o.1; zonas = Some(dividir(asw, s_base, o.0));
        }
        if zonas.is_none() { cabe = false; ramos = 4.0; phi = 12.5; if v.bw < 30.0 { ramos = 2.0; } zonas = Some(vec![(0.0, L, 8.0)]); }
    }
    let Asw = ramos * area(phi); let req = exig(Vsd, ramos); let mut uso: f64 = 0.0;
    let zonas: Vec<Zona> = zonas.unwrap().into_iter().map(|(x0, x1, s)| {
        let Asws = Asw / s; let VRd3 = Vc + jmax(0.0, Asws - (ramos * a90 + susp)) * den; let mut V: f64 = 0.0; let mut rq = min + (ramos * a90 + susp);
        for q in &pts { if q.0 >= x0 - 1e-9 && q.0 <= x1 + 1e-9 { V = jmax(V, q.1); rq = jmax(rq, exig(q.1, ramos)); } }
        let sm = smaxf(V); let u = if a90 > 0.0 || susp > 0.0 { jmax(rq / Asws, s / sm) } else { jmax(jmax(V / VRd3, min / Asws), s / sm) };
        let nz = jmax(1.0, ((x1 - x0) * 100.0 / s - 1e-6).ceil());
        uso = jmax(uso, u);
        Zona { x0, x1, s, Asws, VRd3, V, req: rq, smax: sm, uso: u, n: nz }
    }).collect();
    Cort { d, Vsd, VRd2, Vc0, Vc, min, req, al, smax, ramos, phi, cabe, dado: eh_dado, zonas, Asw, uso, nTotal: None, pos: None, susp }
}

fn cortar_inf(p: &Projeto, m: &Mat, E: &Esf, vs: &[Vec<PtSec>], inf: &[Escolha], cort: &[Cort], i: usize, tracao: f64) -> CorteInf {
    let n = p.vaos.len(); let v = &p.vaos[i]; let a = inf[i].arr.as_ref().unwrap(); let a1 = area(a.phi); let al = cort[i].al / 100.0;
    let Mv = pico(&E.elu[i], |q| q.Mmax).Mmax;
    let mut ap: Vec<Option<ApCorte>> = vec![];
    for k in [i, i + 1] {
        let tipo = p.apoios[k].tipo.as_str();
        if tipo == "livre" { ap.push(None); continue; }
        let ext = k == 0 || k == n; let pt = if k == i { &E.elu[i][0] } else { &E.elu[i][E.elu[i].len() - 1] };
        let frac = if pt.Mmin < -EPSM && pt.Mmin.abs() > 0.5 * Mv { 0.25 } else { 1.0 / 3.0 };
        let V = jmax(pt.Vmax.abs(), pt.Vmin.abs());
        let For = if ext && tipo != "engaste" { cort[i].al / cort[i].d * V + tracao } else { 0.0 };
        ap.push(Some(ApCorte { no: k, extremo: ext, V, Rs: For, Asb: For / m.fyd, Asc: frac * jmin(a.As, inf[i].req), frac, Asap: 0.0, disp: 0.0, uso: 0.0, lb: None, lbmin: 0.0, lbnec: 0.0, nec: None, cabe: None, falta: 0.0, grampo: None }));
    }
    let mut nmin = 2.0;
    for q in ap.iter().flatten() { nmin = jmax(nmin, (jmax(q.Asb, q.Asc) / a1 - 1e-6).ceil()); }
    nmin = jmin(a.n, nmin);
    let mut r = CorteInf { ap: vec![], corridas: a.n, cortadas: 0.0, x0: None, x1: None };
    let mut nc = a.n - nmin;
    while nc > 0.0 {
        let resta = (a.n - nc) * a1;
        let fora: Vec<&PtSec> = vs[i].iter().filter(|q| q.inf > resta + 1e-9).collect();
        let l = lb(m, a.phi, "boa") / 100.0; let px = inf[i].x;
        let b0 = if fora.is_empty() { px } else { fora[0].x }; let b1 = if fora.is_empty() { px } else { fora[fora.len() - 1].x };
        let mut x0 = jmin(px - al - l, b0 - al - 10.0 * a.phi / 1000.0); let mut x1 = jmax(px + al + l, b1 + al + 10.0 * a.phi / 1000.0);
        x0 = (x0 * 20.0).floor() / 20.0; x1 = (x1 * 20.0).ceil() / 20.0;
        if x0 > 0.15 && x1 < v.L - 0.15 && x1 - x0 < 0.85 * v.L { r.cortadas = nc; r.corridas = a.n - nc; r.x0 = Some(x0); r.x1 = Some(x1); break; }
        nc -= 1.0;
    }
    for q in ap.iter_mut().flatten() {
        q.Asap = r.corridas * a1; q.disp = p.apoios[q.no].larg - p.cob;
        q.uso = q.Asc / q.Asap;
        if q.extremo && q.Rs > 0.0 {
            let l = lb(m, a.phi, "boa"); let raio = (if a.phi < 20.0 { 2.5 } else { 4.0 }) * a.phi / 10.0;
            q.lb = Some(l); q.lbmin = jmax(raio + 5.5 * a.phi / 10.0, 6.0);
            q.lbnec = jmax(jmax(jmax(0.7 * l * jmin(1.0, q.Asb / q.Asap), 0.3 * l), a.phi), 10.0);
            let nec = jmax(q.lbnec, q.lbmin); q.nec = Some(nec);
            q.uso = jmax(q.uso, q.Asb / q.Asap);
            let cabe = nec <= q.disp + 1e-9; q.cabe = Some(cabe);
            if !cabe && q.disp >= jmax(jmax(jmax(q.lbmin, 0.3 * l), a.phi), 10.0) {
                q.falta = jmax(0.0, q.Asb - q.Asap * q.disp / (0.7 * l));
                // grampos
                for &f in [6.3, 8.0, 10.0, 12.5].iter() {
                    let lg = lb(m, f, "boa") * 0.7; let ef = jmin(1.0, q.disp / lg); let mn = jmax(jmax(0.3 * lg / 0.7, f), 10.0);
                    let ng = (q.falta / (2.0 * area(f) * ef) - 1e-6).ceil();
                    if q.disp >= mn && ng <= 3.0 { q.grampo = Some(Grampo { n: jmax(1.0, ng), phi: f, comp: arred5(2.0 * (q.disp + 0.0 + lb(m, f, "boa")) + v.bw - 2.0 * p.cob), pos: None }); break; }
                }
            }
        }
    }
    r.ap = ap;
    r
}

fn cortar_sup(p: &Projeto, m: &Mat, E: &Esf, secs: &[Sec], vs: &[Vec<PtSec>], s: Option<&Escolha>, cort: &[Cort], k: usize, so: Option<usize>, no_do_ponto: &dyn Fn(usize, f64) -> usize) -> Option<CorteSup> {
    let n = p.vaos.len(); let s = s?; let a = s.arr.as_ref()?;
    let a1 = area(a.phi); let nl0 = if a.n >= 4.0 { jmax(2.0, (a.n / 2.0).ceil()) } else { a.n };
    let mut longas = nl0; let mut curtas = a.n - nl0;
    let lado = |i: i64, dir: i32, resta: f64| -> f64 {
        if i < 0 || i as usize >= n { return 0.0; }
        let i = i as usize;
        let L = p.vaos[i].L; let al = cort[i].al / 100.0; let l = lb(m, a.phi, zona(secs[i].h, secs[i].h - a.cg)) / 100.0; let mut dist: f64 = 0.0;
        let todo_neg = E.elu[i].iter().all(|z| z.Mmin < -EPSM);
        for q in &vs[i] {
            if no_do_ponto(i, q.x) != k && !todo_neg { continue; }
            if q.sup > resta + 1e-6 { dist = jmax(dist, if dir > 0 { q.x } else { L - q.x }); }
        }
        let outro = &p.apoios[if dir > 0 { i + 1 } else { i }].tipo;
        if outro == "livre" && (resta == 0.0 || p.vaos[i].alav.is_some()) { return L - p.cob / 100.0; }
        jmin(L, (jmax(al + l, dist + al + 10.0 * a.phi / 1000.0) * 20.0).ceil() / 20.0)
    };
    // `so`: com degrau no apoio, o vão a que as barras servem. Do lado mais alto elas dobram no apoio; do mais baixo entram retas no vizinho.
    let mut zn = zona(secs[s.vao].h, secs[s.vao].h - a.cg); let (mut alto, mut ponta) = (false, 0.0);
    if let Some(i) = so {
        let viz = if i == k { k - 1 } else { k }; alto = topo(p, i) > topo(p, viz);
        let dentro = topo(p, i) - topo(p, viz) + secs[viz].h - a.cg;      // altura das barras dentro do vizinho
        zn = if zona(secs[i].h, secs[i].h - a.cg) == "ma" || (!alto && zona(secs[viz].h, dentro) == "ma") { "ma" } else { "boa" };
        ponta = if alto { (p.apoios[k].larg / 2.0 - p.cob) / 100.0 } else { jmin(p.vaos[viz].L, ((p.apoios[k].larg / 200.0 + lb(m, a.phi, zn) / 100.0) * 20.0).ceil() / 20.0) };
    }
    let par = |resta: f64| match so { Some(i) if i == k => (ponta, lado(k as i64, 1, resta)), Some(_) => (lado(k as i64 - 1, -1, resta), ponta), None => (lado(k as i64 - 1, -1, resta), lado(k as i64, 1, resta)) };
    let L1 = par(0.0); let mut L2 = None;
    if curtas > 0.0 {
        let l2 = par(nl0 * a1);
        if L1.0 + L1.1 - l2.0 - l2.1 < 0.3 { longas = a.n; curtas = 0.0; } else { L2 = Some(l2); }
    }
    let lbv = lb(m, a.phi, zn);
    let (mut disp, mut nec, mut gancho) = (None, None, false);
    if k == 0 || k == n || alto {
        disp = Some(p.apoios[k].larg - p.cob);
        nec = Some(jmax(jmax(jmax(0.7 * lbv * jmin(1.0, s.calc / a.As), 0.3 * lbv), a.phi), 10.0));
        gancho = p.apoios[k].tipo != "livre";
    }
    Some(CorteSup { longas, curtas, L1, L2, lb: lbv, zona: zn, disp, nec, gancho, divisa: false, alca: false, degrau: so.map_or(0.0, |_| degrau(p, k)), vao: so.unwrap_or(s.vao) })
}

fn flechas(p: &Projeto, m: &Mat, E: &Esf, secs: &[Sec], peso: &[Sec], inf: &[Escolha], sup: &[Escolha], sup_dir: &[Option<Escolha>], porta: &[Arr], cortes: &[CorteInf], ae: f64, no_do_ponto: &dyn Fn(usize, f64) -> usize) -> Result<Vec<Flecha>, Recusa> {
    let n = p.vaos.len();
    let mut els: Vec<El> = vec![]; let mut nos: Vec<No> = vec![]; let mut dono: Vec<(usize, f64)> = vec![];
    for (i, v) in p.vaos.iter().enumerate() {
        let dx = v.L / NFLECHA as f64; let c = [carga(v, &peso[i], "pp", p.pp), carga(v, &peso[i], "g", p.pp), carga(v, &peso[i], "q", p.pp)]; let f = [1.0, 1.0, p.comb.psi2];
        for k in 0..NFLECHA {
            let a = k as f64 * dx; let ult = k == NFLECHA - 1; let (mut P, mut M) = (vec![], vec![]);
            for (z, q) in c.iter().enumerate() {
                for w in &q.P { if w.x >= a - 1e-9 && (w.x < a + dx - 1e-9 || ult) { P.push(PtP { x: jmin(dx, jmax(0.0, w.x - a)), P: f[z] * w.P }); } }
                for w in &q.M { if w.x >= a - 1e-9 && (w.x < a + dx - 1e-9 || ult) { M.push(PtM { x: jmin(dx, jmax(0.0, w.x - a)), M: f[z] * w.M }); } }
            }
            els.push(El { L: dx, w: c[0].w + c[1].w + f[2] * c[2].w, P, M, EI: E.EI[i] });
            dono.push((i, a + dx / 2.0));
            nos.push(if k == 0 { vinculo(&p.apoios[i].tipo, p.kr) } else { No { v: false, t: false, kr: 0.0 } });
        }
    }
    nos.push(vinculo(&p.apoios[n].tipo, p.kr));
    struct ArmI { pos: f64, neg: Vec<(usize, f64)> }
    let arm: Vec<ArmI> = (0..n).map(|i| {
        let sec = &secs[i]; let ia = inf[i].arr.as_ref().unwrap();
        let pos = estadio2(sec, 1, ia.As, sec.h - ia.cg, ae).1;
        let neg = [i, i + 1].iter().map(|&k| { let a = sup_em(sup, sup_dir, k, i).arr.as_ref().unwrap_or(&porta[i]); (k, estadio2(sec, -1, a.As, sec.h - a.cg, ae).1) }).collect();
        ArmI { pos, neg }
    }).collect();
    let neg_de = |i: usize, k: usize| -> f64 { arm[i].neg.iter().find(|z| z.0 == k).unwrap().1 };
    let mut s = None; let mut Mm: Vec<f64> = vec![0.0; els.len()]; let mut ok = false;
    for it in 0..40 {
        let so = resolver_portico(&els, &nos).ok_or_else(|| Recusa("A viga está solta: faltam apoios para equilibrar as cargas.".into()))?;
        let mut dif: f64 = 0.0;
        for z in 0..els.len() {
            let i = dono[z].0; let Mo = no_ponto(&els[z], &so.pontas[z], els[z].L / 2.0, 1).0;
            let I = if Mo >= 0.0 { inercia_ef(m, &secs[i], 1, Mo, arm[i].pos) } else { inercia_ef(m, &secs[i], -1, Mo, neg_de(i, no_do_ponto(i, dono[z].1))) };
            let EI = m.Ecs * I / 1e4;
            dif = jmax(dif, (EI - els[z].EI).abs() / els[z].EI); Mm[z] = Mo;
            els[z].EI = if it > 12 { (EI + els[z].EI) / 2.0 } else { EI };
        }
        s = Some(so);
        if dif < 1e-4 { ok = true; break; }
    }
    let s = s.unwrap();
    Ok(p.vaos.iter().enumerate().map(|(i, v)| {
        let b = i * NFLECHA; let mut l = vec![]; let mut imed = 0.0; let mut xg = None; let mut crit = b;
        for k in 0..=NFLECHA {
            let y = -s.u[2 * (b + k)] * 100.0;
            l.push((v.L * k as f64 / NFLECHA as f64, y));
            if y.abs() > f64::abs(imed) { imed = y; xg = Some(v.L * k as f64 / NFLECHA as f64); }
            if k < NFLECHA && Mm[b + k].abs() > Mm[crit].abs() { crit = b + k; }
        }
        let pos = Mm[crit] >= 0.0; let no = no_do_ponto(i, dono[crit].1); let sec = &secs[i]; let ia = inf[i].arr.as_ref().unwrap();
        let comp = if pos { porta[i].As } else { cortes[i].corridas * area(ia.phi) };
        let d = if pos { sec.h - ia.cg } else { sec.h - sup_em(sup, sup_dir, no, i).arr.as_ref().unwrap_or(&porta[i]).cg };
        let Ma = Mm[crit]; let Mr = momento_fissuracao(m, sec, if pos { 1 } else { -1 });
        let Ief = els[crit].EI * 1e4 / m.Ecs; let I2 = if pos { arm[i].pos } else { neg_de(i, no) };
        let rhol = comp / (sec.bw * d);
        let (xi0, alfaf) = fluencia(p.t0, rhol);
        let total = imed * (1.0 + alfaf);
        let fb = if em_balanco(p, i) { 2.0 } else { 1.0 };
        Flecha { imed, x: xg, total, lim: fb * v.L * 100.0 / 250.0, contraMax: fb * v.L * 100.0 / 350.0, alfaf, xi0, rhol, Ma, Mr, Ief, I2, converge: ok,
            curva: l.iter().map(|q| (q.0, q.1 * (1.0 + alfaf))).collect() }
    }).collect())
}

fn por(l: &mut Vec<Verif>, id: &'static str, nome: &'static str, uso: f64, sol: f64, res: f64, un: &'static str) -> usize {
    l.push(Verif { id, nome, uso, sol, res, un, estado: if uso > 1.0005 { "falha" } else { "ok" }, nota: None, no: None, contra: None }); l.len() - 1
}
