//! Blocos rígidos sobre estacas: modelo de bielas e tirantes tridimensional (22.3 e 22.7.3), para 1 a 8 estacas
//! (disposições prontas) ou coordenadas livres, com força normal e momentos nas duas direções.
//! Ações permanentes e variáveis separadas, força horizontal, excentricidade de execução em todos os sentidos, armaduras
//! construtivas, suspensão e quantitativo. ABNT NBR 6118:2026.
//!
//! Unidades de entrada: cm (geometria), kN, kN·m (momentos), MPa. Internamente: kN e cm.
//! Eixos em planta: x horizontal, y vertical, origem no centro do pilar. N > 0 é compressão. Mx > 0 carrega as
//! estacas de y > 0 e My > 0 as de x > 0.

use crate::flexao;
use crate::js::{de_num, de_texto, de_valor, jmax, jmin, nan, ou, truthy};
use crate::nucleo as N;
use crate::Recusa;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

fn isnum(v: f64) -> bool { v.is_finite() }
fn isnum_o(v: Option<f64>) -> bool { v.is_some_and(|x| x.is_finite()) }
fn pos(v: f64) -> bool { isnum(v) && v > 0.0 }

pub const BITOLAS: [f64; 6] = [10.0, 12.5, 16.0, 20.0, 25.0, 32.0]; // mm, tirantes
pub const BITOLAS_MALHA: [f64; 4] = [8.0, 10.0, 12.5, 16.0]; // mm, malha de distribuição
pub const GAMA_CONC: f64 = 25.0; // kN/m³, peso próprio do concreto armado
const DMAX_AGR: f64 = 1.9; // cm, brita 1
pub const TAN_MIN: f64 = 0.57;
pub const TAN_MAX: f64 = 2.0; // 22.3.1
pub const ANG_BLEVOT: [f64; 2] = [45.0, 55.0]; // graus, faixa de validade do método de Blévot
pub const EV_PADRAO: f64 = 15.0; // cm, da face da estaca à face do bloco (prática; a confirmar)
fn area1(phi: f64) -> f64 { std::f64::consts::PI * phi * phi / 400.0 } // cm², phi em mm

// ---------- entrada ----------
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Pt {
    #[serde(deserialize_with = "de_num")] pub x: f64,
    #[serde(deserialize_with = "de_num")] pub y: f64,
}

/// `None` se a chave falta ou é nula; `Some(NaN)` se não é número.
fn de_opc<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    let v: Value = Deserialize::deserialize(d)?;
    Ok(if v.is_null() { None } else { Some(v.as_f64().unwrap_or(f64::NAN)) })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Entrada {
    #[serde(deserialize_with = "de_num")] pub fck: f64,
    #[serde(deserialize_with = "de_num")] pub fyk: f64,
    #[serde(deserialize_with = "de_num")] pub gc: f64,
    #[serde(deserialize_with = "de_num")] pub gs: f64,
    #[serde(deserialize_with = "de_num")] pub gg: f64,
    #[serde(deserialize_with = "de_num")] pub gq: f64,
    #[serde(deserialize_with = "de_num")] pub ggfav: f64,
    #[serde(deserialize_with = "de_num")] pub ap: f64,
    #[serde(deserialize_with = "de_num")] pub bp: f64,
    #[serde(deserialize_with = "de_num")] pub phi: f64,
    #[serde(deserialize_with = "de_num")] pub h: f64,
    #[serde(deserialize_with = "de_num")] pub dl: f64,
    #[serde(deserialize_with = "de_num")] pub c: f64,
    #[serde(deserialize_with = "de_num")] pub Ng: f64,
    #[serde(deserialize_with = "de_num")] pub Nq: f64,
    #[serde(deserialize_with = "de_num")] pub Mxg: f64,
    #[serde(deserialize_with = "de_num")] pub Mxq: f64,
    #[serde(deserialize_with = "de_num")] pub Myg: f64,
    #[serde(deserialize_with = "de_num")] pub Myq: f64,
    #[serde(deserialize_with = "de_num")] pub Hx: f64,
    #[serde(deserialize_with = "de_num")] pub Hy: f64,
    #[serde(deserialize_with = "de_num")] pub eexec: f64,
    #[serde(deserialize_with = "de_num")] pub maj: f64,
    #[serde(deserialize_with = "de_num")] pub n: f64,
    #[serde(deserialize_with = "de_num")] pub caa: f64,
    #[serde(deserialize_with = "de_opc")] pub e: Option<f64>,
    #[serde(deserialize_with = "de_opc")] pub giro: Option<f64>,
    #[serde(deserialize_with = "de_opc")] pub ev: Option<f64>,
    #[serde(deserialize_with = "de_opc")] pub Lx: Option<f64>,
    #[serde(deserialize_with = "de_opc")] pub Ly: Option<f64>,
    #[serde(deserialize_with = "de_opc")] pub Padm: Option<f64>,
    #[serde(deserialize_with = "de_opc")] pub phiTir: Option<f64>,
    #[serde(deserialize_with = "de_texto")] pub forma: Option<String>,
    #[serde(deserialize_with = "de_valor")] pub pp: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub travado: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub legado: Option<Value>,
    pub estacas: Option<Vec<Pt>>,
}
impl Default for Entrada {
    fn default() -> Self {
        Entrada { fck: nan(), fyk: nan(), gc: nan(), gs: nan(), gg: nan(), gq: nan(), ggfav: nan(), ap: nan(), bp: nan(), phi: nan(), h: nan(), dl: nan(), c: nan(), Ng: nan(), Nq: nan(), Mxg: nan(), Mxq: nan(), Myg: nan(), Myq: nan(), Hx: nan(), Hy: nan(), eexec: nan(), maj: nan(), n: nan(), caa: nan(),
                  e: None, giro: None, ev: None, Lx: None, Ly: None, Padm: None, phiTir: None, forma: None, pp: None, travado: None, legado: None, estacas: None }
    }
}

// ---------- disposição das estacas ----------
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Estaca { pub x: f64, pub y: f64 }

pub fn gerarEstacas(n: f64, e: f64, giro: f64, forma: Option<&str>) -> Vec<Estaca> {
    let s3 = 3f64.sqrt();
    let mut p: Vec<[f64; 2]> = Vec::new();
    let pi = std::f64::consts::PI;
    if n == 1.0 { p = vec![[0.0, 0.0]]; }
    else if n == 2.0 { p = vec![[-e / 2.0, 0.0], [e / 2.0, 0.0]]; }
    else if n == 3.0 {
        p = if forma == Some("linha") { vec![[-e, 0.0], [0.0, 0.0], [e, 0.0]] } else { vec![[-e / 2.0, -e * s3 / 6.0], [e / 2.0, -e * s3 / 6.0], [0.0, e * s3 / 3.0]] };
    }
    else if n == 4.0 { p = vec![[-e / 2.0, -e / 2.0], [e / 2.0, -e / 2.0], [e / 2.0, e / 2.0], [-e / 2.0, e / 2.0]]; }
    else if n == 5.0 { let q = e / std::f64::consts::SQRT_2; p = vec![[0.0, 0.0], [-q, -q], [q, -q], [q, q], [-q, q]]; }
    else if n == 6.0 {
        if forma == Some("hex") { for k in 0..6 { p.push([e * (k as f64 * pi / 3.0).cos(), e * (k as f64 * pi / 3.0).sin()]); } }
        else { p = vec![[-e, -e / 2.0], [0.0, -e / 2.0], [e, -e / 2.0], [e, e / 2.0], [0.0, e / 2.0], [-e, e / 2.0]]; }
    }
    else if n == 7.0 { p = vec![[0.0, 0.0]]; for k in 0..6 { p.push([e * (k as f64 * pi / 3.0).cos(), e * (k as f64 * pi / 3.0).sin()]); } }
    else if n == 8.0 {
        p = vec![[-1.5 * e, -e / 2.0], [-0.5 * e, -e / 2.0], [0.5 * e, -e / 2.0], [1.5 * e, -e / 2.0], [1.5 * e, e / 2.0], [0.5 * e, e / 2.0], [-0.5 * e, e / 2.0], [-1.5 * e, e / 2.0]];
    }
    let g = giro * pi / 180.0;
    let (cg, sg) = (g.cos(), g.sin());
    p.iter().map(|a| {
        let x = a[0] * cg - a[1] * sg;
        let y = a[0] * sg + a[1] * cg;
        Estaca { x: if x.abs() < 1e-9 { 0.0 } else { x }, y: if y.abs() < 1e-9 { 0.0 } else { y } }
    }).collect()
}

// ---------- reações nas estacas (bloco rígido, estacas com a mesma rigidez) ----------
#[derive(Debug, Clone)]
pub struct ReacoesEst { pub R: Vec<f64>, pub xg: f64, pub yg: f64, pub Ix: f64, pub Iy: f64, pub Ixy: f64, pub foraDoEixo: bool }

/// N em kN (compressão +); Mx, My em kN·m. Devolve as reações em kN, na ordem das estacas.
pub fn reacoes(est: &[Estaca], N: f64, Mx: f64, My: f64) -> ReacoesEst {
    let n = est.len();
    let nf = n as f64;
    let (mut xg, mut yg, mut Ix, mut Iy, mut Ixy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for e in est { xg += e.x / nf; yg += e.y / nf; }
    for e in est { let (dx, dy) = (e.x - xg, e.y - yg); Iy += dx * dx; Ix += dy * dy; Ixy += dx * dy; }
    let Mgx = My * 100.0 + N * (0.0 - xg);
    let Mgy = Mx * 100.0 + N * (0.0 - yg); // kN·cm em torno do centro das estacas
    // [Iy Ixy; Ixy Ix]·[a; b] = [Mgx; Mgy], com pseudo-inversa quando as estacas estão alinhadas
    let tr = Iy + Ix;
    let df = (Iy - Ix) / 2.0;
    let rr = (df * df + Ixy * Ixy).sqrt();
    let (l1, l2) = (tr / 2.0 + rr, tr / 2.0 - rr);
    let (mut a, mut b) = (0.0, 0.0);
    let vecs: Vec<(f64, f64, f64)> = if rr > 1e-12 * jmax(1.0, tr) {
        let th = 0.5 * (2.0 * Ixy).atan2(Iy - Ix); // direção do autovetor de l1
        vec![(l1, th.cos(), th.sin()), (l2, -th.sin(), th.cos())]
    } else { vec![(Iy, 1.0, 0.0), (Ix, 0.0, 1.0)] };
    let mut res = [Mgx, Mgy];
    let tol = 1e-6 * jmax(1.0, l1);
    for &(l, vx, vy) in &vecs {
        let proj = vx * Mgx + vy * Mgy;
        if l > tol { a += vx * proj / l; b += vy * proj / l; res[0] -= vx * proj; res[1] -= vy * proj; }
    }
    let fora = res[0].hypot(res[1]) > 1e-6 * jmax(jmax(1.0, Mgx.abs()), Mgy.abs()); // momento sem braço de alavanca
    let R: Vec<f64> = est.iter().map(|e| N / nf + a * (e.x - xg) + b * (e.y - yg)).collect();
    ReacoesEst { R, xg, yg, Ix, Iy, Ixy, foraDoEixo: fora }
}

// ---------- geometria de polígonos (recorte por semiplanos e momentos de área) ----------
pub type Poly = Vec<[f64; 2]>;

pub fn clip(poly: &[[f64; 2]], f: &dyn Fn([f64; 2]) -> f64) -> Poly {
    let n = poly.len();
    let mut out: Poly = Vec::new();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (fa, fb) = (f(a), f(b));
        if fa >= 0.0 { out.push(a); }
        if (fa >= 0.0) != (fb >= 0.0) { let t = fa / (fa - fb); out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]); }
    }
    out
}

/// Momentos de área até a 2ª ordem em relação à origem: A, Sx = ∫x, Sy = ∫y, Ixx = ∫x², Iyy = ∫y², Ixy = ∫xy.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct MomArea { pub A: f64, pub Sx: f64, pub Sy: f64, pub Ixx: f64, pub Iyy: f64, pub Ixy: f64 }

pub fn momentos(poly: &[[f64; 2]]) -> MomArea {
    let mut m = MomArea::default();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let c = a[0] * b[1] - b[0] * a[1];
        m.A += c / 2.0; m.Sx += (a[0] + b[0]) * c / 6.0; m.Sy += (a[1] + b[1]) * c / 6.0;
        m.Ixx += (a[0] * a[0] + a[0] * b[0] + b[0] * b[0]) * c / 12.0;
        m.Iyy += (a[1] * a[1] + a[1] * b[1] + b[1] * b[1]) * c / 12.0;
        m.Ixy += (a[0] * b[1] + 2.0 * a[0] * a[1] + 2.0 * b[0] * b[1] + b[0] * a[1]) * c / 24.0;
    }
    m
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Pesado { pub W: f64, pub Wx: f64, pub Wy: f64 }

/// Integral da tensão linear w = 1 + kx·x + ky·y na região: resultante W e momentos de primeira ordem Wx = ∫x·w, Wy = ∫y·w.
pub fn pesado(m: &MomArea, kx: f64, ky: f64) -> Pesado {
    Pesado { W: m.A + kx * m.Sx + ky * m.Sy, Wx: m.Sx + kx * m.Ixx + ky * m.Ixy, Wy: m.Sy + kx * m.Ixy + ky * m.Iyy }
}

/// Resolve A·x = b (eliminação de Gauss com pivotamento parcial); `None` se singular.
pub fn resolver(A: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = b.len();
    let mut M: Vec<Vec<f64>> = A.iter().enumerate().map(|(i, l)| { let mut r = l.clone(); r.push(b[i]); r }).collect();
    for i in 0..n {
        let mut p = i;
        for j in i + 1..n { if M[j][i].abs() > M[p][i].abs() { p = j; } }
        if M[p][i].abs() < 1e-300 { return None; }
        M.swap(i, p);
        for j in i + 1..n {
            let f = M[j][i] / M[i][i];
            for k in i..=n { let v = M[i][k]; M[j][k] -= f * v; }
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut t = M[i][n];
        for j in i + 1..n { t -= M[i][j] * x[j]; }
        x[i] = t / M[i][i];
    }
    Some(x)
}

// ---------- pontos de cada biela no pilar ----------
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct No { pub qx: f64, pub qy: f64, pub Ai: f64 }

#[derive(Debug, Clone)]
pub struct SaidaPilar {
    pub nos: Vec<No>, pub foraNucleo: bool, pub foraPilar: bool, pub kx: f64, pub ky: f64, pub iter: usize, pub resto: f64, pub convergiu: bool,
    pub dx: Option<f64>, pub dy: Option<f64>, pub act: Option<Vec<usize>>, pub w: Option<Vec<f64>>,
}

/// O pilar ap × bp (centrado na origem) é repartido entre as estacas em células de potência (Voronoi com pesos) cuja resultante de tensões é a reação
/// da estaca; a tensão no pilar é linear e equivale a N e aos momentos (ex = 100·My/N, ey = 100·Mx/N, em cm).
pub fn pontosPilar(ap: f64, bp: f64, est: &[Estaca], R: &[f64], ex: f64, ey: f64) -> SaidaPilar {
    let n = est.len();
    let Ap = ap * bp;
    let rect: Poly = vec![[-ap / 2.0, -bp / 2.0], [ap / 2.0, -bp / 2.0], [ap / 2.0, bp / 2.0], [-ap / 2.0, bp / 2.0]];
    let mut nos = vec![No::default(); n];
    let ex = ou(Some(ex), 0.0);
    let ey = ou(Some(ey), 0.0);
    let mut kx = 12.0 * ex / (ap * ap);
    let mut ky = 12.0 * ey / (bp * bp);
    let nucleo = 6.0 * ex.abs() / ap + 6.0 * ey.abs() / bp;
    let fora = nucleo > 1.0;
    if fora { kx /= nucleo; ky /= nucleo; }
    let mut act: Vec<usize> = Vec::new();
    let mut Rt = 0.0;
    for i in 0..n { if R[i] > 1e-9 { act.push(i); Rt += R[i]; } }
    let mut saida = SaidaPilar { nos: vec![], foraNucleo: fora, foraPilar: false, kx, ky, iter: 0, resto: 0.0, convergiu: true, dx: None, dy: None, act: None, w: None };
    if act.is_empty() { saida.nos = nos; return saida; }
    let m = act.len();
    let T: Vec<f64> = act.iter().map(|&a| Ap * R[a] / Rt).collect();
    let mut w = vec![0.0; m];
    let mut S = 0.0;
    for i in 0..m { S = jmax(S, est[act[i]].x * est[act[i]].x + est[act[i]].y * est[act[i]].y); }
    S += ap * ap + bp * bp;
    let cel = |kk: usize, ww: &[f64]| -> Poly {
        let P = est[act[kk]];
        let mut poly = rect.clone();
        let mut jj = 0;
        while jj < m && poly.len() >= 3 {
            if jj != kk {
                let Q = est[act[jj]];
                let f0 = Q.x * Q.x + Q.y * Q.y - P.x * P.x - P.y * P.y + ww[kk] - ww[jj];
                let (qx, qy) = (Q.x - P.x, Q.y - P.y);
                poly = clip(&poly, &|z| f0 - 2.0 * (z[0] * qx + z[1] * qy));
            }
            jj += 1;
        }
        poly
    };
    // pesos iniciais: cada estaca começa com uma célula não vazia, que contém um ponto do pilar na direção da estaca (a partir do centro)
    let rho0 = 0.1 * jmin(ap, bp);
    let mut w0: Vec<f64> = act.iter().map(|&a| { let L = est[a].x.hypot(est[a].y); L * L - 2.0 * rho0 * L }).collect();
    let base0 = w0[0];
    w0 = w0.iter().map(|v| v - base0).collect();
    let Fval = |ww: &[f64]| -> Vec<f64> {
        (0..m).map(|kk| { let p = cel(kk, ww); if p.len() < 3 { 0.0 } else { pesado(&momentos(&p), kx, ky).W } }).collect()
    };
    let res = |F: &[f64]| -> f64 { let mut r = 0.0; for kk in 0..m { r = jmax(r, (F[kk] - T[kk]).abs()); } r };
    if m > 1 {
        w = w0;
        let mut F = Fval(&w);
        let mut r0 = res(&F);
        let h = 1e-6 * S;
        let mut it = 0usize;
        while it < 200 && r0 > 1e-10 * Ap {
            let mut J: Vec<Vec<f64>> = (1..m).map(|_| vec![0.0; m - 1]).collect();
            for c in 1..m { // coluna c: derivada em relação a w[c]
                let mut w2 = w.clone();
                w2[c] += h;
                let F2 = Fval(&w2);
                for rr in 1..m { J[rr - 1][c - 1] = (F2[rr] - F[rr]) / h; }
            }
            let mut tr = 0.0;
            for rr in 0..m - 1 { tr += J[rr][rr]; }
            let lam = 1e-9 + 1e-6 * tr / (m - 1) as f64;
            for rr in 0..m - 1 { J[rr][rr] += lam; }
            let rhs: Vec<f64> = (1..m).map(|q| T[q] - F[q]).collect();
            let d = match resolver(&J, &rhs) { Some(d) => d, None => break };
            let mut mx = 0.0;
            for v in &d { mx = jmax(mx, v.abs()); }
            let mut passo = if mx > S { S / mx } else { 1.0 };
            let mut ok = false;
            for _ in 0..40 {
                let mut wn = w.clone();
                for rr in 1..m { wn[rr] += passo * d[rr - 1]; }
                let Fn = Fval(&wn);
                let rn = res(&Fn);
                if rn < r0 { w = wn; F = Fn; r0 = rn; ok = true; break; }
                passo /= 2.0;
            }
            if !ok { break; }
            it += 1;
        }
        saida.iter = it; saida.resto = r0 / Ap; saida.convergiu = r0 <= 1e-6 * Ap;
    }
    let (mut sx, mut sy) = (0.0, 0.0);
    for k in 0..m {
        let poly = if m == 1 { rect.clone() } else { cel(k, &w) };
        if poly.len() < 3 { continue; }
        let mo = momentos(&poly);
        let pw = pesado(&mo, kx, ky);
        let no = &mut nos[act[k]];
        no.Ai = mo.A;
        if pw.W > 1e-12 { no.qx = pw.Wx / pw.W; no.qy = pw.Wy / pw.W; }
        sx += R[act[k]] * no.qx; sy += R[act[k]] * no.qy;
    }
    let dx = ex - sx / Rt;
    let dy = ey - sy / Rt; // nulo dentro do núcleo central
    for k in 0..m { nos[act[k]].qx += dx; nos[act[k]].qy += dy; }
    saida.dx = Some(dx); saida.dy = Some(dy);
    saida.foraPilar = act.iter().any(|&a| nos[a].qx.abs() > ap / 2.0 + 1e-6 || nos[a].qy.abs() > bp / 2.0 + 1e-6);
    saida.act = Some(act); saida.w = Some(w); saida.nos = nos;
    saida
}

// ---------- tirantes: decomposição do empuxo de cada estaca nas linhas que a ligam às estacas vizinhas ----------
pub const NIVEIS_VIZ: [f64; 4] = [1.4, 1.7, 2.3, 1e9];

#[derive(Debug, Clone, Copy)]
pub struct Viz { pub j: usize, pub ux: f64, pub uy: f64, pub L: f64 }

/// Vizinhas da estaca i: até fac × (menor distância), sem outra estaca no meio do segmento.
pub fn vizinhas(est: &[Estaca], i: usize, fac: Option<f64>) -> Vec<Viz> {
    let n = est.len();
    let mut dmin = f64::INFINITY;
    for j in 0..n { if j != i { dmin = jmin(dmin, (est[j].x - est[i].x).hypot(est[j].y - est[i].y)); } }
    let mut out = Vec::new();
    for j in 0..n {
        if j == i { continue; }
        let (dx, dy) = (est[j].x - est[i].x, est[j].y - est[i].y);
        let L = dx.hypot(dy);
        let mut bloq = false;
        if L > ou(fac, 1.4) * dmin * (1.0 + 1e-9) { continue; }
        for k in 0..n { // há outra estaca no meio do segmento?
            if k == i || k == j { continue; }
            let t = ((est[k].x - est[i].x) * dx + (est[k].y - est[i].y) * dy) / (L * L);
            let dist = ((est[k].x - est[i].x) * dy - (est[k].y - est[i].y) * dx).abs() / L;
            if t > 0.0 && t < 1.0 && dist < 0.05 * L { bloq = true; }
        }
        if !bloq { out.push(Viz { j, ux: dx / L, uy: dy / L, L }); }
    }
    out
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Empuxo { pub Hx: f64, pub Hy: f64, pub H: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Anc { pub phi: f64, pub fbd: f64, pub lb: f64, pub alfa: f64, pub lbnec: f64, pub disp: f64, pub gancho: f64, pub ok: bool }

#[derive(Debug, Clone, Serialize)]
pub struct OpTirante { pub phi: f64, pub A1: f64, pub n: f64, pub Asef: f64, pub camadas: f64, pub nCamada: f64, pub cabe: bool }

#[derive(Debug, Clone, Serialize)]
pub struct Tirante {
    pub i: usize, pub j: usize, pub T: f64, pub L: f64, pub ux: f64, pub uy: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub id: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Fd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub As: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub opcoes: Option<Vec<OpTirante>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub sug: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")] pub anc: Option<Anc>,
    #[serde(skip_serializing_if = "Option::is_none")] pub comp: Option<f64>,
}

pub struct ResTirantes { pub lista: Vec<Tirante>, pub semTirante: Vec<usize> }

/// `emp[i]` = empuxo da estaca i para o nó do pilar (kN).
pub fn tirantes(est: &[Estaca], emp: &[Empuxo]) -> ResTirantes {
    let n = est.len();
    // contribuições por par (i < j): maior força vinda de cada ponta
    let mut contrib: BTreeMap<(usize, usize), [Option<f64>; 2]> = BTreeMap::new();
    let mut add = |i: usize, j: usize, f: f64| {
        let (lo, hi) = (i.min(j), i.max(j));
        let e = contrib.entry((lo, hi)).or_insert([None, None]);
        let k = if i == lo { 0 } else { 1 };
        e[k] = Some(jmax(ou(e[k], 0.0), f));
    };
    let mut semTirante: Vec<usize> = Vec::new();
    for i in 0..n {
        let H = emp[i].H;
        if !(H > 1e-9) { continue; }
        let (psx, psy) = (emp[i].Hx, emp[i].Hy);
        struct Melhor { a: Viz, b: Viz, la: f64, lb: f64, cone: f64 }
        let mut melhor: Option<Melhor> = None;
        let mut achou = false;
        // o empuxo é decomposto nas duas linhas vizinhas que o enquadram (ou numa só, se estiver alinhado); se as vizinhas próximas não o enquadram, alarga-se a busca
        let mut nv = 0;
        while nv < NIVEIS_VIZ.len() && !achou && melhor.is_none() {
            let cand = vizinhas(est, i, Some(NIVEIS_VIZ[nv]));
            let mut a = 0;
            while a < cand.len() && !achou {
                if (psx * cand[a].uy - psy * cand[a].ux).abs() < 1e-6 * H && psx * cand[a].ux + psy * cand[a].uy > 0.0 { add(i, cand[a].j, H); achou = true; }
                a += 1;
            }
            if achou { break; }
            for a in 0..cand.len() {
                for b in a + 1..cand.len() {
                    let det = cand[a].ux * cand[b].uy - cand[a].uy * cand[b].ux;
                    if det.abs() < 1e-9 { continue; }
                    let la = (psx * cand[b].uy - psy * cand[b].ux) / det;
                    let lb = (cand[a].ux * psy - cand[a].uy * psx) / det;
                    if la < -1e-9 || lb < -1e-9 { continue; }
                    let cone = jmax(-1.0, jmin(1.0, cand[a].ux * cand[b].ux + cand[a].uy * cand[b].uy)).acos();
                    let melhor_q = match &melhor { None => true, Some(m) => cone < m.cone - 1e-12 || ((cone - m.cone).abs() <= 1e-12 && la + lb < m.la + m.lb) };
                    if melhor_q { melhor = Some(Melhor { a: cand[a], b: cand[b], la, lb, cone }); }
                }
            }
            nv += 1;
        }
        if achou { continue; }
        match melhor {
            Some(m) => { add(i, m.a.j, jmax(0.0, m.la)); add(i, m.b.j, jmax(0.0, m.lb)); }
            None => semTirante.push(i),
        }
    }
    let mut lista: Vec<Tirante> = Vec::new();
    for (&(ci, cj), de) in contrib.iter() {
        let f = jmax(ou(de[0], 0.0), ou(de[1], 0.0));
        let (dx, dy) = (est[cj].x - est[ci].x, est[cj].y - est[ci].y);
        let L = dx.hypot(dy);
        if f > 1e-9 { lista.push(Tirante { i: ci, j: cj, T: f, L, ux: dx / L, uy: dy / L, id: None, Fd: None, As: None, opcoes: None, sug: None, anc: None, comp: None }); }
    }
    lista.sort_by(|u, v| u.i.cmp(&v.i).then(u.j.cmp(&v.j)));
    ResTirantes { lista, semTirante }
}

// ---------- ancoragem (9.3.2.1, 9.4.2.4 e 9.4.2.5) ----------
/// Tabela 8.2: CA-50 2,25; CA-25 e CA-60 1,00.
pub fn eta1(fyk: f64) -> f64 { N::eta1(fyk) }

#[derive(Debug, Clone, Copy)]
pub struct Ancor { pub fbd: f64, pub lb: f64, pub alfa: f64, pub lbmin: f64, pub lbnec: f64 }

/// phi em mm; razaoAs = As,calc/As,ef.
pub fn ancoragem(phi: f64, razaoAs: f64, fck: f64, fyk: f64, gc: f64, gs: f64, c: f64) -> Ancor {
    // boa aderência (armadura inferior); α = 0,7 com gancho e cobrimento ≥ 3φ (núcleo comum)
    let alfa = if c >= 3.0 * phi / 10.0 { 0.7 } else { 1.0 };
    let a = N::ancoragem(phi, fck, fyk, gc, gs, "boa", Some(alfa), Some(razaoAs));
    Ancor { fbd: a.fbd, lb: a.lb, alfa: a.alfa, lbmin: a.lbmin, lbnec: a.lbnec }
}

// ---------- escolha de bitolas ----------
/// As em cm²; W = largura da faixa (1,2·φ da estaca), cm.
pub fn opcoesTirante(As: f64, W: f64) -> Vec<OpTirante> {
    BITOLAS.iter().map(|&phi| {
        let A1 = area1(phi);
        let db = phi / 10.0;
        let sl = jmax(jmax(2.0, db), 1.2 * DMAX_AGR);
        let n = if As > 0.0 { jmax(2.0, (As / A1 - 1e-9).ceil()) } else { 0.0 };
        let nmax = jmax(1.0, ((W - db) / (db + sl)).floor() + 1.0);
        OpTirante { phi, A1, n, Asef: n * A1, camadas: if n > 0.0 { (n / nmax).ceil() } else { 0.0 }, nCamada: nmax, cabe: n <= nmax }
    }).collect()
}

/// Bitola pedida ou, na falta, menos camadas, bitola a partir de 12,5 mm com até 10 barras e a menor área.
pub fn sugerida(ops: &[OpTirante], phiForcado: Option<f64>) -> usize {
    if let Some(p) = phiForcado.filter(|p| p.is_finite()) { if let Some(k) = ops.iter().position(|o| o.phi == p) { return k; } }
    let mut cand: Vec<usize> = (0..ops.len()).filter(|&i| ops[i].n > 0.0).collect();
    let pen = |o: &OpTirante| (o.phi < 12.5) as u8 + (o.n > 10.0) as u8;
    cand.sort_by(|&a, &b| {
        let (a, b) = (&ops[a], &ops[b]);
        a.camadas.total_cmp(&b.camadas).then(pen(a).cmp(&pen(b))).then(a.Asef.total_cmp(&b.Asef))
    });
    cand.first().copied().unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct OpMalha { pub phi: f64, pub s: f64, pub Asef: f64, pub ok: bool }

/// Asm em cm²/m.
/// Com a área total As (cm²) e a largura útil (cm), o espaçamento diminui até as barras que cabem cobrirem a área.
pub fn opcoesMalha(Asm: f64, As: f64, util: f64) -> Vec<OpMalha> {
    BITOLAS_MALHA.iter().map(|&phi| {
        let A1 = area1(phi);
        let mut s = if Asm > 0.0 { jmax(1.0, jmin(20.0, (100.0 * A1 / Asm + 1e-9).floor())) } else { 20.0 };
        let falta = |s: f64| util > 0.0 && ((util / s).floor() + 1.0) * A1 < As - 1e-9;
        while s > 7.0 && falta(s) { s -= 1.0; }
        OpMalha { phi, s, Asef: 100.0 * A1 / s, ok: s >= 7.0 && !falta(s) }
    }).collect()
}


// ---------- polígono do bloco em planta (o mesmo no cálculo e no desenho) ----------
fn retangulo(Lx: f64, Ly: f64) -> Poly { vec![[-Lx / 2.0, -Ly / 2.0], [Lx / 2.0, -Ly / 2.0], [Lx / 2.0, Ly / 2.0], [-Lx / 2.0, Ly / 2.0]] }
fn poligonoBloco(i: &Entrada, est: &[Estaca], Lx: f64, Ly: f64) -> Poly {
    if isnum_o(i.Lx) || isnum_o(i.Ly) { return retangulo(Lx, Ly); } // lado imposto: retângulo
    let pi = std::f64::consts::PI;
    let off = i.phi / 2.0 + i.ev.filter(|v| isnum(*v)).unwrap_or(EV_PADRAO);
    let giro = ou(i.giro, 0.0) * pi / 180.0;
    let raio = est.iter().fold(0.0, |r, e| jmax(r, e.x.hypot(e.y)));
    if (est.len() == 6 && i.forma.as_deref() == Some("hex")) || est.len() == 7 {
        let R = raio + off / (pi / 6.0).cos();
        return (0..6).map(|k| { let a = giro + k as f64 * pi / 3.0; [R * a.cos(), R * a.sin()] }).collect();
    }
    if est.len() == 3 && i.forma.as_deref() != Some("linha") {
        let ang = [pi / 2.0, 7.0 * pi / 6.0, 11.0 * pi / 6.0];
        let cx = 1e4;
        let mut poly: Poly = vec![[-cx, -cx], [cx, -cx], [cx, cx], [-cx, cx]];
        for ba in ang {
            let (nx, ny, dl) = ((ba + pi + giro).cos(), (ba + pi + giro).sin(), raio * 0.5 + off);
            poly = clip(&poly, &|p| dl - (p[0] * nx + p[1] * ny));
        }
        for ba in ang {
            let (nx, ny, dp) = ((ba + giro).cos(), (ba + giro).sin(), raio + off);
            poly = clip(&poly, &|p| dp - (p[0] * nx + p[1] * ny));
        }
        if poly.len() >= 3 { return poly; }
    }
    retangulo(Lx, Ly)
}
/// Distância do centro da estaca até a face do polígono na direção unitária (dx, dy).
fn raioAteFace(p: Estaca, dx: f64, dy: f64, poly: &Poly) -> f64 { raio_ate_face([p.x, p.y], dx, dy, poly) }
pub fn raio_ate_face(p: [f64; 2], dx: f64, dy: f64, poly: &[[f64; 2]]) -> f64 {
    let mut tmax = f64::INFINITY;
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let L = ex.hypot(ey);
        if L < 1e-9 { continue; }
        let (nx, ny) = (-ey / L, ex / L); // normal interna (polígono anti-horário)
        let num = (p[0] - a[0]) * nx + (p[1] - a[1]) * ny;
        let den = -(dx * nx + dy * ny);
        if den.abs() < 1e-12 { continue; }
        let t = num / den;
        if den > 0.0 && t >= 0.0 { tmax = jmin(tmax, t); }
    }
    tmax
}
fn escolherMalha(ops: &[OpMalha]) -> usize { ops.iter().position(|o| o.ok).unwrap_or(ops.len() - 1) }

#[derive(Debug, Clone, Serialize)]
pub struct BarrasFace { pub phi: f64, pub n: f64, pub Asef: f64, pub s: f64, pub ok: bool }
/// Barras paralelas numa face: quantidade por área e por espaçamento (7 a 20 cm).
fn barrasFace(As: f64, altura: f64) -> BarrasFace {
    for phi in [10.0, 12.5, 16.0, 20.0, 25.0] {
        let A1 = area1(phi);
        let n = jmax(jmax(2.0, (As / A1 - 1e-9).ceil()), (altura / 20.0).ceil() - 1.0);
        let s = altura / (n + 1.0);
        if s >= 7.0 { return BarrasFace { phi, n, Asef: n * A1, s, ok: s <= 20.0 + 1e-9 }; }
    }
    let A1 = area1(25.0);
    let n = jmax(2.0, (As / A1 - 1e-9).ceil());
    BarrasFace { phi: 25.0, n, Asef: n * A1, s: altura / (n + 1.0), ok: false }
}

fn vg(v: f64) -> String { format!("{v}").replace('.', ",") }

// ---------- validação ----------
pub fn validar(i: &Entrada) -> Vec<String> {
    let mut er: Vec<String> = Vec::new();
    let fora = |v: f64, a: f64, b: f64| !pos(v) || v < a || v > b;
    if fora(i.fck, 20.0, 90.0) { er.push("fck deve estar entre 20 e 90 MPa.".into()); }
    if ![250.0, 500.0, 600.0].contains(&i.fyk) { er.push("fyk deve ser 250 (CA-25), 500 (CA-50) ou 600 MPa (CA-60).".into()); }
    if fora(i.gc, 1.0, 1.6) { er.push("γc deve estar entre 1,00 e 1,60.".into()); }
    if fora(i.gs, 1.0, 1.3) { er.push("γs deve estar entre 1,00 e 1,30.".into()); }
    if fora(i.gg, 1.0, 1.6) { er.push("γg deve estar entre 1,00 e 1,60.".into()); }
    if fora(i.gq, 1.0, 1.6) { er.push("γq deve estar entre 1,00 e 1,60.".into()); }
    if fora(i.ggfav, 0.8, 1.1) { er.push("γg,fav deve estar entre 0,80 e 1,10.".into()); }
    if !pos(i.ap) || !pos(i.bp) || i.ap < 14.0 || i.bp < 14.0 { er.push("As dimensões do pilar devem ser de pelo menos 14 cm.".into()); }
    if !pos(i.phi) || i.phi < 15.0 { er.push("O diâmetro da estaca deve ser de pelo menos 15 cm.".into()); }
    if !pos(i.h) || i.h < 30.0 { er.push("A altura do bloco deve ser de pelo menos 30 cm.".into()); }
    if !isnum(i.c) || i.c < 0.0 { er.push("O cobrimento deve ser um número não negativo.".into()); }
    else {
        let cob = N::cobrimento("solo", &json!(i.caa), false)["cnom"].as_f64(); // Tabela 7.2
        let cmin = cob.map_or(4.0, |c| c / 10.0);
        if cob.is_none() { er.push("A classe de agressividade deve ser de 1 a 4.".into()); }
        if i.c < cmin - 1e-9 { er.push(format!("Cobrimento de {} cm abaixo do mínimo de {} cm para a CAA informada em contato com o solo (NBR 6118:2026, Tabela 7.2).", vg(i.c), cmin)); }
        if i.c > 10.0 { er.push("Cobrimento acima de 10 cm: revise o valor.".into()); }
    }
    if !(isnum(i.dl) && i.dl >= 0.0) { er.push("d' não pode ser negativo.".into()); }
    else {
        if pos(i.h) && i.dl >= i.h / 2.0 { er.push("d' deve ser menor que h/2.".into()); }
        if isnum(i.c) && i.dl < i.c + 0.5 { er.push("d' deve ser pelo menos o cobrimento mais 0,5 cm (centroide da armadura inferior).".into()); }
    }
    if !(isnum(i.Ng) && i.Ng > 0.0) { er.push("A força normal permanente Ngk deve ser maior que zero.".into()); }
    if !(isnum(i.Nq) && i.Nq >= 0.0) { er.push("A força normal variável Nqk não pode ser negativa.".into()); }
    if ![i.Mxg, i.Mxq, i.Myg, i.Myq].iter().all(|v| isnum(*v)) { er.push("Os momentos devem ser números (zero se não houver).".into()); }
    if !isnum(i.Hx) || !isnum(i.Hy) { er.push("As forças horizontais devem ser números (zero se não houver).".into()); }
    if !(isnum(i.eexec) && i.eexec >= 0.0 && i.eexec <= 20.0) { er.push("A excentricidade executiva deve estar entre 0 e 20 cm.".into()); }
    if !(isnum(i.maj) && i.maj >= 1.0 && i.maj <= 2.0) { er.push("A majoração dos tirantes deve estar entre 1,00 e 2,00.".into()); }
    if i.Padm.is_some_and(|v| !pos(v)) { er.push("A carga admissível da estaca, se informada, deve ser maior que zero.".into()); }
    if i.ev.is_some_and(|v| !(isnum(v) && v >= 0.0)) { er.push("ev, se informado, não pode ser negativo.".into()); }
    if isnum_o(i.ev) && isnum(i.c) && i.ev.unwrap() < i.c { er.push("ev menor que o cobrimento: a face da estaca fica sem cobrimento lateral para a armadura.".into()); }
    if i.Lx.is_some_and(|v| !pos(v)) { er.push("Lx, se informado, deve ser maior que zero (vazio para automático).".into()); }
    if i.Ly.is_some_and(|v| !pos(v)) { er.push("Ly, se informado, deve ser maior que zero (vazio para automático).".into()); }
    if i.giro.is_some_and(|v| !(isnum(v) && v.abs() <= 180.0)) { er.push("O giro deve estar entre -180 e 180 graus.".into()); }
    if i.phiTir.is_some_and(|v| !BITOLAS.contains(&v)) { er.push("Bitola de tirante inválida.".into()); }
    match &i.estacas {
        None => {
            let e = i.e.unwrap_or(f64::NAN);
            if !(isnum(i.n) && i.n >= 1.0 && i.n <= 8.0 && i.n.floor() == i.n) { er.push("O número de estacas deve ser inteiro, de 1 a 8.".into()); }
            else if i.n > 1.0 && !pos(e) { er.push("O espaçamento entre estacas deve ser maior que zero.".into()); }
            else if i.n > 1.0 && pos(i.phi) && e <= i.phi { er.push("Espaçamento e menor ou igual ao diâmetro da estaca: as estacas se sobrepõem.".into()); }
        }
        Some(est) => {
            if !(!est.is_empty() && est.len() <= 16) { er.push("Informe de 1 a 16 estacas.".into()); }
            else {
                'k: for k in 0..est.len() {
                    if !isnum(est[k].x) || !isnum(est[k].y) { er.push("As coordenadas das estacas devem ser números.".into()); break; }
                    for l in k + 1..est.len() {
                        if (est[k].x - est[l].x).hypot(est[k].y - est[l].y) < 1e-6 { er.push("Há duas estacas na mesma posição.".into()); break 'k; }
                    }
                }
            }
        }
    }
    er
}

/// Entrada antiga (Nk, Mxk, Myk, gf): Nk vira permanente e a convenção antiga de momentos (Mx gerando
/// excentricidade em x) passa para a atual. Também preenche os campos que podem faltar.
fn normalizar(inp: &Value) -> Value {
    let mut o: Map<String, Value> = inp.as_object().cloned().unwrap_or_default();
    let num = |o: &Map<String, Value>, k: &str| o.get(k).and_then(|v| v.as_f64());
    if num(&o, "Ng").is_none() {
        if let Some(nk) = num(&o, "Nk") {
            let (mx, my, gf) = (num(&o, "Myk").unwrap_or(0.0), num(&o, "Mxk").unwrap_or(0.0), num(&o, "gf").unwrap_or(1.4));
            for (k, v) in [("Ng", nk), ("Nq", 0.0), ("Mxg", mx), ("Mxq", 0.0), ("Myg", my), ("Myq", 0.0), ("gg", gf), ("gq", gf), ("ggfav", 1.0)] { o.insert(k.into(), json!(v)); }
            o.insert("legado".into(), json!(true));
        }
    }
    for (k, v) in [("Hx", 0.0), ("Hy", 0.0), ("eexec", 0.0), ("caa", 3.0)] { if num(&o, k).is_none() { o.insert(k.into(), json!(v)); } }
    Value::Object(o)
}

#[derive(Debug, Clone, Serialize)]
pub struct Aviso { pub nivel: &'static str, pub texto: String }

#[derive(Debug, Clone, Serialize)]
pub struct Biela {
    pub i: usize, pub ativa: bool, pub Rb: f64, pub qx: f64, pub qy: f64, pub Ai: f64, pub rho: f64, pub tg: f64, pub direta: bool, pub theta: f64, pub Fc: f64, pub H: f64,
    pub sigE: f64, pub sigP: f64, pub okP: bool, pub okAng: bool, pub emBlevot: bool, pub tipoNo: &'static str, pub limE: f64, pub okE: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verificacao {
    pub id: String, pub nome: String, pub valor: f64, pub limite: f64, pub unid: &'static str, pub ok: bool, pub item: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")] pub sentido: Option<&'static str>,
}
fn vf(id: &str, nome: impl Into<String>, valor: f64, limite: f64, unid: &'static str, ok: bool, item: &'static str) -> Verificacao {
    Verificacao { id: id.into(), nome: nome.into(), valor, limite, unid, ok, item, sentido: None }
}

#[derive(Debug, Clone, Serialize)]
pub struct Barra { pub tipo: &'static str, pub descricao: String, pub phi: f64, pub n: f64, pub comp: f64, pub Asef: f64, pub massa: f64 }
#[derive(Default)]
struct Barras(Vec<Barra>);
impl Barras {
    fn add(&mut self, tipo: &'static str, descricao: impl Into<String>, phi: f64, n: f64, comp: f64) {
        if !(n > 0.0) || !(comp > 0.0) { return; }
        let A1 = area1(phi);
        self.0.push(Barra { tipo, descricao: descricao.into(), phi, n, comp, Asef: n * A1, massa: n * A1 * comp * 0.00785 }); // 7850 kg/m³
    }
}

/// Todas as estacas numa linha só (ou uma ou duas estacas)?
fn estaoAlinhadas(est: &[Estaca], Lx: f64, Ly: f64) -> bool {
    let (n, o) = (est.len(), est[0]);
    for q in 1..n { for q2 in q + 1..n {
        if ((est[q].x - o.x) * (est[q2].y - o.y) - (est[q2].x - o.x) * (est[q].y - o.y)).abs() > 1e-6 * jmax(1.0, Lx * Ly) { return false; }
    } }
    true
}
/// Sentidos da excentricidade de execução: os quatro quadrantes, os dois do alinhamento ou nenhum (uma estaca).
fn direcoesExec(est: &[Estaca], alinhadas: bool) -> Vec<(f64, f64)> {
    if est.len() < 2 { return vec![(0.0, 0.0)]; }
    if !alinhadas { return vec![(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]; }
    let (dx, dy) = (est[1].x - est[0].x, est[1].y - est[0].y);
    let L = dx.hypot(dy);
    vec![(dx / L, dy / L), (-dx / L, -dy / L)]
}

struct Caso { Mxd: f64, Myd: f64, R: Vec<f64>, Rtot: Vec<f64> }

// ---------- dimensionamento ----------
pub fn dimensionar(inp: &Value) -> Result<Value, Recusa> {
    let raw = normalizar(inp);
    let i: Entrada = serde_json::from_value(raw.clone()).map_err(|e| Recusa::nova(vec![format!("Entrada inválida: {e}")]))?;
    let erros = validar(&i);
    if !erros.is_empty() { return Err(Recusa::nova(erros)); }
    let mut dlEff = i.dl;
    for iter in 0..4 {
        match iterar(&i, &raw, dlEff, iter)? { Passo::Pronto(r) => return Ok(r), Passo::Refazer(novo) => dlEff = novo }
    }
    unreachable!("a última iteração sempre termina")
}

enum Passo { Pronto(Value), Refazer(f64) }

fn iterar(i: &Entrada, raw: &Value, dlEff: f64, iter: usize) -> Result<Passo, Recusa> {
    let recusa = |m: &str| Err(Recusa::nova(vec![m.to_string()]));
    let mut avisos: Vec<Aviso> = Vec::new();
    macro_rules! av { ($n:expr, $($t:tt)*) => { avisos.push(Aviso { nivel: $n, texto: format!($($t)*) }) }; }
    let est: Vec<Estaca> = match &i.estacas {
        Some(v) => v.iter().map(|p| Estaca { x: p.x, y: p.y }).collect(),
        None => gerarEstacas(i.n, ou(i.e, 0.0), ou(i.giro, 0.0), i.forma.as_deref()),
    };
    let n = est.len();
    let phi = i.phi;
    let ev = i.ev.filter(|v| isnum(*v)).unwrap_or(EV_PADRAO);
    let m = flexao::materiais(&flexao::Entrada { fck: i.fck, fyk: i.fyk, gc: i.gc, gs: i.gs, ..Default::default() });
    let fyd = m.fyd;
    let fcd = m.fcd / 10.0; // kN/cm²
    let av2 = 1.0 - i.fck / 250.0;
    let (fcd1, fcd2, fcd3) = (0.85 * av2 * fcd, 0.60 * av2 * fcd, 0.72 * av2 * fcd);
    let maxi = |v: &mut dyn Iterator<Item = f64>| v.fold(f64::NEG_INFINITY, jmax);
    let mini = |v: &mut dyn Iterator<Item = f64>| v.fold(f64::INFINITY, jmin);
    let (minx, maxx) = (mini(&mut est.iter().map(|p| p.x)), maxi(&mut est.iter().map(|p| p.x)));
    let (miny, maxy) = (mini(&mut est.iter().map(|p| p.y)), maxi(&mut est.iter().map(|p| p.y)));
    let mut Lx = jmax(maxx - minx + phi + 2.0 * ev, 2.0 * jmax(minx.abs(), maxx.abs()) + phi + 2.0 * ev);
    let mut Ly = jmax(maxy - miny + phi + 2.0 * ev, 2.0 * jmax(miny.abs(), maxy.abs()) + phi + 2.0 * ev);
    Lx = jmax(Lx, i.ap + 10.0); Ly = jmax(Ly, i.bp + 10.0);
    let (LxAuto, LyAuto) = (!isnum_o(i.Lx), !isnum_o(i.Ly));
    if !LxAuto { Lx = i.Lx.unwrap(); }
    if !LyAuto { Ly = i.Ly.unwrap(); }
    let (cx0, cy0) = (jmax(minx.abs(), maxx.abs()) + phi / 2.0, jmax(miny.abs(), maxy.abs()) + phi / 2.0);
    if Lx / 2.0 < cx0 - 1e-9 || Ly / 2.0 < cy0 - 1e-9 { return recusa("O bloco informado não contém as estacas."); }
    if Lx / 2.0 < i.ap / 2.0 || Ly / 2.0 < i.bp / 2.0 { return recusa("O bloco informado é menor que o pilar."); }
    // acima disto é erro de digitação, e a malha teria milhões de barras
    if jmax(jmax(Lx, Ly), i.h) > 3000.0 { return recusa("O bloco passa de 30 m: confira as medidas e as distâncias entre estacas, em cm."); }
    let poly = poligonoBloco(i, &est, Lx, Ly);
    let areaBloco = momentos(&poly).A.abs();
    let h = i.h;
    let d = h - dlEff;
    // Peso próprio: real (área do polígono) ou mínimo de 5 % de Ngk (NBR 6122:2022, 5.6)
    let PpReal = GAMA_CONC * areaBloco * h / 1e6;
    let ppMinimo = matches!(i.pp, Some(Value::Bool(false)));
    let Pp = if ppMinimo { 0.05 * i.Ng } else { PpReal };
    let Nd = i.gg * i.Ng + i.gq * i.Nq; // carga do pilar nas bielas
    let NdTot = i.gg * (i.Ng + Pp) + i.gq * i.Nq; // com peso próprio, nos nós das estacas e na seção S1
    let NdMin = i.ggfav * i.Ng;
    let momx = |g: f64| g * i.Mxg + i.gq * i.Mxq + i.gq * i.Hy * h / 100.0;
    let momy = |g: f64| g * i.Myg + i.gq * i.Myq + i.gq * i.Hx * h / 100.0;
    let (Mxd0, Myd0, MxMin, MyMin) = (momx(i.gg), momy(i.gg), momx(i.ggfav), momy(i.ggfav));
    let NkTot = i.Ng + i.Nq + Pp;
    let (MxK, MyK) = (i.Mxg + i.Mxq + i.Hy * h / 100.0, i.Myg + i.Myq + i.Hx * h / 100.0);
    // Excentricidade de execução: um caso por sentido e envoltória dos resultados
    let alinhadas = estaoAlinhadas(&est, Lx, Ly);
    let dirs = if i.eexec > 0.0 { direcoesExec(&est, alinhadas) } else { vec![(0.0, 0.0)] };
    let ee = i.eexec / 100.0;
    let (mut R, mut Rtot, mut Rk) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let (mut Rmin, mut RminD, mut tracao, mut fora, mut gov, mut pico, mut somaRd) = (f64::INFINITY, f64::INFINITY, false, false, 0usize, f64::NEG_INFINITY, 0.0);
    let mut casos: Vec<Caso> = Vec::new();
    for (kc, &(qx, qy)) in dirs.iter().enumerate() {
        let (mx, my) = (Mxd0 + qy * Nd * ee, Myd0 + qx * Nd * ee);
        let rk = reacoes(&est, NkTot, MxK + qy * (i.Ng + i.Nq) * ee, MyK + qx * (i.Ng + i.Nq) * ee);
        let rt = reacoes(&est, NdTot, mx, my);
        let rd = reacoes(&est, Nd, mx, my);
        let rm = reacoes(&est, NdMin + i.ggfav * Pp, MxMin + qy * NdMin * ee, MyMin + qx * NdMin * ee);
        let mut soma = 0.0;
        fora = fora || rd.foraDoEixo || rk.foraDoEixo;
        for a in 0..n {
            let mm = |v: f64, x: f64| if kc > 0 { jmax(v, x) } else { x };
            R[a] = mm(R[a], rd.R[a]); Rtot[a] = mm(Rtot[a], rt.R[a]); Rk[a] = mm(Rk[a], rk.R[a]);
            Rmin = jmin(Rmin, rk.R[a]); RminD = jmin(RminD, rm.R[a]);
            if rt.R[a] < -1e-9 || rm.R[a] < -1e-9 || rk.R[a] < -1e-9 { tracao = true; }
            if rk.R[a] > pico + 1e-9 { pico = rk.R[a]; gov = kc; }
            if rt.R[a] > 0.0 { soma += rt.R[a]; }
        }
        somaRd = jmax(somaRd, soma);
        casos.push(Caso { Mxd: mx, Myd: my, R: rd.R, Rtot: rt.R });
    }
    let (Mxd, Myd) = (casos[gov].Mxd, casos[gov].Myd); // o caso com a estaca mais carregada
    if fora { return recusa("Os momentos informados não têm braço de alavanca nas estacas (estacas alinhadas ou uma só): a estaca ou as vigas de travamento devem absorvê-los. Zere o momento fora do eixo das estacas (2E em x resiste a My; momento Mx não tem braço)."); }
    if n == 1 && (Mxd.abs() > 1e-9 || Myd.abs() > 1e-9) { return recusa("Bloco de uma estaca não resiste a momento: zere os momentos e as forças horizontais (a estaca ou as vigas de travamento os absorvem), ou declare o travamento e informe a excentricidade executiva absorvida pelas vigas."); }
    let travado = truthy(&i.travado);
    if truthy(&i.legado) { av!("pendente", "Entrada no formato antigo convertida: Nk como permanente e momentos trocados para a convenção padrão (Mx em torno de x, My em torno de y). Confira os valores."); }
    if i.Hx != 0.0 || i.Hy != 0.0 { av!("pendente", "Forças horizontais em triagem declarada: entraram só como momento H·h na base. A distribuição horizontal nas estacas, a capacidade lateral das estacas e a interação solo-estrutura não são verificadas (22.7.3)."); }
    if i.eexec == 0.0 && !travado { av!("pendente", "Excentricidade executiva não considerada: informe o valor ou declare o travamento por vigas (NBR 6122:2022, 8.5.6)."); }
    if i.eexec > 0.0 && alinhadas && !travado {
        av!("pendente", "{}", if n == 1 { "Uma estaca não resiste ao momento da excentricidade executiva: ela não entrou na conta. Trave o bloco com vigas nas duas direções (NBR 6122:2022, 8.5.6.1)." }
            else { "Excentricidade executiva considerada só na linha das estacas: a parcela transversal precisa de travamento por vigas (NBR 6122:2022, 8.5.6.1)." });
    }
    if i.maj > 1.0 { av!("pendente", "Majoração dos tirantes de {} é opção fora da norma (não consta na NBR 6118:2026); o status fica em Pendente.", vg(i.maj)); }
    if jmin(i.ap, i.bp) < 19.0 { av!("pendente", "Pilar com dimensão menor que 19 cm: confira as condições especiais da NBR 6118:2026 para pilares esbeltos em planta."); }

    let rig = ((Lx - i.ap) / 3.0, (Ly - i.bp) / 3.0);
    let rigOk = h >= rig.0 - 1e-9 && h >= rig.1 - 1e-9;
    if !rigOk { av!("erro", "Bloco flexível (h < (a − ap)/3): o modelo de bielas e tirantes não vale; a norma pede análise completa e verificação de punção (22.7.2.2, 22.7.4.2)."); }
    let Rmax = maxi(&mut Rk.iter().copied());
    if tracao { av!("erro", "Há estaca tracionada (inclusive na combinação com permanente favorável): o modelo considera só as estacas comprimidas e não vale sem verificar a ancoragem das estacas tracionadas no bloco (22.7.4.1.1, Figura 22.7)."); }
    let Padm = i.Padm.filter(|v| isnum(*v));
    if Padm.is_some_and(|p| !(Rmax <= p + 1e-9)) { av!("erro", "A maior reação característica passa da carga admissível da estaca informada."); }
    let mut dmin = f64::INFINITY;
    for a in 0..n { for b in a + 1..n { dmin = jmin(dmin, (est[a].x - est[b].x).hypot(est[a].y - est[b].y)); } }
    let finito = dmin.is_finite();
    if finito && dmin / phi < 2.5 - 1e-9 { av!("pendente", "Espaçamento entre estacas abaixo de 2,5Ø (prática, não consta valor na NBR 6122:2022): confira o mínimo para o tipo de estaca e o efeito de grupo."); }

    let Ac0 = i.ap * i.bp;
    let esc = jmin(jmin(Lx / i.ap, Ly / i.bp), 3.3);
    let FRd = Ac0 * fcd * esc;
    let contatoOk = Nd <= FRd + 1e-9;
    if !contatoOk { av!("erro", "Pressão de contato do pilar sobre o bloco acima do limite (21.2.1)."); }

    let mut r: Map<String, Value> = Map::new();
    macro_rules! por { ($($k:ident : $v:expr),* $(,)?) => { $( r.insert(stringify!($k).into(), json!($v)); )* }; }
    por!(entrada: raw, estacas: est, n: n, Lx: Lx, Ly: Ly, LxAuto: LxAuto, LyAuto: LyAuto, poly: poly, areaBloco: areaBloco, h: h, d: d, dlEff: dlEff, Pp: Pp, PpReal: PpReal, ppMinimo: ppMinimo,
         Nk: i.Ng + i.Nq, NkEst: NkTot, Nd: Nd, NdTot: NdTot, NdMin: NdMin, Mxd: Mxd, Myd: Myd, casos: casos.len(), fcd1: fcd1 * 10.0, fcd2: fcd2 * 10.0, fcd3: fcd3 * 10.0, av2: av2, fyd: fyd * 10.0,
         R: Rtot, Rbiela: R, Rk: Rk, RminD: RminD, Rmax: Rmax, Rmin: Rmin, tracao: tracao, alinhadas: alinhadas,
         espacamentoMin: finito.then_some(dmin), espRel: finito.then_some(dmin / phi));
    r.insert("rigidez".into(), json!({ "x": rig.0, "y": rig.1, "ok": rigOk }));
    r.insert("contato".into(), json!({ "FRd": FRd, "Nd": Nd, "ok": contatoOk, "fator": esc }));
    if let Some(p) = Padm { r.insert("PadmOk".into(), json!(Rmax <= p + 1e-9)); }
    let mut barras = Barras::default();
    let construtivas = |Asmax: f64, barras: &mut Barras| -> (Value, bool, f64) {
        let (sup, lat) = (Asmax / 5.0, 0.001 * jmin(Lx, Ly) * h);
        let (mut supX, mut supY, latF) = (barrasFace(sup, Ly), barrasFace(sup, Lx), barrasFace(lat, h));
        for (b, L) in [(&mut supX, Ly), (&mut supY, Lx)] { // também pelo espaçamento máximo de 20 cm na largura
            b.n = jmax(b.n, ((L - 2.0 * i.c) / 20.0).ceil() + 1.0); b.Asef = b.n * area1(b.phi); b.s = (L - 2.0 * i.c) / jmax(1.0, b.n - 1.0);
        }
        barras.add("construtiva", "Superior paralela a x", supX.phi, supX.n, Lx - 2.0 * i.c);
        barras.add("construtiva", "Superior paralela a y", supY.phi, supY.n, Ly - 2.0 * i.c);
        barras.add("construtiva", "Lateral faces normais a y (2 faces)", latF.phi, 2.0 * latF.n, Lx - 2.0 * i.c);
        barras.add("construtiva", "Lateral faces normais a x (2 faces)", latF.phi, 2.0 * latF.n, Ly - 2.0 * i.c);
        let ok = latF.ok && supX.s <= 20.0 + 1e-9 && supY.s <= 20.0 + 1e-9;
        let s = latF.s;
        (json!({ "sup": sup, "lat": lat, "obrigatoria": n >= 2, "supX": supX, "supY": supY, "latF": latF, "ok": ok }), ok, s)
    };
    let quantitativo = |b: &Barras| -> Value {
        let total: f64 = b.0.iter().fold(0.0, |s, x| s + x.massa);
        let per = (0..poly.len()).fold(0.0, |s, k| { let (a, b) = (poly[k], poly[(k + 1) % poly.len()]); s + (b[0] - a[0]).hypot(b[1] - a[1]) });
        json!({ "barras": b.0, "massa": total, "massaPerdas": total * 1.10, "perdas": 0.10, "volume": areaBloco * h / 1e6, "forma": per * h / 1e4 })
    };

    // ---- uma estaca: fendilhamento (triagem declarada) ----
    if n == 1 {
        let bq = std::f64::consts::PI.sqrt() / 2.0 * phi;
        let Tx = 0.25 * (1.0 - jmin(i.ap, bq) / jmax(i.ap, bq)) * Nd;
        let Ty = 0.25 * (1.0 - jmin(i.bp, bq) / jmax(i.bp, bq)) * Nd;
        let (Asx, Asy) = (Tx * i.maj / fyd, Ty * i.maj / fyd);
        let (bx, by) = (barrasFace(Asx, Ly), barrasFace(Asy, Lx));
        barras.add("fendilhamento", "Fendilhamento paralela a x", bx.phi, bx.n, Lx - 2.0 * i.c);
        barras.add("fendilhamento", "Fendilhamento paralela a y", by.phi, by.n, Ly - 2.0 * i.c);
        let cons = construtivas(jmax(Asx, Asy), &mut barras).0;
        let (sigP, sigE) = (Nd / Ac0 * 10.0, NdTot / (std::f64::consts::PI * phi * phi / 4.0) * 10.0);
        let mut v = vec![
            vf("contato", "Pressão de contato pilar–bloco (21.2.1)", Nd, FRd, "kN", contatoOk, "21.2.1"),
            vf("rigidez", "Bloco rígido: h ≥ (a − ap)/3 nas duas direções", h, jmax(rig.0, rig.1), "cm", rigOk, "22.7.1"),
            vf("nopilar", "Nó no pilar (CCC): Nd/Ap ≤ fcd1", sigP, fcd1 * 10.0, "MPa", sigP <= fcd1 * 10.0 + 1e-9, "22.3.2"),
            vf("noestaca", "Nó na estaca: Nd,tot/Ae ≤ fcd3", sigE, fcd3 * 10.0, "MPa", sigE <= fcd3 * 10.0 + 1e-9, "22.3.2"),
            vf("fend", "Fendilhamento detalhado nas duas direções (espaçamento)", jmax(bx.s, by.s), 20.0, "cm", bx.ok && by.ok, "21.2 (triagem)"),
        ];
        if let Some(p) = Padm { v.push(vf("padm", "Reação característica ≤ carga admissível da estaca", Rmax, p, "kN", Rmax <= p + 1e-9, "NBR 6122:2022")); }
        av!("pendente", "Bloco de uma estaca em triagem declarada: tração transversal de fendilhamento por 0,25·(1 − a/b)·Nd em cada direção (a NBR 6118:2026 pede considerar o efeito e não traz a fórmula). Armadura vertical do arranque e cintamento do pilar não são calculados.");
        r.insert("umaEstaca".into(), json!({ "Tx": Tx, "Ty": Ty, "Asx": Asx, "Asy": Asy, "bEq": bq, "barrasX": bx, "barrasY": by }));
        r.insert("quantitativo".into(), quantitativo(&barras));
        por!(construtivas: cons, bielas: Vec::<Value>::new(), tirantes: Vec::<Value>::new(), malha: Value::Null, flexaoS1: Value::Null, barras: barras.0);
        return Ok(Passo::Pronto(finalizar(r, avisos, v)));
    }

    // ---- pontos do pilar e bielas, caso a caso ----
    let Ae = std::f64::consts::PI * phi * phi / 4.0;
    let mut bielas: Vec<Option<Biela>> = vec![None; n];
    let mut tgs: Vec<f64> = Vec::new();
    let (mut foraNucleo, mut foraPilar, mut convergiu, mut iterMax) = (false, false, true, 0usize);
    let mut semTir: Vec<usize> = Vec::new();
    let mut juntos: BTreeMap<(usize, usize), Tirante> = BTreeMap::new();
    for cs in &casos {
        let pp = pontosPilar(i.ap, i.bp, &est, &cs.R, 100.0 * cs.Myd / Nd, 100.0 * cs.Mxd / Nd);
        foraNucleo |= pp.foraNucleo; foraPilar |= pp.foraPilar; convergiu &= pp.convergiu; iterMax = iterMax.max(pp.iter);
        let mut emp: Vec<Empuxo> = Vec::new();
        for a in 0..n {
            let Ra = cs.R[a];
            if !(Ra > 1e-9) { emp.push(Empuxo::default()); continue; }
            let no = pp.nos[a];
            let (hx, hy) = (no.qx - est[a].x, no.qy - est[a].y);
            let rho = hx.hypot(hy);
            let direta = rho <= phi / 2.0; // estaca sob o pilar: compressão direta, sem tirante relevante
            let tg = if rho > 1e-9 { d / rho } else { f64::INFINITY };
            let s2 = if tg.is_finite() { tg * tg / (1.0 + tg * tg) } else { 1.0 };
            let H = Ra * rho / d;
            let (sigE, sigP) = (cs.Rtot[a] / (Ae * s2) * 10.0, Ra / (no.Ai * s2) * 10.0);
            let theta = tg.atan() * 180.0 / std::f64::consts::PI;
            emp.push(Empuxo { Hx: Ra * hx / d, Hy: Ra * hy / d, H });
            let okAng = direta || (tg >= TAN_MIN - 1e-9 && tg <= TAN_MAX + 1e-9);
            let emBlevot = theta >= ANG_BLEVOT[0] - 1e-9 && theta <= ANG_BLEVOT[1] + 1e-9;
            if !direta { tgs.push(tg); }
            // mostra a biela do caso que mais carrega a estaca, com a maior tensão entre os casos
            let nova = Biela { i: a, ativa: true, Rb: Ra, qx: no.qx, qy: no.qy, Ai: no.Ai, rho, tg, direta, theta, Fc: (Ra * Ra + H * H).sqrt(), H, sigE, sigP, okP: true, okAng, emBlevot,
                               tipoNo: "", limE: 0.0, okE: true };
            let mut b = match bielas[a].take() {
                None => nova,
                Some(ant) => {
                    let (sE, sP, dr, oa, eb) = (jmax(sigE, ant.sigE), jmax(sigP, ant.sigP), direta && ant.direta, okAng && ant.okAng, emBlevot && ant.emBlevot);
                    let mut x = if Ra > ant.Rb + 1e-9 { nova } else { ant };
                    x.sigE = sE; x.sigP = sP; x.direta = dr; x.okAng = oa; x.emBlevot = eb;
                    x
                }
            };
            b.okP = b.sigP / 10.0 <= fcd1 + 1e-12;
            bielas[a] = Some(b);
        }
        let tc = tirantes(&est, &emp);
        for k in tc.semTirante { if !semTir.contains(&k) { semTir.push(k); } }
        for t in tc.lista { juntos.entry((t.i, t.j)).and_modify(|x| x.T = jmax(x.T, t.T)).or_insert(t); }
    }
    r.insert("pilarTensao".into(), json!({ "foraNucleo": foraNucleo, "foraPilar": foraPilar, "ex": 100.0 * Myd / Nd, "ey": 100.0 * Mxd / Nd, "convergiu": convergiu, "iter": iterMax }));
    if !convergiu { av!("erro", "Não foi possível repartir o pilar entre as estacas (alguma estaca está longe demais do pilar para receber biela). Revise as coordenadas das estacas."); }
    if foraNucleo { av!("erro", "Excentricidade do pilar (M/N) fora do núcleo central: parte do pilar descomprime e o modelo de pontos de biela não vale. Aumente o pilar ou reduza o momento."); }
    if foraPilar { av!("erro", "Ponto de biela fora da seção do pilar por causa da excentricidade: o modelo não vale com esses dados."); }
    semTir.sort();
    let mut lista: Vec<Tirante> = juntos.into_values().collect();
    let mut nTir = vec![0usize; n];
    for t in &lista { nTir[t.i] += 1; nTir[t.j] += 1; }
    let mut temCTT = false;
    for (k, b) in bielas.iter_mut().enumerate() {
        if let Some(b) = b {
            let ctt = nTir[k] >= 2;
            temCTT |= ctt;
            let lim = if ctt { fcd2 } else { fcd3 };
            b.tipoNo = if ctt { "CTT" } else { "CCT" }; b.limE = lim * 10.0; b.okE = b.sigE / 10.0 <= lim + 1e-12;
        }
    }
    let ativos: Vec<&Biela> = bielas.iter().flatten().collect();
    let (tgMin, tgMax) = (mini(&mut tgs.iter().copied()), maxi(&mut tgs.iter().copied()));
    let (sigEmax, sigPmax) = (maxi(&mut ativos.iter().map(|q| q.sigE)), maxi(&mut ativos.iter().map(|q| q.sigP)));
    if ativos.iter().any(|q| !q.okAng) { av!("erro", "Inclinação de biela fora de 0,57 ≤ tg θ ≤ 2 (22.3.1). Ajuste a altura do bloco ou o espaçamento."); }
    else if n <= 4 && ativos.iter().any(|q| !q.direta && !q.emBlevot) { av!("aviso", "Biela fora da faixa de 45° a 55° em que o método de Blévot foi calibrado; a norma aceita 0,57 ≤ tg θ ≤ 2 (22.3.1)."); }
    if !semTir.is_empty() { av!("erro", "Não foi possível decompor o empuxo da(s) estaca(s) {} em tirantes entre estacas vizinhas: revise a disposição.", semTir.iter().map(|k| (k + 1).to_string()).collect::<Vec<_>>().join(", ")); }
    if n >= 5 { av!("pendente", "Com 5 ou mais estacas não há fórmula clássica consagrada: a distribuição dos tirantes pelas linhas entre estacas vizinhas é modelo do programa, em triagem declarada."); }
    if Mxd.abs() > 1e-9 || Myd.abs() > 1e-9 { av!("aviso", "Com momento, os pontos das bielas seguem a tensão linear do pilar repartida pelas reações e cada tirante adota a maior das forças das duas pontas (modelo do programa, declarado na memória)."); }
    if alinhadas { av!("aviso", "Estacas em um único alinhamento: excentricidade executiva e travamento conforme a NBR 6122:2022, 8.5.6.1."); }

    let W = 1.2 * phi;
    let (mut Fx, mut Fy, mut maxCamadas, mut phiCamada) = (0.0, 0.0, 1.0, 10.0);
    for (k, t) in lista.iter_mut().enumerate() {
        t.id = Some(k + 1);
        let As = t.T * i.maj / fyd;
        t.Fd = Some(t.T * i.maj); t.As = Some(As);
        let opcoes = opcoesTirante(As, W);
        let sug = sugerida(&opcoes, i.phiTir);
        let o = opcoes[sug].clone();
        if o.camadas > maxCamadas { maxCamadas = o.camadas; phiCamada = o.phi; }
        let razao = jmin(1.0, if o.Asef > 0.0 { As / o.Asef } else { 1.0 });
        let (ra, rb) = (raioAteFace(est[t.i], -t.ux, -t.uy, &poly), raioAteFace(est[t.j], t.ux, t.uy, &poly));
        let disp = jmin(ra + phi / 2.0 - i.c, rb + phi / 2.0 - i.c);
        let reto = ancoragem(o.phi, razao, i.fck, i.fyk, i.gc, i.gs, 0.0); // α = 1
        let com = ancoragem(o.phi, razao, i.fck, i.fyk, i.gc, i.gs, i.c);
        let (mut gancho, mut lbnec, mut ok) = (0.0, reto.lbnec, true);
        if !(reto.lbnec <= disp + 1e-9) {
            lbnec = com.lbnec;
            gancho = jmax(10.0 * o.phi / 10.0, lbnec - disp);
            ok = gancho <= h - dlEff - i.c + 1e-9;
        }
        t.anc = Some(Anc { phi: o.phi, fbd: com.fbd, lb: com.lb, alfa: if gancho > 0.0 { com.alfa } else { 1.0 }, lbnec, disp, gancho, ok });
        t.comp = Some(t.L + (ra - i.c) + (rb - i.c) + 2.0 * gancho);
        t.opcoes = Some(opcoes); t.sug = Some(sug);
        Fx += t.T * t.ux.abs(); Fy += t.T * t.uy.abs();
    }
    // camadas de tirante reduzem d: refaz com o centroide das camadas
    if maxCamadas > 1.0 && iter < 3 {
        let novo = i.dl + (maxCamadas - 1.0) / 2.0 * (phiCamada / 10.0 + 2.5);
        if novo > dlEff + 0.05 && novo < h / 2.0 { return Ok(Passo::Refazer(novo)); }
    }
    let anc = |t: &Tirante| t.anc.clone().expect("ancoragem calculada");
    let barra = |t: &Tirante| t.opcoes.as_ref().unwrap()[t.sug.unwrap()].clone();
    for t in &lista {
        let o = barra(t);
        barras.add("tirante", format!("Tirante T{} (E{}–E{}){}", t.id.unwrap(), t.i + 1, t.j + 1, if anc(t).gancho > 0.0 { " com gancho" } else { " reto" }), o.phi, o.n, t.comp.unwrap());
    }
    // malha de distribuição: 20 % das trações, com o mínimo da maior delas nas duas direções
    let Fmalha = jmax(Fx, Fy);
    let mesh = (0.2 * jmax(Fx, Fmalha) * i.maj / fyd, 0.2 * jmax(Fy, Fmalha) * i.maj / fyd);
    let (porMx, porMy) = (mesh.0 / (Ly / 100.0), mesh.1 / (Lx / 100.0));
    let (opX, opY) = (opcoesMalha(porMx, mesh.0, Ly - 2.0 * i.c), opcoesMalha(porMy, mesh.1, Lx - 2.0 * i.c));
    let (sugX, sugY) = (escolherMalha(&opX), escolherMalha(&opY));
    let (moX, moY) = (opX[sugX].clone(), opY[sugY].clone());
    let (nX, nY) = (((Ly - 2.0 * i.c) / moX.s).floor() + 1.0, ((Lx - 2.0 * i.c) / moY.s).floor() + 1.0);
    let (AsefX, AsefY) = (nX * area1(moX.phi), nY * area1(moY.phi));
    let malhaOk = moX.ok && moY.ok && AsefX >= mesh.0 - 1e-9 && AsefY >= mesh.1 - 1e-9;
    r.insert("malha".into(), json!({ "Asx": mesh.0, "Asy": mesh.1, "porMx": porMx, "porMy": porMy, "opcoesX": opX, "opcoesY": opY, "sugX": sugX, "sugY": sugY, "nX": nX, "nY": nY, "AsefX": AsefX, "AsefY": AsefY, "ok": malhaOk }));
    barras.add("malha", format!("Malha inferior paralela a x (c/{})", moX.s), moX.phi, nX, Lx - 2.0 * i.c);
    barras.add("malha", format!("Malha inferior paralela a y (c/{})", moY.s), moY.phi, nY, Ly - 2.0 * i.c);
    let (cons, consOk, consS) = construtivas(lista.iter().fold(0.0, |a, t| jmax(a, t.As.unwrap())), &mut barras);
    av!("aviso", "Armaduras lateral e superior obrigatórias (22.7.4.1.5) detalhadas com quantidade declarada do programa (superior As/5 por direção; lateral 0,10% de B·h por face), pois a norma não dá a quantidade.");
    // Suspensão (22.7.4.1.3): espaçamento entre estacas maior que 3h
    let lim3 = 3.0 * h;
    let necessaria = finito && dmin > lim3 + 1e-9;
    let mut susp = json!({ "necessaria": necessaria, "limite": lim3, "espRel": if finito { dmin / h } else { 0.0 }, "espRelPhi": if finito { dmin / phi } else { 0.0 } });
    if necessaria {
        let As = 0.20 * somaRd / fyd;
        let ne = (As / (2.0 * area1(10.0)) - 1e-9).ceil();
        susp["As"] = json!(As);
        susp["estribos"] = json!({ "phi": 10, "n": ne, "Asef": ne * 2.0 * area1(10.0) });
        barras.add("suspensao", "Estribos de suspensão (2 ramos, ao longo dos tirantes)", 10.0, ne, 2.0 * (h - 2.0 * i.c) + 2.0 * jmin(W, 60.0));
        av!("pendente", "Espaçamento entre estacas maior que 3h: armadura de suspensão dimensionada por critério declarado do programa (20% da carga vertical de cálculo) e detalhada, em triagem (22.7.4.1.3).");
    }

    // ---- flexão complementar na seção S1 (face do pilar, método simplificado) ----
    let (mut MyS, mut MxS) = (0.0, 0.0);
    for cs in &casos {
        let (mut xp, mut xn, mut yp, mut yn) = (0.0, 0.0, 0.0, 0.0);
        for k in 0..n {
            let q = cs.Rtot[k];
            if !(q > 0.0) { continue; }
            if est[k].x > i.ap / 2.0 { xp += q * (est[k].x - i.ap / 2.0); }
            if est[k].x < -i.ap / 2.0 { xn += q * (-i.ap / 2.0 - est[k].x); }
            if est[k].y > i.bp / 2.0 { yp += q * (est[k].y - i.bp / 2.0); }
            if est[k].y < -i.bp / 2.0 { yn += q * (-i.bp / 2.0 - est[k].y); }
        }
        MyS = jmax(MyS, jmax(xp, xn) / 100.0); MxS = jmax(MxS, jmax(yp, yn) / 100.0);
    }
    let flx = |bw: f64, M: f64| flexao::flexao(&m, &flexao::geometria(&flexao::Entrada { secao: "R".into(), bw, h, dl: dlEff, ..Default::default() }), M * 100.0);
    let (fx, fy) = (flx(Ly, MyS), flx(Lx, MxS));
    let (mut provX, mut provY) = (AsefX, AsefY);
    for t in &lista { let o = barra(t); provX += o.Asef * t.ux.abs(); provY += o.Asef * t.uy.abs(); }
    let se = |f: &flexao::ResFlexao, v: f64| if f.erro.is_some() { 0.0 } else { v };
    let (okX, okY) = (fx.erro.is_none() && provX >= fx.As - 1e-9, fy.erro.is_none() && provY >= fy.As - 1e-9);
    let (AsxS, AsyS) = (se(&fx, fx.As), se(&fy, fy.As));
    r.insert("flexaoS1".into(), json!({ "Mx": MxS, "My": MyS, "Asx": AsxS, "Aslx": se(&fx, fx.Asl), "xdx": se(&fx, fx.xi), "provX": provX, "okX": okX, "Asy": AsyS, "Asly": se(&fy, fy.Asl), "xdy": se(&fy, fy.xi), "provY": provY, "okY": okY }));
    if fx.Asl > 0.0 { let b = barrasFace(fx.Asl, Ly); barras.add("s1", "Superior S1 paralela a x (armadura dupla)", b.phi, b.n, Lx - 2.0 * i.c); }
    if fy.Asl > 0.0 { let b = barrasFace(fy.Asl, Lx); barras.add("s1", "Superior S1 paralela a y (armadura dupla)", b.phi, b.n, Ly - 2.0 * i.c); }
    if !okX || !okY { av!("erro", "Flexão na seção S1 (método simplificado): a armadura inferior detalhada não cobre a área pedida em {}. Aumente a altura do bloco ou a armadura dos tirantes e da malha.", if !okX && !okY { "x e y" } else if !okX { "x" } else { "y" }); }

    // ---- verificações ----
    let mut v: Vec<Verificacao> = vec![vf("rigidez", "Bloco rígido: h ≥ (a − ap)/3 nas duas direções", h, jmax(rig.0, rig.1), "cm", rigOk, "22.7.1")];
    let minimo = |x: Verificacao| Verificacao { sentido: Some("min"), ..x };
    if !tgs.is_empty() {
        v.push(minimo(vf("angmin", "Inclinação das bielas: tg θ mínimo ≥ 0,57", tgMin, TAN_MIN, "", tgMin >= TAN_MIN - 1e-9, "22.3.1")));
        v.push(vf("angmax", "Inclinação das bielas: tg θ máximo ≤ 2 (biela direta sob o pilar é isenta, declarada)", tgMax, TAN_MAX, "", tgMax <= TAN_MAX + 1e-9, "22.3.1"));
    }
    let (ruimP, ruimE) = (ativos.iter().any(|q| !q.okP), ativos.iter().any(|q| !q.okE));
    v.push(vf("nopilar", "Nó no pilar (CCC): σ ≤ fcd1 = 0,85·αv2·fcd", sigPmax, fcd1 * 10.0, "MPa", !ruimP, "22.3.2"));
    for tipo in ["CCT", "CTT"] {
        let q: Vec<&&Biela> = ativos.iter().filter(|q| q.tipoNo == tipo).collect();
        if q.is_empty() { continue; }
        v.push(vf(&format!("noestaca{tipo}"), format!("Nó na estaca ({tipo}): σ ≤ {} (com peso próprio)", if tipo == "CTT" { "fcd2 = 0,60·αv2·fcd" } else { "fcd3 = 0,72·αv2·fcd" }),
                  maxi(&mut q.iter().map(|q| q.sigE)), q[0].limE, "MPa", !q.iter().any(|q| !q.okE), "22.3.2"));
    }
    v.push(vf("contato", "Pressão de contato pilar–bloco (21.2.1)", Nd, FRd, "kN", contatoOk, "21.2.1"));
    let ancOk = lista.iter().all(|t| anc(t).ok);
    if !lista.is_empty() {
        let rz = |t: &Tirante| { let a = anc(t); a.lbnec / jmax(1.0, a.disp + a.gancho) };
        let pior = lista.iter().fold(&lista[0], |p, t| if rz(t) > rz(p) + 1e-9 { t } else { p });
        let a = anc(pior);
        v.push(vf("anc", format!("Ancoragem dos tirantes a partir da face interna da estaca (pior: T{}{})", pior.id.unwrap(), if a.gancho > 0.0 { ", com gancho calculado" } else { ", reta" }), a.lbnec, a.disp + a.gancho, "cm", ancOk, "22.7.4.1.1 / 9.4.2.5"));
        v.push(vf("camadas", "Camadas de tirante na faixa de 1,2Ø (d iterado pelo centroide)", maxCamadas, 2.0, "", maxCamadas <= 2.0, "22.7.4.1.1"));
    }
    v.push(minimo(vf("tracao", "Estaca mais aliviada na combinação favorável (sem tração)", RminD, 0.0, "kN", !tracao, "22.7.4.1.1")));
    if let Some(p) = Padm { v.push(vf("padm", "Reação característica máxima ≤ carga admissível da estaca", Rmax, p, "kN", Rmax <= p + 1e-9, "NBR 6122:2022")); }
    v.push(vf("malha", "Malha de distribuição de 20% detalhada nas duas direções (espaçamento de 7 a 20 cm)", if malhaOk { jmax(moX.s, moY.s) } else { jmin(moX.s, moY.s) }, if malhaOk { 20.0 } else { 7.0 }, "cm", malhaOk, "22.7.4.1.2"));
    v.push(vf("construtiva", "Armaduras lateral e superior detalhadas (espaçamento, quantidade declarada)", consS, 20.0, "cm", consOk, "22.7.4.1.5"));
    v.push(vf("s1x", "Flexão S1, barras paralelas a x: As pedida ≤ As detalhada", AsxS, provX, "cm²", okX, "22.7.4.1.1 (simplificado)"));
    v.push(vf("s1y", "Flexão S1, barras paralelas a y: As pedida ≤ As detalhada", AsyS, provY, "cm²", okY, "22.7.4.1.1 (simplificado)"));
    if ruimP { av!("erro", "Tensão da biela junto ao pilar acima de fcd1 (22.3.2): aumente a seção do pilar, a altura do bloco ou o fck."); }
    if ruimE { av!("erro", "Tensão da biela junto à estaca acima do limite do nó (22.3.2): aumente o diâmetro da estaca, a altura do bloco ou o fck."); }
    if !ancOk { av!("erro", "Ancoragem de algum tirante não cabe nem com o gancho calculado: use barras de menor diâmetro, mais barras ou aumente o bloco e a altura."); }

    let bj: Vec<Value> = bielas.iter().enumerate().map(|(k, b)| b.as_ref().map_or_else(|| json!({ "i": k, "ativa": false }), |b| json!(b))).collect();
    r.insert("quantitativo".into(), quantitativo(&barras));
    r.insert("tracaoTotal".into(), json!({ "x": Fx * i.maj, "y": Fy * i.maj }));
    por!(temCTT: temCTT, bielas: bj, tgMin: (!tgs.is_empty()).then_some(tgMin), tgMax: (!tgs.is_empty()).then_some(tgMax), sigEmax: sigEmax, sigPmax: sigPmax, maxCamadas: maxCamadas,
         tirantes: lista, faixaLargura: W, construtivas: cons, suspensao: susp, barras: barras.0);
    Ok(Passo::Pronto(finalizar(r, avisos, v)))
}

fn finalizar(mut r: Map<String, Value>, avisos: Vec<Aviso>, v: Vec<Verificacao>) -> Value {
    let erro = avisos.iter().any(|a| a.nivel == "erro") || v.iter().any(|v| !v.ok);
    let pend: Vec<&String> = avisos.iter().filter(|a| a.nivel == "pendente").map(|a| &a.texto).collect();
    let status = if erro { "Revisar" } else if !pend.is_empty() { "Pendente" } else { "Atende" };
    r.insert("pendencias".into(), json!(pend));
    for (k, x) in [("ok", json!(true)), ("status", json!(status)), ("aprovado", json!(status == "Atende")), ("avisos", json!(avisos)), ("verificacoes", json!(v))] { r.insert(k.into(), x); }
    Value::Object(r)
}
