//! Lajes maciças retangulares: Marcus, Czerny, ruptura por charneiras plásticas, elementos finitos (com borda livre e balanço), reações, cortante, flecha, fissura e quantitativo.
//! ABNT NBR 6118:2026.
//!
//! Unidades de entrada: m, kN/m², kN·m/m, cm (seção), MPa. Internamente: kN e cm nas faixas de 1 m de largura.
//! Convenção: x horizontal (vão Lx), y vertical (vão Ly); bordas: esq (x = 0), dir (x = Lx), inf (y = 0), sup (y = Ly);
//! cada borda é 'A' (simplesmente apoiada), 'E' (engastada, com continuidade) ou 'L' (livre, só em elementos finitos).

use crate::czerny::CZERNY;
use crate::flexao;
use crate::js::{de_num, jmax, jmin, n1, nan, ou};
use crate::nucleo as N;
use crate::Recusa;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::collections::BTreeMap;

fn isnum(v: f64) -> bool { v.is_finite() }
fn isnum_o(v: Option<f64>) -> bool { v.is_some_and(|x| x.is_finite()) }
fn pos(v: f64) -> bool { isnum(v) && v > 0.0 }

pub const NOMES: [&str; 4] = ["esq", "dir", "inf", "sup"];
pub fn nome_borda(n: &str) -> &'static str {
    match n { "esq" => "esquerda", "dir" => "direita", "inf" => "inferior", _ => "superior" }
}
pub const BITOLAS: [f64; 6] = [5.0, 6.3, 8.0, 10.0, 12.5, 16.0]; // mm; 5,0 mm em CA-60, demais no aço escolhido
const ESP_MIN_PRATICO: f64 = 7.0; // cm, só para sugerir (não é limite da norma)

fn div_pos(t: &str) -> f64 { match t { "SS" => 8.0, "EA" => 14.22, _ => 24.0 } }
fn div_neg(t: &str) -> f64 { match t { "EA" => 8.0, _ => 12.0 } }
fn flex(t: &str) -> f64 { match t { "SS" => 5.0, "EA" => 2.0, _ => 1.0 } }
fn w_e() -> f64 { 1.0 / 3f64.sqrt() } // peso da borda engastada nas charneiras (60° a partir do engaste)
fn hmin(uso: &str) -> Option<f64> {
    match uso { "cobertura" => Some(7.0), "piso" => Some(8.0), "veiculo_leve" => Some(10.0), "veiculo_pesado" => Some(12.0), _ => None }
}
fn fator_min(t: &str) -> f64 { match t { "pos2" => 0.67, "pos1" => 1.0, "neg" => 1.0, "negBorda" => 0.67, _ => f64::NAN } }

// ---------- entrada ----------
/// Condições das quatro bordas: "A" (apoiada), "E" (engastada) ou "L" (livre).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Bordas {
    pub esq: Option<String>, pub dir: Option<String>, pub inf: Option<String>, pub sup: Option<String>,
}
impl Bordas {
    fn get(&self, n: &str) -> Option<&str> {
        match n { "esq" => self.esq.as_deref(), "dir" => self.dir.as_deref(), "inf" => self.inf.as_deref(), _ => self.sup.as_deref() }
    }
    pub fn e(&self, n: &str) -> bool { self.get(n) == Some("E") }
    fn valida(&self) -> bool { NOMES.iter().all(|n| matches!(self.get(n), Some("A") | Some("E") | Some("L"))) }
    pub fn livre(&self, n: &str) -> bool { self.get(n) == Some("L") }
    pub fn tem_livre(&self) -> bool { NOMES.iter().any(|n| self.livre(n)) }
    /// Balanço: nenhuma direção tem apoio nas duas bordas.
    pub fn em_balanco(&self) -> bool { (self.livre("esq") || self.livre("dir")) && (self.livre("inf") || self.livre("sup")) }
    /// Bordas livres na direção x ou y.
    fn livres(&self, x: bool) -> f64 { (if x { ["esq", "dir"] } else { ["inf", "sup"] }).iter().filter(|n| self.livre(n)).count() as f64 }
}

/// Valores por borda (momentos impostos, negativos adotados, escolhas de bitola): `null` = sem valor.
pub type PorNome = BTreeMap<String, Option<f64>>;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Campos {
    #[serde(deserialize_with = "de_num")] pub lx: f64,
    #[serde(deserialize_with = "de_num")] pub ly: f64,
    #[serde(deserialize_with = "de_num")] pub g: f64,
    #[serde(deserialize_with = "de_num")] pub q: f64,
    #[serde(deserialize_with = "de_num")] pub gf: f64,
    #[serde(deserialize_with = "de_num")] pub h: f64,
    #[serde(deserialize_with = "de_num")] pub c: f64,
    #[serde(deserialize_with = "de_num")] pub fck: f64,
    #[serde(deserialize_with = "de_num")] pub fyk: f64,
    #[serde(deserialize_with = "de_num")] pub gc: f64,
    #[serde(deserialize_with = "de_num")] pub gs: f64,
    pub uso: Option<String>,
    pub bordas: Option<Bordas>,
    pub metodo: Option<String>,
    pub modo: Option<String>,
    pub r: Option<f64>,
    pub X: Option<PorNome>,
    pub K: Option<f64>,
    pub padrao45: Option<bool>,
    pub negAdot: Option<PorNome>,
    pub escolhas: Option<PorNome>,
    #[serde(deserialize_with = "de_presente")] pub gpp: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub gg: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub gq: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub ppVal: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub apoio: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub psi1: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub psi2: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub t0: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub alphaE: Option<f64>,
    #[serde(deserialize_with = "de_presente")] pub caa: Option<f64>,
    pub vaoEixos: Option<bool>,
    pub aberturas: Option<Vec<EntAbertura>>,
    pub cargas: Option<Vec<EntCarga>>,
}

/// Abertura que atravessa a laje: tipo "R" ou "C", lados em cm (diâmetro em `ax` no circular), centro em m.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct EntAbertura {
    pub tipo: Option<String>,
    #[serde(deserialize_with = "de_num")] pub ax: f64, #[serde(deserialize_with = "de_num")] pub ay: f64,
    #[serde(deserialize_with = "de_num")] pub x: f64, #[serde(deserialize_with = "de_num")] pub y: f64,
}

/// Parede ("P", com `dir`, `comp` em m, `esp` em cm e carga em kN/m) ou carga concentrada ("C", com `ax` e `ay` em cm e carga em kN); centro em m.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct EntCarga {
    pub tipo: Option<String>, pub dir: Option<String>,
    #[serde(deserialize_with = "de_num")] pub x: f64, #[serde(deserialize_with = "de_num")] pub y: f64,
    #[serde(deserialize_with = "de_num")] pub comp: f64, #[serde(deserialize_with = "de_num")] pub esp: f64,
    #[serde(deserialize_with = "de_num")] pub ax: f64, #[serde(deserialize_with = "de_num")] pub ay: f64,
    #[serde(deserialize_with = "de_num")] pub g: f64, #[serde(deserialize_with = "de_num")] pub q: f64,
}

/// Campo opcional: ausente = `None`; nulo ou não numérico = `Some(NaN)` (no JavaScript, diferente de `undefined`).
fn de_presente<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> { Ok(Some(de_num(d)?)) }
fn fin(v: Option<f64>, padrao: f64) -> f64 { v.filter(|x| x.is_finite()).unwrap_or(padrao) }

impl Default for Campos {
    fn default() -> Self {
        Campos { lx: nan(), ly: nan(), g: nan(), q: nan(), gf: nan(), h: nan(), c: nan(), fck: nan(), fyk: nan(), gc: nan(), gs: nan(),
                 uso: None, bordas: None, metodo: None, modo: None, r: None, X: None, K: None, padrao45: None, negAdot: None, escolhas: None,
                 gpp: None, gg: None, gq: None, ppVal: None, apoio: None, psi1: None, psi2: None, t0: None, alphaE: None, caa: None, vaoEixos: None, aberturas: None, cargas: None }
    }
}

/// Entrada de `dimensionar`. O resultado devolve a entrada como foi recebida (`entrada`), por isso guarda o JSON original.
#[derive(Debug, Clone)]
pub struct Entrada { pub raw: Value, pub campos: Campos }

impl std::ops::Deref for Entrada { type Target = Campos; fn deref(&self) -> &Campos { &self.campos } }

impl Entrada {
    pub fn nova(campos: Campos) -> Entrada { Entrada { raw: serde_json::to_value(&campos).unwrap_or(Value::Null), campos } }
}
impl<'de> Deserialize<'de> for Entrada {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Entrada, D::Error> {
        let raw = Value::deserialize(d)?;
        let campos: Campos = serde_json::from_value(raw.clone()).map_err(serde::de::Error::custom)?;
        Ok(Entrada { raw, campos })
    }
}
impl Serialize for Entrada {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { self.raw.serialize(s) }
}

/// Valores por borda, sempre com as quatro chaves.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Neg4 { pub esq: f64, pub dir: f64, pub inf: f64, pub sup: f64 }
impl Neg4 {
    pub fn get(&self, n: &str) -> f64 { match n { "esq" => self.esq, "dir" => self.dir, "inf" => self.inf, _ => self.sup } }
    pub fn set(&mut self, n: &str, v: f64) { match n { "esq" => self.esq = v, "dir" => self.dir = v, "inf" => self.inf = v, _ => self.sup = v } }
}

// ---------- tipos de faixa ----------
fn tipo_faixa(b1: bool, b2: bool) -> &'static str {
    match (b1 as u8) + (b2 as u8) { 0 => "SS", 1 => "EA", _ => "EE" }
}
pub fn tipos(b: &Bordas) -> (&'static str, &'static str) {
    (tipo_faixa(b.e("esq"), b.e("dir")), tipo_faixa(b.e("inf"), b.e("sup")))
}

// ---------- Marcus ----------
#[derive(Debug, Clone, Serialize)]
pub struct Marcus {
    pub tx: String, pub ty: String, pub la: f64, pub kx: f64, pub vx: f64, pub vy: f64, pub dx: f64, pub dy: f64,
    pub Cmx: f64, pub Cmy: f64, pub Cnx: f64, pub Cny: f64,
}

/// Coeficientes: Mx = Cmx·p·Lx², My = Cmy·p·Ly², negativo em x = Cnx·p·Lx², negativo em y = Cny·p·Ly².
pub fn marcus(tx: &str, ty: &str, lx: f64, ly: f64) -> Marcus {
    let la = ly / lx;
    let la4 = la.powf(4.0);
    let kx = la4 * flex(ty) / (la4 * flex(ty) + flex(tx));
    let (dx, dy) = (div_pos(tx), div_pos(ty));
    let vx = 1.0 - 20.0 * kx / (3.0 * dx * la * la);
    let vy = 1.0 - 20.0 * (1.0 - kx) * la * la / (3.0 * dy);
    Marcus { tx: tx.into(), ty: ty.into(), la, kx, vx, vy, dx, dy, Cmx: kx * vx / dx, Cmy: (1.0 - kx) * vy / dy,
             Cnx: if tx == "SS" { 0.0 } else { kx / div_neg(tx) }, Cny: if ty == "SS" { 0.0 } else { (1.0 - kx) / div_neg(ty) } }
}

// ---------- Czerny ----------
#[derive(Debug, Clone, Serialize)]
pub struct KCzerny { pub ax: f64, pub ay: f64, pub bx: f64, pub by: f64, pub a2: f64 }

fn caso_czerny(n_maior: u8, n_menor: u8) -> &'static str {
    match (n_maior, n_menor) {
        (0, 0) => "1", (0, 1) => "2A", (1, 0) => "2B", (1, 1) => "3", (0, 2) => "4A", (2, 0) => "4B", (1, 2) => "5A", (2, 1) => "5B", _ => "6",
    }
}

fn interp_czerny(caso: &str, lamb: f64) -> KCzerny {
    let tab: &[[f64; 6]] = CZERNY.iter().find(|(k, _)| *k == caso).map(|(_, t)| *t).unwrap();
    let linha = |r: &[f64; 6]| KCzerny { ax: r[1], ay: r[2], bx: r[3], by: r[4], a2: r[5] };
    if lamb > 2.0 { // interpola entre lambda = 2 e o limite unidirecional ('> 2') entre 2 e 4, sem salto
        let (r2, rl) = (&tab[tab.len() - 2], &tab[tab.len() - 1]);
        let u = jmin((lamb - 2.0) / 2.0, 1.0);
        let f = |k: usize| r2[k] + u * (rl[k] - r2[k]);
        return KCzerny { ax: f(1), ay: f(2), bx: f(3), by: f(4), a2: f(5) };
    }
    for i in 0..tab.len() - 2 {
        if lamb <= tab[i + 1][0] + 1e-12 {
            let (r0, r1) = (&tab[i], &tab[i + 1]);
            let f = (lamb - r0[0]) / (r1[0] - r0[0]);
            return KCzerny { ax: r0[1] + f * (r1[1] - r0[1]), ay: r0[2] + f * (r1[2] - r0[2]), bx: r0[3] + f * (r1[3] - r0[3]),
                             by: r0[4] + f * (r1[4] - r0[4]), a2: r0[5] + f * (r1[5] - r0[5]) };
        }
    }
    linha(&tab[tab.len() - 2])
}

#[derive(Debug, Clone, Serialize)]
pub struct Czerny {
    pub caso: String, pub lambda: f64, pub lmin: f64, pub k: KCzerny, pub Mx: f64, pub My: f64, pub neg: Neg4,
    #[serde(skip_serializing_if = "Option::is_none")] pub wElastMm: Option<f64>,
}

fn neg4(b: &Bordas, nx: f64, ny: f64) -> Neg4 {
    Neg4 { esq: if b.e("esq") { nx } else { 0.0 }, dir: if b.e("dir") { nx } else { 0.0 }, inf: if b.e("inf") { ny } else { 0.0 }, sup: if b.e("sup") { ny } else { 0.0 } }
}

fn momentos_czerny(lx: f64, ly: f64, p: f64, b: &Bordas) -> Czerny {
    let n_v = b.e("esq") as u8 + b.e("dir") as u8;
    let n_h = b.e("inf") as u8 + b.e("sup") as u8;
    let swap = lx > ly;
    let lmin = if swap { ly } else { lx };
    let lmax = if swap { lx } else { ly };
    let lamb = lmax / lmin;
    let caso = caso_czerny(if swap { n_h } else { n_v }, if swap { n_v } else { n_h });
    let k = interp_czerny(caso, lamb);
    let mx_c = p * lmin * lmin / k.ax;
    let my_c = p * lmin * lmin / k.ay;
    let nx_c = if k.bx > 0.0 { p * lmin * lmin / k.bx } else { 0.0 };
    let ny_c = if k.by > 0.0 { p * lmin * lmin / k.by } else { 0.0 };
    let (Mx, My) = if swap { (my_c, mx_c) } else { (mx_c, my_c) };
    let (nx, ny) = if swap { (ny_c, nx_c) } else { (nx_c, ny_c) };
    Czerny { caso: caso.into(), lambda: lamb, lmin, k, Mx, My, neg: neg4(b, nx, ny), wElastMm: None }
}

#[derive(Debug, Clone, Serialize)]
pub struct MomMarcus { pub c: Marcus, pub Mx: f64, pub My: f64, pub neg: Neg4 }

pub fn momentosMarcus(lx: f64, ly: f64, p: f64, b: &Bordas) -> MomMarcus {
    let (tx, ty) = tipos(b);
    let c = marcus(tx, ty, lx, ly);
    let (Mx, My) = (c.Cmx * p * lx * lx, c.Cmy * p * ly * ly);
    let (nx, ny) = (c.Cnx * p * lx * lx, c.Cny * p * ly * ly);
    MomMarcus { c, Mx, My, neg: neg4(b, nx, ny) }
}

// ---------- reações pelas charneiras (áreas de influência com pesos) ----------
type Poly = Vec<[f64; 2]>;

/// Mantém f(p) <= 0 (Sutherland-Hodgman com f linear).
fn recortar(poly: &[[f64; 2]], f: &dyn Fn([f64; 2]) -> f64) -> Poly {
    let n = poly.len();
    let mut out: Poly = Vec::new();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (fa, fb) = (f(a), f(b));
        if fa <= 0.0 { out.push(a); }
        if (fa < 0.0 && fb > 0.0) || (fa > 0.0 && fb < 0.0) {
            let t = fa / (fa - fb);
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    out
}

fn area(poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    let mut s = 0.0;
    for i in 0..n { let (a, b) = (poly[i], poly[(i + 1) % n]); s += a[0] * b[1] - b[0] * a[1]; }
    s.abs() / 2.0
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Polys { pub esq: Poly, pub dir: Poly, pub inf: Poly, pub sup: Poly }
impl Polys {
    fn get(&self, n: &str) -> &Poly { match n { "esq" => &self.esq, "dir" => &self.dir, "inf" => &self.inf, _ => &self.sup } }
    fn set(&mut self, n: &str, p: Poly) { match n { "esq" => self.esq = p, "dir" => self.dir = p, "inf" => self.inf = p, _ => self.sup = p } }
}

#[derive(Debug, Clone, Serialize)]
pub struct Reacoes { pub R: Neg4, pub Rpico: Neg4, pub A: Neg4, pub polys: Polys, pub total: f64, pub G: Neg4, pub Q: Neg4 }

pub fn reacoes(lx: f64, ly: f64, p: f64, b: &Bordas) -> Reacoes {
    let dist = |k: usize, q: [f64; 2]| -> f64 { match k { 0 => q[0], 1 => lx - q[0], 2 => q[1], _ => ly - q[1] } };
    let w: Vec<f64> = NOMES.iter().map(|n| if b.e(n) { w_e() } else { 1.0 }).collect();
    let comp = [ly, ly, lx, lx];
    let (mut R, mut A, mut polys, mut tot) = (Neg4::default(), Neg4::default(), Polys::default(), 0.0);
    for i in 0..4 {
        let mut poly: Poly = vec![[0.0, 0.0], [lx, 0.0], [lx, ly], [0.0, ly]];
        for j in 0..4 {
            if poly.is_empty() { break; }
            if j == i { continue; }
            poly = recortar(&poly, &|q| w[i] * dist(i, q) - w[j] * dist(j, q));
        }
        let ar = if poly.len() >= 3 { area(&poly) } else { 0.0 };
        A.set(NOMES[i], ar); R.set(NOMES[i], p * ar / comp[i]); polys.set(NOMES[i], poly); tot += ar;
    }
    let mut Rpico = Neg4::default(); // pico da distribuição da charneira (triangular ou trapezoidal), kN/m
    for (i, n) in NOMES.iter().enumerate() { Rpico.set(n, p * polys.get(n).iter().fold(0.0, |m, q| jmax(m, dist(i, *q)))); }
    Reacoes { R, Rpico, A, polys, total: tot, G: Neg4::default(), Q: Neg4::default() }
}

// ---------- ruptura: charneiras plásticas ----------
#[derive(Debug, Clone, Serialize)]
pub struct Orient {
    pub fam: String, pub s: f64, pub l: f64, pub curtoX: bool, pub sx: bool, pub inv: bool, pub S: [&'static str; 2], pub L: [&'static str; 2],
}

/// Família 'A': crista paralela ao lado maior; 'B': crista paralela ao lado menor.
pub fn orientar(lx: f64, ly: f64, fam: &str) -> Orient {
    let curto_x = lx <= ly;
    let b = fam == "B";
    let rx = curto_x != b; // rx: a crista é paralela a y e s corre ao longo de x
    Orient { fam: if b { "B" } else { "A" }.into(), s: if rx { lx } else { ly }, l: if rx { ly } else { lx }, curtoX: curto_x, sx: rx, inv: b,
             S: if rx { ["esq", "dir"] } else { ["inf", "sup"] }, L: if rx { ["inf", "sup"] } else { ["esq", "dir"] } }
}

/// Parâmetros do padrão de ruptura (s = lado menor, l = lado maior, K = m_l/m_s, fS/fL = bordas engastadas, Sv/Lv = momentos impostos).
pub struct ParR { pub s: f64, pub l: f64, pub p: f64, pub K: f64, pub razao: bool, pub r: f64, pub fS: [f64; 2], pub fL: [f64; 2], pub Sv: [f64; 2], pub Lv: [f64; 2] }

struct Interno { F: f64, c: f64, a1: f64, a2: f64, m: f64 }

/// Para um m_s dado, minimiza sobre (c, a1, a2) e devolve F(m) = (carga) − (resistência) e o padrão.
fn interno(m: f64, P: &ParR) -> Interno {
    let (s, l, p, K) = (P.s, P.l, P.p, P.K);
    let S1 = if P.razao { P.r * m * P.fS[0] } else { P.Sv[0] };
    let S2 = if P.razao { P.r * m * P.fS[1] } else { P.Sv[1] };
    let L1 = if P.razao { P.r * K * m * P.fL[0] } else { P.Lv[0] };
    let L2 = if P.razao { P.r * K * m * P.fL[1] } else { P.Lv[1] };
    let (al1, al2) = (l * (m + S1), l * (m + S2));
    let (be1, be2) = (s * (K * m + L1), s * (K * m + L2));
    let eps = 1e-9;
    let k = p * s / 6.0;
    let (r1, r2) = (jmax(al1, 0.0).sqrt(), jmax(al2, 0.0).sqrt());
    let (c, fc);
    if r1 + r2 < eps { c = s / 2.0; fc = 0.0; }
    else {
        let c0 = s * r1 / (r1 + r2);
        c = jmin(jmax(c0, s * 1e-6), s * (1.0 - 1e-6));
        fc = al1 / c + al2 / (s - c);
    }
    let (b1, b2) = (jmax(be1, 0.0).sqrt(), jmax(be2, 0.0).sqrt());
    let mut a1 = b1 / k.sqrt(); // sem restrição: a_i = sqrt(β_i/k)
    let mut a2 = b2 / k.sqrt();
    if a1 + a2 > l { // crista de comprimento nulo: a1 + a2 = l
        if b1 + b2 < eps { a1 = l / 2.0; a2 = l / 2.0; } else { a1 = l * b1 / (b1 + b2); a2 = l * b2 / (b1 + b2); }
    }
    a1 = jmax(a1, l * 1e-6); a2 = jmax(a2, l * 1e-6);
    let fa = k * (a1 + a2) + be1 / a1 + be2 / a2;
    Interno { F: p * s * l / 2.0 - fc - fa, c, a1, a2, m: f64::NAN }
}

/// Resistência m_s para um padrão fixo (c, a1, a2).
pub fn msPadrao(c: f64, a1: f64, a2: f64, P: &ParR) -> f64 {
    let (s, l, K) = (P.s, P.l, P.K);
    let EW = P.p * s * (3.0 * l - a1 - a2) / 6.0;
    let D = l * (1.0 / c + 1.0 / (s - c)) + K * s * (1.0 / a1 + 1.0 / a2);
    if P.razao {
        let Dn = P.r * (l * (P.fS[0] / c + P.fS[1] / (s - c)) + K * s * (P.fL[0] / a1 + P.fL[1] / a2));
        return EW / (D + Dn);
    }
    let N = l * (P.Sv[0] / c + P.Sv[1] / (s - c)) + s * (P.Lv[0] / a1 + P.Lv[1] / a2);
    (EW - N) / D
}

fn resolver_ruptura(P: &ParR) -> Interno {
    let mut f0 = interno(0.0, P);
    if f0.F <= 0.0 { f0.m = 0.0; return f0; }
    let (mut lo, mut hi) = (0.0, P.p * P.s * P.s);
    let mut k = 0;
    while k < 80 && interno(hi, P).F > 0.0 { hi *= 2.0; k += 1; }
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        if interno(mid, P).F > 0.0 { lo = mid; } else { hi = mid; }
        if hi - lo < 1e-15 * jmax(1.0, hi) { break; }
    }
    let mut r = interno((lo + hi) / 2.0, P);
    r.m = (lo + hi) / 2.0;
    r
}

/// Entrada da ruptura: p = carga de cálculo; K = momento do vão maior / momento do vão menor (padrão (menor/maior)²).
#[derive(Debug, Clone, Default)]
pub struct EntradaRuptura {
    pub lx: f64, pub ly: f64, pub p: f64, pub bordas: Bordas, pub modo: Option<String>, pub r: Option<f64>, pub X: Option<PorNome>, pub K: Option<f64>, pub padrao45: bool,
}

fn x_de(x: &Option<PorNome>, n: &str) -> Option<f64> { x.as_ref().and_then(|m| m.get(n).copied().flatten()) }

fn validar_ruptura(i: &EntradaRuptura) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    if !pos(i.lx) { e.push("Lx deve ser maior que zero.".into()); }
    if !pos(i.ly) { e.push("Ly deve ser maior que zero.".into()); }
    if !pos(i.p) { e.push("A carga deve ser maior que zero.".into()); }
    if let Some(k) = i.K { if !pos(k) { e.push("K = my/mx deve ser maior que zero.".into()); } }
    let modo = i.modo.as_deref();
    if modo != Some("razao") && modo != Some("imposto") { e.push("Escolha como obter os momentos negativos (razão borda/vão ou valores impostos).".into()); }
    let nE = NOMES.iter().filter(|n| i.bordas.e(n)).count();
    if modo == Some("razao") && nE > 0 && !(isnum_o(i.r) && i.r.unwrap() >= 1.5) { e.push("A razão entre momento de borda e de vão deve ser no mínimo 1,5 (14.7.4).".into()); }
    if modo == Some("imposto") {
        for n in NOMES.iter() {
            let xv = x_de(&i.X, n);
            if i.bordas.e(n) && !(isnum_o(xv) && xv.unwrap() >= 0.0) { e.push(format!("Informe o momento negativo da borda {} (zero ou maior).", nome_borda(n))); }
        }
    }
    e
}

#[derive(Debug, Clone, Serialize)]
pub struct Rup {
    pub ok: bool, pub K: f64, pub Klong: f64, pub fam: String, pub orient: Orient, pub ms: f64, pub ml: f64, pub Mcurto: f64, pub Mlongo: f64, pub Mx: f64, pub My: f64,
    pub neg: Neg4, pub c: f64, pub a1: f64, pub a2: f64, pub R: Neg4, pub Rpico: Neg4, pub A: Neg4, pub polys: Polys,
    pub razaoBorda: BTreeMap<String, f64>, pub avisos: Vec<String>,
}

/// Ruptura por charneiras: a família 'B' só vale se exigir mais momento do vão menor que a 'A'.
pub fn ruptura(i: &EntradaRuptura) -> Result<Rup, Recusa> {
    let erros = validar_ruptura(i);
    if !erros.is_empty() { return Err(Recusa::nova(erros)); }
    let a = ruptura_fam(i, "A");
    if i.padrao45 { return Ok(a); }
    let b = ruptura_fam(i, "B");
    Ok(if b.Mcurto > a.Mcurto * (1.0 + 1e-12) + 1e-300 { b } else { a })
}

fn ruptura_fam(i: &EntradaRuptura, fam: &str) -> Rup {
    let o = orientar(i.lx, i.ly, fam);
    let Klong = if isnum_o(i.K) && i.K.unwrap() > 0.0 { i.K.unwrap() } else { (jmin(i.lx, i.ly) / jmax(i.lx, i.ly)).powf(2.0) };
    let K = if o.inv { 1.0 / Klong } else { Klong }; // K = m_l/m_s da família
    let fl = |n: &str| if i.bordas.e(n) { 1.0 } else { 0.0 };
    let _nE = fl(o.S[0]) + fl(o.S[1]) + fl(o.L[0]) + fl(o.L[1]);
    let xv = |n: &str| ou(x_de(&i.X, n), 0.0);
    let P = ParR { s: o.s, l: o.l, p: i.p, K, razao: i.modo.as_deref() == Some("razao") && _nE > 0.0, r: if _nE > 0.0 { i.r.unwrap_or(f64::NAN) } else { 0.0 },
                   fS: [fl(o.S[0]), fl(o.S[1])], fL: [fl(o.L[0]), fl(o.L[1])],
                   Sv: [fl(o.S[0]) * xv(o.S[0]), fl(o.S[1]) * xv(o.S[1])], Lv: [fl(o.L[0]) * xv(o.L[0]), fl(o.L[1]) * xv(o.L[1])] };
    let (ms, mut c, mut a1, mut a2);
    if i.padrao45 {
        c = o.s / 2.0; a1 = o.s / 2.0; a2 = o.s / 2.0;
        ms = jmax(msPadrao(c, a1, a2, &P), 0.0);
    } else {
        let sol = resolver_ruptura(&P);
        ms = sol.m; c = sol.c; a1 = sol.a1; a2 = sol.a2;
        if ms <= 0.0 { c = o.s / 2.0; a1 = o.s / 2.0; a2 = o.s / 2.0; } // positivo nulo: padrão usual a 45° só para as reações
    }
    let ml = K * ms;
    let S = [if P.razao { P.r * ms * P.fS[0] } else { P.Sv[0] }, if P.razao { P.r * ms * P.fS[1] } else { P.Sv[1] }];
    let L = [if P.razao { P.r * ml * P.fL[0] } else { P.Lv[0] }, if P.razao { P.r * ml * P.fL[1] } else { P.Lv[1] }];
    let mut neg = Neg4::default();
    neg.set(o.S[0], S[0]); neg.set(o.S[1], S[1]); neg.set(o.L[0], L[0]); neg.set(o.L[1], L[1]);
    // reações: áreas das regiões do padrão (14.7.6.1-a); (u, v) = (ao longo de s, ao longo de l)
    let q = i.p;
    let mut Ar = Neg4::default();
    Ar.set(o.S[0], c * (2.0 * o.l - a1 - a2) / 2.0); Ar.set(o.S[1], (o.s - c) * (2.0 * o.l - a1 - a2) / 2.0);
    Ar.set(o.L[0], o.s * a1 / 2.0); Ar.set(o.L[1], o.s * a2 / 2.0);
    let mut R = Neg4::default();
    for n in NOMES.iter() { let len = if *n == o.S[0] || *n == o.S[1] { o.l } else { o.s }; R.set(n, q * Ar.get(n) / len); }
    let mut Rpico = Neg4::default(); // maior profundidade da região
    Rpico.set(o.S[0], q * c); Rpico.set(o.S[1], q * (o.s - c)); Rpico.set(o.L[0], q * a1); Rpico.set(o.L[1], q * a2);
    let uv = |u: f64, v: f64| -> [f64; 2] { if o.sx { [u, v] } else { [v, u] } };
    let mut polys = Polys::default();
    polys.set(o.S[0], vec![uv(0.0, 0.0), uv(c, a1), uv(c, o.l - a2), uv(0.0, o.l)]);
    polys.set(o.S[1], vec![uv(o.s, 0.0), uv(o.s, o.l), uv(c, o.l - a2), uv(c, a1)]);
    polys.set(o.L[0], vec![uv(0.0, 0.0), uv(o.s, 0.0), uv(c, a1)]);
    polys.set(o.L[1], vec![uv(0.0, o.l), uv(c, o.l - a2), uv(o.s, o.l)]);
    let (curto_x, inv) = (o.curtoX, o.inv);
    let mut res = Rup {
        ok: true, K, Klong, fam: o.fam.clone(), orient: o.clone(), ms, ml, Mcurto: if inv { ml } else { ms }, Mlongo: if inv { ms } else { ml },
        Mx: if curto_x { if inv { ml } else { ms } } else if inv { ms } else { ml },
        My: if curto_x { if inv { ms } else { ml } } else if inv { ml } else { ms },
        neg, c, a1, a2, R, Rpico, A: Ar, polys, razaoBorda: BTreeMap::new(), avisos: Vec::new(),
    };
    // razão borda/vão (14.7.4): ≥ 1,5 nos bordos com continuidade
    for n in NOMES.iter() {
        if !i.bordas.e(n) { continue; }
        let base = if *n == o.S[0] || *n == o.S[1] { ms } else { ml };
        let rz = if base > 1e-12 { neg.get(n) / base } else { f64::INFINITY };
        res.razaoBorda.insert(n.to_string(), rz);
        if rz < 1.5 - 1e-9 {
            res.avisos.push(format!("Borda {}: razão borda/vão = {} (a norma pede no mínimo 1,5; 14.7.4).", nome_borda(n), if rz.is_finite() { n1(rz, 2) } else { "∞".to_string() }));
        }
    }
    if ms <= 1e-12 { res.avisos.push("Os momentos negativos informados já equilibram a carga; o momento positivo calculado é nulo (vale a armadura mínima).".into()); }
    res
}

// ---------- armadura das faixas ----------
pub fn interpRho(fck: f64) -> f64 { flexao::interpTab(fck) }

/// Materiais da laje: o limite x/d pode ser reduzido (ruptura: 14.7.4).
pub fn matLaje(fck: f64, fyk: f64, gc: f64, gs: f64, xiMax: Option<f64>) -> flexao::Materiais {
    let mut m = flexao::materiais(&flexao::Entrada { fck, fyk, gc, gs, ..Default::default() });
    if let Some(x) = xiMax { if isnum(x) { m.xiLim = jmin(m.xiLim, x); } }
    m
}

fn areaBarra(phi: f64) -> f64 { std::f64::consts::PI * (phi / 10.0).powf(2.0) / 4.0 }
fn fykBarra(phi: f64, fyk: f64) -> f64 { if phi == 5.0 { 600.0 } else { fyk } }

pub struct FaixaFlexao { pub m: flexao::Materiais, pub g: flexao::Geometria, pub f: flexao::ResFlexao }

/// Faixa de 1 m: dimensiona para o momento de cálculo Md (kN·m/m) com a camada de armadura a dl (cm) da face tracionada.
pub fn flexaoFaixa(par: &ParFaixa, dl: f64) -> FaixaFlexao {
    let m = matLaje(par.fck, par.fyk, par.gc, par.gs, par.xiMax);
    let g = flexao::geometria(&flexao::Entrada { secao: "R".into(), bw: 100.0, h: par.h, dl, ..Default::default() });
    let f = flexao::flexao(&m, &g, par.Md * 100.0);
    FaixaFlexao { m, g, f }
}

/// Parâmetros de uma faixa. `tipo`: "pos1", "pos2", "sec" ou "neg".
#[derive(Debug, Clone)]
pub struct ParFaixa {
    pub fck: f64, pub fyk: f64, pub gc: f64, pub gs: f64, pub h: f64, pub c: f64, pub Md: f64, pub xiMax: Option<f64>,
    pub tipo: String, pub offsetFi: f64, pub AsPrincipal: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpcaoFaixa {
    pub phi: f64, pub fyk: f64, pub A1: f64, pub dl: f64, pub d: f64, pub ok: bool, pub motivos: Vec<String>, pub As: f64, pub xi: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub AsMin: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub AsAdot: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub sCalc: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub sMax: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub s: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Asef: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpcoesFaixa { pub opcoes: Vec<OpcaoFaixa>, pub sugerida: i64 }

/// Opções por bitola: As necessária (com d da bitola), mínima, espaçamento máximo e adotado.
pub fn opcoesFaixa(par: &ParFaixa) -> OpcoesFaixa {
    let h = par.h;
    let sec = par.tipo == "sec";
    let fatorMin = if sec { f64::NAN } else { fator_min(&par.tipo) };
    let rho = interpRho(par.fck);
    let mut out: Vec<OpcaoFaixa> = Vec::new();
    for &phi in BITOLAS.iter() {
        let fy = fykBarra(phi, par.fyk);
        let dl = par.c + par.offsetFi / 10.0 + phi / 20.0;
        let ff = flexaoFaixa(&ParFaixa { fyk: fy, ..par.clone() }, dl);
        let mut op = OpcaoFaixa { phi, fyk: fy, A1: areaBarra(phi), dl, d: h - dl, ok: true, motivos: vec![], As: f64::NAN, xi: f64::NAN,
                                  x: None, AsMin: None, AsAdot: None, sCalc: None, sMax: None, s: None, Asef: None };
        if ff.f.dupla || ff.f.erro.is_some() {
            op.ok = false; op.As = f64::NAN; op.motivos.push("x/d acima do limite: aumente h".into());
            op.xi = ff.f.xi; out.push(op); continue;
        }
        op.As = ff.f.As; op.xi = ff.f.xi; op.x = Some(ff.f.x);
        let AsMin = if sec { jmax(jmax(0.2 * par.AsPrincipal, 0.9), 0.5 * rho / 100.0 * 100.0 * h) } else { fatorMin * rho / 100.0 * 100.0 * h };
        op.AsMin = Some(AsMin);
        let AsAdot = jmax(op.As, AsMin);
        op.AsAdot = Some(AsAdot);
        let sCalc = 100.0 * op.A1 / AsAdot;
        let sMax = if sec { 33.0 } else { jmin(2.0 * h, 20.0) };
        op.sCalc = Some(sCalc); op.sMax = Some(sMax);
        let s = (jmin(sCalc, sMax) + 1e-9).floor();
        op.s = Some(s); op.Asef = Some(if s > 0.0 { 100.0 * op.A1 / s } else { f64::INFINITY });
        if phi == 5.0 && par.fyk < 500.0 { op.ok = false; op.motivos.push("Ø5,0 só existe em CA-60; com o aço escolhido esta opção não vale".into()); }
        if phi > h * 10.0 / 8.0 + 1e-9 { op.ok = false; op.motivos.push("Ø > h/8 (20.1)".into()); }
        if s < ESP_MIN_PRATICO { op.ok = false; op.motivos.push(format!("espaçamento < {} cm", ESP_MIN_PRATICO)); }
        out.push(op);
    }
    let mut melhor: i64 = -1;
    for (idx, op) in out.iter().enumerate() {
        if op.ok {
            let sel = if melhor < 0 { true } else {
                let b = &out[melhor as usize];
                op.Asef.unwrap() < b.Asef.unwrap() - 1e-9 || ((op.Asef.unwrap() - b.Asef.unwrap()).abs() < 1e-9 && op.phi > b.phi)
            };
            if sel { melhor = idx as i64; }
        }
    }
    OpcoesFaixa { opcoes: out, sugerida: melhor }
}

// ---------- cortante sem armadura transversal (19.4.1) ----------
#[derive(Debug, Clone)]
pub struct ParCortante { pub fck: f64, pub gc: f64, pub d: f64, pub As1: f64, pub VSd: f64, pub metade: bool }

#[derive(Debug, Clone, Serialize)]
pub struct Cortante { pub fctd: f64, pub tauRd: f64, pub k: f64, pub rho1: f64, pub VRd1: f64, pub VSd: f64, pub ok: bool, pub razao: f64 }

pub fn cortanteLaje(par: &ParCortante) -> Cortante {
    let c = N::cortante_laje(&N::ParCortanteLaje { fck: par.fck, fckMax: Some(60.0), gc: par.gc, d: par.d, bw: Some(100.0), As1: Some(par.As1),
                                                   metade: par.metade, ..Default::default() }); // núcleo comum; kN/m
    let VRd1 = c.VRd1;
    Cortante { fctd: c.fctd, tauRd: c.tauRd, k: c.k, rho1: c.rho1, VRd1, VSd: par.VSd, ok: par.VSd <= VRd1 + 1e-9, razao: par.VSd / VRd1 }
}

#[derive(Debug, Clone, Serialize)]
pub struct CortanteBorda {
    pub Rk: f64, pub Rpico: f64,
    #[serde(flatten)] pub c: Cortante,
}

// ---------- tabela de momentos resistentes (ARMADURA) ----------
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ParTabela {
    #[serde(deserialize_with = "de_num")] pub fck: f64,
    #[serde(deserialize_with = "de_num")] pub fyk: f64,
    #[serde(deserialize_with = "de_num")] pub gc: f64,
    #[serde(deserialize_with = "de_num")] pub gs: f64,
    #[serde(deserialize_with = "de_num")] pub gf: f64,
    #[serde(deserialize_with = "de_num")] pub h: f64,
    #[serde(deserialize_with = "de_num")] pub c: f64,
    pub xiMax: Option<f64>, pub esp: Option<Vec<f64>>, pub phis: Option<Vec<f64>>, pub fyks: Option<Vec<f64>>, pub dl: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CelTab { pub phi: f64, pub As: f64, pub y: f64, pub xi: f64, pub MRd: f64, pub Mk: f64, pub ok: bool }
#[derive(Debug, Clone, Serialize)]
pub struct LinhaTab { pub s: f64, pub cel: Vec<CelTab> }
#[derive(Debug, Clone, Serialize)]
pub struct TabelaArmadura { pub m: flexao::Materiais, pub phis: Vec<f64>, pub linhas: Vec<LinhaTab>, pub xiLim: f64 }

/// Mk,max (kN·m/m) para cada bitola e espaçamento, h e d' dados; `ok` falso se x/d passar do limite.
pub fn tabelaArmadura(par: &ParTabela) -> TabelaArmadura {
    let esp: Vec<f64> = par.esp.clone().unwrap_or_else(|| (6..=25).map(|s| s as f64).collect());
    let phis: Vec<f64> = par.phis.clone().unwrap_or_else(|| BITOLAS.to_vec());
    let m = matLaje(par.fck, par.fyk, par.gc, par.gs, par.xiMax);
    let linhas = esp.iter().map(|&s| LinhaTab {
        s,
        cel: phis.iter().enumerate().map(|(idx, &phi)| {
            let fy = match &par.fyks { Some(v) => v.get(idx).copied().unwrap_or(f64::NAN), None => fykBarra(phi, par.fyk) };
            let fyd = fy / par.gs / 10.0;
            let As = 100.0 * areaBarra(phi) / s;
            let d = par.h - if isnum_o(par.dl) { par.dl.unwrap() } else { par.c + phi / 20.0 };
            let y = As * fyd / (m.sig * 100.0);
            let xi = y / (m.lambda * d);
            let Md = As * fyd * (d - y / 2.0) / 100.0; // kN·m/m
            CelTab { phi, As, y, xi, MRd: Md, Mk: Md / par.gf, ok: xi <= m.xiLim + 1e-12 }
        }).collect(),
    }).collect();
    let xiLim = m.xiLim;
    TabelaArmadura { m, phis, linhas, xiLim }
}

// ---------- projeto completo ----------
fn apoio_de(i: &Entrada) -> f64 { fin(i.apoio, 20.0) }
/// Vão livre em cm; a borda livre não desconta apoio.
pub fn vao_livre(i: &Entrada, x: bool) -> f64 {
    let n = i.bordas.as_ref().map_or(0.0, |b| b.livres(x));
    (if x { i.lx } else { i.ly }) * 100.0 - if i.vaoEixos == Some(true) { apoio_de(i) / 2.0 * (2.0 - n) } else { 0.0 }
}
pub fn validar(i: &Entrada) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    let fora = |v: f64, a: f64, b: f64| !pos(v) || v < a || v > b;
    if fora(i.lx, 0.5, 30.0) { e.push("Lx deve estar entre 0,50 m e 30,00 m.".into()); }
    if fora(i.ly, 0.5, 30.0) { e.push("Ly deve estar entre 0,50 m e 30,00 m.".into()); }
    if pos(i.lx) && pos(i.ly) && jmax(i.lx, i.ly) / jmin(i.lx, i.ly) > 10.0 { e.push("λ = vão maior/vão menor acima de 10 está fora do modelo de laje (trate como faixa/viga).".into()); }
    if !isnum(i.g) || i.g < 0.0 || i.g > 100.0 { e.push("Carga permanente g deve estar entre 0 e 100 kN/m².".into()); }
    if !isnum(i.q) || i.q < 0.0 || i.q > 100.0 { e.push("Carga variável q deve estar entre 0 e 100 kN/m².".into()); }
    if isnum(i.g) && isnum(i.q) && i.g + i.q <= 0.0 { e.push("Informe alguma carga.".into()); }
    if i.gg.is_some() || i.gq.is_some() {
        if fora(i.gg.unwrap_or(f64::NAN), 0.9, 1.7) { e.push("γg deve estar entre 0,90 e 1,70.".into()); }
        if fora(i.gq.unwrap_or(f64::NAN), 0.9, 1.7) { e.push("γq deve estar entre 0,90 e 1,70.".into()); }
        if i.gpp.is_some_and(|v| fora(v, 0.9, 1.7)) { e.push("γpp deve estar entre 0,90 e 1,70.".into()); }
    } else if fora(i.gf, 0.9, 1.7) { e.push("γf deve estar entre 0,90 e 1,70.".into()); }
    if fora(i.fck, 20.0, 90.0) { e.push("fck deve estar entre 20 e 90 MPa.".into()); }
    if ![250.0, 500.0, 600.0].contains(&i.fyk) { e.push("fyk deve ser 250 (CA-25), 500 (CA-50) ou 600 (CA-60) MPa.".into()); }
    if fora(i.gc, 1.0, 1.7) { e.push("γc deve estar entre 1,00 e 1,70.".into()); }
    if fora(i.gs, 1.0, 1.4) { e.push("γs deve estar entre 1,00 e 1,40.".into()); }
    if fora(i.h, 5.0, 60.0) { e.push("h deve estar entre 5 cm e 60 cm.".into()); }
    if !isnum(i.c) || i.c <= 0.0 { e.push("O cobrimento c deve ser maior que zero.".into()); }
    else if pos(i.h) && i.c + 1.0 >= i.h / 2.0 { e.push("O cobrimento é grande demais para a espessura da laje.".into()); }
    if i.uso.as_deref().and_then(hmin).is_none() { e.push("Escolha o uso da laje (define o h mínimo do item 13.2.4.1).".into()); }
    if i.apoio.is_some_and(|v| fora(v, 5.0, 100.0)) { e.push("A largura de apoio deve estar entre 5 cm e 100 cm.".into()); }
    if i.psi1.is_some_and(|v| !(v >= 0.0 && v <= 1.0)) { e.push("ψ1 deve estar entre 0 e 1.".into()); }
    if i.psi2.is_some_and(|v| !(v >= 0.0 && v <= 1.0)) { e.push("ψ2 deve estar entre 0 e 1.".into()); }
    if i.t0.is_some_and(|v| !pos(v) || v > 70.0) { e.push("t0 (idade do carregamento, meses) deve estar entre 0 e 70.".into()); }
    if i.alphaE.is_some_and(|v| ![0.7, 0.8, 0.9, 1.0, 1.2].contains(&v)) { e.push("αE deve ser 0,7, 0,8, 0,9, 1,0 ou 1,2 (item 8.2.8).".into()); }
    if i.caa.is_some_and(|v| ![1.0, 2.0, 3.0, 4.0].contains(&v)) { e.push("A classe de agressividade deve ser I, II, III ou IV.".into()); }
    if i.vaoEixos == Some(true) && pos(i.lx) && pos(i.ly) && apoio_de(i) / 100.0 > 0.5 * jmin(i.lx, i.ly) { e.push("A largura de apoio passa da metade do vão.".into()); }
    if !i.bordas.as_ref().is_some_and(|b| b.valida()) { e.push("Defina as condições das quatro bordas.".into()); }
    let metodo = i.metodo.as_deref();
    if let Some(b) = i.bordas.as_ref().filter(|b| b.valida() && b.tem_livre()) {
        if metodo != Some("mef") { e.push("Borda livre só é calculada pelo método dos elementos finitos (MEF).".into()); }
        else if b.em_balanco() && !NOMES.iter().any(|n| b.e(n)) { e.push("Com essas bordas a laje não fica estável: engaste uma borda ou apoie duas opostas.".into()); }
    }
    if !matches!(metodo, Some("marcus") | Some("czerny") | Some("ruptura") | Some("mef")) { e.push("Escolha o método (Marcus, Czerny, ruptura ou elementos finitos).".into()); }
    if metodo == Some("ruptura") {
        let e2 = validar_ruptura(&EntradaRuptura { lx: i.lx, ly: i.ly, p: 1.0, bordas: i.bordas.clone().unwrap_or_default(), modo: i.modo.clone(), r: i.r, X: i.X.clone(), K: i.K, padrao45: false });
        e.extend(e2.into_iter().filter(|m| !m.contains("carga deve") && !m.contains("Lx deve") && !m.contains("Ly deve")));
    }
    e.extend(validar_cargas(i));
    e.extend(validar_aberturas(i));
    e
}

#[derive(Debug, Clone, Serialize)]
pub struct Faixa {
    pub nome: String, pub Md: f64, pub tipo: String, pub opcoes: Vec<OpcaoFaixa>, pub sugerida: i64, pub escolha: Option<OpcaoFaixa>, pub offsetFi: f64, pub deUsuario: bool,
    /// Até onde vai o momento negativo, em m (só em elementos finitos).
    #[serde(skip_serializing_if = "Option::is_none")] pub ext: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Cortantes { pub esq: Option<CortanteBorda>, pub dir: Option<CortanteBorda>, pub inf: Option<CortanteBorda>, pub sup: Option<CortanteBorda> }

#[derive(Debug, Clone, Serialize)]
pub struct Dimensionamento {
    pub ok: bool, pub entrada: Entrada, pub pk: f64, pub pd: f64, pub gfEquiv: f64, pub lambda: f64, pub umaDir: bool, pub avisos: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub marcus: Option<MomMarcus>,
    #[serde(skip_serializing_if = "Option::is_none")] pub czerny: Option<Czerny>,
    #[serde(skip_serializing_if = "Option::is_none")] pub ruptura: Option<Rup>,
    pub reacoes: Reacoes,
    #[serde(skip_serializing_if = "Option::is_none")] pub charneiras: Option<String>, pub Mx: f64, pub My: f64, pub neg: Neg4, pub xiMax: Option<f64>, pub negAdot: Neg4,
    pub faixas: BTreeMap<String, Faixa>, pub listaFaixas: Vec<Faixa>,
    pub AsMinBorda: f64, pub AsMinPos2: f64, pub rhoMin: f64, pub hmin: Option<f64>, pub cortante: Cortantes, pub semSolucao: Vec<String>,
    pub els: Els, pub quantitativo: Quantitativo, pub verificacoes: Vec<N::Verificacao>, pub pendencias: Vec<String>, pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub aberturas: Option<Vec<Abertura>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub cargas: Option<Cargas>,
    #[serde(skip_serializing_if = "Option::is_none")] pub puncao: Option<Vec<PuncaoCarga>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub uniforme: Option<Uniforme>,
    #[serde(skip_serializing_if = "Option::is_none")] pub areas: Option<Vec<AreaCarga>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub mef: Option<Mef>,
    pub gov: String,
}

// ---------- paredes e cargas concentradas ----------
pub const MAX_CARGAS: usize = 6;
#[derive(Debug, Clone, Serialize)]
pub struct AreaCarga { pub caixa: [f64; 4], pub x0: f64, pub x1: f64, pub y0: f64, pub y1: f64, pub G: f64, pub Q: f64, pub A: f64 }
#[derive(Debug, Clone, Default, Serialize)]
pub struct EsfCarga { pub Mx: f64, pub My: f64, pub neg: Neg4, pub w: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Cargas {
    pub larg: f64, pub d: EsfCarga, pub fr: EsfCarga, pub qp: EsfCarga, pub RG: Neg4, pub RQ: Neg4, pub pico: Neg4, pub Vd: Neg4, pub G: f64, pub Q: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct Uniforme { pub Mx: f64, pub My: f64, pub neg: Neg4 }

/// Retângulo da carga em planta, em m: `[x0, x1, y0, y1]`.
fn caixa_carga(c: &EntCarga) -> [f64; 4] {
    let (par, em_x) = (c.tipo.as_deref() == Some("P"), c.dir.as_deref() == Some("x"));
    let ax = if par { if em_x { c.comp } else { c.esp / 100.0 } } else { c.ax / 100.0 };
    let ay = if par { if em_x { c.esp / 100.0 } else { c.comp } } else { c.ay / 100.0 };
    [c.x - ax / 2.0, c.x + ax / 2.0, c.y - ay / 2.0, c.y + ay / 2.0]
}
fn validar_cargas(i: &Entrada) -> Vec<String> {
    let mut e = Vec::new();
    let Some(l) = &i.cargas else { return e };
    if l.len() > MAX_CARGAS { return vec![format!("São no máximo {MAX_CARGAS} paredes e cargas concentradas por laje.")]; }
    for (k, c) in l.iter().enumerate() {
        let n = format!("Carga {}: ", k + 1);
        let par = c.tipo.as_deref() == Some("P");
        if (!par && c.tipo.as_deref() != Some("C")) || (par && !matches!(c.dir.as_deref(), Some("x") | Some("y"))) { e.push(n + "escolha parede em x, parede em y ou carga concentrada."); continue; }
        if if par { !pos(c.comp) || !pos(c.esp) } else { !pos(c.ax) || !pos(c.ay) } { e.push(n + "as dimensões devem ser maiores que zero."); continue; }
        if !isnum(c.x) || !isnum(c.y) { e.push(n + "informe a posição do centro."); continue; }
        if !isnum(c.g) || !isnum(c.q) || c.g < 0.0 || c.q < 0.0 || !(c.g + c.q > 0.0) || c.g + c.q > 1000.0 { e.push(n + "informe o valor da carga (até 1.000 kN ou kN/m)."); continue; }
        let b = caixa_carga(c);
        if pos(i.lx) && pos(i.ly) && (b[0] < -1e-6 || b[2] < -1e-6 || b[1] > i.lx + 1e-6 || b[3] > i.ly + 1e-6) { e.push(n + "passa do limite da laje."); }
    }
    e
}
/// Maior reação média numa largura b da borda; cada nó ocupa a meia distância até os vizinhos.
fn pico_borda(pos: &[f64], rea: &[f64], b: f64) -> f64 {
    let l = pos[pos.len() - 1];
    let lim: Vec<f64> = std::iter::once(0.0).chain(pos.windows(2).map(|w| (w[0] + w[1]) / 2.0)).chain(std::iter::once(l)).collect();
    let ate = |s: f64| { let mut t = 0.0; for (q, r) in rea.iter().enumerate() { let (a, z) = (lim[q], lim[q + 1]); if s >= z { t += r; } else if s > a { t += r * (s - a) / (z - a); } } t };
    let mut m = 0.0;
    for &s in &lim { for a in [s, s - b] { if a >= -1e-9 && a + b <= l + 1e-9 { m = jmax(m, (ate(a + b) - ate(a)) / b); } } }
    m
}
/// Área carregada de cada parede ou carga, aberta a 45° até o plano médio (m), com o total em kN.
fn areas_carga(i: &Entrada) -> Vec<AreaCarga> {
    let h = i.h / 100.0;
    i.cargas.iter().flatten().map(|c| {
        let b = caixa_carga(c);
        let p = if c.tipo.as_deref() == Some("P") { c.comp } else { 1.0 };
        let (x0, x1, y0, y1) = (jmax(0.0, b[0] - h / 2.0), jmin(i.lx, b[1] + h / 2.0), jmax(0.0, b[2] - h / 2.0), jmin(i.ly, b[3] + h / 2.0));
        AreaCarga { caixa: b, x0, x1, y0, y1, G: c.g * p, Q: c.q * p, A: (x1 - x0) * (y1 - y0) }
    }).collect()
}
fn gamas_gq(i: &Entrada) -> (f64, f64) { match (i.gg, i.gq) { (Some(a), Some(b)) => (a, b), _ => (i.gf, i.gf) } }
fn largura_pico(i: &Entrada) -> f64 { jmin(1.0, jmin(i.lx, i.ly) / 4.0) }
fn caso_areas(areas: &[AreaCarga], q: bool) -> Vec<crate::placa::Area> { areas.iter().map(|a| crate::placa::Area { x0: a.x0, x1: a.x1, y0: a.y0, y1: a.y1, p: (if q { a.Q } else { a.G }) / a.A }).collect() }
fn cargas_laje(i: &Entrada, bordas: &Bordas, areas: &[AreaCarga]) -> Cargas {
    let bd = NOMES.map(|n| bordas.get(n).unwrap_or("A").as_bytes()[0]);
    let pl = crate::placa::resolver(i.lx, i.ly, bd, 0.2, &[caso_areas(areas, false), caso_areas(areas, true)]).expect("quatro bordas apoiadas");
    let (g, q, nx, ny) = (&pl.casos[0], &pl.casos[1], pl.xs.len(), pl.ys.len());
    let (gg, gq) = gamas_gq(i);
    let comb = |a: f64, b: f64| -> EsfCarga {
        let mut r = EsfCarga::default();
        for x in 0..nx { for y in 0..ny {
            let (mx, my) = (a * g.mx[x][y] + b * q.mx[x][y], a * g.my[x][y] + b * q.my[x][y]);
            r.Mx = jmax(r.Mx, mx); r.My = jmax(r.My, my); r.w = jmax(r.w, a * g.w[x][y] + b * q.w[x][y]);
            if x == 0 && bordas.e("esq") { r.neg.esq = jmax(r.neg.esq, -mx); }
            if x == nx - 1 && bordas.e("dir") { r.neg.dir = jmax(r.neg.dir, -mx); }
            if y == 0 && bordas.e("inf") { r.neg.inf = jmax(r.neg.inf, -my); }
            if y == ny - 1 && bordas.e("sup") { r.neg.sup = jmax(r.neg.sup, -my); }
        } }
        r
    };
    let larg = largura_pico(i);
    let mut o = Cargas { larg, d: comb(gg, gq), fr: comb(1.0, fin(i.psi1, 0.4)), qp: comb(1.0, fin(i.psi2, 0.3)), RG: Neg4::default(), RQ: Neg4::default(), pico: Neg4::default(), Vd: Neg4::default(),
        G: areas.iter().map(|a| a.G).sum(), Q: areas.iter().map(|a| a.Q).sum() };
    for (k, n) in NOMES.iter().enumerate() {
        let (l, p) = if k < 2 { (i.ly, &pl.ys) } else { (i.lx, &pl.xs) };
        let (rg, rq) = (g.r[k].as_ref().unwrap(), q.r[k].as_ref().unwrap());
        let soma = |a: f64, b: f64| -> Vec<f64> { rg.iter().zip(rq).map(|(x, y)| a * x + b * y).collect() };
        o.RG.set(n, g.R[k] / l); o.RQ.set(n, q.R[k] / l); o.pico.set(n, pico_borda(p, &soma(1.0, 1.0), larg)); o.Vd.set(n, pico_borda(p, &soma(gg, gq), larg));
    }
    o
}
/// Parcela das paredes e cargas concentradas no momento de uma faixa.
fn extra_faixa(e: Option<&EsfCarga>, nome: &str) -> f64 {
    let Some(e) = e else { return 0.0 };
    match nome { "pos_x" => e.Mx, "pos_y" => e.My, _ => nome.strip_prefix("neg_").map_or(0.0, |b| e.neg.get(b)) }
}

// ---------- método dos elementos finitos: qualquer combinação de bordas, com borda livre e balanço ----------
const NU: f64 = 0.2;
/// Momentos de uma combinação (kN·m/m): cada faixa usa o maior m + |mxy|; `ext` é até onde vai o negativo de cada engaste (m).
#[derive(Debug, Clone, Default, Serialize)]
pub struct EsfMef { pub Mx: f64, pub My: f64, pub neg: Neg4, pub ext: Neg4, pub w: f64, pub torcao: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Mef { pub bal: bool, pub gn: f64, pub larg: f64, pub lef: f64, pub d: EsfMef, pub fr: EsfMef, pub qp: EsfMef, pub Vd: Neg4 }

fn placa_laje(i: &Entrada, bordas: &Bordas, pd: f64, areas: &[AreaCarga]) -> Option<(Mef, Reacoes)> {
    let bal = bordas.em_balanco();
    let gn = if bal && i.h < 19.0 { 1.95 - 0.05 * i.h } else { 1.0 };
    let ((gg, gq), larg) = (gamas_gq(i), largura_pico(i));
    let (psi1, psi2) = (fin(i.psi1, 0.4), fin(i.psi2, 0.3));
    let bd = NOMES.map(|n| bordas.get(n).unwrap_or("A").as_bytes()[0]);
    let uni = vec![crate::placa::Area { x0: 0.0, x1: i.lx, y0: 0.0, y1: i.ly, p: 1.0 }];
    let pl = crate::placa::resolver(i.lx, i.ly, bd, NU, &[uni, caso_areas(areas, false), caso_areas(areas, true)])?;
    let (c, nx, ny) = (&pl.casos, pl.xs.len(), pl.ys.len());
    let comb = |u: f64, a: f64, b: f64| -> EsfMef {
        let v = |k: fn(&crate::placa::Caso) -> &Vec<Vec<f64>>, x: usize, y: usize| u * k(&c[0])[x][y] + a * k(&c[1])[x][y] + b * k(&c[2])[x][y];
        let mut r = EsfMef::default();
        for x in 0..nx { for y in 0..ny {
            let t = v(|c| &c.mxy, x, y).abs();
            r.Mx = jmax(r.Mx, v(|c| &c.mx, x, y) + t); r.My = jmax(r.My, v(|c| &c.my, x, y) + t); r.w = jmax(r.w, v(|c| &c.w, x, y)); r.torcao = jmax(r.torcao, t);
        } }
        for (k, n) in NOMES.iter().enumerate() {
            if !bordas.e(n) { continue; }
            let (em_x, fim) = (k < 2, k % 2 == 1);
            let (np, nt, eixo) = if em_x { (nx, ny, &pl.xs) } else { (ny, nx, &pl.ys) };
            let no = |s: usize, j: usize| { let q = if fim { np - 1 - s } else { s }; if em_x { (q, j) } else { (j, q) } };
            let m = |s: usize, j: usize| { let (x, y) = no(s, j); -(if em_x { v(|c| &c.mx, x, y) } else { v(|c| &c.my, x, y) }) };
            let pico = (0..nt).fold(0.0, |p, j| jmax(p, m(0, j)));
            let (mut neg, mut ext) = (0.0, 0.0);
            for j in 0..nt { for s in 0..np {
                let mm = m(s, j);
                if m(0, j) >= 0.5 * pico { ext = jmax(ext, if fim { eixo[np - 1] - eixo[np - 1 - s] } else { eixo[s] }); }
                if !(mm > 0.03 * pico) { break; }
                let (x, y) = no(s, j);
                neg = jmax(neg, mm + v(|c| &c.mxy, x, y).abs());
            } }
            r.neg.set(n, neg); r.ext.set(n, ext);
        }
        r
    };
    // vão equivalente da flecha: o vão entre apoios, ou o dobro do balanço
    let mut lef = f64::INFINITY;
    for x in [true, false] { let n = 2.0 - bordas.livres(x); if n > 0.0 { lef = jmin(lef, (if x { i.lx } else { i.ly }) * (3.0 - n)); } }
    let mut m = Mef { bal, gn, larg, lef, d: comb(gn * pd, gn * gg, gn * gq), fr: comb(i.g + psi1 * i.q, 1.0, psi1), qp: comb(i.g + psi2 * i.q, 1.0, psi2), Vd: Neg4::default() };
    let z = Neg4::default();
    let mut q = Reacoes { R: z, Rpico: z, A: z, polys: Polys::default(), total: i.lx * i.ly, G: z, Q: z };
    for (k, n) in NOMES.iter().enumerate() {
        let (l, p) = if k < 2 { (i.ly, &pl.ys) } else { (i.lx, &pl.xs) };
        let (Some(r0), Some(rg), Some(rq)) = (&c[0].r[k], &c[1].r[k], &c[2].r[k]) else { continue };
        let soma = |u: f64, a: f64, b: f64| -> Vec<f64> { (0..r0.len()).map(|j| u * r0[j] + a * rg[j] + b * rq[j]).collect() };
        let (g, v) = ((i.g * c[0].R[k] + c[1].R[k]) / l, (i.q * c[0].R[k] + c[2].R[k]) / l);
        q.G.set(n, g); q.Q.set(n, v); q.R.set(n, g + v); q.A.set(n, c[0].R[k]);
        q.Rpico.set(n, pico_borda(p, &soma(i.g + i.q, 1.0, 1.0), larg)); m.Vd.set(n, pico_borda(p, &soma(gn * pd, gn * gg, gn * gq), larg));
    }
    Some((m, q))
}
/// Momento de serviço de uma faixa em elementos finitos; `s` é a combinação (`fr` ou `qp`).
fn mom_servico(d: &EsfMef, s: &EsfMef, f: &Faixa) -> f64 {
    let val = |e: &EsfMef| match f.nome.as_str() { "pos_x" => e.Mx, "pos_y" => e.My, n => n.strip_prefix("neg_").map_or(0.0, |b| e.neg.get(b)) };
    if val(d) > 0.0 { val(s) * f.Md / val(d) } else { 0.0 }
}

// ---------- aberturas que atravessam a laje (13.2.5.2 e 21.3.4) ----------
pub const MAX_ABERTURAS: usize = 8;
const FAIXA_MIN: f64 = 10.0; // cm
const PASSO_REF: f64 = 5.0; // cm
const MAX_REF: f64 = 4.0; // barras de reforço por lado e face

#[derive(Debug, Clone, Serialize)]
pub struct Reforco {
    pub faixa: String, pub dir: &'static str, pub sup: bool, pub AsInt: f64, pub AsNec: Option<f64>, pub As: Option<f64>, pub w: f64, pub p0: f64, pub p1: f64, pub b0: f64, pub b1: f64, pub conc: Option<f64>,
    pub Md: f64, pub Mloc: Option<f64>, pub xi: Option<f64>, pub xiLim: Option<f64>, pub phi: Option<f64>, pub fyk: Option<f64>, pub dl: Option<f64>, pub n0: f64, pub n1: f64,
    pub comp: Option<f64>, pub lb: Option<f64>, pub g0: f64, pub g1: f64, pub e0: Option<f64>, pub e1: Option<f64>, pub motivo: String, pub ok: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct CorteAb { pub borda: &'static str, pub VSd: Option<f64>, pub VRd1: f64, pub ok: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Abertura {
    pub n: usize, pub tipo: String, pub ax: f64, pub ay: f64, pub x: f64, pub y: f64, pub caixa: [f64; 4], pub motivos: Vec<String>, pub reforcos: Vec<Reforco>, pub cortes: Vec<CorteAb>,
    pub ok: bool, pub dispensa: bool, pub grande: bool,
}

/// Retângulo que envolve a abertura, em cm: `[direção][início, fim]`, com x = 0 e y = 1.
type Caixa = [[f64; 2]; 2];
fn caixa_ab(a: &EntAbertura) -> Caixa {
    let b = if a.tipo.as_deref() == Some("C") { a.ax } else { a.ay };
    [[a.x * 100.0 - a.ax / 2.0, a.x * 100.0 + a.ax / 2.0], [a.y * 100.0 - b / 2.0, a.y * 100.0 + b / 2.0]]
}
fn validar_aberturas(i: &Entrada) -> Vec<String> {
    let mut e = Vec::new();
    let Some(l) = &i.aberturas else { return e };
    if l.len() > MAX_ABERTURAS { return vec![format!("São no máximo {MAX_ABERTURAS} aberturas por laje.")]; }
    if !l.is_empty() && i.bordas.as_ref().is_some_and(|b| b.tem_livre()) { return vec!["As aberturas não são calculadas em laje com borda livre.".into()]; }
    let dv = if i.vaoEixos == Some(true) { apoio_de(i) / 2.0 } else { 0.0 };
    let mut cx: Vec<Option<Caixa>> = Vec::new();
    for (k, a) in l.iter().enumerate() {
        let n = format!("Abertura {}: ", k + 1);
        let tipo = a.tipo.as_deref().unwrap_or("");
        if tipo != "R" && tipo != "C" { e.push(n + "escolha retangular ou circular."); cx.push(None); continue; }
        if !pos(a.ax) || (tipo == "R" && !pos(a.ay)) { e.push(n + "as dimensões devem ser maiores que zero."); cx.push(None); continue; }
        if !isnum(a.x) || !isnum(a.y) { e.push(n + "informe a posição do centro."); cx.push(None); continue; }
        let c = caixa_ab(a);
        if pos(i.lx) && pos(i.ly) && (c[0][0] < dv - 1e-6 || c[1][0] < dv - 1e-6 || c[0][1] > i.lx * 100.0 - dv + 1e-6 || c[1][1] > i.ly * 100.0 - dv + 1e-6) {
            e.push(n + "passa da face do apoio. Ela deve ficar dentro do vão livre.");
        }
        cx.push(Some(c));
    }
    for k in 0..cx.len() {
        for j in k + 1..cx.len() {
            if let (Some(a), Some(b)) = (&cx[k], &cx[j]) {
                if (0..2).all(|d| a[d][0] < b[d][1] - 1e-6 && b[d][0] < a[d][1] - 1e-6) { e.push(format!("As aberturas {} e {} se sobrepõem.", k + 1, j + 1)); }
            }
        }
    }
    e
}
/// Faixas de laje que sobram dos dois lados da abertura `k`, na direção `p`: [largura interrompida, início e fim dela, lado de baixo, lado de cima], em cm.
/// Aberturas alinhadas somam na largura interrompida; as vizinhas do lado dividem a faixa ao meio.
fn faixas_lado(cx: &[Caixa], k: usize, p: usize, lim: f64, f0: f64, f1: f64) -> [f64; 5] {
    let (a, q) = (&cx[k], 1 - p);
    let (mut p0, mut p1) = (a[p][0], a[p][1]);
    let perto: Vec<bool> = cx.iter().enumerate().map(|(j, b)| j != k && b[q][0] < a[q][1] + lim && b[q][1] > a[q][0] - lim).collect();
    let mut usadas = vec![false; cx.len()];
    let mut mudou = true;
    while mudou {
        mudou = false;
        for (j, b) in cx.iter().enumerate() {
            if perto[j] && !usadas[j] && b[p][0] < p1 && b[p][1] > p0 { usadas[j] = true; mudou = true; p0 = jmin(p0, b[p][0]); p1 = jmax(p1, b[p][1]); }
        }
    }
    let (mut b0, mut b1) = (jmin(lim, p0 - f0), jmin(lim, f1 - p1));
    for (j, b) in cx.iter().enumerate() {
        if !perto[j] || usadas[j] { continue; }
        if b[p][1] <= p0 { b0 = jmin(b0, (p0 - b[p][1]) / 2.0); } else { b1 = jmin(b1, (b[p][0] - p1) / 2.0); }
    }
    let f = |b: f64| if b >= FAIXA_MIN { b } else { 0.0 };
    [p1 - p0, p0, p1, f(b0), f(b1)]
}
fn aberturas_laje(i: &Entrada, r: &Dimensionamento) -> Vec<Abertura> {
    let ent = i.aberturas.as_deref().unwrap_or(&[]);
    let ap = apoio_de(i);
    let (dv, eixo) = if i.vaoEixos == Some(true) { (ap / 2.0, 0.0) } else { (0.0, -ap / 2.0) };
    let menor = jmin(i.lx, i.ly) * 100.0;
    let lim = 0.25 * menor;
    let cx: Vec<Caixa> = ent.iter().map(caixa_ab).collect();
    let ll = [i.lx * 100.0, i.ly * 100.0];
    let bd: [[&'static str; 2]; 2] = [["esq", "dir"], ["inf", "sup"]];
    cx.iter().enumerate().map(|(k, a)| {
        let (ax, ay) = (ent[k].ax, if ent[k].tipo.as_deref() == Some("C") { ent[k].ax } else { ent[k].ay });
        let mut s = Abertura { n: k + 1, tipo: ent[k].tipo.clone().unwrap_or_default(), ax, ay, x: ent[k].x, y: ent[k].y, caixa: [a[0][0], a[1][0], a[0][1], a[1][1]],
                               motivos: vec![], reforcos: vec![], cortes: vec![], ok: true, dispensa: false, grande: false };
        // dispensa da verificação de resistência e deformação (13.2.5.2)
        if r.umaDir { s.motivos.push("a laje é armada em uma direção".into()); }
        if jmax(ax, ay) > menor / 10.0 + 1e-6 { s.motivos.push("o lado maior passa de 1/10 do vão menor".into()); }
        let mut perto = [[false; 2]; 2];
        for d in 0..2 {
            let vao = ll[d] - 2.0 * eixo;
            let q = [a[d][0] - eixo, ll[d] - eixo - a[d][1]];
            for j in 0..2 {
                if q[j] < vao / 4.0 - 1e-6 {
                    perto[d][j] = true;
                    let n = match bd[d][j] { "esq" => "esquerdo", "dir" => "direito", x => nome_borda(x) };
                    s.motivos.push(format!("a face fica a menos de 1/4 do vão do apoio {n}"));
                }
            }
        }
        for (j, b) in cx.iter().enumerate() {
            let g = |d: usize| jmax(0.0, jmax(b[d][0] - a[d][1], a[d][0] - b[d][1]));
            if j != k && g(0).hypot(g(1)) <= menor / 2.0 + 1e-6 { s.motivos.push(format!("a abertura {} fica a menos da metade do vão menor", j + 1)); }
        }
        s.dispensa = s.motivos.is_empty();
        s.grande = jmax(ax, ay) > lim + 1e-6;
        // armadura interrompida e seção que sobra ao lado, em cada faixa que a abertura corta (21.3.4)
        for d in 0..2 {
            let p = 1 - d;
            let [w, p0, p1, b0, b1] = faixas_lado(&cx, k, p, lim, dv, ll[p] - dv);
            let b = b0 + b1;
            let conc = if b > 0.0 { Some((w + b) / b) } else { None };
            let vao = ll[d] - 2.0 * dv;
            let (ini, fim) = (a[d][0] - dv, ll[d] - dv - a[d][1]); // distâncias às faces dos apoios
            let mut lista: Vec<&Faixa> = r.faixas.get(["pos_x", "pos_y"][d]).into_iter().collect();
            for j in 0..2 {
                let f = r.faixas.get(&format!("neg_{}", bd[d][j])).or_else(|| r.faixas.get(&format!("negb_{}", bd[d][j])));
                if let Some(f) = f { if f.escolha.is_some() && (if j == 1 { fim } else { ini }) < alcance_neg(i, f, vao) - 1e-6 { lista.push(f); } }
            }
            for f in lista {
                let Some(o) = &f.escolha else { continue };
                let sup = !f.nome.starts_with("pos_");
                let asef = o.Asef.unwrap_or(f64::NAN);
                let mut x = Reforco { faixa: f.nome.clone(), dir: ["x", "y"][d], sup, AsInt: (a[p][1] - a[p][0]) * asef / 100.0, AsNec: None, As: None, w, p0, p1, b0, b1, conc, Md: f.Md, Mloc: None, xi: None, xiLim: None,
                                      phi: None, fyk: None, dl: None, n0: 0.0, n1: 0.0, comp: None, lb: None, g0: 0.0, g1: 0.0, e0: None, e1: None, motivo: String::new(), ok: false };
                let Some(cc) = conc else { x.motivo = "não sobra laje ao lado da abertura".into(); s.reforcos.push(x); continue };
                let mloc = f.Md * cc;
                x.Mloc = Some(mloc);
                let lados = (b0 > 0.0) as i32 as f64 + (b1 > 0.0) as i32 as f64;
                let ou_inf = |v: f64| if v > 0.0 { v } else { f64::INFINITY };
                let b_min = jmin(ou_inf(b0), ou_inf(b1));
                x.motivo = "as barras de reforço não cabem ao lado da abertura".into();
                for &phi in BITOLAS.iter() {
                    if phi < o.phi || phi > i.h * 10.0 / 8.0 + 1e-9 { continue; }
                    let fy = fykBarra(phi, i.fyk);
                    let dl = i.c + f.offsetFi / 10.0 + phi / 20.0;
                    let ff = flexaoFaixa(&ParFaixa { fck: i.fck, fyk: jmin(fy, o.fyk), gc: i.gc, gs: i.gs, h: i.h, c: i.c, Md: mloc, xiMax: r.xiMax, tipo: String::new(), offsetFi: 0.0, AsPrincipal: 0.0 }, dl);
                    x.xiLim = Some(ff.m.xiLim);
                    if ff.f.dupla || ff.f.erro.is_some() {
                        x.motivo = "o concreto ao lado da abertura não resiste (x/d acima do limite): aumente h".into();
                        break;
                    }
                    let nec = jmax(x.AsInt * o.fyk / fy, (ff.f.As - asef) * b / 100.0);
                    let n = jmax(1.0, (nec / lados / areaBarra(phi) - 1e-9).ceil());
                    if n > MAX_REF || i.c + phi / 10.0 + (n - 1.0) * PASSO_REF > b_min + 1e-9 { continue; }
                    let zona = N::zona_aderencia(Some(i.h), Some(if sup { i.h - dl } else { dl }), None, false);
                    let anc = N::ancoragem(phi, i.fck, fy, i.gc, i.gs, zona, None, None);
                    let lb = jmax(anc.lb, anc.lbmin);
                    let (d0, d1) = (ini + ap - i.c, fim + ap - i.c);
                    x.phi = Some(phi); x.fyk = Some(fy); x.dl = Some(dl); x.xi = Some(ff.f.xi); x.AsNec = Some(nec);
                    x.n0 = if b0 > 0.0 { n } else { 0.0 }; x.n1 = if b1 > 0.0 { n } else { 0.0 };
                    x.As = Some((x.n0 + x.n1) * areaBarra(phi)); x.lb = Some(lb);
                    // ancoragem reta de lb além da abertura; sem espaço, a barra vai até o fim do apoio e leva gancho
                    let (e0, e1) = (jmin(lb, d0), jmin(lb, d1));
                    let gancho = |d: f64| if d < lb - 1e-9 { jmax(5.0 * phi / 10.0, 0.7 * lb - d) } else { 0.0 };
                    x.g0 = gancho(d0); x.g1 = gancho(d1); x.e0 = Some(e0); x.e1 = Some(e1);
                    x.comp = Some(a[d][1] - a[d][0] + e0 + e1 + x.g0 + x.g1);
                    x.motivo = String::new(); x.ok = true;
                    break;
                }
                s.reforcos.push(x);
            }
            // cortante no apoio próximo: a reação da largura interrompida passa às faixas do lado
            for j in 0..2 {
                let c = match bd[d][j] { "esq" => &r.cortante.esq, "dir" => &r.cortante.dir, "inf" => &r.cortante.inf, _ => &r.cortante.sup };
                if let (true, Some(c)) = (perto[d][j], c) {
                    let v = conc.map(|cc| c.c.VSd * cc);
                    s.cortes.push(CorteAb { borda: bd[d][j], VSd: v, VRd1: c.c.VRd1, ok: v.is_some_and(|v| v <= c.c.VRd1 + 1e-9) });
                }
            }
        }
        s.ok = !s.grande && s.reforcos.iter().all(|x| x.ok) && s.cortes.iter().all(|x| x.ok);
        s
    }).collect()
}

pub fn dimensionar(i: &Entrada) -> Result<Dimensionamento, Recusa> {
    let erros = validar(i);
    if !erros.is_empty() { return Err(Recusa::nova(erros)); }
    let bordas = i.bordas.clone().unwrap();
    let metodo = i.metodo.clone().unwrap();
    let pk = i.g + i.q;
    // ações: γf único ou γpp (peso próprio ppVal, já dentro de g), γg e γq
    let pd = match (i.gg, i.gq) {
        (Some(gg), Some(gq)) => { let pp = fin(i.ppVal, 0.0); fin(i.gpp, gg) * pp + gg * (i.g - pp) + gq * i.q }
        _ => i.gf * pk,
    };
    let gfe = pd / pk;
    let (ls, ll) = (jmin(i.lx, i.ly), jmax(i.lx, i.ly));
    let lamb = ll / ls;
    let bal = metodo == "mef" && bordas.em_balanco();
    let (sem_x, sem_y) = (bordas.livres(true) == 2.0, bordas.livres(false) == 2.0);
    let uma_dir = if bordas.tem_livre() { sem_x || sem_y } else { lamb > 2.0 };
    let mut avisos: Vec<String> = Vec::new();
    let areas = areas_carga(i);
    let mut mef: Option<Mef> = None;
    let mut xiMax: Option<f64> = None;
    let (mut Mx, mut My, mut neg);
    let (mut mar, mut czr, mut rup): (Option<MomMarcus>, Option<Czerny>, Option<Rup>) = (None, None, None);
    let (mut reac, charneiras);
    if metodo == "mef" {
        let Some((m, rr)) = placa_laje(i, &bordas, pd, &areas) else { return Err(Recusa::nova(vec!["Com essas bordas a laje não fica estável: engaste uma borda ou apoie duas opostas.".into()])) };
        Mx = m.d.Mx; My = m.d.My; neg = m.d.neg;
        reac = rr;
        charneiras = Some("Placa elástica em elementos finitos (ν = 0,2)".to_string());
        if bal { avisos.push("Laje em balanço: as barras de cima precisam continuar na laje vizinha ou ancorar na viga, e pedem barras de distribuição (20.1). O quantitativo só conta o trecho desta laje.".into()); }
        for n in NOMES.iter() { if reac.R.get(n) < -1e-6 { avisos.push(format!("Borda {}: a laje tende a levantar do apoio.", nome_borda(n))); } }
        mef = Some(m);
    } else if metodo == "marcus" {
        let m = momentosMarcus(i.lx, i.ly, pd, &bordas); // momentos de cálculo diretamente com a carga de cálculo (linear)
        Mx = m.Mx; My = m.My; neg = m.neg;
        mar = Some(m);
        reac = reacoes(i.lx, i.ly, pk, &bordas); // reações características
        charneiras = Some("Reações pelas áreas das charneiras (45° / 60°): 14.7.6.1-b".to_string());
    } else if metodo == "czerny" {
        let mut cz = momentos_czerny(i.lx, i.ly, pd, &bordas);
        Mx = cz.Mx; My = cz.My; neg = cz.neg;
        // Flecha elástica de referência (Czerny, Beton-Kalender 1976, Ecs estimado pela NBR 6118)
        let (Eci, ai) = (N::eci(i.fck, 1.0), N::alphai(i.fck)); // núcleo comum (8.2.8)
        let Ecs = ai * Eci * 1000.0; // kPa
        let hm = i.h / 100.0;
        cz.wElastMm = Some((pk * cz.lmin.powf(4.0) / (Ecs * hm.powf(3.0) * cz.k.a2)) * 1000.0);
        czr = Some(cz);
        reac = reacoes(i.lx, i.ly, pk, &bordas);
        charneiras = Some("Momentos pelas tabelas de Czerny (1976); reações pelas charneiras (45° / 60°): 14.7.6.1-b".to_string());
    } else {
        xiMax = Some(if i.fck <= 50.0 { 0.25 } else { 0.15 }); // 14.7.4
        let r = ruptura(&EntradaRuptura { lx: i.lx, ly: i.ly, p: pd, bordas: bordas.clone(), modo: i.modo.clone(), r: i.r, X: i.X.clone(), K: i.K, padrao45: i.padrao45.unwrap_or(false) })?;
        Mx = r.Mx; My = r.My; neg = r.neg;
        // pico: o maior entre o do próprio padrão de ruptura e o das charneiras a 45° e 60°
        let rp = reacoes(i.lx, i.ly, pk, &bordas);
        let mut rr = Reacoes { R: r.R, Rpico: r.Rpico, A: r.A, polys: r.polys.clone(), total: i.lx * i.ly, G: Neg4::default(), Q: Neg4::default() };
        for n in NOMES.iter() { rr.R.set(n, r.R.get(n) / gfe); rr.Rpico.set(n, jmax(r.Rpico.get(n) / gfe, rp.Rpico.get(n))); }
        reac = rr; // características (o padrão foi calculado com a carga de cálculo)
        avisos.extend(r.avisos.iter().cloned());
        rup = Some(r);
        charneiras = None;
    }
    // parcelas permanente e variável da reação (proporcionais à carga), para levar à viga
    if mef.is_none() { for n in NOMES.iter() { let R = reac.R.get(n); reac.G.set(n, R * i.g / pk); reac.Q.set(n, R * i.q / pk); } }
    let (mut cargas, mut uniforme) = (None, None);
    if !areas.is_empty() && mef.is_none() {
        let cg = cargas_laje(i, &bordas, &areas);
        uniforme = Some(Uniforme { Mx, My, neg });
        Mx += cg.d.Mx; My += cg.d.My;
        for n in NOMES.iter() {
            neg.set(n, if bordas.e(n) { neg.get(n) + cg.d.neg.get(n) } else { 0.0 });
            let (a, b) = (cg.RG.get(n), cg.RQ.get(n));
            reac.R.set(n, reac.R.get(n) + (a + b)); reac.Rpico.set(n, reac.Rpico.get(n) + cg.pico.get(n)); reac.G.set(n, reac.G.get(n) + a); reac.Q.set(n, reac.Q.get(n) + b);
        }
        if metodo == "ruptura" { avisos.push("Os momentos das paredes e cargas concentradas são elásticos e somam aos da ruptura.".into()); }
        cargas = Some(cg);
    }
    // negativos adotados (compatibilização com lajes vizinhas, só para maior)
    let mut negAdot = Neg4::default();
    for n in NOMES.iter() {
        if !bordas.e(n) { negAdot.set(n, 0.0); continue; }
        let v = i.negAdot.as_ref().and_then(|m| m.get(*n).copied().flatten());
        let mut adot = if isnum_o(v) && v.unwrap() > 0.0 { v } else { None };
        if let Some(a) = adot {
            if a < neg.get(n) - 1e-9 {
                avisos.push(format!("Borda {}: o momento negativo adotado é menor que o calculado; reduzir exige redistribuição (δ ≥ 0,75) e aumento do momento positivo, o que não é feito aqui. Foi usado o calculado.", nome_borda(n)));
                adot = None;
            }
        }
        negAdot.set(n, adot.unwrap_or(neg.get(n)));
    }
    // faixas
    // direção principal: a do vão menor; em elementos finitos, a que tem apoio ou a de maior momento
    let curto_x = if metodo != "mef" || (uma_dir && !bordas.tem_livre()) { i.lx <= i.ly } else if uma_dir { !sem_x } else { Mx >= My };
    let tipo_pos = if uma_dir && !bal { "pos1" } else { "pos2" };
    let mut fx: Vec<Faixa> = Vec::new();
    let mut result_faixa: BTreeMap<String, Faixa> = BTreeMap::new();
    let mut faixa = |nome: &str, M: f64, tipo: &str, off: f64, as_princ: f64| -> Faixa {
        let par = ParFaixa { fck: i.fck, fyk: i.fyk, gc: i.gc, gs: i.gs, h: i.h, c: i.c, Md: M, xiMax, tipo: tipo.into(), offsetFi: off, AsPrincipal: as_princ };
        let o = opcoesFaixa(&par);
        let mut sug: Option<OpcaoFaixa> = if o.sugerida >= 0 { Some(o.opcoes[o.sugerida as usize].clone()) } else { None };
        let mut de_usuario = false;
        let usu = i.escolhas.as_ref().and_then(|m| m.get(nome).copied().flatten());
        if let Some(u) = usu { // bitola escolhida pelo usuário, só vale se a opção atende
            for op in &o.opcoes { if op.phi == u && op.ok { sug = Some(op.clone()); de_usuario = true; } }
        }
        let ext = mef.as_ref().and_then(|m| nome.strip_prefix("neg_").map(|b| m.d.ext.get(b)));
        let rf = Faixa { ext, nome: nome.into(), Md: M, tipo: tipo.into(), opcoes: o.opcoes, sugerida: o.sugerida, escolha: sug, offsetFi: off, deUsuario: de_usuario };
        result_faixa.insert(nome.to_string(), rf.clone()); fx.push(rf.clone());
        rf
    };
    // positivos: a direção de menor vão fica na camada externa (mais próxima da face inferior)
    let (dir_ext, dir_int) = if curto_x { ("x", "y") } else { ("y", "x") };
    let (mpos_ext, mpos_int) = if curto_x { (Mx, My) } else { (My, Mx) };
    let (f_ext, _f_int);
    if uma_dir && !bal {
        // laje armada em uma direção: a principal é a do vão menor; a secundária ≥ 20 % da principal e ≥ 0,9 cm²/m (Tabela 19.1, 20.1)
        f_ext = faixa(&format!("pos_{dir_ext}"), mpos_ext, "pos1", 0.0, 0.0);
        let AsP = match &f_ext.escolha { Some(e) => e.Asef.unwrap_or(f64::NAN), None => ou(f_ext.opcoes[0].AsAdot, 0.0) };
        _f_int = faixa(&format!("pos_{dir_int}"), mpos_int, "sec", f_ext.escolha.as_ref().map_or(8.0, |e| e.phi), AsP);
    } else {
        f_ext = faixa(&format!("pos_{dir_ext}"), mpos_ext, tipo_pos, 0.0, 0.0);
        _f_int = faixa(&format!("pos_{dir_int}"), mpos_int, tipo_pos, f_ext.escolha.as_ref().map_or(8.0, |e| e.phi), 0.0);
    }
    // negativas: as barras em x ficam na camada de cima; as em y passam por baixo delas quando há negativa em x
    let mut off_y = 0.0;
    for n in ["esq", "dir"] { if bordas.e(n) { let f = faixa(&format!("neg_{n}"), negAdot.get(n), "neg", 0.0, 0.0); if let Some(e) = &f.escolha { off_y = jmax(off_y, e.phi); } } }
    for n in ["inf", "sup"] { if bordas.e(n) { faixa(&format!("neg_{n}"), negAdot.get(n), "neg", off_y, 0.0); } }
    // bordas apoiadas ligadas a vigas ou pilares: negativa de borda ≥ 0,67ρmín (Tabela 19.1)
    for n in NOMES.iter() { if !bordas.e(n) && !bordas.livre(n) { faixa(&format!("negb_{n}"), 0.0, "negBorda", if *n == "inf" || *n == "sup" { off_y } else { 0.0 }, 0.0); } }
    // faixa que governa a flecha: a positiva da direção principal ou, na laje com borda livre, a negativa do engaste oposto se o momento for maior
    let mut gov = (if curto_x { "pos_x" } else { "pos_y" }).to_string();
    for (n, op) in [("esq", "dir"), ("dir", "esq"), ("inf", "sup"), ("sup", "inf")] {
        if let Some(f) = result_faixa.get(&format!("neg_{n}")) { if bordas.livre(op) && f.Md > result_faixa[&gov].Md { gov = f.nome.clone(); } }
    }
    let rho = interpRho(i.fck);
    let AsMinBorda = 0.67 * rho / 100.0 * 100.0 * i.h;
    let AsMinPos2 = fator_min("pos2") * rho / 100.0 * 100.0 * i.h;
    // espessura mínima (13.2.4.1)
    let hm = i.uso.as_deref().and_then(hmin).map(|h| if bal { jmax(h, 10.0) } else { h });
    if let Some(hm) = hm { if i.h < hm - 1e-9 { avisos.push(format!("h = {} cm é menor que o mínimo de {} cm (13.2.4.1).", i.h, hm)); } }
    // alternância de sobrecargas (14.7.1)
    if !(i.q <= 5.0 && i.q <= 0.5 * pk + 1e-12) { avisos.push("A carga variável passa de 5 kN/m² ou de 50 % da carga total: avalie a alternância de sobrecargas (14.7.1).".into()); }
    // cortante nas bordas (19.4.1): pico da reação × γ, com a armadura tracionada que chega à borda (negativa se engastada, positiva se apoiada)
    let mut cort: Vec<Option<CortanteBorda>> = Vec::new();
    for n in NOMES.iter() {
        let Rk = reac.R.get(n);
        let Rpico = reac.Rpico.get(n);
        let VSd = if let Some(m) = &mef { m.Vd.get(n) } else { cargas.as_ref().map_or(gfe * Rpico, |c: &Cargas| gfe * (Rpico - c.pico.get(n)) + c.Vd.get(n)) };
        let perp_x = *n == "esq" || *n == "dir"; // borda esq/dir é perpendicular a x: a armadura que chega é a da faixa em x
        let fa = result_faixa.get(&if bordas.e(n) { format!("neg_{n}") } else if perp_x { "pos_x".to_string() } else { "pos_y".to_string() });
        match fa.filter(|_| !bordas.livre(n)).and_then(|f| f.escolha.as_ref()) {
            None => cort.push(None),
            Some(op) => cort.push(Some(CortanteBorda { Rk, Rpico, c: cortanteLaje(&ParCortante { fck: i.fck, gc: i.gc, d: op.d, As1: op.Asef.unwrap(), VSd, metade: false }) })),
        }
    }
    let mut it = cort.into_iter();
    let cortante = Cortantes { esq: it.next().unwrap(), dir: it.next().unwrap(), inf: it.next().unwrap(), sup: it.next().unwrap() };
    // resumo de problemas
    let semSolucao: Vec<String> = fx.iter().filter(|f| f.escolha.is_none()).map(|f| f.nome.clone()).collect();
    let mut r = Dimensionamento {
        ok: true, entrada: i.clone(), pk, pd, gfEquiv: gfe, lambda: lamb, umaDir: uma_dir, avisos, marcus: mar, czerny: czr, ruptura: rup, reacoes: reac,
        charneiras, Mx, My, neg, xiMax, negAdot, faixas: result_faixa, listaFaixas: fx,
        AsMinBorda, AsMinPos2, rhoMin: rho, hmin: hm, cortante, semSolucao,
        els: Els::default(), quantitativo: Quantitativo::default(), verificacoes: Vec::new(), pendencias: Vec::new(), status: String::new(), aberturas: None, cargas, puncao: None, uniforme, areas: if areas.is_empty() { None } else { Some(areas) }, mef, gov,
    };
    if i.cargas.iter().flatten().any(|c| c.tipo.as_deref() == Some("C")) { r.puncao = Some(puncao_cargas(i, &bordas, &r)); }
    if i.aberturas.as_ref().is_some_and(|l| !l.is_empty()) {
        let ab = aberturas_laje(i, &r);
        let sem: Vec<String> = ab.iter().filter(|a| !a.dispensa).map(|a| a.n.to_string()).collect();
        if !sem.is_empty() {
            r.avisos.push(format!("{} a dispensa do item 13.2.5.2. O programa confere a seção ao lado, o reforço e o cortante, mas a flecha e a fissura são as da laje sem abertura.",
                if sem.len() > 1 { format!("As aberturas {} e {} não têm", sem[..sem.len() - 1].join(", "), sem[sem.len() - 1]) } else { format!("A abertura {} não tem", sem[0]) }));
        }
        r.aberturas = Some(ab);
    }
    r.els = elsLaje(i, &bordas, &r);
    r.quantitativo = quantitativoLaje(i, &r);
    r.verificacoes = verificacoes(i, &bordas, &r);
    if metodo == "marcus" { r.pendencias.push("Marcus equivale a uma placa com ν = 0 e dá momentos positivos menores que os da placa com ν = 0,2 da norma: confira por Czerny ou por ruptura.".into()); }
    r.pendencias.extend(r.avisos.iter().cloned());
    r.status = N::resumo_verificacoes(&r.verificacoes)["status"].as_str().unwrap_or("").to_string();
    if r.status == "Atende" && !r.pendencias.is_empty() { r.status = "Pendente".into(); }
    Ok(r)
}

// ---------- estado limite de serviço: flecha diferida e fissuração (estimativa declarada) ----------
#[derive(Debug, Clone, Default, Serialize)]
pub struct WkFaixa { pub wk: f64, pub sigmaS: f64, pub Mfreq: f64, #[serde(skip_serializing_if = "Option::is_none")] pub rhoRi: Option<f64> }

#[derive(Debug, Clone, Default, Serialize)]
pub struct Els {
    pub psi1: f64, pub psi2: f64, pub t0: f64, pub alphaE: f64, pub caa: f64, pub pQP: f64, pub pFreq: f64, pub EcsMPa: f64, pub a2: f64, pub casoCzerny: String,
    pub wElastQP: f64, pub Mr: f64, pub MaQP: f64, pub Ic: f64, pub Ief: f64, pub wImed: f64, pub alphaF: f64, pub wTotal: f64, pub wLim: f64, pub okFlecha: bool,
    pub wkPos: Option<WkFaixa>, pub wkNeg: Option<WkFaixa>, pub wkMax: f64, pub wkLim: f64, pub okWk: bool, pub cMin: f64,
}

fn xi_fluencia(t: f64) -> f64 { if t > 70.0 { 2.0 } else { 0.68 * 0.996f64.powf(t) * t.powf(0.32) } }

fn elsLaje(i: &Entrada, bordas: &Bordas, r: &Dimensionamento) -> Els {
    let (psi1, psi2, t0, alphaE, caa) = (fin(i.psi1, 0.4), fin(i.psi2, 0.3), fin(i.t0, 1.0), fin(i.alphaE, 1.0), fin(i.caa, 2.0));
    let (pQP, pFreq) = (i.g + psi2 * i.q, i.g + psi1 * i.q);
    let mef = r.mef.as_ref();
    let (a2, caso, lmin) = if mef.is_some() { (f64::NAN, String::new(), f64::NAN) } else { let cz = momentos_czerny(i.lx, i.ly, 1.0, bordas); (cz.k.a2, cz.caso, cz.lmin) };
    let (Eci, ai) = (N::eci(i.fck, alphaE), N::alphai(i.fck));
    let Ecs = ai * Eci * 1000.0; // kPa
    let hm = i.h / 100.0;
    // mm, seção bruta
    let mut wElastQP = if let Some(m) = mef { m.qp.w * 12.0 * (1.0 - NU * NU) / (Ecs * hm.powf(3.0)) * 1000.0 } else { pQP * lmin.powf(4.0) / (Ecs * hm.powf(3.0) * a2) * 1000.0 };
    if let Some(c) = &r.cargas { wElastQP += c.qp.w * 12.0 * (1.0 - 0.04) / (Ecs * hm.powf(3.0)) * 1000.0; }
    let f_gov = r.faixas.get(&r.gov);
    let Ic = 100.0 * i.h.powf(3.0) / 12.0;
    let fctm = N::fctm(i.fck);
    let Mr = 1.5 * (fctm / 10.0) * Ic / (i.h / 2.0) / 100.0; // kN·m/m, α = 1,5 na seção retangular
    let (ex_d, ex_fr, ex_qp) = (r.cargas.as_ref().map(|c| &c.d), r.cargas.as_ref().map(|c| &c.fr), r.cargas.as_ref().map(|c| &c.qp));
    let MaQP = match (mef, f_gov) {
        (Some(m), Some(f)) => mom_servico(&m.d, &m.qp, f),
        _ => ((if r.gov == "pos_x" { r.Mx } else { r.My }) - extra_faixa(ex_d, &r.gov)) * pQP / r.pd + extra_faixa(ex_qp, &r.gov),
    };
    let mut Ief = Ic;
    if let (Some(op), true) = (f_gov.and_then(|f| f.escolha.as_ref()), MaQP > Mr) {
        let n = N::ES / (ai * Eci);
        let asef = op.Asef.unwrap_or(f64::NAN);
        let ae = n * asef / 100.0;
        let x2 = -ae + (ae * ae + 2.0 * ae * op.d).sqrt();
        let i2 = 100.0 * x2.powf(3.0) / 3.0 + n * asef * (op.d - x2).powf(2.0);
        let k = (Mr / MaQP).powf(3.0);
        Ief = jmax(jmin(Ic, k * Ic + (1.0 - k) * i2), 0.15 * Ic);
    }
    let wImed = wElastQP * Ic / Ief;
    let alphaF = jmax(xi_fluencia(70.0) - xi_fluencia(t0), 0.0); // sem armadura de compressão: ρ' = 0
    let wTotal = wImed * (1.0 + alphaF);
    let wLim = mef.map_or(jmin(i.lx, i.ly), |m| m.lef) * 1000.0 / 250.0;
    let wk_faixa = |f: Option<&Faixa>| -> Option<WkFaixa> {
        let f = f?;
        let o = f.escolha.as_ref()?;
        let mf = if let Some(m) = mef { mom_servico(&m.d, &m.fr, f) } else { (f.Md - extra_faixa(ex_d, &f.nome)) * pFreq / r.pd + extra_faixa(ex_fr, &f.nome) };
        if mf <= 0.0 { return Some(WkFaixa::default()); }
        let sigmaS = mf * 100.0 / (o.Asef.unwrap_or(f64::NAN) * 0.87 * o.d) * 10.0; // MPa
        let larg = jmin(o.s.unwrap_or(f64::NAN), 15.0 * o.phi / 10.0);
        let alt = jmin(7.5 * o.phi / 10.0 + i.c, i.h / 2.0);
        let rho = o.A1 / (larg * alt);
        let base = o.phi / (12.5 * N::eta1_fissura(o.fyk)) * sigmaS / N::ES;
        Some(WkFaixa { wk: jmin(base * (4.0 / rho + 45.0), base * 3.0 * sigmaS / fctm), sigmaS, Mfreq: mf, rhoRi: Some(rho) })
    };
    let wkPos = wk_faixa(if r.gov.starts_with("pos_") { f_gov } else { r.faixas.get(if r.Mx >= r.My { "pos_x" } else { "pos_y" }) });
    let mut f_neg: Option<&Faixa> = None;
    for f in &r.listaFaixas { if f.nome.starts_with("neg_") && f_neg.is_none_or(|x| f.Md > x.Md) { f_neg = Some(f); } }
    let wkNeg = wk_faixa(f_neg);
    let wkMax = jmax(wkPos.as_ref().map_or(0.0, |x| x.wk), wkNeg.as_ref().map_or(0.0, |x| x.wk));
    let wkLim = N::lim_wk(caa as u32);
    let cMin = N::cobrimento("laje", &Value::from(caa as u32), false)["cnom"].as_f64().unwrap_or(f64::NAN) / 10.0;
    Els { psi1, psi2, t0, alphaE, caa, pQP, pFreq, EcsMPa: ai * Eci, a2, casoCzerny: caso, wElastQP, Mr, MaQP, Ic, Ief, wImed, alphaF, wTotal, wLim,
          okFlecha: wTotal <= wLim + 1e-9, wkPos, wkNeg, wkMax, wkLim, okWk: wkMax <= wkLim + 1e-9, cMin }
}

// ---------- quantitativo ----------
#[derive(Debug, Clone, Default, Serialize)]
pub struct ItemFaixa {
    pub faixa: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub semSolucao: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub phi: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub s: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub n: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub compUnit: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub lb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub gancho: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub kg: Option<f64>,
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct Quantitativo { pub itens: Vec<ItemFaixa>, pub porBitola: Value, pub totalKg: f64, pub totalComPerdas: f64, pub apoio: f64, pub incompleto: bool }

/// Quanto a barra negativa entra no vão, a partir da face do apoio (cm).
fn alcance_neg(i: &Entrada, f: &Faixa, vao: f64) -> f64 {
    let Some(o) = &f.escolha else { return 0.0 };
    let zona = N::zona_aderencia(Some(i.h), Some(i.h - o.dl), None, false);
    let anc = N::ancoragem(o.phi, i.fck, o.fyk, i.gc, i.gs, zona, None, None);
    if let (Some(ext), Some(bordas)) = (f.ext, i.bordas.as_ref()) { // elementos finitos: passa do ponto de momento nulo em 1,5d + 10φ; na borda livre, vai até a ponta
        let op = match &f.nome[4..] { "esq" => "dir", "dir" => "esq", "inf" => "sup", _ => "inf" };
        let fim = vao + if bordas.livre(op) { -i.c } else { jmax(apoio_de(i) - i.c, 0.0) };
        let dv = if i.vaoEixos == Some(true) { apoio_de(i) / 2.0 } else { 0.0 };
        return jmin(fim, [0.7 * anc.lb, anc.lbmin, ext * 100.0 - dv + 1.5 * o.d + o.phi].into_iter().fold(0.25 * vao, jmax));
    }
    if f.nome.starts_with("negb_") { jmax(0.20 * vao, anc.lbmin) } else { jmax(0.25 * vao, jmax(0.7 * anc.lb, anc.lbmin)) }
}

fn quantitativoLaje(i: &Entrada, r: &Dimensionamento) -> Quantitativo {
    let apoio = apoio_de(i);
    let (mut itens, mut barras, mut incompleto) = (Vec::new(), Vec::new(), false);
    for f in &r.listaFaixas {
        let o = match &f.escolha { Some(o) => o, None => { incompleto = true; itens.push(ItemFaixa { faixa: f.nome.clone(), semSolucao: Some(true), ..Default::default() }); continue; } };
        let e_pos = f.nome.starts_with("pos_");
        let dir_x = f.nome == "pos_x" || f.nome.ends_with("_esq") || f.nome.ends_with("_dir");
        let (vao, comp_dist) = (vao_livre(i, dir_x), vao_livre(i, !dir_x)); // cm
        let n_liv = i.bordas.as_ref().map_or(0.0, |b| b.livres(dir_x));
        let s = o.s.unwrap_or(f64::NAN);
        let n = ((comp_dist - 2.0 * i.c) / s).floor() + 1.0;
        let zona = N::zona_aderencia(Some(i.h), Some(if e_pos { o.dl } else { i.h - o.dl }), None, false);
        let anc = N::ancoragem(o.phi, i.fck, o.fyk, i.gc, i.gs, zona, None, None);
        let reto = jmax(apoio - i.c, 0.0);
        let nec = jmax(0.7 * anc.lb, anc.lbmin);
        let mut gancho = 0.0;
        let comp = if e_pos {
            if reto < nec && n_liv < 2.0 && !r.mef.as_ref().is_some_and(|m| m.bal) { gancho = jmax(5.0 * o.phi / 10.0, nec - reto); }
            vao + (2.0 - n_liv) * reto - n_liv * i.c + 2.0 * gancho
        } else { alcance_neg(i, f, vao) + reto };
        barras.push(N::ItemQuant { phi: o.phi, n, comp: comp / 100.0 });
        itens.push(ItemFaixa { faixa: f.nome.clone(), semSolucao: None, phi: Some(o.phi), s: Some(s), n: Some(n), compUnit: Some(comp), lb: Some(anc.lb), gancho: Some(gancho), kg: Some(n * (comp / 100.0) * N::massa_linear(o.phi)) });
    }
    // reforço das aberturas; as barras interrompidas não são descontadas
    for a in r.aberturas.iter().flatten() {
        for x in &a.reforcos {
            let nome = format!("ref{}_{}", a.n, x.faixa);
            let (Some(phi), Some(comp), true) = (x.phi, x.comp, x.ok) else { incompleto = true; itens.push(ItemFaixa { faixa: nome, semSolucao: Some(true), ..Default::default() }); continue; };
            let n = x.n0 + x.n1;
            barras.push(N::ItemQuant { phi, n, comp: comp / 100.0 });
            itens.push(ItemFaixa { faixa: nome, semSolucao: None, phi: Some(phi), s: Some(PASSO_REF), n: Some(n), compUnit: Some(comp), lb: x.lb, gancho: Some(jmax(x.g0, x.g1)), kg: Some(n * (comp / 100.0) * N::massa_linear(phi)) });
        }
    }
    let q = N::quantitativo(&barras, None);
    let v = |k: &str| q[k].as_f64().unwrap_or(f64::NAN);
    Quantitativo { itens, porBitola: q["linhas"].clone(), totalKg: v("massa"), totalComPerdas: v("massaComPerdas"), apoio, incompleto }
}

/// Barras de reforço para desenhar, do JSON do resultado: [posição na perpendicular, início, fim], em cm, nas coordenadas da entrada.
pub fn barras_reforco(a: &Value, x: &Value, c: f64) -> Vec<[f64; 3]> {
    if x["ok"] != Value::Bool(true) { return vec![]; }
    let n = |k: &str| x[k].as_f64().unwrap_or(0.0);
    let d = if x["dir"] == "x" { 0 } else { 1 };
    let cx = |k: usize| a["caixa"][k].as_f64().unwrap_or(0.0);
    let (f, i, z) = (c + n("phi") / 20.0, cx(d) - n("e0"), cx(d + 2) + n("e1"));
    let mut l = vec![];
    for j in 0..n("n0") as usize { l.push([n("p0") - f - j as f64 * PASSO_REF, i, z]); }
    for j in 0..n("n1") as usize { l.push([n("p1") + f + j as f64 * PASSO_REF, i, z]); }
    l
}

// ---------- verificações ----------
pub fn nome_faixa(n: &str) -> String {
    if let Some((k, f)) = ref_abertura(n) { return format!("reforço da abertura {k}, {}", nome_faixa(f)); }
    match n {
        "pos_x" => "positiva em x".into(),
        "pos_y" => "positiva em y".into(),
        _ => match n.strip_prefix("negb_") { Some(b) => format!("mínima de borda {}", nome_borda(b)), None => format!("negativa {}", nome_borda(&n[4..])) },
    }
}

/// Separa "ref2_pos_x" em número da abertura e faixa.
pub fn ref_abertura(n: &str) -> Option<(&str, &str)> { n.strip_prefix("ref")?.split_once('_') }

/// Punção sob uma carga concentrada; sem `c` quando falta a armadura da laje.
#[derive(Debug, Clone, Serialize)]
pub struct PuncaoCarga { pub n: usize, pub Fd: f64, #[serde(flatten)] pub c: Option<crate::pun::PunCarga> }

/// Armadura tracionada: a positiva das duas direções. No balanço, a negativa do engaste numa direção e, na outra, os 20 % de distribuição de 20.1.
fn puncao_cargas(i: &Entrada, bordas: &Bordas, r: &Dimensionamento) -> Vec<PuncaoCarga> {
    let mef = r.mef.as_ref();
    let arm: Option<(f64, f64, f64)> = if mef.is_some_and(|m| m.bal) {
        let mut neg: Option<&Faixa> = None;
        for n in NOMES.iter().filter(|n| bordas.e(n)) { if let Some(f) = r.faixas.get(&format!("neg_{n}")) { if neg.is_none_or(|g| f.Md > g.Md) { neg = Some(f); } } }
        neg.and_then(|f| f.escolha.as_ref()).map(|a| { let rx = a.Asef.unwrap_or(f64::NAN) / (100.0 * a.d); (a.d - a.phi / 20.0, rx, 0.2 * rx) })
    } else {
        let e = |n: &str| r.faixas.get(n).and_then(|f| f.escolha.as_ref());
        match (e("pos_x"), e("pos_y")) { (Some(a), Some(b)) => Some(((a.d + b.d) / 2.0, a.Asef.unwrap_or(f64::NAN) / (100.0 * a.d), b.Asef.unwrap_or(f64::NAN) / (100.0 * b.d))), _ => None }
    };
    let (gg, gq) = gamas_gq(i);
    i.cargas.iter().flatten().enumerate().filter(|(_, c)| c.tipo.as_deref() == Some("C")).map(|(k, c)| {
        let (x, y) = (c.x * 100.0, c.y * 100.0);
        let Fd = (gg * c.g + gq * c.q) * mef.map_or(1.0, |m| m.gn);
        PuncaoCarga { n: k + 1, Fd, c: arm.map(|(d, rhox, rhoy)| crate::pun::cargaNaLaje(&crate::pun::CargaLaje {
            ax: c.ax, ay: c.ay, d, rhox, rhoy, fck: i.fck, gc: i.gc, Fd,
            bordas: [x - c.ax / 2.0, i.lx * 100.0 - x - c.ax / 2.0, y - c.ay / 2.0, i.ly * 100.0 - y - c.ay / 2.0].map(|v| jmax(0.0, v)),
            aberturas: i.aberturas.iter().flatten().map(|o| crate::pun::Abertura { circular: o.tipo.as_deref() == Some("C"), ax: o.ax, ay: o.ay, x: o.x * 100.0 - x, y: o.y * 100.0 - y }).collect(),
        })) }
    }).collect()
}
fn verificacoes(i: &Entrada, bordas: &Bordas, r: &Dimensionamento) -> Vec<N::Verificacao> {
    let e = &r.els;
    let mut v = vec![
        N::verificacao("h", "Espessura mínima", Some(i.h), r.hmin, ">=", "13.2.4.1", "cm"),
        N::verificacao("c", "Cobrimento da classe de agressividade", Some(i.c), Some(e.cMin), ">=", "Tabela 7.2", "cm"),
    ];
    for f in &r.listaFaixas {
        let o = f.escolha.as_ref();
        let mut x = N::verificacao(&f.nome, &format!("Flexão, {}", nome_faixa(&f.nome)), o.and_then(|o| o.Asef), o.and_then(|o| o.AsAdot), ">=", "17.2.2 e Tabela 19.1", "cm²/m");
        if o.is_none() { x.status = "Revisar"; }
        v.push(x);
    }
    for (n, c) in NOMES.iter().zip([&r.cortante.esq, &r.cortante.dir, &r.cortante.inf, &r.cortante.sup]) {
        if bordas.livre(n) { continue; }
        let mut x = N::verificacao(&format!("v_{n}"), &format!("Cortante, borda {}", nome_borda(n)), c.as_ref().map(|c| c.c.VSd), c.as_ref().map(|c| c.c.VRd1), "<=", "19.4.1", "kN/m");
        if c.is_none() { x.status = "Revisar"; }
        v.push(x);
    }
    // sem armadura no vão ou na borda não há seção para verificar em serviço
    let tem = |n: &str| r.faixas.get(n).is_some_and(|f| f.escolha.is_some());
    let vao = tem(&r.gov);
    let neg = NOMES.iter().all(|n| !bordas.e(n) || tem(&format!("neg_{n}")));
    v.push(N::verificacao("flecha", "Flecha total", if vao { Some(e.wTotal) } else { None }, Some(e.wLim), "<=", "17.3.2 e Tabela 13.3", "mm"));
    v.push(N::verificacao("fissura", "Abertura de fissura", if vao && neg { Some(e.wkMax) } else { None }, Some(e.wkLim), "<=", "17.3.3 e Tabela 13.4", "mm"));
    for p in r.puncao.iter().flatten() {
        let c = p.c.as_ref();
        let face = c.is_some_and(|c| c.naFace);
        let mut x = N::verificacao(&format!("pun{}", p.n), &format!("Punção sob a carga {}, {}", p.n, if face { "na face" } else { "a 2d da face" }), c.map(|c| if face { c.tC } else { c.tC1 }), c.map(|c| if face { c.tRd2 } else { c.tRd1 }),
            "<=", if face { "19.5.3.1" } else { "19.5.3.2" }, "MPa");
        if c.is_none() { x.status = "Revisar"; }
        v.push(x);
    }
    for a in r.aberturas.iter().flatten() {
        let nome = format!("Abertura {}, ", a.n);
        v.push(N::verificacao(&format!("ab{}_dim", a.n), &format!("{nome}lado maior"), Some(jmax(a.ax, a.ay)), Some(25.0 * jmin(i.lx, i.ly)), "<=", "alcance do modelo", "cm"));
        let uso = |x: &Reforco| x.xi.unwrap_or(f64::NAN) / x.xiLim.unwrap_or(f64::NAN);
        let mut pior: Option<&Reforco> = None;
        for x in &a.reforcos { if pior.is_none_or(|p| p.ok && (!x.ok || uso(x) > uso(p))) { pior = Some(x); } }
        if let Some(p) = pior {
            let mut y = N::verificacao(&format!("ab{}_sec", a.n), &format!("{nome}x/d e reforço ao lado"), if p.ok { p.xi } else { None }, p.xiLim, "<=", "21.3.4", "");
            if !p.ok { y.status = "Revisar"; }
            v.push(y);
        }
        let mut c: Option<&CorteAb> = None;
        for x in &a.cortes { if c.is_none_or(|c| c.VSd.is_some() && x.VSd.is_none_or(|vx| vx / x.VRd1 > c.VSd.unwrap() / c.VRd1)) { c = Some(x); } }
        if let Some(c) = c {
            let mut z = N::verificacao(&format!("ab{}_v", a.n), &format!("{nome}cortante ao lado, borda {}", nome_borda(c.borda)), c.VSd, Some(c.VRd1), "<=", "19.4.1 e 21.3.4", "kN/m");
            if !c.ok { z.status = "Revisar"; }
            v.push(z);
        }
    }
    v
}

// ---------- carga da laje na viga ----------
/// Reação média da borda em kN/m, separada em permanente e variável, a partir do resultado de `dimensionar`.
pub fn cargaNaViga(r: &Value, borda: &Value) -> Value {
    let b = borda.as_str().unwrap_or("");
    let re = &r["reacoes"];
    if !NOMES.contains(&b) || !re["G"].is_object() || r["entrada"]["bordas"][b] == "L" { return serde_json::json!({ "erro": "Borda ou resultado da laje inválido." }); }
    serde_json::json!({ "borda": b, "g": re["G"][b], "q": re["Q"][b], "pico": re["Rpico"][b], "comp": r["entrada"][if b == "esq" || b == "dir" { "ly" } else { "lx" }] })
}
