//! Flexão normal composta (seção retangular ou T, armaduras As e A's).
//! ABNT NBR 6118:2026. Unidades de entrada: kN, kN·m, cm, MPa. Internamente: kN, kN·cm e cm (tensões em kN/cm²).
//! Convenção: y medido a partir da borda mais comprimida (topo), para baixo; compressão positiva; N > 0 compressão, N < 0 tração.
//! Para M < 0 a seção é refletida (espelhar) e o cálculo é feito como M > 0; As é sempre a armadura da face tracionada
//! (ou menos comprimida) e A's a da face comprimida.
//!
//! Método: para cada plano de deformação de estado-limite último (parâmetro t em [0,3]) as duas equações de equilíbrio
//! fornecem As e A's; escolhe-se o plano de menor As + A's entre os viáveis.

use crate::js::{de_num, jmax, jmin, n1, nan, to_fixed};
use crate::nucleo as N;
use crate::pilares::{self as P, Estado, Secao};
use crate::Recusa;
use serde::{Deserialize, Serialize};
use std::ops::Deref;

fn isnum(v: f64) -> bool { v.is_finite() }
fn isnum_o(v: Option<f64>) -> bool { v.is_some_and(|x| x.is_finite()) }

pub const BITOLAS: [f64; 8] = [6.3, 8.0, 10.0, 12.5, 16.0, 20.0, 25.0, 32.0]; // mm
const TAXA_MIN_ABS: f64 = 0.0015;
const TAXA_MIN_PILAR: f64 = 0.004;
const TAXA_MAX_PILAR: f64 = 0.08;
const TAXA_MAX_VIGA: f64 = 0.04;
const TOL: f64 = 1e-9;

// ---------- materiais ----------
#[derive(Debug, Clone, Serialize)]
pub struct Materiais {
    #[serde(flatten)] pub base: P::Materiais,
    pub lambda: f64, pub alphac: f64, pub sigR: f64, pub xiLim: f64, pub fctm: f64, pub fctkSup: f64,
}
impl Deref for Materiais { type Target = P::Materiais; fn deref(&self) -> &P::Materiais { &self.base } }

pub fn materiais(fck: f64, fyk: f64, gc: f64, gs: f64) -> Materiais {
    let base = P::materiais(fck, fyk, gc, gs);
    let lambda = N::lambda(fck); // 17.2.2 e) (núcleo comum)
    let alphac = N::alphac(fck);
    let sigR = alphac * base.etac * base.fcd / 10.0;
    let xiLim = N::xi_limite(fck); // 14.6.4.3
    let fctm = N::fctm(fck); // 8.2.5 (MPa)
    Materiais { base, lambda, alphac, sigR, xiLim, fctm, fctkSup: 1.3 * fctm }
}

// ---------- entrada e validação ----------
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Entrada {
    #[serde(skip_serializing_if = "String::is_empty")] pub secao: String,
    #[serde(deserialize_with = "de_num")] pub fck: f64,
    #[serde(deserialize_with = "de_num")] pub fyk: f64,
    #[serde(deserialize_with = "de_num")] pub gc: f64,
    #[serde(deserialize_with = "de_num")] pub gs: f64,
    #[serde(deserialize_with = "de_num")] pub gf: f64,
    #[serde(deserialize_with = "de_num")] pub bw: f64,
    #[serde(deserialize_with = "de_num")] pub h: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub bf: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub hf: Option<f64>,
    #[serde(deserialize_with = "de_num")] pub dl: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub dls: Option<f64>,
    #[serde(deserialize_with = "de_num")] pub N: f64,
    #[serde(deserialize_with = "de_num")] pub M: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub esf: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub elem: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub diag: Option<String>,
}

impl Default for Entrada {
    fn default() -> Self {
        Entrada { secao: String::new(), fck: nan(), fyk: nan(), gc: nan(), gs: nan(), gf: nan(), bw: nan(), h: nan(), bf: None, hf: None, dl: nan(), dls: None,
                  N: nan(), M: nan(), esf: None, elem: None, diag: None }
    }
}

pub fn validar(inp: &Entrada) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    crate::flexao::conferir_limites(&mut e, inp.gc, inp.gs, inp.bw, inp.h);
    let mut pos = |v: f64, n: &str| { if !isnum(v) || v <= 0.0 { e.push(format!("{n} deve ser maior que zero.")); } };
    pos(inp.fck, "fck"); pos(inp.fyk, "fyk"); pos(inp.gc, "γc"); pos(inp.gs, "γs"); pos(inp.gf, "γf");
    if isnum(inp.fck) && (inp.fck < 20.0 || inp.fck > 90.0) { e.push("fck deve estar entre 20 e 90 MPa (NBR 6118).".into()); }
    let mut pos = |v: f64, n: &str| { if !isnum(v) || v <= 0.0 { e.push(format!("{n} deve ser maior que zero.")); } };
    pos(inp.bw, "bw"); pos(inp.h, "h");
    if !isnum(inp.dl) || inp.dl < 0.0 { e.push("d' não pode ser negativo.".into()); }
    else if isnum(inp.h) && inp.dl >= inp.h / 2.0 { e.push("d' deve ser menor que h/2.".into()); }
    let dls = if isnum_o(inp.dls) { inp.dls.unwrap() } else { inp.dl };
    if !isnum(dls) || dls < 0.0 { e.push("d'' (As) não pode ser negativo.".into()); }
    else if isnum(inp.h) && dls >= inp.h / 2.0 { e.push("d'' (distância de As à borda) deve ser menor que h/2.".into()); }
    if !isnum(inp.N) { e.push("N inválido.".into()); }
    if !isnum(inp.M) { e.push("M inválido.".into()); }
    if inp.secao == "T" {
        if !isnum_o(inp.bf) || inp.bf.unwrap() <= 0.0 { e.push("bf deve ser maior que zero.".into()); }
        else if isnum(inp.bw) && inp.bf.unwrap() <= inp.bw { e.push("Na seção T, bf deve ser maior que bw.".into()); }
        if !isnum_o(inp.hf) || inp.hf.unwrap() <= 0.0 { e.push("hf deve ser maior que zero.".into()); }
        else if isnum(inp.h) && inp.hf.unwrap() >= inp.h { e.push("hf deve ser menor que h.".into()); }
    }
    e
}

// ---------- contexto de cálculo ----------
/// A seção (refletida se M < 0 e seção T), posições das armaduras, esforços de cálculo (Md ≥ 0, kN·cm) e opções.
#[derive(Debug, Clone, Serialize)]
pub struct Ctx {
    pub inp: Entrada, pub m: Materiais, pub sec0: Secao, pub sec: Secao, pub inv: bool, pub H: f64, pub ys: f64, pub yl: f64, pub d: f64,
    pub dl: f64, pub dls: f64, pub dTop: f64, pub dBot: f64, pub Nd: f64, pub Md: f64, pub Mds: f64, pub diag: String, pub lim: Option<f64>,
}

/// `Mdcalc` = momento de cálculo a usar no lugar de |γf·M| (para o momento mínimo de vigas).
pub fn contexto(inp: &Entrada, Mdcalc: Option<f64>) -> Ctx {
    let gf = if inp.esf.as_deref() == Some("k") { inp.gf } else { 1.0 };
    let Nd = gf * inp.N;
    let Mds = gf * inp.M * 100.0;
    let t = inp.secao == "T";
    let sec0 = if t { P::secao_t(inp.bw, inp.bf.unwrap(), inp.hf.unwrap(), inp.h) } else { P::secao_ret(inp.bw, inp.h) };
    let inv = Mds < 0.0;
    let H = inp.h;
    let dTop = inp.dl;
    let dBot = if isnum_o(inp.dls) { inp.dls.unwrap() } else { inp.dl };
    let dl = if inv { dBot } else { dTop };
    let dls = if inv { dTop } else { dBot };
    let secM = if inv && t { P::espelhar(&sec0, &[]).0 } else { sec0.clone() };
    let m = materiais(inp.fck, inp.fyk, inp.gc, inp.gs);
    let ys = H - dls;
    let d = ys;
    let lim = if inp.elem.as_deref() == Some("viga") { Some(m.xiLim * d) } else { None };
    Ctx { inp: inp.clone(), m, sec0, sec: secM, inv, H, ys, yl: dl, d, dl, dls, dTop, dBot, Nd, Md: Mdcalc.unwrap_or(Mds.abs()), Mds,
          diag: if inp.diag.as_deref() == Some("par") { "par".into() } else { "ret".into() }, lim }
}

struct Conc { N: f64, M: f64, y: f64 }

/// Contribuição do concreto (N, M em relação ao centroide, y do bloco) para um estado de deformações.
fn concreto(c: &Ctx, est: Estado) -> Conc {
    if c.diag == "par" { let r = P::esforcos(&c.sec, &[], &c.m, est); return Conc { N: r.N, M: r.M, y: f64::NAN }; }
    let (et, k, H) = (est.et, est.k, c.H);
    if !(et > 0.0) { return Conc { N: 0.0, M: 0.0, y: 0.0 }; }
    let x = if k > 0.0 { et / k } else { f64::INFINITY };
    let y = jmin(c.m.lambda * x, H);
    let sec = &c.sec;
    let pcs = sec.pieces.as_ref().unwrap();
    // largura diminui para a borda comprimida (17.2.2 e); seção inteira comprimida não sofre a redução
    let estreita = sec.tipo == "T" && pcs[0].w < pcs[1].w && y > pcs[0].y1 + 1e-12 && y < H - 1e-12;
    let sg = c.m.sigR * if estreita { 0.9 } else { 1.0 };
    let (mut N, mut M) = (0.0, 0.0);
    for p in pcs {
        let a = jmax(0.0, p.y0);
        let b = jmin(y, p.y1);
        if b > a { N += sg * p.w * (b - a); M += sg * p.w * (sec.yG * (b - a) - (b * b - a * a) / 2.0); }
    }
    Conc { N, M, y }
}

pub fn estadoT(c: &Ctx, t: f64) -> Estado { P::estado(c.H, c.ys, &c.m, t) }

/// Esforços resistentes para as áreas As (em ys) e Asl (em yl).
pub fn esforcosC(c: &Ctx, est: Estado, As: f64, Asl: f64) -> P::NM {
    let r = concreto(c, est);
    let (mut N, mut M) = (r.N, r.M);
    let ss = P::sigs(&c.m, est.et - est.k * c.ys);
    let sl = P::sigs(&c.m, est.et - est.k * c.yl);
    N += As * ss + Asl * sl;
    M += As * ss * (c.sec.yG - c.ys) + Asl * sl * (c.sec.yG - c.yl);
    P::NM { N, M }
}

/// Equilíbrio no plano t: As e A's necessários.
#[derive(Debug, Clone)]
pub struct Av {
    pub t: f64, pub est: Estado, pub ok: bool, pub As: f64, pub Asl: f64, pub custo: f64, pub ss: f64, pub sl: f64, pub es: f64, pub el: f64,
    pub x: f64, pub y: f64, pub Nc: f64, pub Mc: f64, pub F1: f64, pub F2: f64,
}

pub fn avaliar(c: &Ctx, t: f64) -> Av {
    let est = estadoT(c, t);
    let cc = concreto(c, est);
    let m = &c.m;
    let es = est.et - est.k * c.ys;
    let el = est.et - est.k * c.yl;
    let ss = P::sigs(m, es);
    let sl = P::sigs(m, el);
    let ls = c.sec.yG - c.ys;
    let ll = c.sec.yG - c.yl;
    let dN = c.Nd - cc.N;
    let dM = c.Md - cc.M;
    let F2 = (dM - ls * dN) / (ll - ls);
    let F1 = dN - F2;
    let tolS = 1e-9 * m.fyd;
    let As = if ss.abs() > tolS { F1 / ss } else if F1.abs() < TOL { 0.0 } else { f64::NAN };
    let Asl = if sl.abs() > tolS { F2 / sl } else if F2.abs() < TOL { 0.0 } else { f64::NAN };
    let x = if est.et > 0.0 { if est.k > 0.0 { est.et / est.k } else { f64::INFINITY } } else { 0.0 };
    let mut ok = As.is_finite() && Asl.is_finite() && As >= -TOL && Asl >= -TOL;
    if ok { if let Some(l) = c.lim { if x > l * (1.0 + 1e-12) { ok = false; } } }
    Av { t, est, ok, As: jmax(0.0, As), Asl: jmax(0.0, Asl), custo: if ok { jmax(0.0, As) + jmax(0.0, Asl) } else { f64::INFINITY },
         ss, sl, es, el, x, y: cc.y, Nc: cc.N, Mc: cc.M, F1, F2 }
}

fn ouro(g: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let gr = (5f64.sqrt() - 1.0) / 2.0;
    let mut cc = b - gr * (b - a);
    let mut dd = a + gr * (b - a);
    let mut gc = g(cc);
    let mut gd = g(dd);
    for _ in 0..90 {
        if gc < gd { b = dd; dd = cc; gd = gc; cc = b - gr * (b - a); gc = g(cc); }
        else { a = cc; cc = dd; gc = gd; dd = a + gr * (b - a); gd = g(dd); }
    }
    (a + b) / 2.0
}

fn tenta(c: &Ctx, best: &mut Option<Av>, t: f64) {
    let v = avaliar(c, t).custo;
    if v.is_finite() && best.as_ref().is_none_or(|b| v < b.custo - 1e-12) { *best = Some(avaliar(c, t)); }
}

/// Menor As + A's entre os planos de ELU. O mínimo está num mínimo local do custo ou na fronteira do conjunto viável
/// (As = 0, A's = 0 ou x = limite de dutilidade): além da varredura, as raízes dessas fronteiras são localizadas por bissecção.
pub fn otimizar(c: &Ctx, NS: Option<usize>) -> Option<Av> {
    let ns = NS.filter(|n| *n != 0).unwrap_or(3000);
    let g = |t: f64| avaliar(c, t).custo;
    let mut T = vec![0.0; ns + 1];
    let mut G = vec![0.0; ns + 1];
    let mut V = vec![[0.0f64; 3]; ns + 1];
    for i in 0..=ns {
        T[i] = 3.0 * i as f64 / ns as f64;
        let av = avaliar(c, T[i]);
        G[i] = av.custo;
        V[i] = [av.F1, av.F2, match c.lim { Some(l) => if av.x.is_finite() { av.x - l } else { 1e9 }, None => 0.0 }];
    }
    let mut best: Option<Av> = None;
    // raízes de F1, F2 e x − lim
    let f = |k: usize, t: f64| -> f64 {
        let q = avaliar(c, t);
        match k { 0 => q.F1, 1 => q.F2, _ => if q.x.is_finite() { q.x - c.lim.unwrap() } else { 1e9 } }
    };
    for k in 0..(if c.lim.is_some() { 3 } else { 2 }) {
        for i in 0..ns {
            if V[i][k] == 0.0 { tenta(c, &mut best, T[i]); }
            if (V[i][k] < 0.0 && V[i + 1][k] > 0.0) || (V[i][k] > 0.0 && V[i + 1][k] < 0.0) {
                let (mut a, mut b) = (T[i], T[i + 1]);
                let sa = V[i][k] < 0.0;
                for _ in 0..80 { let mid = (a + b) / 2.0; if (f(k, mid) < 0.0) == sa { a = mid; } else { b = mid; } }
                tenta(c, &mut best, a); tenta(c, &mut best, b);
            }
        }
    }
    let mut cand: Vec<usize> = Vec::new();
    for i in 0..=ns {
        if !G[i].is_finite() { continue; }
        let l = if i > 0 { G[i - 1] } else { f64::INFINITY };
        let r = if i < ns { G[i + 1] } else { f64::INFINITY };
        if G[i] <= l && G[i] <= r { cand.push(i); }
        else if !l.is_finite() || !r.is_finite() { cand.push(i); } // borda do conjunto viável
    }
    cand.sort_by(|p, q| (G[*p] - G[*q]).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
    cand.truncate(10);
    for &n in &cand {
        let mut lo = T[n.saturating_sub(1)];
        let mut hi = T[if n + 1 < ns { n + 1 } else { ns }];
        let tc = T[n];
        if !g(lo).is_finite() { let (mut a, mut b) = (lo, tc); for _ in 0..60 { let mid = (a + b) / 2.0; if g(mid).is_finite() { b = mid; } else { a = mid; } } lo = b; }
        if !g(hi).is_finite() { let (mut a, mut b) = (tc, hi); for _ in 0..60 { let mid = (a + b) / 2.0; if g(mid).is_finite() { a = mid; } else { b = mid; } } hi = a; }
        let ts = [lo, hi, tc, ouro(&g, lo, hi)];
        for &t in &ts { tenta(c, &mut best, t); }
    }
    best
}

/// Momento resistente para a normal Nd com as áreas As (ys) e Asl (yl).
#[derive(Debug, Clone)]
pub struct ResC { pub ok: bool, pub motivo: Option<&'static str>, pub N0: f64, pub Nmax: f64, pub M: f64, pub N: f64, pub t: f64, pub et: f64, pub k: f64, pub x: f64 }

fn xdet(e: Estado) -> f64 { if e.et > 0.0 { if e.k > 0.0 { e.et / e.k } else { f64::INFINITY } } else { 0.0 } }

fn res_ok(M: f64, N: f64, t: f64, e: Estado, x: f64) -> ResC { ResC { ok: true, motivo: None, N0: f64::NAN, Nmax: f64::NAN, M, N, t, et: e.et, k: e.k, x } }

/// Primeiro cruzamento ascendente de N(t) com Nd.
pub fn resistente(c: &Ctx, As: f64, Asl: f64, NG: Option<usize>) -> ResC {
    let n = 3 * NG.filter(|v| *v != 0).unwrap_or(60);
    let nf = n as f64;
    let Nd = c.Nd;
    let e0 = estadoT(c, 0.0);
    let mut r = esforcosC(c, e0, As, Asl);
    let mut N0 = r.N;
    let mut Nmax = N0;
    let mut tmax = 0.0;
    let mut t0 = 0.0;
    if Nd < N0 - 1e-9 * jmax(1.0, N0.abs()) {
        return ResC { ok: false, motivo: Some("tracao"), N0, Nmax: f64::NAN, M: f64::NAN, N: f64::NAN, t: f64::NAN, et: f64::NAN, k: f64::NAN, x: f64::NAN };
    }
    if (Nd - N0).abs() <= 1e-9 * jmax(1.0, N0.abs()) { return res_ok(r.M, r.N, 0.0, e0, 0.0); }
    for i in 1..=n {
        let t1 = 3.0 * i as f64 / nf;
        let e1 = estadoT(c, t1);
        r = esforcosC(c, e1, As, Asl);
        let N1 = r.N;
        if N1 > Nmax { Nmax = N1; tmax = t1; }
        if N0 <= Nd && Nd <= N1 {
            let (mut lo, mut hi) = (t0, t1);
            for _ in 0..60 { let mid = (lo + hi) / 2.0; r = esforcosC(c, estadoT(c, mid), As, Asl); if r.N < Nd { lo = mid; } else { hi = mid; } }
            let tm = (lo + hi) / 2.0;
            let em = estadoT(c, tm);
            r = esforcosC(c, em, As, Asl);
            return res_ok(r.M, r.N, tm, em, xdet(em));
        }
        t0 = t1; N0 = N1;
    }
    // N(t) pode ter um pico estreito entre dois pontos da malha (aço da borda mais comprimida passa de εc2 a εyd): refina o máximo
    let mut ta = jmax(0.0, tmax - 3.0 / nf);
    let mut tb = jmin(3.0, tmax + 3.0 / nf);
    let gr = (5f64.sqrt() - 1.0) / 2.0;
    let mut c1 = tb - gr * (tb - ta);
    let mut c2 = ta + gr * (tb - ta);
    let fN = |t: f64| esforcosC(c, estadoT(c, t), As, Asl).N;
    let mut f1 = fN(c1);
    let mut f2 = fN(c2);
    for _ in 0..80 {
        if f1 > f2 { tb = c2; c2 = c1; f2 = f1; c1 = tb - gr * (tb - ta); f1 = fN(c1); }
        else { ta = c1; c1 = c2; f1 = f2; c2 = ta + gr * (tb - ta); f2 = fN(c2); }
    }
    let mut tp = (ta + tb) / 2.0;
    let Np = fN(tp);
    if Np > Nmax { Nmax = Np; }
    if Nd <= Np + 1e-9 * jmax(1.0, Nd.abs()) && Nd >= Nmax - jmax(1e-6, 1e-6 * Nmax.abs()) {
        let tl = jmax(0.0, tmax - 3.0 / nf);
        if fN(tl) <= Nd {
            let (mut lo, mut hi) = (tl, tp);
            for _ in 0..60 { let mid = (lo + hi) / 2.0; if fN(mid) < Nd { lo = mid; } else { hi = mid; } }
            tp = (lo + hi) / 2.0;
        }
        let ep = estadoT(c, tp);
        r = esforcosC(c, ep, As, Asl);
        return res_ok(r.M, r.N, tp, ep, xdet(ep));
    }
    ResC { ok: false, motivo: Some("compressao"), N0: f64::NAN, Nmax, M: f64::NAN, N: f64::NAN, t: f64::NAN, et: f64::NAN, k: f64::NAN, x: f64::NAN }
}

/// Envoltória M × N da seção com as áreas dadas (M em kN·cm, N em kN; M > 0 traciona a face de As).
pub fn envoltoria(c: &Ctx, As: f64, Asl: f64, npts: Option<usize>) -> Vec<P::PontoEnv> {
    let npts = npts.filter(|n| *n != 0).unwrap_or(240);
    (0..=npts).map(|i| {
        let t = 3.0 * i as f64 / npts as f64;
        let r = esforcosC(c, estadoT(c, t), As, Asl);
        P::PontoEnv { t, N: r.N, M: r.M }
    }).collect()
}

// ---------- domínio e enquadramento ----------
pub fn dominio(c: &Ctx, t: f64, est: Estado, x: f64) -> &'static str {
    let (et, ys, m) = (est.et, c.ys, &c.m);
    if t <= 1e-12 { return "reta a"; }
    if t >= 3.0 - 1e-12 { return "reta b"; }
    if t < 1.0 { return if et <= 0.0 { "1" } else { "2" }; }
    if t <= 2.0 {
        let x34 = ys * m.ecu / (m.ecu + m.eyd);
        if x <= x34 + 1e-12 { return "3"; }
        if x <= ys + 1e-12 { return "4"; }
        return "4a";
    }
    "5"
}

pub fn rot_dominio(d: &str) -> &'static str {
    match d {
        "reta a" => "tração uniforme",
        "1" => "tração não uniforme, sem compressão",
        "2" => "flexão com linha neutra na seção, sem ruptura do concreto",
        "3" => "ruptura do concreto com escoamento da armadura tracionada",
        "4" => "ruptura do concreto, armadura tracionada sem escoar",
        "4a" => "linha neutra entre As e a borda: As comprimida",
        "5" => "compressão não uniforme, seção inteira comprimida",
        _ => "compressão uniforme",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Bitola { pub phi: f64, pub A1: f64, pub n: f64 }

pub fn bitolas(A: f64) -> Vec<Bitola> {
    BITOLAS.iter().map(|&phi| {
        let A1 = std::f64::consts::PI * (phi / 10.0).powf(2.0) / 4.0;
        Bitola { phi, A1, n: if A > 1e-9 { jmax(2.0, (A / A1 - 1e-9).ceil()) } else { 0.0 } }
    }).collect()
}

/// Módulo resistente da seção bruta em relação à fibra mais tracionada (a de baixo, na seção já orientada).
pub fn modW0(sec: &Secao) -> f64 {
    let mut Ic = 0.0;
    for p in sec.pieces.as_ref().unwrap() { Ic += p.w * (p.y1.powf(3.0) - p.y0.powf(3.0)) / 3.0; }
    Ic -= sec.Ac * sec.yG * sec.yG;
    Ic / (sec.H - sec.yG)
}

// ---------- dimensionamento ----------
#[derive(Debug, Clone)]
pub struct Pl { pub folga: bool, pub t: f64, pub est: Estado, pub As: f64, pub Asl: f64, pub x: f64, pub es: f64, pub el: f64, pub ss: f64, pub sl: f64 }

/// 1) o concreto sozinho resiste? 2) senão, otimiza As + A's.
pub fn projetar(c: &Ctx) -> Option<Pl> {
    let z = resistente(c, 0.0, 0.0, None);
    if z.ok && z.M >= c.Md * (1.0 - 1e-12) - 1e-9 && c.lim.is_none_or(|l| z.x <= l * (1.0 + 1e-12)) {
        let est = estadoT(c, z.t);
        return Some(Pl { folga: true, t: z.t, est, As: 0.0, Asl: 0.0, x: z.x, es: est.et - est.k * c.ys, el: est.et - est.k * c.yl,
                         ss: P::sigs(&c.m, est.et - est.k * c.ys), sl: P::sigs(&c.m, est.et - est.k * c.yl) });
    }
    otimizar(c, None).map(|o| Pl { folga: false, t: o.t, est: o.est, As: o.As, Asl: o.Asl, x: o.x, es: o.es, el: o.el, ss: o.ss, sl: o.sl })
}

#[derive(Debug, Clone, Serialize)]
pub struct Geo {
    pub tipo: String, pub bw: f64, pub h: f64, pub bf: f64, pub hf: f64, pub dl: f64, pub dls: f64, pub dTop: f64, pub dBot: f64, pub d: f64, pub Ac: f64, pub yG: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MinInfo {
    #[serde(skip_serializing_if = "Option::is_none")] pub a: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub b: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub W0: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub MdMin: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub AsMdMin: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub piso: Option<f64>,
    pub regra: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Plano {
    pub t: f64, pub et: f64, pub k: f64, pub x: f64, pub xd: f64, pub y: f64, pub es: f64, pub el: f64, pub ss: f64, pub sl: f64,
    pub dominio: String, pub rotDominio: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verif {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub MRd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub razao: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub t: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub motivo: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Dimensionamento {
    pub ok: bool, pub ctx: Ctx, pub mat: Materiais, pub geo: Geo, pub face: String, pub invertida: bool,
    pub Nd: f64, pub Md: f64, pub Mdabs: f64, pub As: f64, pub Asl: f64, pub total: f64, pub folga: bool,
    pub AsAdot: f64, pub AslAdot: f64, pub totAdot: f64, pub rho: f64, pub AsMin: f64, pub AsMax: f64, pub minInfo: MinInfo, pub pilar: bool,
    pub checaMin: bool, pub checaMax: bool, pub plano: Plano, pub caso: u8, pub avisos: Vec<String>,
    pub barrasAs: Vec<Bitola>, pub barrasAsl: Vec<Bitola>, pub verif: Verif,
}

/// Sem solução (insuficiente ou limite de dutilidade): devolve o contexto para a interface explicar.
#[derive(Debug, Clone, Serialize)]
pub struct Falha { pub ok: bool, pub erros: Vec<String>, pub mat: Materiais, pub geo: Geo, pub ctx: Ctx, pub semLimite: bool }

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum ErroDim { Recusa(Recusa), Falha(Box<Falha>) }

pub fn dimensionar(inp: &Entrada) -> Result<Dimensionamento, ErroDim> {
    let erros = validar(inp);
    if !erros.is_empty() { return Err(ErroDim::Recusa(Recusa::nova(erros))); }
    let c = contexto(inp, None);
    let m = c.m.clone();
    let H = c.H;
    let sec = c.sec.clone();
    let pl = projetar(&c);
    let mut avisos: Vec<String> = Vec::new();
    let t = inp.secao == "T";
    let g = Geo { tipo: if t { "T" } else { "R" }.into(), bw: inp.bw, h: inp.h, bf: if t { inp.bf.unwrap() } else { inp.bw }, hf: if t { inp.hf.unwrap() } else { 0.0 },
                  dl: c.dl, dls: c.dls, dTop: c.dTop, dBot: c.dBot, d: c.d, Ac: sec.Ac, yG: sec.yG };
    let face = if c.inv { "superior" } else { "inferior" };
    let pl = match pl {
        Some(p) => p,
        None => {
            let semLim = if c.lim.is_some() { let mut c2 = c.clone(); c2.lim = None; Some(projetar(&c2)) } else { None };
            let sem = matches!(semLim, Some(Some(_)));
            let msg = if sem {
                format!("O limite de dutilidade x/d ≤ {} (14.6.4.3) não pode ser atendido com esta força normal, nem acrescentando A's: a compressão leva a linha neutra para baixo. \
Se o elemento é um pilar, mude \"Elemento\" para pilar (sem esse limite); se é viga, aumente a seção.", m.xiLim.to_string().replace('.', ","))
            } else {
                "Não há solução com armadura positiva em As e A's para este par (N, M): a seção é insuficiente. Aumente a seção ou a resistência do concreto, ou reduza d'.".to_string()
            };
            return Err(ErroDim::Falha(Box::new(Falha { ok: false, erros: vec![msg], mat: m, geo: g, ctx: c, semLimite: sem })));
        }
    };
    let Ac = sec.Ac;
    let (As, Asl, x) = (pl.As, pl.Asl, pl.x);
    let xd = x / c.d;
    let dom = dominio(&c, pl.t, pl.est, pl.x);
    let caso: u8 = if c.Nd < 0.0 && (dom == "reta a" || dom == "1") { 4 }
        else if m.lambda * x >= H - 1e-9 { 3 }
        else if As <= 1e-9 { 2 } else { 1 };

    // armaduras mínima e máxima
    let pilar = inp.elem.as_deref() != Some("viga");
    let (AsMin, AsMax, minInfo);
    if pilar {
        if c.Nd > 0.0 {
            let a = 0.15 * c.Nd / m.fyd;
            let b = TAXA_MIN_PILAR * Ac;
            AsMin = jmax(a, b);
            minInfo = MinInfo { a: Some(a), b: Some(b), W0: None, MdMin: None, AsMdMin: None, piso: None, regra: "pilar".into() };
        } else {
            let b = TAXA_MIN_ABS * Ac;
            AsMin = b;
            minInfo = MinInfo { a: None, b: Some(b), W0: None, MdMin: None, AsMdMin: None, piso: None, regra: "tracao".into() };
        }
        AsMax = TAXA_MAX_PILAR * Ac;
    } else {
        let W0 = modW0(&sec);
        let MdMin = 0.8 * W0 * m.fctkSup / 10.0;
        let cmin = contexto(inp, Some(MdMin));
        let pmin = projetar(&cmin);
        let AsMdMin = pmin.as_ref().map_or(f64::NAN, |p| p.As);
        let piso = TAXA_MIN_ABS * Ac;
        minInfo = MinInfo { a: None, b: None, W0: Some(W0), MdMin: Some(MdMin), AsMdMin: Some(AsMdMin), piso: Some(piso), regra: "viga".into() };
        AsMin = jmax(if AsMdMin.is_finite() { AsMdMin } else { 0.0 }, piso);
        AsMax = TAXA_MAX_VIGA * Ac;
    }
    let total = As + Asl;
    let (AsAdot, AslAdot);
    if pilar {
        if total < AsMin { let f = (AsMin - total) / 2.0; AsAdot = As + f; AslAdot = Asl + f; }
        else { AsAdot = As; AslAdot = Asl; }
    } else { AsAdot = jmax(As, AsMin); AslAdot = Asl; }
    let totAdot = AsAdot + AslAdot;
    let rho = totAdot / Ac;
    let checaMin = total >= AsMin - 1e-9;
    let checaMax = totAdot <= AsMax + 1e-9;
    // verificação com as áreas calculadas
    let v = resistente(&c, As, Asl, None);
    let verif = if v.ok { Verif { ok: true, MRd: Some(v.M / 100.0), razao: Some(if c.Md > 0.0 { v.M / c.Md } else { f64::INFINITY }), t: Some(v.t), motivo: None } }
                else { Verif { ok: false, MRd: None, razao: None, t: None, motivo: v.motivo.map(|s| s.to_string()) } };
    // avisos
    if !checaMax { avisos.push(format!("As + A's = {} cm² supera o máximo de {} cm² ({} % de Ac). Aumente a seção.", n1(totAdot, 2), n1(AsMax, 2), if pilar { "8" } else { "4" })); }
    if pilar && rho > 0.04 && checaMax { avisos.push("Taxa de armadura acima de 4 %: com emendas por traspasse a taxa na região de emenda pode passar de 8 % (17.3.5.3.2).".into()); }
    if !pilar && c.Nd > 0.0 && caso >= 3 { avisos.push("Seção inteira comprimida: trate como pilar (mude \"Elemento\" para pilar) — o limite de dutilidade e a armadura mínima de viga não se aplicam.".into()); }
    if c.Nd < 0.0 && Asl > 1e-9 && caso == 1 { avisos.push("Flexo-tração com compressão no concreto: confira a fissuração (17.3.3) e a ancoragem da armadura.".into()); }
    if Asl > 1e-9 && pl.sl.abs() < m.fyd - 1e-9 && pl.sl > 0.0 { avisos.push(format!("A's não escoa (σ's = {} MPa); o cálculo já considera essa tensão.", to_fixed(pl.sl * 10.0, 0))); }
    if inp.secao == "T" && c.inv && inp.diag.as_deref() != Some("par") && sec.pieces.is_some() && m.lambda * x > sec.pieces.as_ref().unwrap()[0].y1 + 1e-9 {
        avisos.push("Seção T com momento negativo e linha neutra na mesa: a tensão do bloco retangular foi reduzida a 0,9·αc·ηc·fcd (17.2.2 e).".into());
    }
    let plano = Plano { t: pl.t, et: pl.est.et, k: pl.est.k, x, xd, y: m.lambda * x, es: pl.es, el: pl.el, ss: pl.ss, sl: pl.sl, dominio: dom.to_string(), rotDominio: rot_dominio(dom).to_string() };
    Ok(Dimensionamento {
        ok: true, mat: m, geo: g, face: face.into(), invertida: c.inv, Nd: c.Nd, Md: c.Mds / 100.0, Mdabs: c.Md, As, Asl, total, folga: pl.folga,
        AsAdot, AslAdot, totAdot, rho, AsMin, AsMax, minInfo, pilar, checaMin, checaMax, plano, caso, avisos,
        barrasAs: bitolas(AsAdot), barrasAsl: bitolas(AslAdot), verif, ctx: c,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct Verificacao {
    pub ok: bool, pub MRd: f64, pub Md: f64, pub razao: f64, pub x: f64, pub xd: f64, pub t: f64, pub dut: Option<bool>,
}

/// Falha da verificação: a seção não equilibra Nd (tração ou compressão acima do máximo).
#[derive(Debug, Clone, Serialize)]
pub struct FalhaVerif {
    pub ok: bool, pub motivo: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub Nmax: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub N0: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum ErroVerif { Recusa(Recusa), Falha(FalhaVerif) }

/// Verificação do ELU com áreas adotadas (As na face tracionada/menos comprimida, A's na comprimida).
pub fn verificar(inp: &Entrada, As: f64, Asl: f64) -> Result<Verificacao, ErroVerif> {
    let erros = validar(inp);
    if !erros.is_empty() { return Err(ErroVerif::Recusa(Recusa::nova(erros))); }
    let c = contexto(inp, None);
    let v = resistente(&c, As, Asl, None);
    if !v.ok {
        let tracao = v.motivo == Some("tracao");
        return Err(ErroVerif::Falha(FalhaVerif { ok: false, motivo: v.motivo.unwrap().to_string(), Nmax: if tracao { None } else { Some(v.Nmax) }, N0: if tracao { Some(v.N0) } else { None } }));
    }
    Ok(Verificacao { ok: true, MRd: v.M / 100.0, Md: c.Md / 100.0, razao: if c.Md > 0.0 { v.M / c.Md } else { f64::INFINITY }, x: v.x, xd: v.x / c.d, t: v.t,
                     dut: c.lim.map(|l| v.x <= l * (1.0 + 1e-9)) })
}
