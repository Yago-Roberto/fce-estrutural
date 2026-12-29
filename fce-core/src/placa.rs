//! Placa delgada retangular (Kirchhoff) em elementos finitos ACM: 4 nós, com w, ∂w/∂x e ∂w/∂y em cada um. A malha tem linhas nas bordas
//! das cargas. Bordas: 'A' apoiada, 'E' engastada, 'L' livre. Serve a cargas parciais (parede, carga concentrada) e a bordas que as
//! tabelas não cobrem.
//!
//! Vãos em m e cargas em kN/m². Momentos em kN·m/m, positivos com tração embaixo; `w` sai multiplicado pela rigidez (divida por D em
//! kN·m para ter metros). `R` é a reação total de cada borda (kN) e `r`, a parcela de cada nó: a soma é a carga aplicada.
use std::sync::OnceLock;

const DIV: f64 = 16.0;
const MONO: [[i32; 2]; 12] = [[0, 0], [1, 0], [0, 1], [2, 0], [1, 1], [0, 2], [3, 0], [2, 1], [1, 2], [0, 3], [3, 1], [1, 3]];
const CANTO: [[usize; 2]; 4] = [[0, 0], [1, 0], [1, 1], [0, 1]];
type M12 = [[f64; 12]; 12];

/// Área com carga uniforme p (kN/m²), em m.
#[derive(Debug, Clone, Copy)]
pub struct Area { pub x0: f64, pub x1: f64, pub y0: f64, pub y1: f64, pub p: f64 }
/// Resposta de um caso, em `[i][j]` da malha. `R` e `r` na ordem esquerda, direita, inferior, superior; `r` é `None` na borda livre.
pub struct Caso { pub w: Vec<Vec<f64>>, pub mx: Vec<Vec<f64>>, pub my: Vec<Vec<f64>>, pub mxy: Vec<Vec<f64>>, pub R: [f64; 4], pub r: [Option<Vec<f64>>; 4] }
pub struct Placa { pub xs: Vec<f64>, pub ys: Vec<f64>, pub casos: Vec<Caso> }

fn mono(k: usize, dx: i32, dy: i32, x: f64, y: f64) -> f64 {
    let [a, b] = MONO[k];
    if a < dx || b < dy { return 0.0; }
    let mut c = 1.0;
    for q in 0..dx { c *= (a - q) as f64; }
    for q in 0..dy { c *= (b - q) as f64; }
    c * x.powi(a - dx) * y.powi(b - dy)
}
fn inversa(a: &M12) -> M12 {
    let mut m = [[0.0; 24]; 12];
    for i in 0..12 { m[i][..12].copy_from_slice(&a[i]); m[i][12 + i] = 1.0; }
    for i in 0..12 {
        let mut p = i;
        for k in i + 1..12 { if m[k][i].abs() > m[p][i].abs() { p = k; } }
        m.swap(i, p);
        let v = m[i][i];
        for x in m[i].iter_mut() { *x /= v; }
        let li = m[i];
        for (k, l) in m.iter_mut().enumerate() {
            let f = l[i];
            if k == i || f == 0.0 { continue; }
            for j in 0..24 { l[j] -= f * li[j]; }
        }
    }
    let mut r = [[0.0; 12]; 12];
    for i in 0..12 { r[i].copy_from_slice(&m[i][12..]); }
    r
}
/// Elemento de lados 1 × 1: funções de forma e as integrais dos produtos de curvaturas.
struct Base { f: M12, xx: M12, yy: M12, xy: M12, tt: M12 }
fn base() -> &'static Base {
    static B: OnceLock<Base> = OnceLock::new();
    B.get_or_init(|| {
        let mut c = [[0.0; 12]; 12];
        for (q, p) in CANTO.iter().enumerate() { for (d, e) in [[0, 0], [1, 0], [0, 1]].iter().enumerate() { for k in 0..12 { c[3 * q + d][k] = mono(k, e[0], e[1], p[0] as f64, p[1] as f64); } } }
        let f = inversa(&c);
        let integral = |a: [i32; 2], b: [i32; 2]| -> M12 {
            let mut p = [[0.0; 12]; 12];
            for k in 0..12 { for l in 0..12 {
                let c = mono(k, a[0], a[1], 1.0, 1.0) * mono(l, b[0], b[1], 1.0, 1.0);
                if c != 0.0 { p[k][l] = c / (((MONO[k][0] - a[0] + MONO[l][0] - b[0] + 1) * (MONO[k][1] - a[1] + MONO[l][1] - b[1] + 1)) as f64); }
            } }
            let mut r = [[0.0; 12]; 12];
            for g in 0..12 { for h in 0..12 { let mut s = 0.0; for k in 0..12 { for l in 0..12 { s += f[k][g] * p[k][l] * f[l][h]; } } r[g][h] = s; } }
            r
        };
        Base { xx: integral([2, 0], [2, 0]), yy: integral([0, 2], [0, 2]), xy: integral([2, 0], [0, 2]), tt: integral([1, 1], [1, 1]), f }
    })
}
fn escala(a: f64, b: f64) -> [f64; 12] { let mut s = [1.0; 12]; for k in 0..4 { s[3 * k + 1] = a; s[3 * k + 2] = b; } s }
fn rigidez(a: f64, b: f64, nu: f64) -> M12 {
    let (q, s) = (base(), escala(a, b));
    let mut k = [[0.0; 12]; 12];
    for g in 0..12 { for h in 0..12 { k[g][h] = s[g] * s[h] * (q.xx[g][h] * b / (a * a * a) + q.yy[g][h] * a / (b * b * b) + (nu * (q.xy[g][h] + q.xy[h][g]) + 2.0 * (1.0 - nu) * q.tt[g][h]) / (a * b)); } }
    k
}
/// Linhas da malha: as marcas e divisões de até `passo`; marca a menos de passo/8 da anterior é descartada.
fn linhas(l: f64, marcas: &[f64], passo: f64) -> Vec<f64> {
    let mut m: Vec<f64> = [0.0, l].into_iter().chain(marcas.iter().copied().filter(|x| *x > 0.0 && *x < l)).collect();
    m.sort_by(|a, b| a.total_cmp(b));
    let (mut t, mut out) = (vec![0.0], vec![0.0]);
    for &x in &m[1..] { if x - t[t.len() - 1] > passo / 8.0 && (x == l || l - x > passo / 8.0) { t.push(x); } }
    for w in t.windows(2) {
        let n = ((w[1] - w[0]) / passo - 1e-9).ceil() as usize;
        for k in 1..=n { out.push(if k == n { w[1] } else { w[0] + (w[1] - w[0]) * k as f64 / n as f64 }); }
    }
    out
}

struct El { i: usize, j: usize, a: f64, b: f64, d: [usize; 12], k: M12 }

/// Resolve a placa de lados lx × ly (m); `bd` na ordem esquerda, direita, inferior, superior: b'A', b'E' ou b'L'. `None` se faltar apoio.
pub fn resolver(lx: f64, ly: f64, bd: [u8; 4], nu: f64, casos: &[Vec<Area>]) -> Option<Placa> {
    let passo = lx.min(ly) / DIV;
    let (px, py) = ((2.0 * passo).min(passo.max(lx / 32.0)), (2.0 * passo).min(passo.max(ly / 32.0)));
    let xs = linhas(lx, &casos.iter().flatten().flat_map(|q| [q.x0, q.x1]).collect::<Vec<_>>(), px);
    let ys = linhas(ly, &casos.iter().flatten().flat_map(|q| [q.y0, q.y1]).collect::<Vec<_>>(), py);
    let (nx, ny) = (xs.len(), ys.len());
    let nn = nx * ny;
    let no = |i: usize, j: usize| if nx > ny { i * ny + j } else { j * nx + i };
    let mut livre = vec![true; 3 * nn];
    for j in 0..ny { for (b, i) in [(0, 0), (1, nx - 1)] { if bd[b] == b'L' { continue; } let k = 3 * no(i, j); livre[k] = false; livre[k + 2] = false; if bd[b] == b'E' { livre[k + 1] = false; } } }
    for i in 0..nx { for (b, j) in [(2, 0), (3, ny - 1)] { if bd[b] == b'L' { continue; } let k = 3 * no(i, j); livre[k] = false; livre[k + 1] = false; if bd[b] == b'E' { livre[k + 2] = false; } } }
    let mut n = 0;
    let num: Vec<Option<usize>> = livre.iter().map(|l| if *l { n += 1; Some(n - 1) } else { None }).collect();
    let (mut el, mut lb) = (Vec::new(), 0);
    for i in 0..nx - 1 { for j in 0..ny - 1 {
        let (a, b) = (xs[i + 1] - xs[i], ys[j + 1] - ys[j]);
        let mut d = [0; 12];
        for (q, (p, r)) in [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].into_iter().enumerate() { let z = 3 * no(p, r); d[3 * q] = z; d[3 * q + 1] = z + 1; d[3 * q + 2] = z + 2; }
        for g in 0..12 { for h in 0..12 { if let (Some(r), Some(s)) = (num[d[g]], num[d[h]]) { if r > s { lb = lb.max(r - s); } } } }
        el.push(El { i, j, a, b, d, k: rigidez(a, b, nu) });
    } }
    // LDLᵀ em banda; a[linha][coluna − linha + lb]
    let mut a = vec![vec![0.0f64; lb + 1]; n];
    for e in &el { for g in 0..12 { for h in 0..12 { if let (Some(r), Some(s)) = (num[e.d[g]], num[e.d[h]]) { if s <= r { a[r][s + lb - r] += e.k[g][h]; } } } } }
    for i in 0..n {
        let (ant, resto) = a.split_at_mut(i);
        let li = &mut resto[0];
        let ini = i.saturating_sub(lb);
        for j in ini..i {
            let lj = &ant[j];
            let mut s = li[j + lb - i];
            for k in ini.max(j.saturating_sub(lb))..j { s -= li[k + lb - i] * lj[k + lb - j]; }
            li[j + lb - i] = s;
        }
        let mut d = li[lb];
        for j in ini..i { let v = li[j + lb - i]; let l = v / ant[j][lb]; d -= v * l; li[j + lb - i] = l; }
        if !(d > 0.0) { return None; }
        li[lb] = d;
    }
    let f0 = &base().f;
    let saida = casos.iter().map(|cargas| {
        let (mut f, mut u, mut x, mut rea) = (vec![0.0; 3 * nn], vec![0.0; 3 * nn], vec![0.0; n], vec![0.0; 3 * nn]);
        for e in &el {
            let s = escala(e.a, e.b);
            for q in cargas {
                let (u0, u1) = (((q.x0 - xs[e.i]) / e.a).max(0.0), ((q.x1 - xs[e.i]) / e.a).min(1.0));
                let (v0, v1) = (((q.y0 - ys[e.j]) / e.b).max(0.0), ((q.y1 - ys[e.j]) / e.b).min(1.0));
                if u1 - u0 <= 1e-12 || v1 - v0 <= 1e-12 { continue; }
                let it: Vec<f64> = MONO.iter().map(|m| (u1.powi(m[0] + 1) - u0.powi(m[0] + 1)) / (m[0] + 1) as f64 * (v1.powi(m[1] + 1) - v0.powi(m[1] + 1)) / (m[1] + 1) as f64).collect();
                for g in 0..12 { let mut t = 0.0; for k in 0..12 { t += f0[k][g] * it[k]; } f[e.d[g]] += q.p * e.a * e.b * s[g] * t; }
            }
        }
        for k in 0..3 * nn { if let Some(r) = num[k] { x[r] = f[k]; } }
        for i in 0..n { let mut t = x[i]; for k in i.saturating_sub(lb)..i { t -= a[i][k + lb - i] * x[k]; } x[i] = t; }
        for i in 0..n { x[i] /= a[i][lb]; }
        for i in (0..n).rev() { let xi = x[i]; for k in i.saturating_sub(lb)..i { x[k] -= a[i][k + lb - i] * xi; } }
        for k in 0..3 * nn { if let Some(r) = num[k] { u[k] = x[r]; } }
        // momentos: média dos elementos que chegam a cada nó
        let zero = || vec![vec![0.0; ny]; nx];
        let mut r = Caso { w: zero(), mx: zero(), my: zero(), mxy: zero(), R: [0.0; 4], r: [None, None, None, None] };
        let mut q = zero();
        for e in &el {
            let s = escala(e.a, e.b);
            let mut co = [0.0; 12];
            for (m, c) in co.iter_mut().enumerate() { for g in 0..12 { *c += f0[m][g] * s[g] * u[e.d[g]]; } }
            for g in 0..12 { let mut t = 0.0; for h in 0..12 { t += e.k[g][h] * u[e.d[h]]; } rea[e.d[g]] += t; }
            for p in CANTO {
                let (i, j, px, py) = (e.i + p[0], e.j + p[1], p[0] as f64, p[1] as f64);
                let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
                for k in 0..12 { xx += co[k] * mono(k, 2, 0, px, py); yy += co[k] * mono(k, 0, 2, px, py); xy += co[k] * mono(k, 1, 1, px, py); }
                xx /= e.a * e.a; yy /= e.b * e.b; xy /= e.a * e.b;
                r.mx[i][j] -= xx + nu * yy; r.my[i][j] -= yy + nu * xx; r.mxy[i][j] -= (1.0 - nu) * xy; q[i][j] += 1.0;
            }
        }
        for i in 0..nx { for j in 0..ny { r.w[i][j] = u[3 * no(i, j)]; r.mx[i][j] /= q[i][j]; r.my[i][j] /= q[i][j]; r.mxy[i][j] /= q[i][j]; } }
        // o nó do canto divide a reação entre as duas bordas apoiadas
        for b in 0..4 {
            if bd[b] == b'L' { continue; }
            let v = b < 2;
            let m = if v { ny } else { nx };
            let lista: Vec<f64> = (0..m).map(|c| {
                let z = if v { no(if b == 0 { 0 } else { nx - 1 }, c) } else { no(c, if b == 2 { 0 } else { ny - 1 }) };
                let viz = if c == 0 { Some(if v { 2 } else { 0 }) } else if c == m - 1 { Some(if v { 3 } else { 1 }) } else { None };
                let t = f[3 * z] - rea[3 * z];
                if viz.is_some_and(|q| bd[q] != b'L') { t / 2.0 } else { t }
            }).collect();
            for t in &lista { r.R[b] += t; }
            r.r[b] = Some(lista);
        }
        r
    }).collect();
    Some(Placa { xs, ys, casos: saida })
}
