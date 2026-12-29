//! Punção em lajes lisas e sob carga concentrada. ABNT NBR 6118:2026, 19.5 e 20.4.
//!
//! Unidades: cm (seção), kN, kN·m (momentos), kN/m² (carga da laje), cm²/m (armadura), MPa.
//! Eixos com origem no centro do pilar: x é a direção de C1, y a de C2. No pilar de borda, a borda livre é a face x = −C1/2 e a laje
//! fica para x positivo; no de canto, a outra borda livre é a face y = −C2/2.
use crate::js::{jmax, jmin, n1};
use crate::nucleo as N;
use crate::nucleo::Verificacao;
use serde::Serialize;
use serde_json::{json, Value};
use std::f64::consts::PI;

const FATIAS: usize = 1000;
pub const MAX_ABERTURAS: usize = 4;
const MAX_LINHAS: usize = 12;
const ESP_TANG: f64 = 5.0;
pub const PHI_STUD: [f64; 4] = [10.0, 12.5, 16.0, 20.0];
pub const PHI_ESTRIBO: [f64; 5] = [5.0, 6.3, 8.0, 10.0, 12.5];
pub fn bitolas(tipo: &str) -> &'static [f64] { if tipo == "stud" { &PHI_STUD } else { &PHI_ESTRIBO } }
const TAB_K: [(f64, f64); 4] = [(0.5, 0.45), (1.0, 0.60), (2.0, 0.70), (3.0, 0.80)];

pub fn kTab(raz: f64) -> f64 {
    if raz <= 0.5 { return 0.45; }
    if raz >= 3.0 { return 0.80; }
    for j in 1..4 { if raz <= TAB_K[j].0 { let (a, b) = (TAB_K[j - 1], TAB_K[j]); return a.1 + (b.1 - a.1) * (raz - a.0) / (b.0 - a.0); } }
    0.80
}

// ---------- entrada ----------
#[derive(Debug, Clone)]
pub struct Abertura { pub circular: bool, pub ax: f64, pub ay: f64, pub x: f64, pub y: f64 }
#[derive(Debug, Clone)]
struct Ent {
    pos: String, forma: String, c1: f64, c2: f64, h: f64, c: f64, fck: f64, fyk: f64, gc: f64, gs: f64, gf: f64, Fk: f64, M1k: f64, M2k: f64, pk: f64,
    phi: f64, sx: f64, sy: f64, vaos: bool, estab: bool, tipoArm: String, phiw: f64, sr: f64, s0: f64, phiC: f64, aberturas: Vec<Abertura>,
}
fn num(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(f64::NAN) }
/// Número opcional: ausente, nulo ou zero vale zero.
fn opc(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(0.0) }
fn ler(v: &Value) -> Ent {
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Ent {
        pos: t("pos"), forma: t("forma"), c1: num(v, "c1"), c2: num(v, "c2"), h: num(v, "h"), c: num(v, "c"), fck: num(v, "fck"), fyk: num(v, "fyk"), gc: num(v, "gc"), gs: num(v, "gs"), gf: num(v, "gf"),
        Fk: num(v, "Fk"), M1k: num(v, "M1k"), M2k: num(v, "M2k"), pk: num(v, "pk"), phi: num(v, "phi"), sx: num(v, "sx"), sy: num(v, "sy"), vaos: v["vaos"] == true, estab: v["estab"] == true,
        tipoArm: t("tipoArm"), phiw: opc(v, "phiw"), sr: opc(v, "sr"), s0: opc(v, "s0"), phiC: num(v, "phiC"),
        aberturas: v["aberturas"].as_array().into_iter().flatten().map(|a| Abertura { circular: a["tipo"] == "C", ax: num(a, "ax"), ay: num(a, "ay"), x: num(a, "x"), y: num(a, "y") }).collect(),
    }
}

// ---------- contornos ----------
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pos { Interno, Borda, Canto }
#[derive(Debug, Clone, Copy)]
pub struct Geom { pub pos: Pos, pub circular: bool, pub c1: f64, pub c2: f64 }
fn geom(i: &Ent) -> Geom {
    let circular = i.forma == "C";
    Geom { pos: match i.pos.as_str() { "borda" => Pos::Borda, "canto" => Pos::Canto, _ => Pos::Interno }, circular, c1: i.c1, c2: if circular { i.c1 } else { i.c2 } }
}
#[derive(Debug, Clone, Copy)]
pub enum Trecho { Reta(f64, f64, f64, f64), Arco(f64, f64, f64, f64, f64) }
use Trecho::{Arco, Reta};
impl Trecho {
    fn comprimento(&self) -> f64 { match *self { Arco(_, _, r, a, b) => r * (b - a), Reta(x0, y0, x1, y1) => (x1 - x0).hypot(y1 - y0) } }
    pub fn curvo(&self) -> bool { matches!(self, Arco(..)) }
    pub fn ponto(&self, s: f64) -> (f64, f64) {
        match *self {
            Reta(x0, y0, x1, y1) => (x0 + (x1 - x0) * s, y0 + (y1 - y0) * s),
            Arco(xc, yc, r, a, b) => { let g = a + (b - a) * s; (xc + r * g.cos(), yc + r * g.sin()) }
        }
    }
}
/// Trechos do contorno à distância `D` da área carregada. `corte`: comprimento máximo das pontas retas que chegam à borda livre
/// (perímetro reduzido u*); infinito dá o perímetro inteiro.
pub fn trechos(g: &Geom, D: f64, corte: f64) -> Vec<Trecho> {
    let (a, b) = (g.c1 / 2.0, g.c2 / 2.0);
    let m = if corte < f64::INFINITY { 0.5 } else { 1.0 };
    if g.circular { return vec![Arco(0.0, 0.0, a + D, 0.0, 2.0 * PI)]; }
    match g.pos {
        Pos::Canto => vec![Reta(a + D, b - jmin(corte, g.c2 * m), a + D, b), Arco(a, b, D, 0.0, PI / 2.0), Reta(a, b + D, a - jmin(corte, g.c1 * m), b + D)],
        Pos::Borda => {
            let p = a - jmin(corte, g.c1 * m);
            vec![Reta(p, -b - D, a, -b - D), Arco(a, -b, D, -PI / 2.0, 0.0), Reta(a + D, -b, a + D, b), Arco(a, b, D, 0.0, PI / 2.0), Reta(a, b + D, p, b + D)]
        }
        Pos::Interno => vec![
            Reta(-a, -b - D, a, -b - D), Arco(a, -b, D, -PI / 2.0, 0.0), Reta(a + D, -b, a + D, b), Arco(a, b, D, 0.0, PI / 2.0),
            Reta(a, b + D, -a, b + D), Arco(-a, b, D, PI / 2.0, PI), Reta(-a - D, b, -a - D, -b), Arco(-a, -b, D, PI, 3.0 * PI / 2.0),
        ],
    }
}
fn volta(mut g: f64) -> f64 { while g > PI { g -= 2.0 * PI; } while g <= -PI { g += 2.0 * PI; } g }
/// Setor visto do centro da área carregada, entre as duas tangentes à abertura.
#[derive(Debug, Clone, Copy)]
pub struct Setor { pub meio: f64, pub de: f64, pub ate: f64 }
fn setor(ab: &Abertura) -> Setor {
    let m = ab.y.atan2(ab.x);
    if ab.circular { let s = jmin(1.0, ab.ax / 2.0 / ab.x.hypot(ab.y)).asin(); return Setor { meio: m, de: -s, ate: s }; }
    let (mut de, mut ate) = (0.0, 0.0);
    for q in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let v = volta((ab.y + q.1 * ab.ay / 2.0).atan2(ab.x + q.0 * ab.ax / 2.0) - m);
        de = jmin(de, v); ate = jmax(ate, v);
    }
    Setor { meio: m, de, ate }
}
pub fn atras(s: &[Setor], x: f64, y: f64) -> bool { s.iter().any(|s| { let v = volta(y.atan2(x) - s.meio); v > s.de + 1e-9 && v < s.ate - 1e-9 }) }
#[derive(Debug, Clone, Default)]
struct Integral { u: f64, W1: f64, W2: f64, e1: f64, e2: f64, cortado: f64 }
fn integrar(lista: &[Trecho], setores: &[Setor]) -> Integral {
    let mut r = Integral::default();
    for t in lista {
        let l = t.comprimento();
        let dl = l / FATIAS as f64;
        if !(l > 0.0) { continue; }
        for j in 0..FATIAS {
            let p = t.ponto((j as f64 + 0.5) / FATIAS as f64);
            if !setores.is_empty() && atras(setores, p.0, p.1) { r.cortado += dl; continue; }
            r.u += dl; r.W1 += p.0.abs() * dl; r.W2 += p.1.abs() * dl; r.e1 += p.0 * dl; r.e2 += p.1 * dl;
        }
    }
    if r.u > 0.0 { r.e1 /= r.u; r.e2 /= r.u; }
    r
}
fn area_dentro(g: &Geom, D: f64) -> f64 {
    if g.circular { return PI * (g.c1 / 2.0 + D).powf(2.0); }
    match g.pos {
        Pos::Canto => g.c1 * g.c2 + D * (g.c1 + g.c2) + PI * D * D / 4.0,
        Pos::Borda => g.c1 * g.c2 + D * (2.0 * g.c1 + g.c2) + PI * D * D / 2.0,
        Pos::Interno => g.c1 * g.c2 + 2.0 * D * (g.c1 + g.c2) + PI * D * D,
    }
}
/// Distância da abertura à área carregada, em planta (0 quando se tocam).
fn distancia(g: &Geom, ab: &Abertura) -> f64 {
    let (x, y) = (ab.x.abs(), ab.y.abs());
    if g.circular {
        if ab.circular { return jmax(0.0, x.hypot(y) - ab.ax / 2.0 - g.c1 / 2.0); }
        return jmax(0.0, jmax(0.0, x - ab.ax / 2.0).hypot(jmax(0.0, y - ab.ay / 2.0)) - g.c1 / 2.0);
    }
    if ab.circular { return jmax(0.0, jmax(0.0, x - g.c1 / 2.0).hypot(jmax(0.0, y - g.c2 / 2.0)) - ab.ax / 2.0); }
    jmax(0.0, x - ab.ax / 2.0 - g.c1 / 2.0).hypot(jmax(0.0, y - ab.ay / 2.0 - g.c2 / 2.0))
}

// ---------- resistências (MPa) ----------
#[derive(Debug, Clone, Serialize)]
pub struct Resist { pub ke: f64, pub rho: f64, pub av: f64, pub tRd2: f64, pub tRd1: f64, pub tRc: f64 }
pub fn resistencias(d: f64, rhox: f64, rhoy: f64, fck: f64, gc: f64) -> Resist {
    let ke = jmin(1.0 + (20.0 / d).sqrt(), 2.0);
    let rho = jmin((rhox * rhoy).sqrt(), 0.02);
    let raiz = (100.0 * rho * fck).powf(1.0 / 3.0);
    let av = 1.0 - fck / 250.0;
    Resist { ke, rho, av, tRd2: 0.27 * av * fck / gc, tRd1: 0.13 * ke * raiz, tRc: 0.10 * ke * raiz }
}
pub fn fywd(tipo: &str, h: f64, fyk: f64, gs: f64) -> f64 {
    let b = if tipo == "stud" { 300.0 } else { 250.0 };
    let v = if h <= 15.0 { b } else if h >= 35.0 { 435.0 } else { b + (435.0 - b) * (h - 15.0) / 20.0 };
    jmin(v, fyk / gs)
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Tensao {
    pub D: f64, pub F: f64, pub W1: f64, pub W2: f64, pub cortado: f64, pub u: f64, pub K1: f64, pub K2: f64, pub M1: f64, pub M2: f64, pub tF: f64, pub t1: f64, pub t2: f64, pub tau: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub uCheio: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub e1: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub e2: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Mex1: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Mex2: Option<f64>,
}
/// Ações de cálculo e altura útil usadas em todos os contornos.
struct Acoes { d: f64, gf: f64, p: f64, F: f64, M1: f64, M2: f64 }
fn liquido(m: f64) -> f64 { if m > 1e-9 { m } else { 0.0 } }
fn tensao(g: &Geom, q: &Acoes, D: f64, setores: &[Setor]) -> Tensao {
    let F = q.F - q.gf * q.p * area_dentro(g, D) / 1e4;
    let s: &[Setor] = if D > 0.0 { setores } else { &[] };
    let cheio = integrar(&trechos(g, D, f64::INFINITY), s);
    let d = q.d;
    let tm = |k: f64, m: f64, w: f64| if m > 0.0 { k * m * 100.0 / (w * d) * 10.0 } else { 0.0 };
    let mut t = Tensao { D, F, W1: cheio.W1, W2: cheio.W2, cortado: cheio.cortado, ..Default::default() };
    if g.pos == Pos::Interno {
        t.u = cheio.u;
        t.K1 = if g.circular { 0.6 } else { kTab(g.c1 / g.c2) };
        t.K2 = if g.circular { 0.6 } else { kTab(g.c2 / g.c1) };
        t.M1 = q.M1; t.M2 = q.M2;
    } else {
        let red = integrar(&trechos(g, D, 1.5 * d), s);
        t.u = red.u; t.uCheio = Some(cheio.u); t.e1 = Some(red.e1); t.e2 = Some(red.e2);
        t.K1 = kTab(g.c1 / g.c2);
        let m1 = F * red.e1 / 100.0;
        t.Mex1 = Some(m1); t.M1 = liquido(q.M1 - m1);
        if g.pos == Pos::Borda { t.K2 = kTab(g.c2 / (2.0 * g.c1)); t.M2 = q.M2; }
        else { t.K2 = kTab(g.c2 / g.c1); let m2 = F * red.e2 / 100.0; t.Mex2 = Some(m2); t.M2 = liquido(q.M2 - m2); }
    }
    t.tF = F / (t.u * d) * 10.0; t.t1 = tm(t.K1, t.M1, t.W1); t.t2 = tm(t.K2, t.M2, t.W2);
    // canto: uma verificação para cada borda livre, com o momento perpendicular a ela (19.5.2.4)
    t.tau = t.tF + if g.pos == Pos::Canto { jmax(t.t1, t.t2) } else { t.t1 + t.t2 };
    t
}

// ---------- validação ----------
fn validar(i: &Ent) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    let pos_ok = ["interno", "borda", "canto"].contains(&i.pos.as_str());
    if !pos_ok { e.push("Escolha a posição do pilar.".into()); }
    if i.forma != "R" && i.forma != "C" { e.push("Escolha a forma do pilar.".into()); }
    else if i.forma == "C" && i.pos != "interno" { e.push("Pilar circular só é calculado na posição interna.".into()); }
    let faixa = |e: &mut Vec<String>, v: f64, a: f64, b: f64, t: &str| if !v.is_finite() || v < a || v > b { e.push(t.into()); };
    faixa(&mut e, i.c1, 10.0, 300.0, if i.forma == "C" { "O diâmetro do pilar deve estar entre 10 e 300 cm." } else { "C1 deve estar entre 10 e 300 cm." });
    if i.forma != "C" { faixa(&mut e, i.c2, 10.0, 300.0, "C2 deve estar entre 10 e 300 cm."); }
    faixa(&mut e, i.h, 8.0, 100.0, "h deve estar entre 8 e 100 cm.");
    faixa(&mut e, i.c, 0.5, 10.0, "O cobrimento deve estar entre 0,5 e 10 cm.");
    faixa(&mut e, i.fck, 20.0, 90.0, "fck deve estar entre 20 e 90 MPa.");
    if ![250.0, 500.0, 600.0].contains(&i.fyk) { e.push("fyk deve ser 250 (CA-25), 500 (CA-50) ou 600 (CA-60) MPa.".into()); }
    faixa(&mut e, i.gc, 1.0, 1.7, "γc deve estar entre 1,00 e 1,70.");
    faixa(&mut e, i.gs, 1.0, 1.4, "γs deve estar entre 1,00 e 1,40.");
    faixa(&mut e, i.gf, 0.9, 1.7, "γf deve estar entre 0,90 e 1,70.");
    if !i.Fk.is_finite() || !(i.Fk > 0.0) { e.push("A reação do pilar deve ser maior que zero.".into()); }
    if !i.M1k.is_finite() || i.M1k < 0.0 || !i.M2k.is_finite() || i.M2k < 0.0 { e.push("Informe os momentos em módulo, sem sinal.".into()); }
    faixa(&mut e, i.pk, 0.0, 100.0, "A carga da laje dentro do contorno deve estar entre 0 e 100 kN/m².");
    faixa(&mut e, i.phi, 5.0, 32.0, "O diâmetro das barras de cima deve estar entre 5 e 32 mm.");
    faixa(&mut e, i.sx, 5.0, 40.0, "O espaçamento das barras em x deve estar entre 5 e 40 cm.");
    faixa(&mut e, i.sy, 5.0, 40.0, "O espaçamento das barras em y deve estar entre 5 e 40 cm.");
    if i.tipoArm != "stud" && i.tipoArm != "estribo" { e.push("Escolha conectores ou estribos.".into()); }
    else if i.phiw != 0.0 && !bitolas(&i.tipoArm).contains(&i.phiw) { e.push("Bitola fora do catálogo da armadura de punção.".into()); }
    if ![10.0, 12.5, 16.0, 20.0, 25.0].contains(&i.phiC) { e.push("Escolha a bitola das barras contra colapso progressivo.".into()); }
    if e.is_empty() {
        let d = i.h - i.c - i.phi / 10.0;
        if d < 4.0 { e.push("O cobrimento é grande demais para a espessura da laje.".into()); }
        if i.sr != 0.0 && !(i.sr >= 2.0 && i.sr <= 0.75 * d + 1e-9) { e.push("O espaçamento radial deve ficar entre 2 cm e 0,75d.".into()); }
        if i.s0 != 0.0 && !(i.s0 >= 2.0 && i.s0 <= 0.5 * d + 1e-9) { e.push("A distância da face do pilar à primeira linha deve ficar entre 2 cm e 0,5d.".into()); }
    }
    for (k, a) in i.aberturas.iter().enumerate() {
        let n = format!("Abertura {}: ", k + 1);
        if k >= MAX_ABERTURAS { if k == MAX_ABERTURAS { e.push(format!("São no máximo {MAX_ABERTURAS} aberturas.")); } continue; }
        if !a.x.is_finite() || !a.y.is_finite() || !(a.ax >= 1.0 && a.ax <= 300.0) || (!a.circular && !(a.ay >= 1.0 && a.ay <= 300.0)) { e.push(n + "preencha lados de 1 a 300 cm e a posição do centro."); continue; }
        if (i.pos != "interno" && a.x - a.ax / 2.0 < -i.c1 / 2.0 - 1e-9) || (i.pos == "canto" && a.y - (if a.circular { a.ax } else { a.ay }) / 2.0 < -i.c2 / 2.0 - 1e-9) { e.push(n + "passa da borda livre."); continue; }
        if e.is_empty() && distancia(&geom(i), a) < 0.1 { e.push(n + "encosta no pilar ou o atravessa, o que o programa não calcula."); }
    }
    e
}

// ---------- cálculo ----------
#[derive(Debug, Clone, Serialize)]
pub struct AbRes { pub dist: f64, pub conta: bool, pub meio: f64, pub de: f64, pub ate: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Larg { pub x: f64, pub y: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Armadura {
    pub tipo: String, pub sr: f64, pub s0: f64, pub fywd: f64, pub ok: bool, pub AswNec: f64, pub AswEst: f64, pub AswMin: f64, pub contornos: usize, pub fim: f64, pub C2: Tensao, pub nGeo: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub phi: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub n: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Asw: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub st1: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub stf: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub tRd3: Option<f64>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Colapso { pub As: f64, pub faces: f64, pub n: f64, pub phi: f64, pub Asef: f64, pub lb: f64, pub alem: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Resultado {
    pub ok: bool, pub entrada: Value, pub dx: f64, pub dy: f64, pub d: f64, pub F: f64, pub M1: f64, pub M2: f64, pub Asx: f64, pub Asy: f64, pub res: Resist, pub larg: Larg,
    pub aberturas: Vec<AbRes>, pub amplia: bool, pub tRd2: f64, pub C: Tensao, pub C1: Tensao, pub precisa: bool, pub obrig: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub arm: Option<Armadura>,
    pub colapso: Colapso, pub verificacoes: Vec<Verificacao>, pub resumo: Value, pub avisos: Vec<String>, pub status: String, pub passos: Vec<String>,
}

pub fn dimensionar(v: &Value) -> Value {
    match calcular(v) { Ok(r) => serde_json::to_value(r).unwrap(), Err(e) => json!({ "ok": false, "erros": e }) }
}

fn calcular(ent: &Value) -> Result<Resultado, Vec<String>> {
    let i = &ler(ent);
    let e = validar(i);
    if !e.is_empty() { return Err(e); }
    let g = &geom(i);
    let pr = N::verificacao;
    let (mut v, mut avisos): (Vec<Verificacao>, Vec<String>) = (Vec::new(), Vec::new());
    let a1 = N::area_barra(i.phi);
    let dx = i.h - i.c - i.phi / 20.0;
    let dy = dx - i.phi / 10.0;
    let d = (dx + dy) / 2.0;
    let q = Acoes { d, gf: i.gf, p: i.pk, F: i.gf * i.Fk, M1: i.gf * i.M1k, M2: i.gf * i.M2k };
    let (Asx, Asy) = (100.0 * a1 / i.sx, 100.0 * a1 / i.sy);
    let res = resistencias(d, Asx / (100.0 * dx), Asy / (100.0 * dy), i.fck, i.gc);
    let larg = Larg { x: g.c2 + 3.0 * d * if g.pos == Pos::Canto { 1.0 } else { 2.0 }, y: g.c1 + 3.0 * d * if g.pos == Pos::Interno { 2.0 } else { 1.0 } };
    // aberturas a menos de 8d da face
    let mut setores: Vec<Setor> = Vec::new();
    let aberturas: Vec<AbRes> = i.aberturas.iter().map(|a| {
        let (dist, s) = (distancia(g, a), setor(a));
        let conta = dist < 8.0 * d;
        if conta { setores.push(s); }
        AbRes { dist, conta, meio: s.meio, de: s.de, ate: s.ate }
    }).collect();
    let amplia = g.pos == Pos::Interno && i.vaos && setores.is_empty();
    let tRd2 = res.tRd2 * if amplia { 1.2 } else { 1.0 };
    if !(q.F - i.gf * i.pk * area_dentro(g, 2.0 * d) / 1e4 > 0.0) { return Err(vec!["A carga da laje dentro do contorno passa da reação do pilar.".into()]); }
    let C = tensao(g, &q, 0.0, &setores);
    let C1 = tensao(g, &q, 2.0 * d, &setores);
    if !(C1.u > 0.1 * (C1.u + C1.cortado)) { return Err(vec!["As aberturas tiram quase todo o contorno crítico.".into()]); }
    v.push(pr("h", "Espessura mínima de laje lisa", Some(i.h), Some(16.0), ">=", "13.2.4.1", "cm"));
    v.push(pr("C", "Compressão diagonal, contorno C", Some(C.tau), Some(tRd2), "<=", "19.5.3.1", "MPa"));
    let precisa = C1.tau > res.tRd1 * (1.0 + 1e-9);
    let obrig = i.estab;
    let mut ult = 2.0 * d;
    let mut arm = None;
    if precisa || obrig {
        let a = armadura(i, g, &q, &C1, &res, obrig, &setores);
        v.push(pr("C1", "Punção com armadura, contorno C′", Some(C1.tau), a.tRd3, "<=", "19.5.3.3", "MPa"));
        v.push(pr("C2", "Punção além da armadura, contorno C″", Some(a.C2.tau), Some(res.tRd1), "<=", "19.5.3.4", "MPa"));
        if obrig { v.push(pr("estab", "Armadura para metade de FSd", a.Asw, Some(a.AswEst), ">=", "19.5.3.5", "cm²")); }
        if !a.ok {
            v[2].status = "Revisar";
            avisos.push(format!("Nenhuma bitola da armadura de punção resolve com pelo menos {ESP_TANG} cm entre barras no primeiro contorno: aumente h ou o pilar."));
        }
        ult = a.C2.D;
        arm = Some(a);
    } else { v.push(pr("C1", "Punção sem armadura, contorno C′", Some(C1.tau), Some(res.tRd1), "<=", "19.5.3.2", "MPa")); }
    let colapso = colapso(i, g, ult);
    if g.pos != Pos::Interno && !(i.M1k > 0.0) && !(g.pos == Pos::Canto && i.M2k > 0.0) { avisos.push("Pilar de borda ou de canto sem momento: confira se o modelo da estrutura não transfere momento da laje para o pilar.".into()); }
    let resumo = N::resumo_verificacoes(&v);
    let status = resumo["status"].as_str().unwrap_or("").to_string();
    let mut r = Resultado { ok: true, entrada: ent.clone(), dx, dy, d, F: q.F, M1: q.M1, M2: q.M2, Asx, Asy, res, larg, aberturas, amplia, tRd2, C, C1, precisa, obrig, arm, colapso, verificacoes: v, resumo, avisos, status, passos: Vec::new() };
    r.passos = passos(i, g, &r);
    Ok(r)
}

fn armadura(i: &Ent, g: &Geom, q: &Acoes, c1: &Tensao, res: &Resist, obrig: bool, setores: &[Setor]) -> Armadura {
    let d = q.d;
    let sr = if i.sr != 0.0 { i.sr } else { (1.5 * d).floor() / 2.0 };
    let s0 = if i.s0 != 0.0 { i.s0 } else { d.floor() / 2.0 };
    let fy = fywd(&i.tipoArm, i.h, i.fyk, i.gs);
    let fk = fy / 10.0;
    let AswNec = jmax(0.0, (c1.tau - res.tRc) / 10.0 * c1.u * sr / (1.5 * fk));
    let AswEst = if obrig { 0.5 * q.F * sr / (1.5 * d * fk) } else { 0.0 };
    let AswMin = jmax(AswNec, AswEst);
    let (mut nc, mut fim, mut c2);
    nc = 3;
    loop {
        fim = s0 + (nc as f64 - 1.0) * sr;
        c2 = tensao(g, q, fim + 2.0 * d, setores);
        if c2.tau <= res.tRd1 * (1.0 + 1e-9) || nc == MAX_LINHAS { break; }
        nc += 1;
    }
    // barras por contorno: a área necessária e no máximo 2d entre elas no último contorno (Figura 19.8); na borda livre, meio espaço
    let u1 = integrar(&trechos(g, s0, f64::INFINITY), &[]).u;
    let uf = integrar(&trechos(g, fim, f64::INFINITY), &[]).u;
    let mul = if g.pos == Pos::Interno { 4.0 } else { 1.0 };
    let nGeo = (uf / (2.0 * d) - 1e-9).ceil();
    let mut m: Option<(f64, f64, f64, f64)> = None;       // Ø, n, Asw, espaçamento no primeiro
    for &phi in bitolas(&i.tipoArm) {
        if i.phiw != 0.0 && phi != i.phiw { continue; }
        if i.tipoArm == "estribo" && phi > i.h / 2.0 + 1e-9 { continue; }      // Ø ≤ h/20 (20.4)
        let a = N::area_barra(phi);
        let n = (jmax(nGeo, (AswMin / a - 1e-9).ceil()) / mul).ceil() * mul;
        let st = u1 / n;
        if st < ESP_TANG - 1e-9 { continue; }
        if m.is_none_or(|m| n * a < m.2 - 1e-9) { m = Some((phi, n, n * a, st)); }
    }
    Armadura {
        tipo: i.tipoArm.clone(), sr, s0, fywd: fy, ok: m.is_some(), AswNec, AswEst, AswMin, contornos: nc, fim, C2: c2, nGeo,
        phi: m.map(|m| m.0), n: m.map(|m| m.1), Asw: m.map(|m| m.2), st1: m.map(|m| m.3), stf: m.map(|m| uf / m.1), total: m.map(|m| m.1 * nc as f64),
        tRd3: m.map(|m| res.tRc + 1.5 * m.2 * fk / (sr * c1.u) * 10.0),
    }
}

/// 19.5.4: barras de baixo que cruzam as faces do pilar, com FSd de γf = 1,2, ancoradas além do último contorno crítico.
fn colapso(i: &Ent, g: &Geom, ult: f64) -> Colapso {
    let faces = match g.pos { Pos::Interno => 4.0, Pos::Borda => 3.0, Pos::Canto => 2.0 };
    let a = N::area_barra(i.phiC);
    let As = 1.5 * 1.2 * i.Fk / (i.fyk / i.gs / 10.0);
    let n = jmax(2.0, (As / (faces * a) - 1e-9).ceil());
    let lb = N::ancoragem(i.phiC, i.fck, i.fyk, i.gc, i.gs, "boa", None, None).lb;
    Colapso { As, faces, n, phi: i.phiC, Asef: n * faces * a, lb, alem: (ult + lb).ceil() }
}

// ---------- desenho ----------
/// O que a planta precisa: contornos (com setores das aberturas) e posição das barras de punção.
pub struct Desenho { pub geom: Geom, pub d: f64, pub setores: Vec<Setor>, pub aberturas: Vec<Abertura> }
pub fn desenho(r: &Value) -> Desenho {
    let i = ler(&r["entrada"]);
    let g = geom(&i);
    let conta = |k: usize| r["aberturas"][k]["conta"] == true;
    Desenho { setores: i.aberturas.iter().enumerate().filter(|(k, _)| conta(*k)).map(|(_, a)| setor(a)).collect(), geom: g, d: num(r, "d"), aberturas: i.aberturas }
}
fn na_fracao(g: &Geom, D: f64, f: f64) -> (f64, f64) {
    let t = trechos(g, D, f64::INFINITY);
    let l: Vec<f64> = t.iter().map(Trecho::comprimento).collect();
    let (mut s, mut m) = (f * l.iter().fold(0.0, |a, b| a + b), 0);
    while m < t.len() - 1 && s > l[m] { s -= l[m]; m += 1; }
    t[m].ponto(if l[m] > 0.0 { jmin(1.0, s / l[m]) } else { 0.0 })
}
/// Posição de cada conector ou perna de estribo, em cm: linhas retas da face do pilar ao último contorno. Os que caem dentro de uma abertura ficam de fora.
pub fn barras(r: &Value) -> Vec<(f64, f64)> {
    let (q, a) = (desenho(r), &r["arm"]);
    if a["ok"] != true { return vec![]; }
    let (n, nc, s0, sr, fim) = (num(a, "n"), num(a, "contornos") as usize, num(a, "s0"), num(a, "sr"), num(a, "fim"));
    let mut l = Vec::new();
    for j in 0..n as usize {
        let f = (j as f64 + 0.5) / n;
        let (p, z) = (na_fracao(&q.geom, 0.0, f), na_fracao(&q.geom, fim, f));
        for k in 0..nc {
            let t = (s0 + k as f64 * sr) / fim;
            let (x, y) = (p.0 + (z.0 - p.0) * t, p.1 + (z.1 - p.1) * t);
            if !q.aberturas.iter().any(|o| if o.circular { (x - o.x).hypot(y - o.y) < o.ax / 2.0 } else { (x - o.x).abs() < o.ax / 2.0 && (y - o.y).abs() < o.ay / 2.0 }) { l.push((x, y)); }
        }
    }
    l
}

// ---------- memória ----------
fn passos(i: &Ent, g: &Geom, r: &Resultado) -> Vec<String> {
    let f = n1;
    let mut L: Vec<String> = Vec::new();
    let R = &r.res;
    let inter = g.pos == Pos::Interno;
    let u = if inter { "u" } else { "u*" };
    let bit = |p: f64| p.to_string().replace('.', ",");
    let se = |c: bool, t: String| if c { t } else { String::new() };
    L.push(format!("Pilar {}{}; laje com h = {} cm", match g.pos { Pos::Interno => "interno", Pos::Borda => "de borda", Pos::Canto => "de canto" },
        if g.circular { format!(", Ø {} cm", f(g.c1, 1)) } else { format!(", C1 × C2 = {} × {} cm", f(g.c1, 1), f(g.c2, 1)) }, f(i.h, 1)));
    L.push(format!("FSd = {} × {} kN = {} kN{}{}", f(i.gf, 2), f(i.Fk, 1), f(r.F, 1), se(r.M1 > 0.0, format!("; MSd1 = {} kN·m", f(r.M1, 2))), se(r.M2 > 0.0, format!("; MSd2 = {} kN·m", f(r.M2, 2)))));
    L.push(format!("d = (dx + dy)/2 = ({} + {})/2 = {} cm", f(r.dx, 2), f(r.dy, 2), f(r.d, 2)));
    L.push(format!("Barras de cima: Ø{} c/{} em x ({} cm²/m) e c/{} em y ({} cm²/m), na faixa do pilar mais 3d de cada lado", bit(i.phi), bit(i.sx), f(r.Asx, 2), bit(i.sy), f(r.Asy, 2)));
    L.push(format!("ρ = √(ρx·ρy) = {} % (até 2 %); ke = 1 + √(20/d) = {} (até 2)", f(R.rho * 100.0, 3), f(R.ke, 3)));
    for (k, a) in r.aberturas.iter().enumerate() {
        L.push(format!("Abertura {}: a {} cm da face, {} que 8d = {} cm{}", k + 1, f(a.dist, 1), if a.conta { "menos" } else { "mais" }, f(8.0 * r.d, 1),
            if a.conta { format!("; sai do contorno o setor de {}°", f((a.ate - a.de) * 180.0 / PI, 1)) } else { "; não interfere".into() }));
    }
    let bloco = |L: &mut Vec<String>, nome: String, t: &Tensao| {
        L.push(String::new()); L.push(nome);
        if i.pk > 0.0 { L.push(format!("  FSd menos a carga da laje dentro do contorno = {} kN", f(t.F, 1))); }
        L.push(format!("  {u} = {} cm{}{}; FSd/({u}·d) = {} MPa", f(t.u, 1), se(!inter, format!(" (inteiro: {} cm)", f(t.uCheio.unwrap_or(0.0), 1))), se(t.cortado > 0.0, format!(", sem {} cm atrás de aberturas", f(t.cortado, 1))), f(t.tF, 3)));
        if !inter && r.M1 > 0.0 { L.push(format!("  MSd1 = {} kN·m − {} kN × {}/100 = {} kN·m (não menor que zero)", f(r.M1, 2), f(t.F, 1), f(t.e1.unwrap_or(0.0), 2), f(t.M1, 2))); }
        if g.pos == Pos::Canto && r.M2 > 0.0 { L.push(format!("  MSd2 = {} kN·m − {} kN × {}/100 = {} kN·m (não menor que zero)", f(r.M2, 2), f(t.F, 1), f(t.e2.unwrap_or(0.0), 2), f(t.M2, 2))); }
        if t.t1 > 0.0 { L.push(format!("  K1 = {}; Wp1 = {} cm²; K1·MSd1/(Wp1·d) = {} MPa", f(t.K1, 3), f(t.W1, 0), f(t.t1, 3))); }
        if t.t2 > 0.0 { L.push(format!("  K2 = {}; Wp2 = {} cm²; K2·MSd2/(Wp2·d) = {} MPa", f(t.K2, 3), f(t.W2, 0), f(t.t2, 3))); }
        if g.pos == Pos::Canto && t.t1 > 0.0 && t.t2 > 0.0 { L.push("  Canto: vale a maior das duas verificações, uma para cada borda livre".into()); }
        L.push(format!("  τSd = {} MPa", f(t.tau, 3)));
    };
    bloco(&mut L, "Contorno C, na face do pilar".into(), &r.C);
    L.push(format!("  τRd2 = 0,27·αv·fcd{} = {} MPa (αv = {})", if r.amplia { " × 1,20" } else { "" }, f(r.tRd2, 3), f(R.av, 3)));
    bloco(&mut L, format!("Contorno C′, a 2d = {} cm da face", f(2.0 * r.d, 1)), &r.C1);
    L.push(format!("  τRd1 = 0,13·ke·(100·ρ·fck)^(1/3) = {} MPa: {}", f(R.tRd1, 3), if r.precisa { "precisa de armadura de punção" } else { "dispensa armadura de punção" }));
    if let Some(a) = &r.arm {
        L.push(String::new());
        L.push(format!("Armadura de punção ({}){}", if a.tipo == "stud" { "conectores" } else { "estribos" }, if r.precisa { "" } else { ", obrigatória porque a estabilidade global depende da laje" }));
        L.push(format!("  fywd = {} MPa; s0 = {} cm (até 0,5d = {}); sr = {} cm (até 0,75d = {})", f(a.fywd, 1), f(a.s0, 1), f(0.5 * r.d, 1), f(a.sr, 1), f(0.75 * r.d, 1)));
        L.push(format!("  Asw = (τSd − 0,10·ke·(100·ρ·fck)^(1/3))·{u}·sr/(1,5·fywd) = {} cm² por contorno", f(a.AswNec, 2)));
        if r.obrig { L.push(format!("  Mínimo para metade de FSd: 0,5·FSd·sr/(1,5·d·fywd) = {} cm² por contorno", f(a.AswEst, 2))); }
        if let (Some(n), Some(phi), Some(asw), Some(s1), Some(sf), Some(t3)) = (a.n, a.phi, a.Asw, a.st1, a.stf, a.tRd3) {
            L.push(format!("  {n} Ø{} por contorno = {} cm²; de {} cm no primeiro a {} cm no último (até 2d = {})", bit(phi), f(asw, 2), f(s1, 1), f(sf, 1), f(2.0 * r.d, 1)));
            L.push(format!("  τRd3 = {} MPa + 1,5·Asw·fywd/(sr·{u}) = {} MPa", f(R.tRc, 3), f(t3, 3)));
        }
        L.push(format!("  {} contornos, o último a {} cm da face", a.contornos, f(a.fim, 1)));
        bloco(&mut L, format!("Contorno C″, a {} cm da face", f(a.C2.D, 1)), &a.C2);
        L.push(format!("  τRd1 = {} MPa", f(R.tRd1, 3)));
    }
    let c = &r.colapso;
    L.push(String::new()); L.push("Colapso progressivo".into());
    L.push(format!("  As,ccp = 1,5 × 1,2 × {} kN / fyd = {} cm², somando as {} faces", f(i.Fk, 1), f(c.As, 2), c.faces));
    L.push(format!("  {} Ø{} de baixo cruzando cada face = {} cm², até {} cm além da face (contorno crítico mais lb = {} cm)", c.n, bit(c.phi), f(c.Asef, 2), c.alem, f(c.lb, 0)));
    L
}

// ---------- carga concentrada sobre a laje apoiada em vigas ----------
/// `bordas`: `[esq, dir, inf, sup]` em cm, da face da carga até a borda ou o eixo do apoio; aberturas em cm a partir do centro da carga.
pub struct CargaLaje { pub ax: f64, pub ay: f64, pub d: f64, pub rhox: f64, pub rhoy: f64, pub fck: f64, pub gc: f64, pub Fd: f64, pub bordas: [f64; 4], pub aberturas: Vec<Abertura> }
#[derive(Debug, Clone, Serialize)]
pub struct PunCarga {
    pub d: f64, pub u: f64, pub uFechado: f64, pub cortado: f64, pub aberto: bool, pub tC: f64, pub tRd2: f64, pub tC1: f64, pub tRd1: f64, pub rho: f64, pub ke: f64, pub naFace: bool,
}
/// O contorno C′ pode fechar em volta da carga ou abrir até uma ou duas bordas: vale o menor perímetro. Sem armadura de punção.
pub fn cargaNaLaje(o: &CargaLaje) -> PunCarga {
    let g = Geom { pos: Pos::Interno, circular: false, c1: o.ax, c2: o.ay };
    let d = o.d;
    let D = 2.0 * d;
    let q = PI * D / 2.0;
    let b = &o.bordas;
    let r = resistencias(d, o.rhox, o.rhoy, o.fck, o.gc);
    let set: Vec<Setor> = o.aberturas.iter().filter(|a| distancia(&g, a) < 8.0 * d).map(setor).collect();
    let fechado = integrar(&trechos(&g, D, f64::INFINITY), &set);
    let uf = 2.0 * (o.ax + o.ay) + 4.0 * q;
    let (x, y) = (jmin(b[0], b[1]), jmin(b[2], b[3]));
    let ux = o.ay + 2.0 * o.ax + 2.0 * q + 2.0 * x;
    let uy = o.ax + 2.0 * o.ay + 2.0 * q + 2.0 * y;
    let u = [ux, uy, o.ax + o.ay + q + x + y, 2.0 * (o.ax + b[0] + b[1]), 2.0 * (o.ay + b[2] + b[3])].iter().fold(uf, |a, v| jmin(a, *v));
    let liq = jmax(u - fechado.cortado, 0.1 * u);
    let (t0, t1) = (o.Fd / (2.0 * (o.ax + o.ay) * d) * 10.0, o.Fd / (liq * d) * 10.0);
    PunCarga { d, u: liq, uFechado: uf, cortado: fechado.cortado, aberto: u < uf - 1e-9, tC: t0, tRd2: r.tRd2, tC1: t1, tRd1: r.tRd1, rho: r.rho, ke: r.ke, naFace: t0 / r.tRd2 > t1 / r.tRd1 }
}
