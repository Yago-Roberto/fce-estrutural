//! Pilares: vários lances em flexo-compressão normal e oblíqua, seções retangular, circular, L e T.
//! ABNT NBR 6118:2026. Unidades de entrada: kN, kN·m, cm, mm (bitolas), MPa. Internamente: kN, kN·cm e cm.
//! Convenção da seção: y medido a partir da borda mais comprimida (topo), para baixo; compressão positiva.
//! Análise da seção: compatibilidade de deformações (seções planas, 17.2.2), diagrama parábola-retângulo do concreto,
//! aço elastoplástico (8.3.6), domínios da Figura 17.1.

use crate::js::{de_num, jmax, jmin, jround, nan, to_fixed};
use crate::nucleo as N;
use crate::normas_extra as X;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;

fn isnum(v: f64) -> bool { v.is_finite() }

pub const ES: f64 = 21000.0; // kN/cm² (210 GPa, 8.3.5)
pub const ESU: f64 = 0.010; // alongamento limite da armadura (Figura 17.1)
pub const PHI: [f64; 6] = [10.0, 12.5, 16.0, 20.0, 25.0, 32.0]; // bitolas longitudinais consideradas (mm)
pub const ESTRIBOS: [f64; 5] = [5.0, 6.3, 8.0, 10.0, 12.5]; // bitolas de estribo (mm)

// ---------- quadratura de Gauss-Legendre ----------
pub struct Gl { pub x: Vec<f64>, pub w: Vec<f64> }

pub fn gl(n: usize) -> Gl {
    let mut x = vec![0.0; n];
    let mut w = vec![0.0; n];
    let m = (n + 1) >> 1;
    for i in 0..m {
        let mut z = (std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
        let mut pp;
        loop {
            let (mut p1, mut p2) = (1.0, 0.0);
            for j in 0..n {
                let p3 = p2; p2 = p1;
                p1 = ((2 * j + 1) as f64 * z * p2 - j as f64 * p3) / (j + 1) as f64;
            }
            pp = n as f64 * (z * p1 - p2) / (z * z - 1.0);
            let z1 = z;
            z = z1 - p1 / pp;
            if (z - z1).abs() <= 1e-15 { break; }
        }
        x[i] = -z; x[n - 1 - i] = z;
        w[i] = 2.0 / ((1.0 - z * z) * pp * pp);
        w[n - 1 - i] = w[i];
    }
    Gl { x, w }
}

fn g16() -> &'static Gl {
    static G: OnceLock<Gl> = OnceLock::new();
    G.get_or_init(|| gl(16))
}

// ---------- materiais ----------
#[derive(Debug, Clone, Serialize)]
pub struct Materiais {
    pub fck: f64, pub fyk: f64, pub gc: f64, pub gs: f64, pub fcd: f64, pub fcdc: f64, pub etac: f64, pub ec2: f64, pub ecu: f64, pub n: f64,
    pub sig0: f64, pub fyd: f64, pub Es: f64, pub eyd: f64,
}

pub fn materiais(fck: f64, fyk: f64, gc: f64, gs: f64) -> Materiais {
    let fcd = fck / gc; // MPa
    let (etac, ec2, ecu, n) = (N::etac(fck), N::ec2(fck), N::ecu(fck), N::n_parabola(fck)); // 8.2.10.1 (núcleo comum); ε em ‰
    let fyd = fyk / gs / 10.0; // kN/cm²
    Materiais { fck, fyk, gc, gs, fcd, fcdc: fcd / 10.0, etac, ec2: ec2 / 1000.0, ecu: ecu / 1000.0, n,
                sig0: 0.85 * etac * fcd / 10.0, fyd, Es: ES, eyd: fyd / ES }
}

// ---------- seções ----------
#[derive(Debug, Clone, Serialize)]
pub struct Piece { pub y0: f64, pub y1: f64, pub w: f64 }

/// Parâmetros que o chamador passou a `secao` (devolvidos em `p`).
#[derive(Debug, Clone, Default, Serialize)]
pub struct SecParams {
    #[serde(skip_serializing_if = "Option::is_none")] pub b: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub h: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub bf: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub hf: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub bw: Option<f64>,
}

/// Seção: "C" (circular), "T" ou "R" (retangular).
#[derive(Debug, Clone, Serialize)]
pub struct Secao {
    pub tipo: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub b: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub D: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub R: Option<f64>,
    pub H: f64, pub yG: f64, pub Ac: f64,
    pub pieces: Option<Vec<Piece>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub p: Option<SecParams>,
}


pub fn secao_t(bw: f64, bf: f64, hf: f64, h: f64) -> Secao {
    let A1 = bf * hf;
    let A2 = bw * (h - hf);
    let yG = (A1 * hf / 2.0 + A2 * (hf + (h - hf) / 2.0)) / (A1 + A2);
    Secao { tipo: "T".into(), b: None, D: None, R: None, H: h, yG, Ac: A1 + A2,
            pieces: Some(vec![Piece { y0: 0.0, y1: hf, w: bf }, Piece { y0: hf, y1: h, w: bw }]),
            p: Some(SecParams { b: None, h: Some(h), bf: Some(bf), hf: Some(hf), bw: Some(bw) }) }
}

pub fn secao_ret(b: f64, h: f64) -> Secao {
    Secao { tipo: "R".into(), b: Some(b), D: None, R: None, H: h, yG: h / 2.0, Ac: b * h,
            pieces: Some(vec![Piece { y0: 0.0, y1: h, w: b }]), p: Some(SecParams { b: Some(b), h: Some(h), bf: None, hf: None, bw: None }) }
}

/// Barra para a análise da seção: y = distância ao topo (cm), a = área (cm²).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Bar { pub y: f64, pub a: f64 }

/// Seção refletida (para momento de sinal contrário em seções assimétricas).
pub fn espelhar(sec: &Secao, bars: &[Bar]) -> (Secao, Vec<Bar>) {
    let H = sec.H;
    let s = if sec.tipo == "T" {
        let p = sec.p.clone().unwrap();
        let (h, hf, bw, bf) = (p.h.unwrap(), p.hf.unwrap(), p.bw.unwrap(), p.bf.unwrap());
        Secao { tipo: "T".into(), b: None, D: None, R: None, H, yG: H - sec.yG, Ac: sec.Ac,
                pieces: Some(vec![Piece { y0: 0.0, y1: h - hf, w: bw }, Piece { y0: h - hf, y1: h, w: bf }]), p: Some(p) }
    } else { sec.clone() };
    (s, bars.iter().map(|b| Bar { y: H - b.y, a: b.a }).collect())
}

// ---------- estado de deformações ----------
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Estado { pub et: f64, pub k: f64 }

/// t em [0,3]: [0,1] domínios 1-2; [1,2] domínios 3-4; [2,3] domínio 5 (ponto C); t = 3: compressão uniforme.
pub fn estado(H: f64, yt: f64, m: &Materiais, t: f64) -> Estado {
    let (ecu, ec2) = (m.ecu, m.ec2);
    if t <= 1.0 { let et = -ESU + t * (ecu + ESU); return Estado { et, k: (et + ESU) / yt }; }
    if t <= 2.0 { let x23 = yt * ecu / (ecu + ESU); let x = x23 + (t - 1.0) * (H - x23); return Estado { et: ecu, k: ecu / x }; }
    if t >= 3.0 { return Estado { et: ec2, k: 0.0 }; }
    let eb = ec2 * (t - 2.0);
    let yp = H * (1.0 - ec2 / ecu);
    let x = (ec2 * H - eb * yp) / (ec2 - eb);
    let k = ec2 / (x - yp);
    Estado { et: k * x, k }
}

/// Tensão no concreto (kN/cm²), compressão positiva.
pub fn sigc(m: &Materiais, e: f64) -> f64 {
    if e <= 0.0 { return 0.0; }
    if e >= m.ec2 { return m.sig0; }
    m.sig0 * (1.0 - (1.0 - e / m.ec2).powf(m.n))
}
pub fn sigs(m: &Materiais, e: f64) -> f64 { let s = m.Es * e; if s > m.fyd { m.fyd } else if s < -m.fyd { -m.fyd } else { s } }

/// Integral de σc·w sobre [a,b] (força) e de σc·w·(yG − y) (momento), em uma peça de largura constante.
fn int_ret(m: &Materiais, et: f64, k: f64, a: f64, b: f64, w: f64, yG: f64, plat: bool) -> (f64, f64) {
    if b <= a { return (0.0, 0.0); }
    if plat { return (m.sig0 * w * (b - a), m.sig0 * w * (yG * (b - a) - (b * b - a * a) / 2.0)); }
    let g = g16();
    let ns = 4;
    let (mut N, mut I1) = (0.0, 0.0);
    let h = (b - a) / ns as f64;
    for s in 0..ns {
        let a0 = a + s as f64 * h;
        let c = h / 2.0;
        for j in 0..16 {
            let y = a0 + c + c * g.x[j];
            let f = sigc(m, et - k * y) * g.w[j] * c;
            N += f; I1 += f * y;
        }
    }
    (w * N, w * (yG * N - I1))
}

/// Seção circular: y = R(1 − cosθ), w dy = 2R² sin²θ dθ, (yG − y) = R cosθ.
fn int_circ(m: &Materiais, et: f64, k: f64, a: f64, b: f64, R: f64, plat: bool) -> (f64, f64) {
    if b <= a { return (0.0, 0.0); }
    let g = g16();
    let ta = jmax(-1.0, jmin(1.0, 1.0 - a / R)).acos();
    let tb = jmax(-1.0, jmin(1.0, 1.0 - b / R)).acos();
    let ns = if plat { 2 } else { 4 };
    let (mut N, mut M) = (0.0, 0.0);
    let h = (tb - ta) / ns as f64;
    for s in 0..ns {
        let a0 = ta + s as f64 * h;
        let c = h / 2.0;
        for j in 0..16 {
            let th = a0 + c + c * g.x[j];
            let y = R * (1.0 - th.cos());
            let f = (if plat { m.sig0 } else { sigc(m, et - k * y) }) * 2.0 * R * R * th.sin() * th.sin() * g.w[j] * c;
            N += f; M += f * R * th.cos();
        }
    }
    (N, M)
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct NM { pub N: f64, pub M: f64 }

pub fn esforcos(sec: &Secao, bars: &[Bar], m: &Materiais, est: Estado) -> NM {
    let (et, k, H) = (est.et, est.k, sec.H);
    let (mut N, mut M) = (0.0, 0.0);
    if et > 0.0 {
        let mut yn = if k > 0.0 { et / k } else { H };
        if yn > H { yn = H; }
        let mut yc2 = if k > 0.0 { (et - m.ec2) / k } else if et >= m.ec2 { H } else { 0.0 };
        if yc2 > yn { yc2 = yn; }
        if yc2 < 0.0 { yc2 = 0.0; }
        if sec.tipo == "C" {
            let R = sec.R.unwrap();
            let r = int_circ(m, et, k, 0.0, yc2, R, true); N += r.0; M += r.1;
            let r = int_circ(m, et, k, yc2, yn, R, false); N += r.0; M += r.1;
        } else {
            for p in sec.pieces.as_ref().unwrap() {
                let a = jmax(0.0, p.y0);
                let b = jmin(yc2, p.y1);
                if b > a { let r = int_ret(m, et, k, a, b, p.w, sec.yG, true); N += r.0; M += r.1; }
                let a = jmax(yc2, p.y0);
                let b = jmin(yn, p.y1);
                if b > a { let r = int_ret(m, et, k, a, b, p.w, sec.yG, false); N += r.0; M += r.1; }
            }
        }
    }
    for b in bars {
        let s = sigs(m, et - k * b.y);
        N += b.a * s; M += b.a * s * (sec.yG - b.y);
    }
    NM { N, M }
}

#[derive(Debug, Clone, Serialize)]
pub struct PontoEnv { pub t: f64, pub N: f64, pub M: f64 }

pub fn areaBarra(phi: f64) -> f64 { std::f64::consts::PI * (phi / 10.0).powf(2.0) / 4.0 }

// ---------- seção do pilar no plano (polígono ou círculo), com o centroide na origem ----------
type P2 = [f64; 2];

#[derive(Debug, Clone, Serialize)]
pub struct SecaoPilar {
    pub tipo: String, pub hx: f64, pub hy: f64, pub D: f64, pub t: f64, pub bMin: f64, pub Ac: f64, pub Ix: f64, pub Iy: f64, pub ix: f64, pub iy: f64,
    pub imin: f64, pub cx: f64, pub cy: f64, pub poly: Option<Vec<P2>>,
}
impl SecaoPilar {
    fn assimetrica(&self) -> bool { self.tipo == "L" || self.tipo == "T" }
}

/// hx é a largura (eixo x) e hy a altura (eixo y). Mx é o momento no plano de hy e My no plano de hx; positivo comprime o lado +y ou +x.
pub fn secaoPilar(lc: &Lance) -> SecaoPilar {
    let (hx, hy, t) = (lc.hx, lc.hy, lc.t);
    if lc.secao == "C" {
        let D = lc.D;
        let I = std::f64::consts::PI * D.powf(4.0) / 64.0;
        return SecaoPilar { tipo: "C".into(), hx: D, hy: D, D, t: D, bMin: D, Ac: std::f64::consts::PI * D * D / 4.0, Ix: I, Iy: I, ix: D / 4.0, iy: D / 4.0, imin: D / 4.0, cx: D / 2.0, cy: D / 2.0, poly: None };
    }
    let P: Vec<P2> = match lc.secao.as_str() {
        "L" => vec![[0.0, 0.0], [hx, 0.0], [hx, t], [t, t], [t, hy], [0.0, hy]],
        "T" => vec![[0.0, hy - t], [(hx - t) / 2.0, hy - t], [(hx - t) / 2.0, 0.0], [(hx + t) / 2.0, 0.0], [(hx + t) / 2.0, hy - t], [hx, hy - t], [hx, hy], [0.0, hy]],
        _ => vec![[0.0, 0.0], [hx, 0.0], [hx, hy], [0.0, hy]],
    };
    let (mut A, mut cx, mut cy, mut Ix, mut Iy, mut Ixy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let n = P.len();
    for i in 0..n {
        let (p, q) = (P[i], P[(i + 1) % n]);
        let c = p[0] * q[1] - q[0] * p[1];
        A += c; cx += (p[0] + q[0]) * c; cy += (p[1] + q[1]) * c;
        Ix += c * (p[1] * p[1] + p[1] * q[1] + q[1] * q[1]);
        Iy += c * (p[0] * p[0] + p[0] * q[0] + q[0] * q[0]);
        Ixy += c * (p[0] * q[1] + 2.0 * p[0] * p[1] + 2.0 * q[0] * q[1] + q[0] * p[1]);
    }
    A /= 2.0; cx /= 6.0 * A; cy /= 6.0 * A;
    Ix = Ix / 12.0 - A * cy * cy; Iy = Iy / 12.0 - A * cx * cx; Ixy = Ixy / 24.0 - A * cx * cy;
    let I2 = (Ix + Iy) / 2.0 - ((Ix - Iy) * (Ix - Iy) / 4.0 + Ixy * Ixy).sqrt(); // menor momento principal de inércia
    SecaoPilar { tipo: lc.secao.clone(), hx, hy, D: 0.0, t, bMin: if lc.secao == "R" { jmin(hx, hy) } else { t }, Ac: A, Ix, Iy, ix: (Ix / A).sqrt(), iy: (Iy / A).sqrt(),
                 imin: (I2 / A).sqrt(), cx, cy, poly: Some(P.iter().map(|v| [v[0] - cx, v[1] - cy]).collect()) }
}

/// Contorno deslocado de dl para dentro (seções ortogonais, vértices no sentido anti-horário).
pub fn contornoInterno(sp: &SecaoPilar, dl: f64) -> Option<Vec<P2>> {
    Some(contorno_interno(sp.poly.as_ref()?, dl))
}
pub fn contorno_interno(P: &[P2], dl: f64) -> Vec<P2> {
    let n = P.len();
    let L: Vec<[f64; 4]> = (0..n).map(|i| {
        let (p, q) = (P[i], P[(i + 1) % n]);
        let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
        let len = ex.hypot(ey);
        [p[0] - ey / len * dl, p[1] + ex / len * dl, ex / len, ey / len]
    }).collect();
    (0..n).map(|i| {
        let (a, b) = (L[(i + n - 1) % n], L[i]);
        let den = a[2] * b[3] - a[3] * b[2];
        let u = ((b[0] - a[0]) * b[3] - (b[1] - a[1]) * b[2]) / den;
        [a[0] + u * a[2], a[1] + u * a[3]]
    }).collect()
}
fn lados(P: &[P2]) -> Vec<f64> { (0..P.len()).map(|i| { let q = P[(i + 1) % P.len()]; (q[0] - P[i][0]).hypot(q[1] - P[i][1]) }).collect() }
fn perimetro_interno(sp: &SecaoPilar, dl: f64) -> f64 {
    match contornoInterno(sp, dl) { None => std::f64::consts::PI * (sp.D - 2.0 * dl), Some(P) => lados(&P).iter().sum() }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct BarraP { pub x: f64, pub y: f64, pub canto: bool }

/// Barras no perímetro interno: uma por vértice e o resto repartido pelos lados na proporção do comprimento.
pub fn disporBarras(sp: &SecaoPilar, n_total: usize, dl: f64) -> Vec<BarraP> {
    let pi = std::f64::consts::PI;
    let Some(P) = contornoInterno(sp, dl) else {
        let R = sp.D / 2.0 - dl;
        return (0..n_total).map(|i| { let an = 2.0 * pi * i as f64 / n_total as f64 + pi / 4.0; BarraP { x: R * an.cos(), y: R * an.sin(), canto: false } }).collect();
    };
    let ne = P.len();
    let lens = lados(&P);
    let per: f64 = lens.iter().sum();
    let mut al: Vec<i64> = lens.iter().map(|l| jmax(1.0, jround(n_total as f64 * l / per)) as i64).collect();
    let mut soma: i64 = al.iter().sum();
    let alvo = n_total as i64;
    let mut guarda = 0;
    while soma != alvo && guarda < 200 {
        guarda += 1;
        let (mut bi, mut melhor) = (0, -1e18);
        for i in 0..ne {
            let nota = if soma < alvo { lens[i] / al[i] as f64 } else if al[i] > 1 { -(lens[i] / (al[i] - 1) as f64) } else { -1e17 };
            if nota > melhor { melhor = nota; bi = i; }
        }
        if soma < alvo { al[bi] += 1; soma += 1; } else { if al[bi] <= 1 { break; } al[bi] -= 1; soma -= 1; }
    }
    let mut pts = Vec::new();
    for i in 0..ne {
        let (a, b) = (P[i], P[(i + 1) % ne]);
        for k in 0..al[i] { let f = k as f64 / al[i] as f64; pts.push(BarraP { x: a[0] + f * (b[0] - a[0]), y: a[1] + f * (b[1] - a[1]), canto: k == 0 }); }
    }
    pts
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Espac { pub min: f64, pub max: f64 }
fn espacamentos(bars: &[BarraP]) -> Espac {
    let (mut mn, mut mx) = (1e9, 0.0);
    let n = bars.len();
    for i in 0..n {
        let (a, b) = (bars[i], bars[(i + 1) % n]);
        let d = (b.x - a.x).hypot(b.y - a.y);
        if d > mx { mx = d; }
        for q in &bars[i + 1..] { let d = (q.x - a.x).hypot(q.y - a.y); if d < mn { mn = d; } }
    }
    Espac { min: mn, max: mx }
}
/// 18.2.4: cada canto do estribo segura, em cada face, até duas barras a no máximo 20φt dele; as outras pedem grampo suplementar.
fn barras_sem_apoio(bars: &[BarraP], phi_est: f64) -> Vec<usize> {
    let (lim, n) = (2.0 * phi_est + 1e-9, bars.len());
    if !bars.iter().any(|b| b.canto) { return vec![]; }
    let segura = |i: usize, frente: bool| -> bool {
        for k in 1..=3usize {
            let c = &bars[if frente { (i + k) % n } else { (i + 3 * n - k) % n }];
            if c.canto { return k <= 2 && (bars[i].x - c.x).hypot(bars[i].y - c.y) <= lim; }
        }
        false
    };
    (0..n).filter(|&i| !bars[i].canto && !segura(i, true) && !segura(i, false)).collect()
}

// ---------- resistência da seção em qualquer direção ----------
fn g8() -> &'static Gl {
    static G: OnceLock<Gl> = OnceLock::new();
    G.get_or_init(|| gl(8))
}
/// Fatia da seção: largura w0 + w1·u e momento transversal da largura s0 + s1·u + s2·u².
struct Fatia { a: f64, b: f64, w0: f64, w1: f64, s0: f64, s1: f64, s2: f64 }
/// Fatias da seção perpendiculares à direção (gx, gy) em que a compressão cresce. u: distância à fibra mais comprimida; v: eixo transversal.
struct Fatias { gx: f64, gy: f64, sl: Vec<Fatia>, u: Vec<f64>, v: Vec<f64>, sMax: f64, H: f64, R: Option<f64>, yt: f64 }

fn fatias(sp: &SecaoPilar, bars: &[BarraP], gx: f64, gy: f64) -> Fatias {
    let mut o = Fatias { gx, gy, sl: vec![], u: vec![], v: vec![], sMax: sp.D / 2.0, H: sp.D, R: None, yt: 0.0 };
    match &sp.poly {
        None => o.R = Some(sp.D / 2.0),
        Some(poly) => {
            let pr: Vec<P2> = poly.iter().map(|p| [gx * p[0] + gy * p[1], gx * p[1] - gy * p[0]]).collect();
            o.sMax = pr.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
            o.H = o.sMax - pr.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
            let q: Vec<P2> = pr.iter().map(|p| [o.sMax - p[0], p[1]]).collect();
            let mut us: Vec<f64> = q.iter().map(|p| p[0]).collect();
            us.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let n = q.len();
            for w in us.windows(2) {
                let (a, b) = (w[0], w[1]);
                if b - a < 1e-9 { continue; }
                let mid = (a + b) / 2.0;
                let mut cr: Vec<[f64; 3]> = Vec::new();
                for k in 0..n {
                    let (p1, p2) = (q[k], q[(k + 1) % n]);
                    if (p1[0] < mid) == (p2[0] < mid) { continue; }
                    let m1 = (p2[1] - p1[1]) / (p2[0] - p1[0]);
                    let c0 = p1[1] - m1 * p1[0];
                    cr.push([c0 + m1 * mid, c0, m1]);
                }
                cr.sort_by(|x, y| x[0].partial_cmp(&y[0]).unwrap());
                let mut f = Fatia { a, b, w0: 0.0, w1: 0.0, s0: 0.0, s1: 0.0, s2: 0.0 };
                for par in cr.chunks_exact(2) {
                    let (A, B) = (par[0], par[1]);
                    f.w0 += B[1] - A[1]; f.w1 += B[2] - A[2];
                    f.s0 += (B[1] * B[1] - A[1] * A[1]) / 2.0; f.s1 += B[1] * B[2] - A[1] * A[2]; f.s2 += (B[2] * B[2] - A[2] * A[2]) / 2.0;
                }
                o.sl.push(f);
            }
        }
    }
    for b in bars {
        let u = o.sMax - (gx * b.x + gy * b.y);
        o.u.push(u); o.v.push(gx * b.y - gy * b.x);
        if u > o.yt { o.yt = u; }
    }
    o
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct NMxy { pub N: f64, pub Mx: f64, pub My: f64, pub th: f64 }

/// N (kN), Mx e My (kN·m) no estado de deformações t (ver `estado`); as1: área de uma barra (cm²).
fn esforcos_dir(o: &Fatias, as1: f64, m: &Materiais, t: f64) -> NMxy {
    let Estado { et, k } = estado(o.H, o.yt, m, t);
    let (mut N0, mut Ms, mut Mv) = (0.0, 0.0, 0.0);
    if et > 0.0 {
        let yn = if k > 0.0 { jmin(o.H, et / k) } else { o.H };
        let y2 = if k > 0.0 { (et - m.ec2) / k } else { o.H };
        let y2 = jmax(0.0, jmin(yn, y2));
        if let Some(R) = o.R {
            let r = int_circ(m, et, k, 0.0, y2, R, true); N0 += r.0; Ms += r.1;
            let r = int_circ(m, et, k, y2, yn, R, false); N0 += r.0; Ms += r.1;
        } else {
            let g = g8();
            for f in &o.sl {
                for r in 0..2 {
                    let a = jmax(f.a, if r == 1 { y2 } else { 0.0 });
                    let b = jmin(f.b, if r == 1 { yn } else { y2 });
                    let c = (b - a) / 2.0;
                    if c <= 0.0 { continue; }
                    for j in 0..8 {
                        let u = a + c + c * g.x[j];
                        let s = (if r == 1 { sigc(m, et - k * u) } else { m.sig0 }) * g.w[j] * c;
                        let F = s * (f.w0 + f.w1 * u);
                        N0 += F; Ms += F * (o.sMax - u); Mv += s * (f.s0 + (f.s1 + f.s2 * u) * u);
                    }
                }
            }
        }
    }
    for i in 0..o.u.len() { let F = as1 * sigs(m, et - k * o.u[i]); N0 += F; Ms += F * (o.sMax - o.u[i]); Mv += F * o.v[i]; }
    NMxy { N: N0, Mx: (Ms * o.gy + Mv * o.gx) / 100.0, My: (Ms * o.gx - Mv * o.gy) / 100.0, th: 0.0 }
}

/// Momentos resistentes com N = Nd e compressão crescendo no ângulo th; None se Nd sai da faixa que a seção resiste.
fn ponto_n(sp: &SecaoPilar, bars: &[BarraP], as1: f64, m: &Materiais, Nd: f64, th: f64) -> Option<NMxy> {
    let o = fatias(sp, bars, th.cos(), th.sin());
    let (mut a, mut b, mut lado) = (0.0, 3.0, 0);
    let mut r = esforcos_dir(&o, as1, m, 3.0);
    let (mut fa, mut fb) = (esforcos_dir(&o, as1, m, 0.0).N - Nd, r.N - Nd);
    if fa > 0.0 || fb < 0.0 { return None; }
    let tol = 1e-12 * jmax(1.0, fb - fa);
    for k in 0..60 { // secante protegida (Illinois), com bisseção a cada 4 passos
        let t = if k % 4 == 3 || fb == fa { (a + b) / 2.0 } else { b - fb * (b - a) / (fb - fa) };
        r = esforcos_dir(&o, as1, m, t);
        let f = r.N - Nd;
        if f.abs() <= tol || b - a < 1e-13 { break; }
        if f < 0.0 { a = t; fa = f; if lado == -1 { fb /= 2.0; } lado = -1; } else { b = t; fb = f; if lado == 1 { fa /= 2.0; } lado = 1; }
    }
    r.th = th;
    Some(r)
}

const NTH: usize = 24;
/// Curva Mx × My resistente para N = Nd.
pub struct Curva<'a> { sp: &'a SecaoPilar, bars: &'a [BarraP], as1: f64, m: &'a Materiais, Nd: f64, pub pts: Vec<NMxy> }

pub fn curvaMxMy<'a>(sp: &'a SecaoPilar, bars: &'a [BarraP], as1: f64, m: &'a Materiais, Nd: f64) -> Option<Curva<'a>> {
    let pts: Option<Vec<NMxy>> = (0..NTH).map(|i| ponto_n(sp, bars, as1, m, Nd, 2.0 * std::f64::consts::PI * i as f64 / NTH as f64)).collect();
    Some(Curva { sp, bars, as1, m, Nd, pts: pts? })
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Obliqua { pub eta: f64, pub MRd: f64 }
const FORA: Obliqua = Obliqua { eta: 99.0, MRd: 0.0 };

/// Momento resistente na direção (Mdx, Mdy): interseção do raio com a curva, refinada no ângulo. eta = Md/MRd (99: fora da curva).
pub fn resistenciaObliqua(cv: Option<&Curva>, Mdx: f64, Mdy: f64) -> Obliqua {
    let Md = Mdx.hypot(Mdy);
    let Some(cv) = cv else { return FORA };
    let (ux, uy) = if Md > 1e-9 { (Mdx / Md, Mdy / Md) } else { (1.0, 0.0) };
    let cruz = |p: &NMxy| p.Mx * uy - p.My * ux;
    let mut pos: Vec<f64> = Vec::new();
    for i in 0..NTH {
        let (a, b) = (cv.pts[i], cv.pts[(i + 1) % NTH]);
        let (mut ca, mut cb) = (cruz(&a), cruz(&b));
        if (ca > 0.0) == (cb > 0.0) { continue; }
        let mut ta = a.th;
        let mut tb = if i + 1 == NTH { 2.0 * std::f64::consts::PI } else { b.th };
        let tol = 1e-11 * jmax(1.0, jmax(ca.abs(), cb.abs()));
        let (mut lado, mut p) = (0, a);
        for k in 0..60 { // mesma busca de ponto_n, agora no ângulo
            let tm = if k % 4 == 3 || cb == ca { (ta + tb) / 2.0 } else { tb - cb * (tb - ta) / (cb - ca) };
            let Some(q) = ponto_n(cv.sp, cv.bars, cv.as1, cv.m, cv.Nd, tm) else { return FORA };
            p = q;
            let cp = cruz(&p);
            if cp.abs() <= tol || tb - ta < 1e-13 { break; }
            if (cp > 0.0) == (ca > 0.0) { ta = tm; ca = cp; if lado == -1 { cb /= 2.0; } lado = -1; } else { tb = tm; cb = cp; if lado == 1 { ca /= 2.0; } lado = 1; }
        }
        let r = p.Mx * ux + p.My * uy;
        if r > 0.0 { pos.push(r); }
    }
    if pos.is_empty() { return FORA; }
    let longe = pos.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let perto = pos.iter().copied().fold(f64::INFINITY, f64::min);
    if pos.len() > 1 && Md < perto - 1e-9 { return Obliqua { eta: 99.0, MRd: longe }; } // seção assimétrica com N alta: a curva não envolve a origem
    Obliqua { eta: Md / longe, MRd: longe }
}
/// Sentidos dos momentos a verificar: nas seções L e T a resistência muda com o sinal, e o momento mínimo pode ter qualquer sentido.
fn sentidos(sp: &SecaoPilar) -> &'static [(f64, f64)] {
    if sp.assimetrica() { &[(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] } else { &[(1.0, 1.0)] }
}

// ---------- entrada ----------
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Lance {
    pub nome: String, pub secao: String, pub vincx: String, pub vincy: String,
    #[serde(deserialize_with = "de_num")] pub hx: f64,
    #[serde(deserialize_with = "de_num")] pub hy: f64,
    #[serde(deserialize_with = "de_num")] pub D: f64,
    #[serde(deserialize_with = "de_num")] pub t: f64,
    #[serde(deserialize_with = "de_num")] pub L: f64,
    #[serde(deserialize_with = "de_num")] pub kx: f64,
    #[serde(deserialize_with = "de_num")] pub ky: f64,
    #[serde(deserialize_with = "de_num")] pub Nk_g: f64,
    #[serde(deserialize_with = "de_num")] pub Nk_q: f64,
    #[serde(deserialize_with = "de_num")] pub Mx_t: f64,
    #[serde(deserialize_with = "de_num")] pub Mx_b: f64,
    #[serde(deserialize_with = "de_num")] pub My_t: f64,
    #[serde(deserialize_with = "de_num")] pub My_b: f64,
    #[serde(deserialize_with = "de_num")] pub Mxq_t: f64,
    #[serde(deserialize_with = "de_num")] pub Mxq_b: f64,
    #[serde(deserialize_with = "de_num")] pub Myq_t: f64,
    #[serde(deserialize_with = "de_num")] pub Myq_b: f64,
    #[serde(deserialize_with = "de_num")] pub phi_adot: f64,
}
impl Default for Lance {
    fn default() -> Self {
        let x = nan();
        Lance { nome: String::new(), secao: String::new(), vincx: String::new(), vincy: String::new(), hx: x, hy: x, D: x, t: x, L: x, kx: x, ky: x, Nk_g: x, Nk_q: x,
                Mx_t: x, Mx_b: x, My_t: x, My_b: x, Mxq_t: x, Mxq_b: x, Myq_t: x, Myq_b: x, phi_adot: x }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EntConsolo {
    #[serde(deserialize_with = "de_num")] pub Vk: f64,
    #[serde(deserialize_with = "de_num")] pub Hk: f64,
    #[serde(deserialize_with = "de_num")] pub a: f64,
    #[serde(deserialize_with = "de_num")] pub h: f64,
    #[serde(deserialize_with = "de_num")] pub b: f64,
}
impl Default for EntConsolo { fn default() -> Self { EntConsolo { Vk: nan(), Hk: nan(), a: nan(), h: nan(), b: nan() } } }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EntCortante {
    #[serde(deserialize_with = "de_num")] pub Vx: f64,
    #[serde(deserialize_with = "de_num")] pub Vy: f64,
}
impl Default for EntCortante { fn default() -> Self { EntCortante { Vx: nan(), Vy: nan() } } }

/// Entrada de `calcular`, montada dos dados da tela.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Entrada {
    #[serde(deserialize_with = "de_num")] pub fck: f64,
    #[serde(deserialize_with = "de_num")] pub fyk: f64,
    #[serde(deserialize_with = "de_num")] pub gc: f64,
    #[serde(deserialize_with = "de_num")] pub gs: f64,
    #[serde(deserialize_with = "de_num")] pub gpp: f64,
    #[serde(deserialize_with = "de_num")] pub gg: f64,
    #[serde(deserialize_with = "de_num")] pub gq: f64,
    #[serde(deserialize_with = "de_num")] pub gfav: f64,
    pub caa: Value,
    #[serde(deserialize_with = "de_num")] pub cob: f64,
    #[serde(deserialize_with = "de_num")] pub dl: f64,
    #[serde(deserialize_with = "de_num")] pub dagg: f64,
    #[serde(deserialize_with = "de_num")] pub phiFl: f64,
    pub pp: bool, pub metodo: String, pub arranque: bool, pub grampos: bool,
    pub consolo: Option<EntConsolo>, pub cortante: Option<EntCortante>,
    pub trrf: Value, pub faces: String,
    #[serde(deserialize_with = "de_num")] pub mfi: f64,
    pub lanceConsolo: usize,
    pub lances: Vec<Lance>,
}
impl Default for Entrada {
    fn default() -> Self {
        let x = nan();
        Entrada { fck: x, fyk: x, gc: x, gs: x, gpp: x, gg: x, gq: x, gfav: x, caa: Value::Null, cob: x, dl: x, dagg: x, phiFl: x, pp: false, metodo: String::new(), arranque: false, grampos: false,
                  consolo: None, cortante: None, trrf: Value::Null, faces: String::new(), mfi: x, lanceConsolo: 0, lances: vec![] }
    }
}
impl Entrada {
    fn tem_trrf(&self) -> bool { let t = crate::js::number(&self.trrf); t.is_finite() && t != 0.0 }
}

// ---------- combinações e efeitos locais de 2ª ordem ----------
/// Coeficientes (γ do peso próprio, da permanente e da variável) da combinação escolhida; `None` = personalizada. O γ favorável é 1.
pub fn gamas(comb: &str) -> Option<(f64, f64, f64)> {
    let c = |regra: &str, tipo: &str| N::coef_agrupada(regra, tipo).map(|(g, q)| (g, g, q));
    match comb { "agrupada" => c("nbr6118", "normal"), "agrupada8681" => c("nbr8681", "normal"), "separada" => Some((1.35, 1.5, 1.5)), "especial" => c("nbr8681", "especial"), "excepcional" => c("nbr8681", "excepcional"), _ => None }
}
const PSI2_FLU: f64 = 0.3;
const LIM_LAMBDA: f64 = 90.0;
const MAX_LANCES: usize = 20;
const VINCULOS: [&str; 3] = ["biapoiado", "transversal", "balanco"];

#[derive(Debug, Clone, Serialize)]
pub struct Direcao {
    pub MA: f64, pub MB: f64, pub e1min: f64, pub M1min: f64, pub M1A: f64, pub abaixo: bool, pub ab: f64, pub e1: f64, pub lam: f64, pub lam1: f64, pub le: f64, pub h: f64,
    pub metodo: String, pub segunda: bool, pub M1C: f64, pub invr: f64, pub e2: f64, pub M2: f64, pub kappa: Option<f64>, pub ecc: f64, pub Mflu: f64, pub Md: f64,
}
struct ParamsDir<'a> { Mt: f64, Mb: f64, h: f64, le: f64, lam: f64, vinc: &'a str, Nd: f64, nu: f64, metodo: &'a str, phiFl: f64, Nsg: f64, Msg: f64, Eci: f64, I: f64 }

/// Uma direção (15.8). Mt e Mb: momentos de cálculo no topo e na base; h na direção do momento; lam = ℓe/i.
fn direcao(p: &ParamsDir) -> Direcao {
    let MA = jmax(p.Mt.abs(), p.Mb.abs());
    let MB = jmin(p.Mt.abs(), p.Mb.abs()) * if p.Mt * p.Mb >= 0.0 { 1.0 } else { -1.0 };
    let Np = jmax(0.0, p.Nd);
    let e1min = 1.5 + 0.03 * p.h;
    let M1min = Np * e1min / 100.0;
    let M1A = jmax(MA, M1min);
    let abaixo = MA < M1min;
    let ab = if abaixo || p.vinc != "biapoiado" { 1.0 } else { jmin(1.0, jmax(0.4, 0.6 + 0.4 * if MA > 1e-9 { MB / MA } else { 0.0 })) };
    let e1 = if p.Nd > 1e-6 { MA * 100.0 / p.Nd } else { 0.0 };
    let lam1 = jmin(90.0, jmax(35.0, (25.0 + 12.5 * e1 / p.h) / ab));
    // M1C: 1ª ordem somada à 2ª, αb·M1d,A sem ficar abaixo do mínimo (11.3.3.4.3)
    let mut o = Direcao { MA, MB, e1min, M1min, M1A, abaixo, ab, e1, lam: p.lam, lam1, le: p.le, h: p.h, metodo: p.metodo.into(), segunda: p.lam > lam1 && p.Nd > 0.0,
                          M1C: jmax(ab * M1A, M1min), invr: 0.0, e2: 0.0, M2: 0.0, kappa: None, ecc: 0.0, Mflu: 0.0, Md: 0.0 };
    o.invr = jmin(0.005 / p.h, 0.005 / (p.h * jmax(0.01, p.nu + 0.5))); // 15.8.3.3.2
    if o.segunda && p.metodo == "rigidez" { // 15.8.3.3.3 (M em kN·cm)
        let M1c = o.M1C * 100.0;
        let a = 5.0 * p.h;
        let bb = p.h * p.h * p.Nd - p.Nd * p.le * p.le / 320.0 - 5.0 * p.h * M1c;
        let c = -p.Nd * p.h * p.h * M1c;
        let Mc = (-bb + (bb * bb - 4.0 * a * c).sqrt()) / (2.0 * a);
        o.kappa = Some(32.0 * (1.0 + 5.0 * Mc / (p.h * p.Nd)) * p.nu);
        o.M2 = Mc / 100.0 - o.M1C;
    } else if o.segunda { o.e2 = p.le * p.le / 10.0 * o.invr; o.M2 = Np * o.e2 / 100.0; }
    if p.lam > LIM_LAMBDA && p.Nd > 0.0 { // fluência (15.8.4), só estimativa
        let Ne = 10.0 * p.Eci * p.I / (p.le * p.le);
        let raz = jmin(3.0, jmax(0.0, p.phiFl * p.Nsg / jmax(1.0, Ne - p.Nsg)));
        o.ecc = (p.Msg * 100.0 / p.Nsg + p.le / 300.0) * (raz.exp() - 1.0);
        o.Mflu = p.Nd * o.ecc / 100.0;
    }
    o.Md = if p.Nd > 0.0 { jmax(M1A, o.M1C + o.M2 + o.Mflu) } else { MA };
    o
}

#[derive(Debug, Clone, Serialize)]
pub struct Combo { pub modo: &'static str, pub Nd: f64, pub nu: f64, pub dx: Direcao, pub dy: Direcao }

fn combinar(i: &Entrada, m: &Materiais, lc: &Lance, sp: &SecaoPilar, gn: f64, pp: f64, modo: &'static str) -> Combo {
    let mx = modo == "max";
    let (gp, gg) = if mx { (i.gpp, i.gg) } else { (i.gfav, i.gfav) };
    let gq = i.gq;
    let Nd = (gp * pp + gg * lc.Nk_g + if mx { gq * lc.Nk_q } else { 0.0 }) * gn;
    let M = |g: f64, q: f64| (gg * g + gq * q) * gn;
    let nu = Nd / (sp.Ac * m.fcdc);
    let Nsg = jmax(1.0, pp + lc.Nk_g + PSI2_FLU * lc.Nk_q);
    let Msg = [lc.Mx_t, lc.Mx_b, lc.My_t, lc.My_b].iter().fold(0.0, |a, v| jmax(a, v.abs()));
    let Eci = N::eci(m.fck, 1.0) / 10.0;
    let dir = |Mt: f64, Mb: f64, h: f64, kv: f64, r: f64, I: f64, vinc: &str| direcao(&ParamsDir { Mt, Mb, h, le: kv * lc.L, lam: kv * lc.L / r, vinc, Nd, nu,
        metodo: if sp.tipo == "R" { &i.metodo } else { "curvatura" }, phiFl: i.phiFl, Nsg, Msg, Eci, I });
    Combo { modo, Nd, nu, dx: dir(M(lc.Mx_t, lc.Mxq_t), M(lc.Mx_b, lc.Mxq_b), sp.hy, lc.kx, sp.ix, sp.Ix, &lc.vincx),
            dy: dir(M(lc.My_t, lc.Myq_t), M(lc.My_b, lc.Myq_b), sp.hx, lc.ky, sp.iy, sp.Iy, &lc.vincy) }
}

// ---------- validação ----------
fn br(v: f64) -> String { let x = jround(v * 1000.0) / 1000.0; format!("{}", if x == 0.0 { 0.0 } else { x }).replace('.', ",") }
fn nome_lance(l: &Lance, k: usize) -> String { if l.nome.is_empty() { (k + 1).to_string() } else { l.nome.clone() } }

pub fn validar(i: &Entrada) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    fn faixa(e: &mut Vec<String>, n: &str, v: f64, a: f64, b: f64, u: &str) {
        if !isnum(v) { e.push(format!("{n}: número inválido.")); }
        else if v < a || v > b { e.push(format!("{n} de {}{}{u} fora da faixa aceita ({} a {}).", br(v), if u.is_empty() { "" } else { " " }, br(a), br(b))); }
    }
    faixa(&mut e, "fck", i.fck, 20.0, 90.0, "MPa"); faixa(&mut e, "fyk", i.fyk, 250.0, 600.0, "MPa"); faixa(&mut e, "γc", i.gc, 1.0, 1.6, ""); faixa(&mut e, "γs", i.gs, 1.0, 1.3, "");
    faixa(&mut e, "γ do peso próprio", i.gpp, 0.8, 1.6, ""); faixa(&mut e, "γg", i.gg, 0.8, 1.6, ""); faixa(&mut e, "γq", i.gq, 0.8, 1.8, ""); faixa(&mut e, "γg favorável", i.gfav, 0.8, 1.2, "");
    faixa(&mut e, "Cobrimento", i.cob, 1.5, 8.0, "cm");
    if i.dl != 0.0 { faixa(&mut e, "d'", i.dl, 2.0, 12.0, "cm"); }
    faixa(&mut e, "Agregado", i.dagg, 5.0, 40.0, "mm"); faixa(&mut e, "φ de fluência", i.phiFl, 0.0, 5.0, "");
    if N::caa_num(&i.caa).is_none() { e.push("Classe de agressividade inválida.".into()); }
    if i.metodo != "curvatura" && i.metodo != "rigidez" { e.push("Método de 2ª ordem inválido.".into()); }
    if i.lances.is_empty() || i.lances.len() > MAX_LANCES { e.push(format!("O pilar precisa ter de 1 a {MAX_LANCES} lances.")); return e; }
    for (k, l) in i.lances.iter().enumerate() {
        let q = format!("Lance {}, ", nome_lance(l, k));
        if !["R", "C", "L", "T"].contains(&l.secao.as_str()) { e.push(format!("{q}seção inválida.")); continue; }
        faixa(&mut e, &format!("{q}altura"), l.L, 50.0, 2000.0, "cm"); faixa(&mut e, &format!("{q}kx"), l.kx, 0.3, 2.5, ""); faixa(&mut e, &format!("{q}ky"), l.ky, 0.3, 2.5, "");
        if l.secao == "C" { faixa(&mut e, &format!("{q}diâmetro"), l.D, 14.0, 300.0, "cm"); }
        else {
            faixa(&mut e, &format!("{q}hx"), l.hx, 10.0, 300.0, "cm"); faixa(&mut e, &format!("{q}hy"), l.hy, 10.0, 300.0, "cm");
            if l.secao != "R" {
                faixa(&mut e, &format!("{q}espessura t"), l.t, 10.0, 100.0, "cm");
                if l.t >= jmin(l.hx, l.hy) { e.push(format!("{q}a espessura t deve ser menor que hx e hy.")); }
                else if l.t < 2.0 * if i.dl != 0.0 && !i.dl.is_nan() { i.dl } else { i.cob + 1.0 } { e.push(format!("{q}a espessura t não comporta barras nas duas faces.")); }
            }
        }
        for (f, v) in [("Nk_g", l.Nk_g), ("Nk_q", l.Nk_q), ("Mx_t", l.Mx_t), ("Mx_b", l.Mx_b), ("My_t", l.My_t), ("My_b", l.My_b), ("Mxq_t", l.Mxq_t), ("Mxq_b", l.Mxq_b), ("Myq_t", l.Myq_t), ("Myq_b", l.Myq_b)] {
            if !isnum(v) { e.push(format!("{q}esforço {f} inválido.")); }
        }
        for (v, x) in [(&l.vincx, "x"), (&l.vincy, "y")] { if !VINCULOS.contains(&v.as_str()) { e.push(format!("{q}vinculação em {x} inválida.")); } }
        if l.phi_adot != 0.0 && !PHI.contains(&l.phi_adot) { e.push(format!("{q}bitola adotada inválida.")); }
    }
    if let Some(c) = &i.consolo {
        faixa(&mut e, "Consolo, V", c.Vk, 0.01, 100000.0, "kN"); faixa(&mut e, "Consolo, H", c.Hk, 0.0, 100000.0, "kN"); faixa(&mut e, "Consolo, a", c.a, 1.0, 300.0, "cm");
        faixa(&mut e, "Consolo, h", c.h, 15.0, 400.0, "cm"); faixa(&mut e, "Consolo, b", c.b, 10.0, 300.0, "cm");
    }
    if let Some(c) = &i.cortante { faixa(&mut e, "Cortante Vx", c.Vx, -100000.0, 100000.0, "kN"); faixa(&mut e, "Cortante Vy", c.Vy, -100000.0, 100000.0, "kN"); }
    if i.tem_trrf() && i.faces == "multi" { faixa(&mut e, "μfi", i.mfi, 0.0, 1.5, ""); }
    e
}

// ---------- dimensionamento de um lance ----------
fn livre_minimo(phi: f64, dagg: f64) -> f64 { jmax(jmax(2.0, phi / 10.0), 1.2 * dagg / 10.0) }
fn d_linha(i: &Entrada, phi: f64, est: f64) -> f64 { if i.dl > 0.0 { i.dl } else { i.cob + est / 10.0 + phi / 20.0 } }

#[derive(Debug, Clone, Serialize)]
pub struct Det { pub modo: &'static str, pub eta: f64, pub MRd: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Arranjo {
    pub phi: f64, pub n: usize, pub a: f64, pub As: f64, pub est: f64, pub dl: f64, pub bars: Vec<BarraP>,
    #[serde(skip_serializing_if = "Option::is_none")] pub motivo: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")] pub semArranjo: Option<bool>,
    pub esp: Espac, pub eta: f64, pub det: Vec<Det>, pub ok: bool,
}

struct Contexto { sp: SecaoPilar, gn: f64, pp: f64, combos: Vec<Combo>, AsMin: f64, AsMax: f64 }

/// Arranjo (phi, n) que cumpre as regras de detalhamento, ou o motivo por que não serve.
fn arranjo(i: &Entrada, c: &Contexto, phi: f64, n: usize, est_min: f64) -> Result<Arranjo, &'static str> {
    let sp = &c.sp;
    let est = ESTRIBOS.iter().copied().find(|s| *s >= jmax(jmax(5.0, phi / 4.0), est_min) - 1e-9).unwrap_or(12.5);
    let dl = d_linha(i, phi, est);
    let a = areaBarra(phi);
    let As = n as f64 * a;
    if phi > sp.bMin * 10.0 / 8.0 + 1e-9 { return Err("bitola"); }
    if dl < i.cob + est / 10.0 + phi / 20.0 - 1e-9 { return Err("dlinha"); }
    if As < c.AsMin - 1e-9 { return Err("minima"); }
    if As > c.AsMax + 1e-9 { return Err("maxima"); }
    let bars = disporBarras(sp, n, dl);
    if bars.len() != n { return Err("cantos"); }
    let esp = espacamentos(&bars);
    if esp.min - phi / 10.0 < livre_minimo(phi, i.dagg) - 1e-9 { return Err("livre"); }
    if esp.max > jmin(40.0, 2.0 * sp.bMin) + 1e-9 { return Err("afastadas"); }
    Ok(Arranjo { phi, n, a, As, est, dl, bars, motivo: Some(""), semArranjo: None, esp, eta: 0.0, det: vec![], ok: false })
}
/// eta do arranjo: a maior relação Md/MRd das combinações e dos sentidos do momento.
fn verificar_arranjo(c: &Contexto, o: &mut Arranjo, m: &Materiais) {
    let mut eta = 0.0;
    o.det.clear();
    for cb in &c.combos {
        let cv = curvaMxMy(&c.sp, &o.bars, o.a, m, cb.Nd);
        let mut pior = Obliqua { eta: -1.0, MRd: 0.0 };
        for s in sentidos(&c.sp) { let r = resistenciaObliqua(cv.as_ref(), s.0 * cb.dx.Md, s.1 * cb.dy.Md); if r.eta > pior.eta { pior = r; } }
        o.det.push(Det { modo: cb.modo, eta: pior.eta, MRd: pior.MRd });
        if pior.eta > eta { eta = pior.eta; }
    }
    o.eta = eta; o.ok = eta <= 1.0 + 1e-9;
}
fn passo_n(sp: &SecaoPilar) -> usize { if sp.tipo == "C" { 1 } else { 2 } }
fn minimo_n(sp: &SecaoPilar) -> usize { match &sp.poly { None => 6, Some(p) => p.len().max(4) } }
const MAX_BARRAS: usize = 32;

fn contexto(i: &Entrada, m: &Materiais, lc: &Lance) -> Contexto {
    let sp = secaoPilar(lc);
    let gn = if sp.bMin >= 19.0 { 1.0 } else { 1.95 - 0.05 * sp.bMin }; // Tabela 13.1
    let pp = if i.pp { 25.0 * (sp.Ac / 10000.0) * (lc.L / 100.0) } else { 0.0 };
    let combos = vec![combinar(i, m, lc, &sp, gn, pp, "max"), combinar(i, m, lc, &sp, gn, pp, "min")];
    Contexto { AsMin: jmax(0.15 * jmax(0.0, combos[0].Nd) / m.fyd, 0.004 * sp.Ac), AsMax: 0.04 * sp.Ac, sp, gn, pp, combos }
}
fn menor_arranjo(i: &Entrada, m: &Materiais, c: &Contexto, phis: &[f64], est_min: f64) -> Option<Arranjo> {
    let mut cands: Vec<Arranjo> = Vec::new();
    for &phi in phis { for n in (minimo_n(&c.sp)..=MAX_BARRAS).step_by(passo_n(&c.sp)) { if let Ok(o) = arranjo(i, c, phi, n, est_min) { cands.push(o); } } }
    cands.sort_by(|a, b| a.As.partial_cmp(&b.As).unwrap().then(a.n.cmp(&b.n)));
    let mut melhor: Option<Arranjo> = None;
    for mut v in cands {
        verificar_arranjo(c, &mut v, m);
        if v.ok { return Some(v); }
        if melhor.as_ref().is_none_or(|b| v.eta < b.eta) { melhor = Some(v); }
    }
    melhor
}

#[derive(Debug, Clone, Serialize)]
pub struct Opcao { pub phi: f64, pub ok: bool, pub n: Option<usize>, pub As: Option<f64>, pub eta: Option<f64>, pub motivo: &'static str }

/// Menor arranjo de cada bitola no lance k, para a tabela de escolha.
pub fn opcoes(i: &Entrada, k: usize) -> Vec<Opcao> {
    let m = materiais(i.fck, i.fyk, i.gc, i.gs);
    let c = contexto(i, &m, &i.lances[k]);
    PHI.iter().map(|&phi| {
        if let Some(o) = menor_arranjo(i, &m, &c, &[phi], 0.0) { return Opcao { phi, ok: o.ok, n: Some(o.n), As: Some(o.As), eta: Some(o.eta), motivo: if o.ok { "" } else { "não resiste" } }; }
        let motivo = match arranjo(i, &c, phi, minimo_n(&c.sp), 0.0) {
            Err("bitola") => "Ø > 1/8 da menor dimensão",
            Err("dlinha") => "não cabe no d' informado",
            _ => if areaBarra(phi) * minimo_n(&c.sp) as f64 > c.AsMax { "As > 4 % de Ac" } else { "barras não cabem" },
        };
        Opcao { phi, ok: false, n: None, As: None, eta: None, motivo }
    }).collect()
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct CortDir { pub Vd: f64, pub VRd2: f64, pub Vc: f64, pub req: f64 }
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Cortante { pub x: CortDir, pub y: CortDir, pub req: f64 }

/// Cortante, só triagem: modelo I, sem o ganho da compressão.
fn cortante_lance(i: &Entrada, ct: &EntCortante, m: &Materiais, c: &Contexto, dl: f64) -> Cortante {
    let sp = &c.sp;
    let gv = jmax(i.gg, i.gq) * c.gn;
    let fctd = 0.7 * N::fctm(i.fck) / i.gc / 10.0;
    let av2 = 1.0 - i.fck / 250.0;
    let fywd = jmin(m.fyd, 43.5);
    let rho = 0.2 * N::fctm(i.fck) / i.fyk;
    let um = |V: f64, bw: f64, h: f64| { let d = h - dl; let Vd = V.abs() * gv; let Vc = 0.6 * fctd * bw * d;
        CortDir { Vd, VRd2: 0.27 * av2 * m.fcdc * bw * d, Vc, req: jmax(rho * bw, (Vd - Vc) / (0.9 * d * fywd)) } };
    let (x, y) = (um(ct.Vx, sp.hy, sp.hx), um(ct.Vy, sp.hx, sp.hy));
    Cortante { x, y, req: jmax(x.req, y.req) }
}

#[derive(Debug, Clone, Serialize)]
pub struct ResLance {
    pub idx: usize, pub lc: Lance, pub sp: SecaoPilar, pub gn: f64, pub pp: f64, pub combos: Vec<Combo>, pub Nd: f64, pub NdMin: f64, pub nu: f64, pub lam: f64, pub AsMin: f64, pub AsMax: f64,
    pub sol: Arranjo, pub rho: f64, pub MRdx: f64, pub MRdy: f64, pub phiEst: f64, pub sEst: f64, pub sMax: f64, pub grampos: Vec<usize>, pub cort: Option<Cortante>, pub eta1: f64, pub fbd: f64,
    pub lb: f64, pub lbnec: f64, pub l0t: f64, pub parede: bool, pub nEst: f64, pub arranque: f64, pub incendio: Option<X::ResPilar>,
}
const ALFA_0T: f64 = 1.8; // metade das barras emendada na mesma seção

fn calcular_lance(i: &Entrada, m: &Materiais, lc: &Lance, idx: usize) -> ResLance {
    let c = contexto(i, m, lc);
    let sp = &c.sp;
    let mut est_min = 0.0;
    let adot = [lc.phi_adot];
    let phis: &[f64] = if lc.phi_adot > 0.0 { &adot } else { &PHI };
    let mut volta = 0;
    let (o, cort, sMax, mut phiEst, mut sEst) = loop {
        let o = menor_arranjo(i, m, &c, phis, est_min).unwrap_or_else(|| { // nenhum arranjo cabe: mostra o mínimo de barras, reprovado
            let fp = if lc.phi_adot > 0.0 { lc.phi_adot } else { 10.0 };
            let (n, a, est) = (minimo_n(sp), areaBarra(fp), jmax(5.0, est_min));
            let dl = d_linha(i, fp, est);
            let bars = disporBarras(sp, n, dl);
            let mut o = Arranjo { phi: fp, n, a, As: n as f64 * a, est, dl, esp: espacamentos(&bars), bars, motivo: None, semArranjo: Some(true), eta: 0.0, det: vec![], ok: false };
            verificar_arranjo(&c, &mut o, m);
            o.ok = false;
            o
        });
        let cort = i.cortante.as_ref().map(|ct| cortante_lance(i, ct, m, &c, o.dl));
        let req = cort.map_or(0.0, |x| x.req);
        let sMax = jmin(jmin(20.0, sp.bMin), (if i.fyk <= 250.0 { 24.0 } else { 12.0 }) * o.phi / 10.0); // 18.4.3
        let mut achou = None;
        'e: for &g in ESTRIBOS.iter() {
            if g < o.est - 1e-9 { continue; }
            let mut s = (sMax / 2.5).floor() * 2.5;
            while s >= 5.0 {
                if 2.0 * areaBarra(g) / s >= req - 1e-9 { achou = Some((g, s)); break 'e; }
                s -= if s > 10.0 { 2.5 } else { 1.0 };
            }
        }
        let (g, s) = achou.unwrap_or((12.5, 5.0));
        volta += 1;
        if g <= o.est + 1e-9 || i.dl > 0.0 || volta >= 5 { break (o, cort, sMax, g, s); } // com d' automático, estribo maior muda d' e a armadura
        est_min = g;
    };
    let req = cort.map_or(0.0, |x| x.req);
    let mut gr = barras_sem_apoio(&o.bars, phiEst);
    if i.dl > 0.0 && !gr.is_empty() { // com d' folgado, um estribo mais grosso pode dispensar os grampos
        for &g in ESTRIBOS.iter() {
            if g <= phiEst || g > 10.0 || i.dl < i.cob + g / 10.0 + o.phi / 20.0 - 1e-9 { continue; }
            if barras_sem_apoio(&o.bars, g).is_empty() {
                phiEst = g; gr = vec![]; sEst = (sMax / 2.5).floor() * 2.5;
                while sEst > 5.0 && 2.0 * areaBarra(phiEst) / sEst < req - 1e-9 { sEst -= if sEst > 10.0 { 2.5 } else { 1.0 }; }
                break;
            }
        }
    }
    let cx = &c.combos[0];
    let raz = jmax(c.AsMin / o.As, jmin(1.0, o.eta));
    let an = N::ancoragem(o.phi, i.fck, i.fyk, i.gc, i.gs, "boa", None, None);
    let fi = o.phi / 10.0;
    let lb = an.lb;
    let lbnec = jmax(jmax(jmax(0.3 * lb, 10.0 * fi), 10.0), lb * jmin(1.0, raz)); // 9.4.2.4 e 9.4.2.5
    let l0t = jmax(jmax(jmax(0.3 * ALFA_0T * lb, 15.0 * fi), 20.0), ALFA_0T * lbnec); // 9.5.2
    let (MRdx, MRdy) = {
        let cv = curvaMxMy(sp, &o.bars, o.a, m, cx.Nd);
        (resistenciaObliqua(cv.as_ref(), 1.0, 0.0).MRd, resistenciaObliqua(cv.as_ref(), 0.0, 1.0).MRd)
    };
    let lam = jmax(jmax(cx.dx.lam, cx.dy.lam), if sp.tipo == "L" { jmax(lc.kx, lc.ky) * lc.L / sp.imin } else { 0.0 });
    let L = jround(lc.L);
    ResLance { idx, lc: lc.clone(), gn: c.gn, pp: c.pp, Nd: cx.Nd, NdMin: c.combos[1].Nd, nu: cx.nu, lam, AsMin: c.AsMin, AsMax: c.AsMax, rho: o.As / sp.Ac * 100.0, MRdx, MRdy, phiEst, sEst, sMax,
               grampos: gr, cort, eta1: an.eta1, fbd: an.fbd, lb, lbnec, l0t, parede: sp.tipo == "R" && jmax(sp.hx, sp.hy) > 5.0 * sp.bMin,
               nEst: (lc.L / sEst).ceil() + 1.0, arranque: if i.arranque { jround(lc.L + l0t) - L } else { 0.0 }, incendio: None, sol: o, combos: c.combos.clone(), sp: c.sp.clone() }
}

#[derive(Debug, Clone, Serialize)]
pub struct PontoMN { pub N: f64, pub M: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Diagramas { pub x: Vec<PontoMN>, pub y: Vec<PontoMN> }

/// Envoltórias M × N nos dois planos (kN e kN·m), para o gráfico.
pub fn diagramas(lr: &ResLance, m: &Materiais, npts: Option<usize>) -> Diagramas {
    let n = npts.unwrap_or(90);
    let f = |gx: f64, gy: f64, x: bool| { let o = fatias(&lr.sp, &lr.sol.bars, gx, gy);
        (0..=n).map(|j| { let r = esforcos_dir(&o, lr.sol.a, m, 3.0 * j as f64 / n as f64); PontoMN { N: r.N, M: if x { r.Mx } else { r.My } } }).collect() };
    Diagramas { x: f(0.0, 1.0, true), y: f(1.0, 0.0, false) }
}

// ---------- consolo (triagem) ----------
#[derive(Debug, Clone, Serialize)]
pub struct Consolo { pub a: f64, pub h: f64, pub b: f64, pub d: f64, pub Vd: f64, pub Hd: f64, pub ad: f64, pub tau: f64, pub tauLim: f64, pub AsTir: f64, pub AsHor: f64, pub phi: f64, pub n: f64 }

fn consolo_de(i: &Entrada, c: &EntConsolo, lr: &ResLance) -> Consolo {
    let gv = jmax(i.gg, i.gq);
    let (Vd, Hd, d) = (c.Vk * gv, c.Hk * gv, c.h - lr.sol.dl);
    let (fyd, mc) = (i.fyk / i.gs / 10.0, c.a < 0.5 * d);
    let As = jmax(jmax((Vd * (0.1 + c.a / d) + Hd) / fyd, if mc { (0.8 * Vd / 1.4 + Hd) / fyd } else { 0.0 }), N::rho_min_tab(i.fck) / 100.0 * (c.b * c.h));
    let phi = PHI.iter().copied().find(|p| 2.0 * areaBarra(*p) >= As).unwrap_or(32.0);
    Consolo { a: c.a, h: c.h, b: c.b, d, Vd, Hd, ad: c.a / d, tau: Vd / (c.b * d), tauLim: 0.27 * (1.0 - i.fck / 250.0) * i.fck / i.gc / 10.0, AsTir: As, AsHor: (if mc { 0.5 } else { 0.4 }) * As, phi, n: jmax(2.0, (As / areaBarra(phi)).ceil()) }
}

// ---------- quantitativo ----------
#[derive(Debug, Clone, Serialize)]
pub struct ItemQ { pub pos: String, pub tipo: &'static str, pub lance: String, pub desc: &'static str, pub phi: f64, pub q: f64, pub comp: f64, pub kg: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Posicao { pub pos: String, pub tipo: &'static str, pub desc: &'static str, pub phi: f64, pub comp: f64, pub q: f64, pub lances: Vec<String>, pub dobra: Value }
#[derive(Debug, Clone, Serialize)]
pub struct Quantitativo { pub itens: Vec<ItemQ>, pub posicoes: Vec<Posicao>, pub porBitola: Value, pub kg: f64, pub kgPerdas: f64, pub volume: f64, pub taxa: f64 }

/// Barras iguais em bitola, comprimento e dobra dividem a mesma posição, mesmo em lances diferentes.
fn quantificar(i: &Entrada, lances: &[ResLance], consolo: Option<&Consolo>, lk: usize) -> Quantitativo {
    let mut itens: Vec<ItemQ> = Vec::new();
    let mut pos: Vec<Posicao> = Vec::new();
    let mut chaves: Vec<String> = Vec::new();
    let f2 = |v: f64| to_fixed(v, 2);
    let mut reg = |tipo: &'static str, desc: &'static str, phi: f64, comp: f64, chave: String, dobra: Value, nome: &str, q: f64| {
        let k = format!("{tipo}|{phi}|{comp}|{chave}");
        let j = chaves.iter().position(|c| *c == k).unwrap_or_else(|| {
            chaves.push(k);
            pos.push(Posicao { pos: format!("N{}", pos.len() + 1), tipo, desc, phi, comp, q: 0.0, lances: vec![], dobra });
            pos.len() - 1
        });
        let p = &mut pos[j];
        p.q += q;
        if !p.lances.iter().any(|l| l == nome) { p.lances.push(nome.to_string()); }
        itens.push(ItemQ { pos: p.pos.clone(), tipo, lance: nome.to_string(), desc, phi, q, comp, kg: q * comp / 100.0 * N::massa_linear(phi) });
    };
    let reta = || json!({ "tipo": "reta" });
    for lr in lances {
        let (g, sp, nome) = (lr.phiEst, &lr.sp, lr.lc.nome.as_str()); // ganchos de 10φt
        reg("longitudinal", "Longitudinal", lr.sol.phi, jround(lr.lc.L), "reta".into(), reta(), nome, lr.sol.n as f64);
        if lr.arranque > 0.0 { reg("arranque", "Arranque (emenda)", lr.sol.phi, lr.arranque, "reta".into(), reta(), nome, lr.sol.n as f64); }
        let (b, h) = (sp.hx - 2.0 * i.cob, sp.hy - 2.0 * i.cob);
        reg("estribo", "Estribo", g, jround(perimetro_interno(sp, i.cob) + 2.0 * g), format!("{}{}x{}{}", sp.tipo, f2(b), f2(h), if sp.assimetrica() { format!("t{}", f2(sp.t)) } else { String::new() }),
            json!({ "tipo": "estribo", "secao": sp.tipo, "b": b, "h": h, "gancho": g, "poly": contornoInterno(sp, i.cob) }), nome, lr.nEst);
        if i.grampos && !lr.grampos.is_empty() {
            let tr = jmin(sp.hx, sp.hy) - 2.0 * i.cob;
            reg("grampo", "Grampo suplementar", g, jround(tr + 2.0 * g), f2(tr), json!({ "tipo": "grampo", "trecho": tr, "gancho": g }), nome, lr.grampos.len() as f64 * lr.nEst);
        }
    }
    if let Some(c) = consolo {
        let lr = &lances[lk];
        let tc = c.b - 2.0 * i.cob;
        reg("tirante", "Tirante do consolo", c.phi, jround(c.a + lr.sp.hx), f2(c.a), json!({ "tipo": "tirante", "a": c.a, "hx": lr.sp.hx }), &lr.lc.nome, c.n);
        reg("consoloEstribo", "Estribo horizontal do consolo", lr.phiEst, jround(2.0 * tc + 2.0 * lr.phiEst), f2(tc), json!({ "tipo": "consoloEstribo", "trecho": tc, "gancho": lr.phiEst }), &lr.lc.nome,
            jmax(2.0, (c.AsHor / (2.0 * areaBarra(lr.phiEst))).ceil()));
    }
    let t = N::quantitativo(&itens.iter().map(|x| N::ItemQuant { phi: x.phi, n: x.q, comp: x.comp / 100.0 }).collect::<Vec<_>>(), None);
    let volume = lances.iter().fold(0.0, |s, l| s + l.sp.Ac / 1e4 * l.lc.L / 100.0);
    let (kg, kgPerdas) = (t["massa"].as_f64().unwrap_or(f64::NAN), t["massaComPerdas"].as_f64().unwrap_or(f64::NAN));
    Quantitativo { itens, posicoes: pos, porBitola: t["linhas"].clone(), kg, kgPerdas, volume, taxa: kgPerdas / volume }
}

// ---------- incêndio ----------
fn incendio(i: &Entrada, lr: &ResLance) -> Option<X::ResPilar> {
    if !i.tem_trrf() { return None; }
    let (sp, lc) = (&lr.sp, &lr.lc);
    let Nk = jmax(1e-6, lr.pp + lc.Nk_g + lc.Nk_q);
    let mk = [lc.Mx_t + lc.Mxq_t, lc.Mx_b + lc.Mxq_b, lc.My_t + lc.Myq_t, lc.My_b + lc.Myq_b].iter().fold(0.0, |a, v| jmax(a, v.abs()));
    let r = sp.tipo == "R";
    X::verificarPilar(&X::EntradaPilar { trrf: Some(i.trrf.clone()), faces: Some(i.faces.clone()), circ: Some(json!(sp.tipo == "C")), b_mm: (if r { sp.hx } else { sp.t }) * 10.0,
        h_mm: (if r { sp.hy } else { jmax(sp.hx, sp.hy) }) * 10.0, D_mm: sp.D * 10.0, c1_mm: i.cob * 10.0 + lr.phiEst + lr.sol.phi / 2.0, le_fi_m: jmax(lc.kx, lc.ky) * lc.L / 100.0, m_fi: i.mfi,
        n_barras: lr.sol.n as f64, rho: lr.sol.As / sp.Ac, Ac_mm2: sp.Ac * 100.0, e1_mm: jmax(mk / Nk * 1000.0, 15.0 + 0.3 * (if sp.tipo == "C" { sp.D } else { jmax(sp.hx, sp.hy) })) })
}

// ---------- verificações ----------
#[derive(Debug, Clone, Serialize)]
pub struct VerifLance { #[serde(flatten)] pub v: N::Verificacao, pub lance: String, pub idx: i64 }

/// Vírgula decimal nos números de um texto.
fn virgulas(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    (0..c.len()).map(|k| if c[k] == '.' && k > 0 && k + 1 < c.len() && c[k - 1].is_ascii_digit() && c[k + 1].is_ascii_digit() { ',' } else { c[k] }).collect()
}

fn verificar(i: &Entrada, lances: &[ResLance], consolo: Option<&Consolo>) -> (Vec<VerifLance>, Vec<String>, String) {
    let mut L: Vec<VerifLance> = Vec::new();
    let mut pend: Vec<String> = Vec::new();
    let mut add = |id: &str, nome: &str, item: &str, valor: f64, limite: f64, un: &str, sentido: &str, forcar: &'static str, lance: Option<&ResLance>| {
        let mut v = N::verificacao(id, nome, Some(valor), Some(limite), sentido, item, un);
        if !forcar.is_empty() && v.status == "Atende" { v.status = forcar; }
        L.push(VerifLance { v, lance: lance.map_or(String::new(), |l| l.lc.nome.clone()), idx: lance.map_or(-1, |l| if l.lc.nome.is_empty() { -1 } else { l.idx as i64 }) });
    };
    for lr in lances {
        let (sp, o, q) = (&lr.sp, &lr.sol, &lr.lc.nome);
        let mut ad = |id: &str, nome: &str, item: &str, v: f64, l: f64, un: &str, s: &str, f: &'static str| add(id, nome, item, v, l, un, s, f, Some(lr));
        ad("bmin", "Menor dimensão", "13.2.3", sp.bMin, 14.0, "cm", ">=", ""); ad("area", "Área da seção", "13.2.3", sp.Ac, 360.0, "cm²", ">=", "");
        ad("lambda", "Esbeltez λ, limite do pilar-padrão", "15.8.3.3", lr.lam, LIM_LAMBDA, "", "<=", "");
        ad("flexao", "Flexão composta oblíqua, Md/MRd", "17.2.2", o.eta, 1.0, "", "<=", if o.semArranjo.is_some() { "Revisar" } else { "" });
        ad("asmin", "Armadura longitudinal mínima", "17.3.5.3", o.As, lr.AsMin, "cm²", ">=", ""); ad("asmax", "Armadura longitudinal máxima fora da emenda", "17.3.5.3", o.As, lr.AsMax, "cm²", "<=", "");
        ad("bitola", "Bitola longitudinal ≤ 1/8 da menor dimensão", "18.4.2.1", o.phi, sp.bMin * 10.0 / 8.0, "mm", "<=", "");
        ad("livre", "Espaçamento livre entre barras", "18.4.2.2", o.esp.min - o.phi / 10.0, livre_minimo(o.phi, i.dagg), "cm", ">=", "");
        ad("eixos", "Espaçamento entre eixos de barras", "18.4.2.2", o.esp.max, jmin(40.0, 2.0 * sp.bMin), "cm", "<=", "");
        ad("dlinha", "d' comporta cobrimento, estribo e barra", "7.4.7", o.dl, i.cob + lr.phiEst / 10.0 + o.phi / 20.0, "cm", ">=", "");
        ad("estribo", "Espaçamento dos estribos", "18.4.3", lr.sEst, lr.sMax, "cm", "<=", "");
        if !lr.grampos.is_empty() && !i.grampos { ad("grampos", "Barras que os cantos do estribo não seguram, sem grampo", "18.2.4", lr.grampos.len() as f64, 0.0, "", "<=", ""); }
        if i.arranque { ad("emenda", "Emenda por traspasse cabe no lance", "9.5.2", lr.l0t, lr.lc.L, "cm", "<=", ""); }
        if let Some(c) = &lr.cort {
            ad("biela", "Cortante, biela comprimida (triagem)", "17.4.2.2", jmax(c.x.Vd / c.x.VRd2, c.y.Vd / c.y.VRd2), 1.0, "", "<=", "Pendente");
            ad("asw", "Cortante, estribo Asw/s (triagem)", "17.4.2.2", 2.0 * areaBarra(lr.phiEst) / lr.sEst * 100.0, c.req * 100.0, "cm²/m", ">=", "Pendente");
        }
        match &lr.incendio {
            Some(X::ResPilar::Tabular(f)) => {
                ad("fogoB", "Incêndio, menor dimensão", "NBR 15200, Tabela 12", f.dimMin, f.bmin, "mm", ">=", ""); ad("fogoC", "Incêndio, c1", "NBR 15200, Tabela 12", f.c1, f.c1min, "mm", ">=", "");
            }
            Some(X::ResPilar::Analitico(f)) => {
                ad("fogoT", "Incêndio, tempo de resistência", "NBR 15200, 8.3.2", f.trf, f.trrf, "min", ">=", "Pendente");
                pend.push(format!("{q}, incêndio. Método analítico do pilar: confirme nós fixos ou γz ≤ 1,30 (8.3.2)."));
                for a in &f.avisos { pend.push(format!("{q}, incêndio: {}", virgulas(a))); }
            }
            None => {}
        }
        let lam = br(jround(lr.lam));
        if lr.lam > 200.0 { pend.push(format!("{q}: λ = {lam}. A norma não admite λ acima de 200, salvo com normal menor que 0,10·fcd·Ac (15.8.1).")); }
        else if lr.lam > 140.0 { pend.push(format!("{q}: λ = {lam}. Acima de 140 a norma pede o método geral (15.8.3.2); os números aqui são só estimativa.")); }
        else if lr.lam > LIM_LAMBDA { pend.push(format!("{q}: λ = {lam}. Acima de 90 a norma pede fluência e diagramas M, N, 1/r (15.8.3.3.4 e 15.8.4); os números aqui são só estimativa.")); }
        if sp.assimetrica() { pend.push(format!("{q}: seção {}. A resistência usa a geometria real, mas a 2ª ordem e o momento mínimo seguem os eixos x e y, e o detalhamento dos estribos precisa ser conferido.", sp.tipo)); }
        if lr.parede { pend.push(format!("{q}: a maior dimensão passa de 5 vezes a menor. Pela norma é pilar-parede (18.5), com verificação própria na direção transversal.")); }
        if lr.nu > 0.85 { pend.push(format!("{q}: força normal reduzida ν = {}, alta. Considere aumentar a seção.", br(jround(lr.nu * 100.0) / 100.0))); }
        if lr.NdMin < 0.0 { pend.push(format!("{q}: há tração no lance. O momento mínimo e a 2ª ordem não se aplicam; confira a emenda e a fissuração.")); }
        if i.fck > 50.0 { pend.push(format!("{q}: concreto acima de C50. A norma recomenda reduzir em 50 % o espaçamento dos estribos, com ganchos de 135° ou mais (18.4.3).")); }
    }
    add("cobrimento", "Cobrimento da classe de agressividade", "Tabela 7.2", i.cob, N::cobrimento("pilar", &i.caa, false)["cnom"].as_f64().unwrap_or(f64::NAN) / 10.0, "cm", ">=", "", None);
    if let Some(c) = consolo {
        add("consoloTau", "Consolo, tensão na biela (triagem)", "22.5", c.tau * 10.0, c.tauLim * 10.0, "MPa", "<=", "Pendente", None);
        add("consoloAd", "Consolo, relação a/d (triagem)", "22.5", c.ad, 1.0, "", "<=", "Pendente", None);
    }
    for w in lances.windows(2) {
        if w[1].Nd > w[0].Nd + 1e-6 { pend.push(format!("{} tem força normal menor que {}, que está acima. Informe em cada lance a carga acumulada.", w[0].lc.nome, w[1].lc.nome)); }
    }
    let st = N::resumo_verificacoes(&L.iter().map(|x| x.v.clone()).collect::<Vec<_>>())["status"].as_str().unwrap_or("").to_string();
    let st = if st == "Atende" && !pend.is_empty() { "Pendente".to_string() } else { st };
    (L, pend, st)
}

// ---------- projeto: vários lances, do primeiro (embaixo) ao último ----------
#[derive(Debug, Clone, Serialize)]
pub struct Projeto {
    pub ok: bool, pub m: Materiais, pub lances: Vec<ResLance>, pub consolo: Option<Consolo>, pub quantitativo: Quantitativo, pub gov: usize,
    pub verificacoes: Vec<VerifLance>, pub pendencias: Vec<String>, pub status: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct Erros { pub erros: Vec<String> }

pub fn calcular(i: &Entrada) -> Result<Projeto, Erros> {
    let e = validar(i);
    if !e.is_empty() { return Err(Erros { erros: e }); }
    let m = materiais(i.fck, i.fyk, i.gc, i.gs);
    let mut lances: Vec<ResLance> = i.lances.iter().enumerate().map(|(k, lc)| calcular_lance(i, &m, lc, k)).collect();
    let lk = i.lanceConsolo.min(lances.len() - 1);
    let consolo = i.consolo.as_ref().map(|c| consolo_de(i, c, &lances[lk]));
    let quantitativo = quantificar(i, &lances, consolo.as_ref(), lk);
    for lr in lances.iter_mut() { lr.incendio = incendio(i, lr); }
    let mut gov = 0;
    for (k, l) in lances.iter().enumerate() { if l.sol.eta > lances[gov].sol.eta { gov = k; } }
    let (verificacoes, pendencias, status) = verificar(i, &lances, consolo.as_ref());
    Ok(Projeto { ok: true, m, lances, consolo, quantitativo, gov, verificacoes, pendencias, status })
}

/// Reação de apoio da viga (kN, característica) somada à normal do lance k e, se `abaixo`, também dos lances sob ele.
/// Recebe as normais (permanente, variável) de cada lance.
pub fn somarReacao(lances: &[(f64, f64)], k: usize, G: f64, Q: f64, abaixo: bool) -> Option<Vec<(f64, f64)>> {
    if k >= lances.len() || !isnum(G) || !isnum(Q) { return None; }
    let r3 = |x: f64| jround(x * 1000.0) / 1000.0;
    Some(lances.iter().enumerate().map(|(j, l)| if j == k || (abaixo && j < k) { (r3(l.0 + G), r3(l.1 + Q)) } else { *l }).collect())
}
