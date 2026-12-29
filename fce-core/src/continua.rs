//! Viga contínua: análise elástica linear pelo método dos deslocamentos (rotações dos apoios).
//! Unidades: kN, m, kN·m. Cargas positivas para baixo.
//! Momento positivo = tração embaixo.
//!
//! Entrada: `vaos: [{ L, I, P: [{ P, a }], Q: [{ q, a, c }] }]`, com a = distância ao apoio esquerdo do vão e c = comprimento da carga;
//! `esq` e `dir`: `{ tipo: 'apoio' | 'engaste' | 'balanco', bal: { L, q, P } }`; `adot`: momentos adotados por apoio (redistribuição).

use crate::js::{ff, jmax, jmin, jround, to_exponential, to_fixed};
use crate::Recusa;
use serde::{Deserialize, Serialize};

fn isnum(v: f64) -> bool { v.is_finite() }

const NAN: f64 = f64::NAN;
use crate::js::nan;

#[derive(Debug, Clone, Deserialize)]
pub struct CargaP { #[serde(default = "nan")] pub P: f64, #[serde(default = "nan")] pub a: f64 }

#[derive(Debug, Clone, Deserialize)]
pub struct CargaQ { #[serde(default = "nan")] pub q: f64, #[serde(default = "nan")] pub a: f64, #[serde(default = "nan")] pub c: f64 }

#[derive(Debug, Clone, Deserialize)]
pub struct Vao {
    #[serde(default = "nan")] pub L: f64,
    #[serde(default = "nan")] pub I: f64,
    #[serde(default)] pub P: Vec<CargaP>,
    #[serde(default)] pub Q: Vec<CargaQ>,
}

/// Balanço na extremidade: comprimento, carga distribuída e carga na ponta.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Bal {
    #[serde(default = "nan")] pub L: f64,
    #[serde(default = "nan")] pub q: f64,
    #[serde(default = "nan")] pub P: f64,
}

/// Extremidade: `tipo` = "apoio" (padrão), "engaste" ou "balanco".
#[derive(Debug, Clone, Deserialize)]
pub struct Extremidade {
    #[serde(default)] pub tipo: String,
    #[serde(default)] pub bal: Option<Bal>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Entrada {
    pub vaos: Vec<Vao>,
    pub esq: Option<Extremidade>,
    pub dir: Option<Extremidade>,
    /// Momentos adotados por apoio (0..N), `None` = elástico (redistribuição).
    pub adot: Vec<Option<f64>>,
}

// ---------- momentos de engastamento perfeito ----------
pub struct Fem { pub A: f64, pub B: f64 }

pub fn femP(P: f64, a: f64, L: f64) -> Fem {
    let b = L - a;
    Fem { A: P * a * b * b / (L * L), B: -P * a * a * b / (L * L) }
}

/// Carga uniforme q no trecho [s, s+c].
pub fn femQ(q: f64, s: f64, c: f64, L: f64) -> Fem {
    let a2 = s + c / 2.0;
    let Z = q * c / 12.0 / (L * L);
    let Z1 = 12.0 * a2 * (L - a2);
    Fem { A: Z * (Z1 * (L - a2) + c * c * (3.0 * a2 - 2.0 * L)), B: -Z * (Z1 * a2 + c * c * (L - 3.0 * a2)) }
}

pub fn validar(inp: &Entrada) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    if inp.vaos.is_empty() { e.push("Informe ao menos um vão.".into()); }
    else if inp.vaos.len() > 20 { e.push("No máximo 20 vãos.".into()); }
    for (i, v) in inp.vaos.iter().enumerate() {
        let n = format!("Vão {}: ", i + 1);
        if !isnum(v.L) || v.L <= 0.0 { e.push(format!("{n}o comprimento deve ser maior que zero.")); }
        if !isnum(v.I) || v.I <= 0.0 { e.push(format!("{n}a inércia relativa deve ser maior que zero.")); }
        for (j, p) in v.P.iter().enumerate() {
            if !isnum(p.P) || !isnum(p.a) { e.push(format!("{n}carga concentrada {} incompleta.", j + 1)); }
            else if isnum(v.L) && (p.a < 0.0 || p.a > v.L + 1e-9) { e.push(format!("{n}carga concentrada {} fora do vão (a deve estar entre 0 e L).", j + 1)); }
        }
        for (j, q) in v.Q.iter().enumerate() {
            if !isnum(q.q) || !isnum(q.a) || !isnum(q.c) { e.push(format!("{n}carga distribuída {} incompleta.", j + 1)); }
            else if isnum(v.L) && (q.a < 0.0 || q.c <= 0.0 || q.a + q.c > v.L + 1e-9) { e.push(format!("{n}carga distribuída {} fora do vão (início ≥ 0, comprimento > 0, fim ≤ L).", j + 1)); }
        }
    }
    for (ext, nome) in [(&inp.esq, "esquerda"), (&inp.dir, "direita")] {
        if let Some(x) = ext {
            if x.tipo == "balanco" {
                let b = x.bal.clone().unwrap_or(Bal { L: NAN, q: NAN, P: NAN });
                if !isnum(b.L) || b.L <= 0.0 { e.push(format!("Balanço da {nome}: comprimento deve ser maior que zero.")); }
                if !isnum(b.q) { e.push(format!("Balanço da {nome}: carga distribuída inválida (use 0 se não houver).")); }
                if !isnum(b.P) { e.push(format!("Balanço da {nome}: carga na ponta inválida (use 0 se não houver).")); }
            }
        }
    }
    e
}

struct Fim { engaste: bool, S: Option<f64>, bal: Option<Bal>, Rb: f64, Lb: f64 }

fn fim(x: &Option<Extremidade>) -> Fim {
    match x {
        Some(x) if x.tipo == "engaste" => Fim { engaste: true, S: None, bal: None, Rb: 0.0, Lb: 0.0 },
        Some(x) if x.tipo == "balanco" => {
            let b = x.bal.clone().unwrap_or(Bal { L: NAN, q: NAN, P: NAN });
            Fim { engaste: false, S: Some(-(b.q * b.L * b.L / 2.0 + b.P * b.L)), Rb: b.q * b.L + b.P, Lb: b.L, bal: Some(b) }
        }
        _ => Fim { engaste: false, S: Some(0.0), bal: None, Rb: 0.0, Lb: 0.0 },
    }
}

/// Eliminação de Gauss com pivotamento parcial. `None` se a matriz for singular.
pub fn resolver(A: &mut [Vec<f64>], b: &mut [f64]) -> Option<Vec<f64>> {
    let n = b.len();
    for k in 0..n {
        let mut p = k;
        for i in k + 1..n { if A[i][k].abs() > A[p][k].abs() { p = i; } }
        if A[p][k].abs() < 1e-14 { return None; }
        if p != k { A.swap(p, k); b.swap(p, k); }
        for i in k + 1..n {
            let f = A[i][k] / A[k][k];
            if f == 0.0 { continue; }
            for j in k..n { let v = A[k][j]; A[i][j] -= f * v; }
            let v = b[k];
            b[i] -= f * v;
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for j in i + 1..n { s -= A[i][j] * x[j]; }
        x[i] = s / A[i][i];
    }
    Some(x)
}

#[derive(Debug, Clone, Serialize)]
pub struct PontoXM { pub x: f64, pub M: f64 }

/// Resultado da análise de um vão, dados os momentos nas extremidades.
#[derive(Debug, Clone, Serialize)]
pub struct Trecho {
    pub L: f64, pub I: f64, pub Ml: f64, pub Mr: f64, pub VA: f64, pub VB: f64,
    pub Mmax: Option<PontoXM>, pub Mmin: Option<PontoXM>,
    pub zeros: Vec<f64>, pub Mpts: Vec<[f64; 2]>, pub Vpts: Vec<[f64; 2]>,
    pub thA: f64, pub thB: f64, pub thRef: f64, pub fecho: f64, pub fechoV: f64,
}

fn trecho(v: &Vao, Ml: f64, Mr: f64) -> Trecho {
    let L = v.L;
    let (Ps, Qs) = (&v.P, &v.Q);
    let mut VA = (Mr - Ml) / L;
    let mut VB = (Ml - Mr) / L;
    for p in Ps { VA += p.P * (L - p.a) / L; VB += p.P * p.a / L; }
    for q in Qs { let a2 = q.a + q.c / 2.0; VA += q.q * q.c * (L - a2) / L; VB += q.q * q.c * a2 / L; }

    let mut br: Vec<f64> = vec![0.0, L];
    for p in Ps { br.push(jmin(L, jmax(0.0, p.a))); }
    for q in Qs { br.push(jmax(0.0, q.a)); br.push(jmin(L, q.a + q.c)); }
    br.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut bk: Vec<f64> = vec![br[0]];
    for &x in &br { if x - bk[bk.len() - 1] > 1e-9 { bk.push(x); } }
    let n = bk.len();
    bk[n - 1] = L;

    let scale = jmax(jmax(jmax(jmax(1.0, Ml.abs()), Mr.abs()), VA.abs() * L), VB.abs() * L);
    let epsM = 1e-9 * scale;
    let (mut Vc, mut Mc) = (VA, Ml);
    let mut cand: Vec<[f64; 2]> = vec![[0.0, Ml]];
    let mut zeros: Vec<f64> = Vec::new();
    let mut Mpts: Vec<[f64; 2]> = vec![[0.0, Ml]];
    let mut Vpts: Vec<[f64; 2]> = Vec::new();
    let (mut I1, mut I2) = (0.0, 0.0);

    for k in 0..bk.len() - 1 {
        let (x0, x1) = (bk[k], bk[k + 1]);
        let len = x1 - x0;
        let mid = (x0 + x1) / 2.0;
        let mut jump = 0.0;
        for p in Ps { if (p.a - x0).abs() <= 1e-9 { jump += p.P; } }
        let Vant = Vc;
        Vc -= jump;
        if k > 0 { cand.push([x0, Mc]); }
        Vpts.push([x0, if k == 0 { Vc } else { Vant }]);
        if k > 0 && jump != 0.0 { Vpts.push([x0, Vc]); }
        let mut q = 0.0;
        for c in Qs { if c.a <= mid && c.a + c.c >= mid { q += c.q; } }
        let (M0, V0) = (Mc, Vc);
        // zeros de M neste trecho: M0 + V0 t - q t²/2 = 0
        let mut roots: Vec<f64> = Vec::new();
        if q.abs() < 1e-12 {
            if V0.abs() > 1e-12 { roots.push(-M0 / V0); }
        } else {
            let disc = V0 * V0 + 2.0 * q * M0;
            let dtol = 1e-12 * (V0 * V0 + (2.0 * q * M0).abs() + 1.0);
            if disc > dtol { let sd = disc.sqrt(); roots.push((V0 - sd) / q); roots.push((V0 + sd) / q); }
            else if disc >= -dtol { roots.push(V0 / q); }
        }
        for t in roots { if t >= -1e-9 && t <= len + 1e-9 { zeros.push(x0 + jmin(jmax(t, 0.0), len)); } }
        // ponto estacionário (V = 0) dentro do trecho
        if q.abs() > 1e-12 {
            let ts = V0 / q;
            if ts > 1e-9 && ts < len - 1e-9 { cand.push([x0 + ts, M0 + V0 * ts - q * ts * ts / 2.0]); }
        }
        // amostras para o desenho
        let ns: i32 = if q.abs() > 1e-12 { jmax(4.0, jmin(24.0, jround(len / L * 48.0))) as i32 } else { 1 };
        for s in 1..=ns {
            let t2 = len * s as f64 / ns as f64;
            Mpts.push([x0 + t2, M0 + V0 * t2 - q * t2 * t2 / 2.0]);
        }
        // integrais para as rotações (exatas, trecho parabólico)
        let i1 = M0 * len + V0 * len * len / 2.0 - q * len.powf(3.0) / 6.0;
        let Lr = L - x0;
        I1 += i1;
        I2 += Lr * i1 - (M0 * len * len / 2.0 + V0 * len.powf(3.0) / 3.0 - q * len.powf(4.0) / 8.0);
        Mc = M0 + V0 * len - q * len * len / 2.0;
        Vc = V0 - q * len;
    }
    Vpts.push([L, Vc]);
    cand.push([L, Mc]);
    let VBfinal = -Vc; // deve coincidir com VB
    // pontos de M = 0 estritamente internos, sem repetições
    zeros.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut z: Vec<f64> = Vec::new();
    for &x in &zeros { if x > 1e-7 && x < L - 1e-7 && (z.is_empty() || x - z[z.len() - 1] > 1e-6) { z.push(x); } }
    let (mut mx, mut mn) = (cand[0], cand[0]);
    for c in &cand {
        if c[1] > mx[1] { mx = *c; }
        if c[1] < mn[1] { mn = *c; }
    }
    let interior = |c: [f64; 2]| c[0] > 1e-7 && c[0] < L - 1e-7;
    let EI = v.I;
    let thA = I2 / (L * EI);
    let thB = thA - I1 / EI;
    Trecho {
        L, I: v.I, Ml, Mr, VA, VB,
        Mmax: if mx[1] > epsM && interior(mx) { Some(PontoXM { x: mx[0], M: mx[1] }) } else { None },
        Mmin: if mn[1] < -epsM && interior(mn) { Some(PontoXM { x: mn[0], M: mn[1] }) } else { None },
        zeros: z, Mpts, Vpts,
        thA, thB, thRef: scale * L / EI,
        fecho: (Mc - Mr).abs() / scale, fechoV: (VBfinal - VB).abs() / jmax(1.0, VB.abs()),
    }
}

/// Limite de x/d da seção cujo momento foi reduzido (NBR 6118, 14.6.4.3).
pub fn limiteXdRedistribuicao(delta: f64, fck: f64) -> f64 {
    (delta - if fck <= 50.0 { 0.44 } else { 0.56 }) / 1.25
}

fn descreve_fim(x: &Option<Extremidade>) -> String {
    match x {
        Some(x) if x.tipo == "engaste" => "engaste perfeito".to_string(),
        Some(x) if x.tipo == "balanco" => {
            let b = x.bal.clone().unwrap_or(Bal { L: NAN, q: NAN, P: NAN });
            let S = -(b.q * b.L * b.L / 2.0 + b.P * b.L);
            format!("apoio com balanço de {} m (q = {} kN/m, P na ponta = {} kN) → M = {} kN·m, R = {} kN",
                    ff(b.L, 2), ff(b.q, 2), ff(b.P, 2), ff(S, 2), ff(b.q * b.L + b.P, 2))
        }
        _ => "apoio simples".to_string(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Apoio { pub i: usize, pub x: f64, pub tipo: String, pub fixo: bool, pub Sel: f64, pub S: f64, pub delta: Option<f64>, pub R: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Diag { pub M: Vec<[f64; 2]>, pub V: Vec<[f64; 2]> }

#[derive(Debug, Clone, Serialize)]
pub struct Checks { pub eqForca: f64, pub eqMom: f64, pub compat: f64, pub nos: f64, pub fecho: f64 }

#[derive(Debug, Clone, Serialize)]
pub struct Analise {
    pub ok: bool, pub N: usize, pub apoios: Vec<Apoio>, pub vaos: Vec<Trecho>, pub vaosElasticos: Vec<Trecho>, pub temAdot: bool,
    pub r: Vec<f64>, pub k: Vec<f64>, pub FA: Vec<f64>, pub FB: Vec<f64>, pub xAp: Vec<f64>, pub xTot: f64,
    pub balEsq: Option<Bal>, pub balDir: Option<Bal>, pub esqEngaste: bool, pub dirEngaste: bool,
    pub diag: Diag, pub checks: Checks, pub carga: f64, pub somaR: f64, pub avisos: Vec<String>,
    pub passos: Vec<String>,
}

fn memoria(inp: &Entrada, r: &Analise) -> Vec<String> {
    let mut L: Vec<String> = Vec::new();
    let N = r.N;
    L.push("DADOS  (cargas para baixo; momento positivo = tração embaixo)".into());
    for (j, v) in inp.vaos.iter().enumerate() {
        let mut t = format!("Vão {}: L = {} m, I = {}", j + 1, ff(v.L, 2), ff(v.I, 2));
        for q in &v.Q { t += &format!(" | q = {} kN/m de {} a {} m", ff(q.q, 2), ff(q.a, 2), ff(q.a + q.c, 2)); }
        for p in &v.P { t += &format!(" | P = {} kN em {} m", ff(p.P, 2), ff(p.a, 2)); }
        L.push(t);
    }
    L.push(format!("Extremidade esquerda: {}", descreve_fim(&inp.esq)));
    L.push(format!("Extremidade direita: {}", descreve_fim(&inp.dir)));
    L.push(String::new());
    L.push("MÉTODO: rotações dos apoios (equações de equilíbrio dos nós), EI constante em cada vão".into());
    L.push(format!("Rigidez relativa k = I/L:  {}", r.k.iter().skip(1).enumerate().map(|(j, &x)| format!("vão {} = {}", j + 1, ff(x, 4))).collect::<Vec<_>>().join("   ")));
    L.push("Momentos de engastamento perfeito (anti-horário positivo sobre a barra):".into());
    for i in 1..=N { L.push(format!("  vão {}: esquerda = {} kN·m   direita = {} kN·m", i, ff(r.FA[i], 2), ff(r.FB[i], 2))); }
    L.push("Rotações dos nós, r = E·θ (anti-horário positivo; 0 nos engastes; valor relativo, com cargas em quilonewton):".into());
    L.push(format!("  {}", r.r.iter().enumerate().map(|(j, &x)| format!("r{} = {}", j + 1, if x == 0.0 { "0".to_string() } else { ff(x, 5) })).collect::<Vec<_>>().join("   ")));
    L.push(String::new());
    L.push("MOMENTOS NOS APOIOS".into());
    for a in &r.apoios {
        let mut t = format!("  apoio {}: elástico = {} kN·m", a.i + 1, ff(a.Sel, 2));
        if let Some(d) = a.delta { t += &format!("   adotado = {} kN·m   δ = {}", ff(a.S, 2), ff(d, 2)); }
        L.push(t);
    }
    L.push("REAÇÕES".into());
    for a in &r.apoios { L.push(format!("  apoio {}: {} kN", a.i + 1, ff(a.R, 2))); }
    L.push(String::new());
    L.push("ESFORÇOS NOS VÃOS".into());
    for (j, v) in r.vaos.iter().enumerate() {
        let mut t = format!("  vão {}: VA = {} kN  VB = {} kN", j + 1, ff(v.VA, 2), ff(v.VB, 2));
        t += &match &v.Mmax {
            Some(m) => format!("  |  M máx = {} kN·m em x = {} m", ff(m.M, 2), ff(m.x, 2)),
            None => "  |  sem momento positivo no vão".to_string(),
        };
        if !v.zeros.is_empty() { t += &format!("  |  M = 0 em x = {} m", v.zeros.iter().map(|&x| ff(x, 2)).collect::<Vec<_>>().join("; ")); }
        L.push(t);
    }
    L.push(String::new());
    L.push("CONFERÊNCIAS".into());
    L.push(format!("  Σ reações = {} kN   Σ cargas = {} kN", ff(r.somaR, 2), ff(r.carga, 2)));
    L.push(format!("  erro de equilíbrio de forças = {}   de momentos = {}", to_exponential(r.checks.eqForca, 1), to_exponential(r.checks.eqMom, 1)));
    L.push(format!("  descontinuidade de rotação (solução elástica) = {} (relativa)", to_exponential(r.checks.compat, 1)));
    L
}

pub fn analisar(inp: &Entrada) -> Result<Analise, Recusa> {
    let erros = validar(inp);
    if !erros.is_empty() { return Err(Recusa::nova(erros)); }
    let N = inp.vaos.len();
    let V = &inp.vaos;
    let E0 = fim(&inp.esq);
    let EN = fim(&inp.dir);
    let mut k = vec![0.0; N + 1];
    let mut FA = vec![0.0; N + 1];
    let mut FB = vec![0.0; N + 1];
    for i in 1..=N {
        let v = &V[i - 1];
        let (mut a, mut b) = (0.0, 0.0);
        for p in &v.P { let f = femP(p.P, p.a, v.L); a += f.A; b += f.B; }
        for q in &v.Q { let f = femQ(q.q, q.a, q.c, v.L); a += f.A; b += f.B; }
        k[i] = v.I / v.L; FA[i] = a; FB[i] = b;
    }
    // incógnitas: rotações (× E) dos nós livres
    let mut idx: Vec<isize> = vec![-1; N + 1];
    let mut m: isize = 0;
    for i in 0..=N {
        let livre = if i == 0 { !E0.engaste } else if i == N { !EN.engaste } else { true };
        idx[i] = if livre { let v = m; m += 1; v } else { -1 };
    }
    let mu = m as usize;
    let mut A: Vec<Vec<f64>> = vec![vec![0.0; mu]; mu];
    let mut bb: Vec<f64> = vec![0.0; mu];
    let add = |A: &mut Vec<Vec<f64>>, row: usize, nodo: usize, c: f64| { if idx[nodo] >= 0 { A[row][idx[nodo] as usize] += c; } };
    for i in 0..=N {
        if idx[i] < 0 { continue; }
        let row = idx[i] as usize;
        if i == 0 { // momento da barra 1 em 0 = −S0
            add(&mut A, row, 0, 4.0 * k[1]);
            if N >= 1 { add(&mut A, row, 1, 2.0 * k[1]); }
            bb[row] = -E0.S.unwrap_or(NAN) - FA[1];
        } else if i == N { // momento da barra N em N = SN
            add(&mut A, row, N - 1, 2.0 * k[N]); add(&mut A, row, N, 4.0 * k[N]);
            bb[row] = EN.S.unwrap_or(NAN) - FB[N];
        } else { // equilíbrio do nó
            add(&mut A, row, i - 1, 2.0 * k[i]);
            add(&mut A, row, i, 4.0 * k[i] + 4.0 * k[i + 1]);
            add(&mut A, row, i + 1, 2.0 * k[i + 1]);
            bb[row] = -(FB[i] + FA[i + 1]);
        }
    }
    let sol = if mu > 0 { match resolver(&mut A, &mut bb) { Some(s) => s, None => return Err(Recusa::nova(vec!["O sistema ficou singular: confira os dados.".into()])) } } else { Vec::new() };
    let r: Vec<f64> = (0..=N).map(|i| if idx[i] >= 0 { sol[idx[i] as usize] } else { 0.0 }).collect();

    // momentos nos apoios (positivo = tração embaixo)
    let mut Sel = vec![0.0; N + 1];
    let mut dif = 0.0;
    Sel[0] = -(FA[1] + 4.0 * k[1] * r[0] + 2.0 * k[1] * r[1]);
    for i in 1..=N { Sel[i] = FB[i] + 2.0 * k[i] * r[i - 1] + 4.0 * k[i] * r[i]; }
    for i in 1..N {
        let Sdir = -(FA[i + 1] + 4.0 * k[i + 1] * r[i] + 2.0 * k[i + 1] * r[i + 1]);
        dif = jmax(dif, (Sdir - Sel[i]).abs() / jmax(1.0, Sel[i].abs()));
    }

    // momentos adotados (redistribuição)
    let mut S = vec![0.0; N + 1];
    let mut temAdot = false;
    let mut avisos: Vec<String> = Vec::new();
    for i in 0..=N {
        let fixo = (i == 0 && !E0.engaste) || (i == N && !EN.engaste);
        let ad = inp.adot.get(i).copied().flatten();
        match ad {
            Some(a) if isnum(a) && !fixo && (a - Sel[i]).abs() > 1e-9 => { S[i] = a; temAdot = true; }
            _ => { S[i] = Sel[i]; }
        }
    }

    let montar = |Sx: &Vec<f64>| -> Vec<Trecho> { (1..=N).map(|j| trecho(&V[j - 1], Sx[j - 1], Sx[j])).collect() };
    let vaosEl = montar(&Sel);
    let vaosAd = if temAdot { montar(&S) } else { vaosEl.clone() };

    // compatibilidade (só vale para a solução elástica)
    let (mut comp, mut escala) = (0.0, 0.0);
    for i in 0..N { escala = jmax(escala, vaosEl[i].thRef); }
    for i in 0..N.saturating_sub(1) { comp = jmax(comp, (vaosEl[i].thB - vaosEl[i + 1].thA).abs()); }
    if E0.engaste { comp = jmax(comp, vaosEl[0].thA.abs()); }
    if EN.engaste { comp = jmax(comp, vaosEl[N - 1].thB.abs()); }
    let compRel = if escala > 0.0 { comp / escala } else { 0.0 };

    // coordenadas globais
    let mut xAp = vec![E0.Lb; N + 1];
    for j in 1..=N { xAp[j] = xAp[j - 1] + V[j - 1].L; }
    let xTot = xAp[N] + EN.Lb;

    // reações
    let vaos = vaosAd;
    let mut R = vec![0.0; N + 1];
    R[0] = vaos[0].VA + E0.Rb;
    for j in 1..N { R[j] = vaos[j - 1].VB + vaos[j].VA; }
    R[N] = vaos[N - 1].VB + EN.Rb;

    // verificação de equilíbrio global
    let mut carga = E0.Rb + EN.Rb;
    let mut mom0 = 0.0;
    for (jj, v) in V.iter().enumerate() {
        let o = xAp[jj];
        for p in &v.P { carga += p.P; mom0 += p.P * (o + p.a); }
        for q in &v.Q { carga += q.q * q.c; mom0 += q.q * q.c * (o + q.a + q.c / 2.0); }
    }
    if let Some(b) = &E0.bal { mom0 += b.q * b.L * (b.L / 2.0); }
    if let Some(b) = &EN.bal { mom0 += b.q * b.L * (xAp[N] + b.L / 2.0) + b.P * (xAp[N] + b.L); }
    let (mut somaR, mut momR) = (0.0, 0.0);
    for j in 0..=N { somaR += R[j]; momR += R[j] * xAp[j]; }
    if E0.engaste { momR += -S[0]; }
    if EN.engaste { momR += S[N]; }
    let esc2 = jmax(jmax(1.0, carga.abs()), mom0.abs());
    let eqForca = (somaR - carga).abs() / jmax(1.0, carga.abs());
    let eqMom = (momR - mom0).abs() / esc2;

    // diagramas globais
    let mut Md: Vec<[f64; 2]> = Vec::new();
    let mut Vd: Vec<[f64; 2]> = Vec::new();
    let bal_diag = |b: &Bal| -> Vec<[f64; 2]> {
        let n = 12;
        (0..=n).map(|u| { let sd = b.L * u as f64 / n as f64; [sd, -(b.q * sd * sd / 2.0 + b.P * sd)] }).collect()
    };
    if let Some(b) = &E0.bal {
        for p in bal_diag(b) { Md.push([p[0], p[1]]); }
        Vd.push([0.0, 0.0]);
        if b.P != 0.0 { Vd.push([0.0, -b.P]); }
        Vd.push([b.L, -(b.q * b.L + b.P)]);
    } else { Vd.push([xAp[0], 0.0]); }
    for (jj, tr) in vaos.iter().enumerate() {
        let o = xAp[jj];
        for p in &tr.Mpts { Md.push([o + p[0], p[1]]); }
        for p in &tr.Vpts { Vd.push([o + p[0], p[1]]); }
    }
    if let Some(b) = &EN.bal {
        let pd = bal_diag(b);
        for t in (0..pd.len()).rev() { Md.push([xAp[N] + (b.L - pd[t][0]), pd[t][1]]); }
        Vd.push([xAp[N], EN.Rb]);
        Vd.push([xTot, b.P]);
        Vd.push([xTot, 0.0]);
    } else { Vd.push([xAp[N], 0.0]); }

    // coeficientes de redistribuição e avisos
    let mut apoios: Vec<Apoio> = Vec::new();
    for i in 0..=N {
        let tipo = if i == 0 { if E0.engaste { "engaste" } else if E0.bal.is_some() { "balanço" } else { "apoio" } }
                   else if i == N { if EN.engaste { "engaste" } else if EN.bal.is_some() { "balanço" } else { "apoio" } }
                   else { "interno" };
        let fx = (i == 0 && !E0.engaste) || (i == N && !EN.engaste);
        let delta = if Sel[i].abs() > 1e-9 && (S[i] - Sel[i]).abs() > 1e-9 { Some(S[i] / Sel[i]) } else { None };
        apoios.push(Apoio { i, x: xAp[i], tipo: tipo.to_string(), fixo: fx, Sel: Sel[i], S: S[i], delta, R: R[i] });
        if let Some(d) = delta {
            if d < 0.75 - 1e-9 {
                avisos.push(format!("Apoio {}: δ = {} é menor que 0,75 (limite de redistribuição da NBR 6118, 14.6.4.3, para estruturas de nós fixos). Só é admitido com análise não linear ou plástica.", i + 1, to_fixed(d, 2).replace('.', ",")));
            } else if d > 1.0 + 1e-9 {
                avisos.push(format!("Apoio {}: o momento adotado é maior que o elástico (δ = {}). Isso não é redistribuição para baixo; confira se é isso mesmo.", i + 1, to_fixed(d, 2).replace('.', ",")));
            }
            if Sel[i] * S[i] < 0.0 { avisos.push(format!("Apoio {}: o momento adotado tem sinal oposto ao elástico.", i + 1)); }
        }
    }

    let fecho = vaos.iter().map(|x| jmax(x.fecho, x.fechoV)).fold(f64::NEG_INFINITY, jmax);
    let mut res = Analise {
        ok: true, N, apoios, vaos, vaosElasticos: vaosEl, temAdot,
        r, k, FA, FB, xAp, xTot, balEsq: E0.bal, balDir: EN.bal, esqEngaste: E0.engaste, dirEngaste: EN.engaste,
        diag: Diag { M: Md, V: Vd },
        checks: Checks { eqForca, eqMom, compat: compRel, nos: dif, fecho },
        carga, somaR, avisos, passos: Vec::new(),
    };
    res.passos = memoria(inp, &res);
    Ok(res)
}
