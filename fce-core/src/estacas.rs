//! Capacidade de carga de estacas por SPT (Aoki-Velloso, Décourt-Quaresma e Teixeira) com a segurança da ABNT NBR 6122:2022
//! (6.2.1.2 e 8.2.1.2) e o índice N da NBR 6484:2020; verificação estrutural simples da seção (Tabela 4 da NBR 6122:2022).
//!
//! Unidades: profundidades em m; seção em cm; capacidades em kN; tensões em MPa. A sondagem é dada metro a metro:
//! a linha de profundidade z representa a camada (z−1, z] e o N medido a z m.
//! - Aoki-Velloso: rl = α·K·N/F2 (atrito por camada) e rp = K·N/F1 (N da linha da ponta).
//! - Décourt-Quaresma: rl = β·10·(N/3 + 1); rp = α·K·Np, com Np a média do N da ponta, do de cima e do de baixo.
//! - "Desprezar os primeiros metros": a estaca começa nessa cota; o atrito e o peso próprio só contam abaixo dela.
//! - Padm = Ql/FSl + Qp/FSp; o peso próprio (25 kN/m³) é descontado para a carga líquida.

use crate::js::{de_num, de_texto, de_valor, jmax, jmin, jround, n1, nan, number, truthy};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const GAMA_CONC: f64 = 25.0; // kN/m³

// ---------- solos ----------
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Solo { pub cod: u32, pub nome: &'static str, pub K: f64, pub a: f64, pub cls: &'static str, pub Kdq: f64 }

pub static SOLOS: [Solo; 15] = [
    Solo { cod: 1, nome: "Areia", K: 1000.0, a: 1.4, cls: "areia", Kdq: 400.0 },
    Solo { cod: 2, nome: "Areia siltosa", K: 800.0, a: 2.0, cls: "areia", Kdq: 400.0 },
    Solo { cod: 3, nome: "Areia silto-argilosa", K: 700.0, a: 2.4, cls: "areia", Kdq: 400.0 },
    Solo { cod: 4, nome: "Areia argilosa", K: 600.0, a: 3.0, cls: "areia", Kdq: 400.0 },
    Solo { cod: 5, nome: "Areia argilo-siltosa", K: 500.0, a: 2.8, cls: "areia", Kdq: 400.0 },
    Solo { cod: 6, nome: "Silte", K: 400.0, a: 3.0, cls: "inter", Kdq: 200.0 },
    Solo { cod: 7, nome: "Silte arenoso", K: 550.0, a: 2.2, cls: "inter", Kdq: 250.0 },
    Solo { cod: 8, nome: "Silte areno-argiloso", K: 450.0, a: 2.8, cls: "inter", Kdq: 250.0 },
    Solo { cod: 9, nome: "Silte argiloso", K: 230.0, a: 3.4, cls: "inter", Kdq: 200.0 },
    Solo { cod: 10, nome: "Silte argilo-arenoso", K: 250.0, a: 3.0, cls: "inter", Kdq: 200.0 },
    Solo { cod: 11, nome: "Argila", K: 200.0, a: 6.0, cls: "argila", Kdq: 120.0 },
    Solo { cod: 12, nome: "Argila arenosa", K: 350.0, a: 2.4, cls: "argila", Kdq: 120.0 },
    Solo { cod: 13, nome: "Argila areno-siltosa", K: 300.0, a: 2.8, cls: "argila", Kdq: 120.0 },
    Solo { cod: 14, nome: "Argila siltosa", K: 220.0, a: 4.0, cls: "argila", Kdq: 120.0 },
    Solo { cod: 15, nome: "Argila silto-arenosa", K: 330.0, a: 3.0, cls: "argila", Kdq: 120.0 },
];

/// K (kN/m²) e α (%) de Aoki-Velloso segundo Monteiro (1997), na ordem dos códigos 1 a 15.
pub static SOLOS_MONTEIRO: [(f64, f64); 15] = [(730.0, 2.1), (680.0, 2.3), (630.0, 2.4), (540.0, 2.8), (570.0, 2.9), (480.0, 3.2), (500.0, 3.0), (450.0, 3.2),
    (320.0, 3.6), (400.0, 3.3), (250.0, 5.5), (440.0, 3.2), (300.0, 3.8), (260.0, 4.5), (330.0, 4.1)];
/// F1 e F2 de Monteiro por tipo de estaca (códigos 1 a 8).
pub static F1F2_MONTEIRO: [(Option<f64>, Option<f64>); 8] = [(Some(3.5), Some(7.0)), (Some(3.0), Some(6.0)), (Some(3.0), Some(3.8)), (Some(2.5), Some(3.5)),
    (Some(4.2), Some(3.9)), (Some(3.5), Some(4.5)), (Some(2.2), Some(2.4)), (None, None)];

// ---------- tipos de estaca ----------
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Tipo { pub cod: u32, pub nome: &'static str, pub f1: Option<f64>, pub f2: Option<f64>, pub cat: &'static str, pub rpRl: bool, pub estr: Option<&'static str> }

pub static TIPOS: [Tipo; 8] = [
    Tipo { cod: 1, nome: "Escavada, diâmetro ≥ 70 cm", f1: Some(3.5), f2: Some(7.0), cat: "escavada", rpRl: false, estr: Some("escavada_sem_fluido") },
    Tipo { cod: 2, nome: "Escavada (trado), diâmetro < 70 cm", f1: Some(3.0), f2: Some(6.0), cat: "escavada", rpRl: false, estr: Some("escavada_sem_fluido") },
    Tipo { cod: 3, nome: "Hélice contínua", f1: Some(3.0), f2: Some(3.8), cat: "helice", rpRl: true, estr: Some("helice") },
    Tipo { cod: 4, nome: "Pré-moldada cravada", f1: Some(2.5), f2: Some(3.5), cat: "cravada", rpRl: false, estr: None },
    Tipo { cod: 5, nome: "Strauss", f1: Some(4.2), f2: Some(3.9), cat: "escavada", rpRl: false, estr: Some("strauss") },
    Tipo { cod: 6, nome: "Escavada com lama bentonítica", f1: Some(3.5), f2: Some(4.5), cat: "bentonita", rpRl: true, estr: Some("escavada_com_fluido") },
    Tipo { cod: 7, nome: "Raiz", f1: Some(2.2), f2: Some(2.4), cat: "raiz", rpRl: false, estr: Some("raiz") },
    Tipo { cod: 8, nome: "Injetada (alta pressão)", f1: None, f2: None, cat: "injetada", rpRl: false, estr: None },
];

/// α (ponta) de Décourt (1996) por categoria de estaca e classe de solo.
fn dq_alfa(cat: &str, cls: &str) -> f64 {
    let i = match cls { "argila" => 0, "inter" => 1, _ => 2 };
    let t: [f64; 3] = match cat {
        "cravada" | "injetada" => [1.0, 1.0, 1.0],
        "escavada" | "bentonita" | "raiz" => [0.85, 0.6, 0.5],
        "helice" => [0.3, 0.3, 0.3],
        _ => return f64::NAN,
    };
    t[i]
}
/// β (atrito) de Décourt (1996).
fn dq_beta(cat: &str, cls: &str) -> f64 {
    let i = match cls { "argila" => 0, "inter" => 1, _ => 2 };
    let t: [f64; 3] = match cat {
        "cravada" | "helice" => [1.0, 1.0, 1.0],
        "escavada" => [0.8, 0.65, 0.5],
        "bentonita" => [0.9, 0.75, 0.6],
        "raiz" => [1.5, 1.5, 1.5],
        "injetada" => [3.0, 3.0, 3.0],
        _ => return f64::NAN,
    };
    t[i]
}

/// Teixeira (1996): α (kPa, ponta) por solo (1 a 15) e categoria (cravada, escavada, raiz).
static TX_ALFA: [[f64; 3]; 15] = [[400.0, 270.0, 260.0], [360.0, 240.0, 220.0], [330.0, 220.0, 205.0], [300.0, 200.0, 190.0], [330.0, 220.0, 205.0], [160.0, 110.0, 110.0],
    [260.0, 160.0, 160.0], [210.0, 135.0, 135.0], [160.0, 110.0, 110.0], [210.0, 135.0, 135.0], [110.0, 100.0, 100.0], [210.0, 130.0, 140.0], [160.0, 115.0, 120.0],
    [110.0, 100.0, 100.0], [160.0, 115.0, 120.0]];
fn tx_beta(cat: &str) -> f64 { match cat { "raiz" | "injetada" => 6.0, _ => 4.0 } }
fn tx_cat_alfa(cat: &str) -> usize { match cat { "cravada" => 0, "raiz" | "injetada" => 2, _ => 1 } }

// ---------- NBR 6122:2022, Tabela 2: ξ1 e ξ2 ----------
#[derive(Debug, Clone, Serialize)]
pub struct Xi { pub xi1: f64, pub xi2: f64, pub n: f64, pub extrapolado: bool }

/// De 7 a 9 perfis a tabela não tem coluna: vale a de n = 6, sem interpolar.
pub fn xi(n: f64, compl: bool) -> Option<Xi> {
    if !(n >= 1.0) || n != n.floor() { return None; }
    let k = if n >= 10.0 { 10 } else { n.min(6.0) as i64 };
    let v: [f64; 2] = match k { 2 => [1.35, 1.27], 3 => [1.33, 1.23], 4 => [1.31, 1.20], 5 => [1.29, 1.15], 6 => [1.27, 1.13], 10 => [1.27, 1.11], _ => [1.42, 1.42] };
    let f = if compl { 0.9 } else { 1.0 };
    Some(Xi { xi1: v[0] * f, xi2: v[1] * f, n, extrapolado: n >= 7.0 && n <= 9.0 })
}

// ---------- texto: solo, SPT (NBR 6484:2020) ----------
fn sem_acento(c: char) -> Option<char> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a', 'ç' => 'c', 'è' | 'é' | 'ê' | 'ë' => 'e', 'ì' | 'í' | 'î' | 'ï' => 'i', 'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', 'ý' | 'ÿ' => 'y',
        '\u{300}'..='\u{36f}' => return None, // marcas de combinação (o que sobra da decomposição NFD)
        _ => c,
    })
}

/// Minúsculas, sem acentos, espaços e sublinhados reduzidos a um espaço e sem espaços ao redor do hífen.
pub fn norm(s: &str) -> String {
    let mut a = String::new();
    for c in s.to_lowercase().chars() { if let Some(x) = sem_acento(c) { a.push(x); } }
    let mut b = String::new(); // [\s_]+ -> ' '
    let mut em_espaco = false;
    for c in a.chars() {
        if c.is_whitespace() || c == '_' { if !em_espaco { b.push(' '); } em_espaco = true; } else { b.push(c); em_espaco = false; }
    }
    let mut d = String::new(); // \s*-\s* -> '-'
    let cs: Vec<char> = b.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '-' {
            while d.ends_with(char::is_whitespace) { d.pop(); }
            d.push('-');
            i += 1;
            while i < cs.len() && cs[i].is_whitespace() { i += 1; }
        } else { d.push(cs[i]); i += 1; }
    }
    d.trim().to_string()
}

/// Código do solo (1 a 15) a partir de um número ou do nome (com ou sem acento); `None` se não reconhecido.
pub fn parseSolo(v: &Value) -> Option<u32> {
    if let Value::Number(n) = v {
        let x = n.as_f64()?;
        return if x >= 1.0 && x <= 15.0 && x == x.floor() { Some(x as u32) } else { None };
    }
    let s = match v { Value::String(s) => s.clone(), Value::Null => "null".into(), Value::Bool(b) => b.to_string(), o => o.to_string() };
    let t = norm(&s);
    if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) {
        let c: f64 = t.parse().unwrap_or(f64::NAN);
        return if c >= 1.0 && c <= 15.0 { Some(c as u32) } else { None };
    }
    let t = if let Some(r) = t.strip_prefix("area ") { format!("areia {r}") } else { t }; // a planilha PROF grafa "Area argilo-siltosa"
    SOLOS.iter().find(|so| norm(so.nome) == t).map(|so| so.cod)
}

#[derive(Debug, Clone, Serialize)]
pub struct SPT {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub N: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub nota: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub erro: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub sug: Option<Option<f64>>,
}

fn spt_erro(m: String) -> SPT { SPT { ok: false, N: None, nota: None, erro: Some(m), sug: None } }

/// Trechos `golpes/cm` (regex `(\d+)\s*\/\s*(\d+)` repetida): (início, fim, golpes, cm), em índices de caractere.
fn trechos(t: &[char]) -> Vec<(usize, usize, f64, f64)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        let mut j = i;
        while j < t.len() && t[j].is_ascii_digit() { j += 1; }
        if j > i {
            let g: String = t[i..j].iter().collect();
            let mut k = j;
            while k < t.len() && t[k].is_whitespace() { k += 1; }
            if k < t.len() && t[k] == '/' {
                k += 1;
                while k < t.len() && t[k].is_whitespace() { k += 1; }
                let mut m = k;
                while m < t.len() && t[m].is_ascii_digit() { m += 1; }
                if m > k {
                    let c: String = t[k..m].iter().collect();
                    out.push((i, m, g.parse().unwrap_or(f64::NAN), c.parse().unwrap_or(f64::NAN)));
                    i = m;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// Índice N a partir do texto da sondagem: número, PH/PM ou golpes/cm (NBR 6484:2020, 5.2.3).
pub fn parseSPT(s: &str) -> SPT {
    let t = s.trim();
    if t.is_empty() { return spt_erro("vazio".into()); }
    let cs: Vec<char> = t.chars().collect();
    // ^\d+([.,]\d+)?$
    {
        let mut i = 0;
        while i < cs.len() && cs[i].is_ascii_digit() { i += 1; }
        let mut ok = i > 0;
        if ok && i < cs.len() {
            if cs[i] == '.' || cs[i] == ',' {
                let mut j = i + 1;
                while j < cs.len() && cs[j].is_ascii_digit() { j += 1; }
                ok = j > i + 1 && j == cs.len();
            } else { ok = false; }
        }
        if ok { return SPT { ok: true, N: Some(t.replace(',', ".").parse().unwrap_or(f64::NAN)), nota: Some(None), erro: None, sug: None }; }
    }
    // ^(PH|PM)(\s*\/\s*\d+)?$
    if cs.len() >= 2 {
        let p: String = cs[..2].iter().collect::<String>().to_uppercase();
        if p == "PH" || p == "PM" {
            let resto = &cs[2..];
            let mut ok = resto.is_empty();
            if !ok {
                let mut k = 0;
                while k < resto.len() && resto[k].is_whitespace() { k += 1; }
                if k < resto.len() && resto[k] == '/' {
                    k += 1;
                    while k < resto.len() && resto[k].is_whitespace() { k += 1; }
                    let d0 = k;
                    while k < resto.len() && resto[k].is_ascii_digit() { k += 1; }
                    ok = k > d0 && k == resto.len();
                }
            }
            if ok { return SPT { ok: true, N: Some(0.0), nota: Some(Some(format!("{}: penetração sem golpes (peso das hastes ou do martelo); adotado N = 0", p))), erro: None, sug: None }; }
        }
    }
    let segs = trechos(&cs);
    // o que sobra depois de retirar os trechos e os separadores
    let mut resto = String::new();
    let mut pos = 0;
    for &(a, b, _, _) in &segs { for &c in &cs[pos..a] { resto.push(c); } pos = b; }
    for &c in &cs[pos..] { resto.push(c); }
    let resto: String = resto.chars().filter(|c| !(c.is_whitespace() || matches!(c, '-' | '–' | '‒' | '—' | ',' | ';'))).collect();
    if segs.is_empty() || !resto.is_empty() {
        return spt_erro("notação não reconhecida (use N, PH, PM ou golpes/cm, como 3/15 – 3/15 – 4/15)".into());
    }
    let cm: f64 = segs.iter().map(|x| x.3).sum();
    if segs.len() >= 3 && cm >= 45.0 {
        return SPT { ok: true, N: Some(segs[1].2 + segs[2].2), nota: Some(Some("N = golpes da 2ª + 3ª etapa de 15 cm (NBR 6484, 5.2.3.9)".into())), erro: None, sug: None };
    }
    let ini = if segs.len() >= 2 { 1 } else { 0 };
    let (mut g, mut c) = (0.0, 0.0);
    for x in &segs[ini..] { g += x.2; c += x.3; }
    let sug = if c > 0.0 { Some(jround(g * 30.0 / c)) } else { None };
    let mut msg = "ensaio interrompido ou penetração diferente de 45 cm: a NBR 6484 não define N".to_string();
    if let Some(v) = sug { msg.push_str(&format!("; por proporção, N ≈ {} (confirme)", v)); }
    SPT { ok: false, N: None, nota: None, erro: Some(msg), sug: Some(sug) }
}

// ---------- seção ----------
#[derive(Debug, Clone, Serialize)]
pub struct Secao { pub U: f64, pub Ap: f64, pub Deq: f64, pub desc: String }

fn secao(p: &Entrada) -> Result<Secao, String> {
    let f = p.forma.as_deref().filter(|s| !s.is_empty()).unwrap_or("circ");
    let pi = std::f64::consts::PI;
    let maior = match f { "circ" => p.d, "quad" => p.lado, _ => jmax(p.b, p.h) };
    if maior > 1000.0 { return Err("A seção da estaca passa de 10 m: confira a medida, em cm".into()); }
    match f {
        "circ" => { if !(p.d > 0.0) { return Err("Informe o diâmetro".into()); } Ok(Secao { U: pi * p.d / 100.0, Ap: pi * p.d * p.d / 4.0 / 1e4, Deq: p.d / 100.0, desc: format!("diâmetro {} cm", p.d) }) }
        "quad" => { if !(p.lado > 0.0) { return Err("Informe o lado".into()); } Ok(Secao { U: 4.0 * p.lado / 100.0, Ap: p.lado * p.lado / 1e4, Deq: p.lado / 100.0, desc: format!("lado {} cm", p.lado) }) }
        "ret" => { if !(p.b > 0.0) || !(p.h > 0.0) { return Err("Informe os lados do barrete".into()); } Ok(Secao { U: 2.0 * (p.b + p.h) / 100.0, Ap: p.b * p.h / 1e4, Deq: (p.b * p.h).sqrt() / 100.0, desc: format!("{} × {} cm", p.b, p.h) }) }
        _ => Err("Forma de seção desconhecida".into()),
    }
}

pub fn tipoPorCod(c: f64) -> Option<&'static Tipo> { TIPOS.iter().find(|t| t.cod as f64 == c) }
pub fn soloPorCod(c: u32) -> &'static Solo { &SOLOS[(c - 1) as usize] }
fn clamp(x: f64, a: f64, b: f64) -> f64 { if x < a { a } else if x > b { b } else { x } }

// ---------- entrada ----------
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Camada {
    #[serde(deserialize_with = "de_num")] pub z: f64,
    #[serde(deserialize_with = "de_num")] pub N: f64,
    #[serde(deserialize_with = "de_num")] pub solo: f64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Furo {
    #[serde(deserialize_with = "de_texto")] pub nome: Option<String>,
    pub camadas: Option<Vec<Camada>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Entrada {
    #[serde(deserialize_with = "de_texto")] pub forma: Option<String>,
    #[serde(deserialize_with = "de_num")] pub d: f64,
    #[serde(deserialize_with = "de_num")] pub lado: f64,
    #[serde(deserialize_with = "de_num")] pub b: f64,
    #[serde(deserialize_with = "de_num")] pub h: f64,
    #[serde(deserialize_with = "de_num")] pub tipo: f64,
    pub furos: Option<Vec<Furo>>,
    #[serde(deserialize_with = "de_valor")] pub desp: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub pct: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub fsL: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub fsP: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub criterio: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub metodo: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub tabAV: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub f1: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub f2: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub rpRl: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub limTX: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub limN: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub limNAV: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub pp: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub compl: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub Pa: Option<Value>,
}

impl Default for Entrada {
    fn default() -> Self {
        Entrada { forma: None, d: nan(), lado: nan(), b: nan(), h: nan(), tipo: nan(), furos: None, desp: None, pct: None, fsL: None, fsP: None, criterio: None, metodo: None, tabAV: None,
                  f1: None, f2: None, rpRl: None, limTX: None, limN: None, limNAV: None, pp: None, compl: None, Pa: None }
    }
}

/// Recusa da estaca: `{ erro }`.
#[derive(Debug, Clone, Serialize)]
pub struct Erro { pub erro: String }
fn erro(m: impl Into<String>) -> Erro { Erro { erro: m.into() } }

fn validarFuro(f: &Furo, idx: usize) -> Result<String, String> {
    let nome = match &f.nome { Some(n) if !n.is_empty() => n.clone(), _ => format!("Furo {}", idx + 1) };
    let cam: &[Camada] = f.camadas.as_deref().unwrap_or(&[]);
    if cam.is_empty() { return Err(format!("{}: sem dados de SPT", nome)); }
    let mut zant = 0.0;
    for (i, c) in cam.iter().enumerate() {
        if !(c.z > zant) { return Err(format!("{}: as profundidades devem crescer (linha {})", nome, i + 1)); }
        if !(c.N >= 0.0) || !c.N.is_finite() { return Err(format!("{}: N inválido na linha {}", nome, i + 1)); }
        if !(c.solo >= 1.0 && c.solo <= 15.0 && c.solo == c.solo.floor()) { return Err(format!("{}: solo inválido na linha {}", nome, i + 1)); }
        zant = c.z;
    }
    Ok(nome)
}

// ---------- por furo ----------
#[derive(Debug, Clone, Serialize)]
pub struct CamadaCalc {
    pub z: f64, pub t: f64, pub len: f64, pub N: f64, pub Nc: f64, pub Nav: f64, pub solo: f64, pub nomeSolo: &'static str, pub K: f64, pub aAV: f64, pub Kdq: f64, pub cls: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")] pub rlAV: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub dQlAV: Option<f64>,
    pub beta: f64, pub alfa: f64, pub rlDQ: f64, pub dQlDQ: f64, pub Ntx: f64, pub alfaTX: f64, pub betaTX: f64, pub rlTX: f64, pub dQlTX: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct PontaAV { pub Ql: f64, pub rp: f64, pub QpCalc: f64, pub Qp: f64, pub Qu: f64, pub QpLimitado: bool }
#[derive(Debug, Clone, Serialize)]
pub struct PontaDQ { pub Ql: f64, pub Np: f64, pub Kdq: f64, pub alfa: f64, pub QpCalc: f64, pub Qp: f64, pub Qu: f64, pub semAbaixo: bool, pub QpLimitado: bool }
#[derive(Debug, Clone, Serialize)]
pub struct PontaTX { pub Ql: f64, pub Np: f64, pub alfa: f64, pub beta: f64, pub QpCalc: f64, pub Qp: f64, pub Qu: f64, pub semAbaixo: bool, pub QpLimitado: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Ponta {
    pub z: f64, pub L: f64, pub PP: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub av: Option<PontaAV>,
    pub dq: PontaDQ, pub tx: PontaTX,
}
#[derive(Debug, Clone, Serialize)]
pub struct Perfil { pub camadas: Vec<CamadaCalc>, pub pontas: Vec<Option<Ponta>> }

pub struct Ctx { pub U: f64, pub Ap: f64, pub Deq: f64, pub tipo: &'static Tipo, pub f1: Option<f64>, pub f2: Option<f64>, pub desp: f64, pub pct: f64, pub limN: bool, pub limNAV: bool, pub limTX: bool,
                 pub rpRl: bool, pub pp: bool, pub temAV: bool, pub monteiro: bool, pub fsL: f64, pub fsP: f64, pub xi: bool, pub compl: bool }

fn perfilFuro(cam: &[Camada], ctx: &Ctx) -> Perfil {
    let n = cam.len();
    let mut C: Vec<CamadaCalc> = Vec::new();
    let mut zant = 0.0;
    for c in cam {
        let s = soloPorCod(c.solo as u32);
        let t = c.z - zant;
        let len = jmax(0.0, c.z - jmax(zant, ctx.desp));
        let Nc = if ctx.limN { clamp(c.N, 3.0, 50.0) } else { c.N };
        let Nav = if ctx.limNAV { jmin(c.N, 50.0) } else { c.N };
        let (avK, avA) = if ctx.monteiro { SOLOS_MONTEIRO[(c.solo as usize) - 1] } else { (s.K, s.a) };
        let (mut rlAV, mut dQlAV) = (None, None);
        if ctx.temAV {
            let r = (avA / 100.0) * avK * Nav / ctx.f2.unwrap_or(f64::NAN);
            rlAV = Some(r); dQlAV = Some(r * ctx.U * len);
        }
        let beta = dq_beta(ctx.tipo.cat, s.cls);
        let alfa = dq_alfa(ctx.tipo.cat, s.cls);
        let rlDQ = beta * 10.0 * (Nc / 3.0 + 1.0);
        let dQlDQ = rlDQ * ctx.U * len;
        let Ntx = if ctx.limTX { clamp(c.N, 4.0, 40.0) } else { c.N };
        let alfaTX = TX_ALFA[(c.solo as usize) - 1][tx_cat_alfa(ctx.tipo.cat)];
        let betaTX = tx_beta(ctx.tipo.cat);
        let rlTX = betaTX * Ntx;
        let dQlTX = rlTX * ctx.U * len;
        C.push(CamadaCalc { z: c.z, t, len, N: c.N, Nc, Nav, solo: c.solo, nomeSolo: s.nome, K: avK, aAV: avA, Kdq: s.Kdq, cls: s.cls, rlAV, dQlAV, beta, alfa, rlDQ, dQlDQ, Ntx, alfaTX, betaTX, rlTX, dQlTX });
        zant = c.z;
    }
    let mut pontas: Vec<Option<Ponta>> = Vec::new();
    let (mut aAV, mut aDQ, mut aTX) = (0.0, 0.0, 0.0);
    for k in 0..n {
        aAV += C[k].dQlAV.unwrap_or(0.0); aDQ += C[k].dQlDQ; aTX += C[k].dQlTX;
        let L = C[k].z - ctx.desp;
        if !(L > 0.0) { pontas.push(None); continue; }
        let pp = if ctx.pp { ctx.Ap * GAMA_CONC * L } else { 0.0 };
        let fr = ctx.pct / 100.0;
        let mut av = None;
        if ctx.temAV {
            let rpAV = C[k].K * C[k].Nav / ctx.f1.unwrap_or(f64::NAN);
            let QpC = rpAV * ctx.Ap;
            let mut Qp = QpC * fr;
            if ctx.rpRl && Qp > aAV { Qp = aAV; }
            av = Some(PontaAV { Ql: aAV, rp: rpAV, QpCalc: QpC, Qp, Qu: aAV + Qp, QpLimitado: ctx.rpRl && QpC * fr > aAV + 1e-9 });
        }
        let mut viz = vec![C[k].Nc];
        if k > 0 { viz.push(C[k - 1].Nc); }
        if k < n - 1 { viz.push(C[k + 1].Nc); }
        let mut Np = 0.0; for v in &viz { Np += v; } Np /= viz.len() as f64;
        let QpCd = C[k].alfa * C[k].Kdq * Np * ctx.Ap;
        let mut Qpd = QpCd * fr;
        if ctx.rpRl && Qpd > aDQ { Qpd = aDQ; }
        let dq = PontaDQ { Ql: aDQ, Np, Kdq: C[k].Kdq, alfa: C[k].alfa, QpCalc: QpCd, Qp: Qpd, Qu: aDQ + Qpd, semAbaixo: k == n - 1, QpLimitado: ctx.rpRl && QpCd * fr > aDQ + 1e-9 };
        // Teixeira (1996): Np é a média ponderada por comprimento, de 4 diâmetros acima a 1 abaixo da ponta
        let (janIni, janFim) = (C[k].z - 4.0 * ctx.Deq, C[k].z + ctx.Deq);
        let (mut soma, mut comp, mut za) = (0.0, 0.0, 0.0);
        for c in &C {
            let ov = jmin(c.z, janFim) - jmax(za, janIni);
            if ov > 0.0 { soma += c.Ntx * ov; comp += ov; }
            za = c.z;
        }
        let NpTx = if comp > 0.0 { soma / comp } else { C[k].Ntx };
        let QpCt = C[k].alfaTX * NpTx * ctx.Ap;
        let mut Qpt = QpCt * fr;
        if ctx.rpRl && Qpt > aTX { Qpt = aTX; }
        let tx = PontaTX { Ql: aTX, Np: NpTx, alfa: C[k].alfaTX, beta: C[k].betaTX, QpCalc: QpCt, Qp: Qpt, Qu: aTX + Qpt, semAbaixo: janFim > C[n - 1].z + 1e-9, QpLimitado: ctx.rpRl && QpCt * fr > aTX + 1e-9 };
        pontas.push(Some(Ponta { z: C[k].z, L, PP: pp, av, dq, tx }));
    }
    Perfil { camadas: C, pontas }
}

// ---------- agregação por profundidade da ponta ----------
#[derive(Debug, Clone, Serialize)]
pub struct Agg {
    pub Ru: Vec<f64>, pub nomes: Vec<String>, pub Rmed: f64, pub Rmin: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub xi1: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub xi2: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub xiExtrap: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub Rk: Option<f64>,
    pub Ql: f64, pub Qp: f64, pub Qu: f64, pub Padm: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub Np: Option<f64>,
    pub fsEf: f64, pub gov: String, pub QpCalc: f64, pub QpLimitado: bool, pub semAbaixo: bool, pub PadmLiq: f64,
}

/// Valores de uma ponta que a agregação usa: (Ql, Qp, Qu, Np, QpCalc, ponta limitada, falta sondagem abaixo).
type Q = (f64, f64, f64, Option<f64>, f64, bool, bool);

fn agregar(per: &[(String, Q)], ctx: &Ctx) -> Agg {
    let mut Ru = Vec::new();
    let mut Pa = Vec::new();
    for (_, q) in per { Ru.push(q.2); Pa.push(q.0 / ctx.fsL + q.1 / ctx.fsP); }
    let (mut med, mut mn) = (0.0, f64::INFINITY);
    for &r in &Ru { med += r; if r < mn { mn = r; } }
    med /= Ru.len() as f64;
    let nomes: Vec<String> = per.iter().map(|p| p.0.clone()).collect();
    let mut o = Agg { Ru: Ru.clone(), nomes: nomes.clone(), Rmed: med, Rmin: mn, xi1: None, xi2: None, xiExtrap: None, Rk: None, Ql: 0.0, Qp: 0.0, Qu: 0.0, Padm: 0.0, Np: None,
                      fsEf: 0.0, gov: String::new(), QpCalc: 0.0, QpLimitado: per.iter().any(|p| p.1 .5), semAbaixo: per.iter().any(|p| p.1 .6), PadmLiq: 0.0 };
    if ctx.xi {
        let x = xi(per.len() as f64, ctx.compl).expect("há ao menos um perfil");
        o.xi1 = Some(x.xi1); o.xi2 = Some(x.xi2); o.xiExtrap = Some(x.extrapolado);
        let rk = jmin(med / x.xi1, mn / x.xi2);
        o.Rk = Some(rk);
        o.Padm = rk / 1.4;
        let (mut Ql, mut Qp) = (0.0, 0.0);
        for (_, q) in per { Ql += q.0; Qp += q.1; }
        o.Ql = Ql / per.len() as f64; o.Qp = Qp / per.len() as f64; o.Qu = med;
        if per[0].1 .3.is_some() { let mut sn = 0.0; for (_, q) in per { sn += q.3.unwrap_or(f64::NAN); } o.Np = Some(sn / per.len() as f64); }
        o.fsEf = if o.Padm > 0.0 { med / o.Padm } else { f64::INFINITY };
        o.gov = "média e mínimo".into();
        o.QpCalc = per.iter().fold(0.0, |s, p| s + p.1 .4) / per.len() as f64;
    } else {
        let mut j = 0;
        for i in 1..Pa.len() { if Pa[i] < Pa[j] { j = i; } }
        let g = &per[j].1;
        o.Ql = g.0; o.Qp = g.1; o.Qu = g.2; o.Padm = Pa[j];
        if g.3.is_some() { o.Np = g.3; }
        o.fsEf = if o.Padm > 0.0 { g.2 / o.Padm } else { f64::INFINITY };
        o.gov = nomes[j].clone();
        o.QpCalc = g.4;
    }
    o
}

// ---------- dimensionamento ----------
#[derive(Debug, Clone, Serialize)]
pub struct Linha {
    pub z: f64, pub L: f64, pub n: usize, pub PP: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub av: Option<Agg>,
    #[serde(skip_serializing_if = "Option::is_none")] pub dq: Option<Agg>,
    #[serde(skip_serializing_if = "Option::is_none")] pub tx: Option<Agg>,
    pub adot: f64, pub adotMetodo: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Lmin { pub av: Option<f64>, pub dq: Option<f64>, pub tx: Option<f64>, pub adot: Option<f64> }

#[derive(Debug, Clone, Serialize)]
pub struct Dimensionamento {
    pub geo: Secao, pub tipo: Tipo, pub f1: Option<f64>, pub f2: Option<f64>, pub temAV: bool, pub usaDQ: bool, pub usaTX: bool, pub metodo: String, pub tabAV: String,
    pub desp: f64, pub pct: f64, pub fsL: f64, pub fsP: f64, pub criterio: String, pub rpRl: bool, pub limN: bool, pub limNAV: bool, pub limTX: bool, pub pp: bool, pub compl: bool,
    pub n: usize, pub linhas: Vec<Linha>, pub perfis: Vec<Perfil>, pub furos: Vec<Furo>, pub Pa: Option<f64>, pub Lmin: Option<Lmin>, pub avisos: Vec<String>, pub pendencias: Vec<String>,
}

pub fn dimensionar(inp: &Entrada) -> Result<Dimensionamento, Erro> {
    let (mut avisos, mut pendencias): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let geo = secao(inp).map_err(erro)?;
    let tipo = tipoPorCod(inp.tipo).ok_or_else(|| erro("Escolha o tipo de estaca"))?;
    let mut furos: Vec<Furo> = inp.furos.clone().unwrap_or_default();
    if furos.is_empty() { return Err(erro("Informe ao menos uma sondagem")); }
    for i in 0..furos.len() {
        let nome = validarFuro(&furos[i], i).map_err(erro)?;
        furos[i].nome = Some(nome);
    }
    let desp = match &inp.desp { None => 0.0, Some(Value::String(s)) if s.is_empty() => 0.0, Some(v) => number(v) };
    if !(desp >= 0.0) || !desp.is_finite() { return Err(erro("A profundidade desprezada deve ser ≥ 0")); }
    let pct = match &inp.pct { None => 100.0, Some(Value::String(s)) if s.is_empty() => 100.0, Some(v) => number(v) };
    if !(pct >= 0.0 && pct <= 100.0) { return Err(erro("A fração da ponta deve estar entre 0 e 100 %")); }
    let fsL = match &inp.fsL { None => 2.0, Some(v) => number(v) };
    let fsP = match &inp.fsP { None => 2.0, Some(v) => number(v) };
    if !(fsL > 0.0) || !(fsP > 0.0) { return Err(erro("Os fatores de segurança devem ser positivos")); }
    let opcao = |v: &Option<Value>, op: &[&'static str], padrao: &'static str, m: &str| -> Result<&'static str, Erro> {
        match v { None => Ok(padrao), Some(x) => op.iter().find(|o| x.as_str() == Some(**o)).copied().ok_or_else(|| erro(m)) }
    };
    let criterio = opcao(&inp.criterio, &["fs", "xi"], "fs", "Critério desconhecido: use fator de segurança ou fatores ξ (NBR 6122:2022)")?;
    let metodo = opcao(&inp.metodo, &["av", "dq", "tx", "todos", "ambos"], "ambos", "Método desconhecido: use Aoki-Velloso, Décourt-Quaresma, Teixeira ou todos")?;
    let tabAV = opcao(&inp.tabAV, &["padrao", "monteiro"], "padrao", "Tabela de Aoki-Velloso desconhecida: use a clássica ou Monteiro (1997)")?;
    if inp.forma.as_deref().filter(|s| !s.is_empty()).unwrap_or("circ") == "circ" {
        if tipo.cod == 1 && !(inp.d >= 70.0) { return Err(erro(format!("Tipo \"Escavada, diâmetro ≥ 70 cm\" exige diâmetro de pelo menos 70 cm (informado: {} cm). Troque o tipo ou o diâmetro.", inp.d))); }
        if tipo.cod == 2 && !(inp.d < 70.0) { return Err(erro(format!("Tipo \"Escavada (trado), diâmetro < 70 cm\" exige diâmetro menor que 70 cm (informado: {} cm). Troque o tipo ou o diâmetro.", inp.d))); }
    }
    let camadas = |f: &Furo| f.camadas.clone().unwrap_or_default();
    if tabAV == "monteiro" && matches!(metodo, "av" | "ambos" | "todos") { pendencias.push("Tabela Monteiro (1997) de K e α de Aoki-Velloso sem fonte pública localizada para conferir (veio da planilha de origem): resultado em triagem, status máximo Pendente.".into()); }
    if matches!(metodo, "tx" | "todos") {
        if furos.iter().any(|f| camadas(f).iter().any(|c| [2.0, 3.0, 5.0, 6.0, 8.0, 10.0, 13.0, 15.0].contains(&c.solo))) { pendencias.push("Teixeira (1996): classes mistas de solo do perfil usam α interpolado pelo programa (o método traz oito classes): triagem declarada, status máximo Pendente.".into()); }
        if matches!(tipo.cat, "helice" | "bentonita" | "injetada") || tipo.cod == 5 { pendencias.push("Teixeira (1996) não traz coluna para este tipo de estaca: usada a coluna de escavada a céu aberto por analogia (raiz para injetada): triagem declarada, status máximo Pendente.".into()); }
    }
    if matches!(metodo, "dq" | "ambos" | "todos") && tipo.cat == "bentonita" { pendencias.push("Décourt-Quaresma em escavada com lama: usado o K da estaca cravada com α e β de 1996, convenção a confirmar: triagem declarada, status máximo Pendente.".into()); }
    let irregular = furos.iter().any(|f| { let mut za = 0.0; camadas(f).iter().any(|c| { let r = (c.z - za - 1.0).abs() > 0.01; za = c.z; r }) });
    if irregular { pendencias.push("Perfil com camada de espessura diferente de 1 m: os métodos e a média da ponta supõem SPT metro a metro (NBR 6484). Confira se faltam metros no perfil: status máximo Pendente.".into()); }
    let (f1Tab, f2Tab) = if tabAV == "monteiro" { F1F2_MONTEIRO[(tipo.cod - 1) as usize] } else { (tipo.f1, tipo.f2) };
    let dado = |v: &Option<Value>| -> bool { !matches!(v, None | Some(Value::Null)) && !matches!(v, Some(Value::String(s)) if s.is_empty()) };
    let f1: Option<f64> = if dado(&inp.f1) { Some(number(inp.f1.as_ref().unwrap())) } else { f1Tab };
    let f2: Option<f64> = if dado(&inp.f2) { Some(number(inp.f2.as_ref().unwrap())) } else { f2Tab };
    let temAV = f1.is_some_and(|x| x > 0.0) && f2.is_some_and(|x| x > 0.0);
    let usaAV = (metodo == "ambos" || metodo == "todos" || metodo == "av") && temAV;
    let usaDQ = metodo == "ambos" || metodo == "todos" || metodo == "dq";
    let usaTX = metodo == "todos" || metodo == "tx";
    if metodo == "av" && !temAV { return Err(erro(format!("Aoki-Velloso: o tipo \"{}\" não tem F1 e F2 nesta tabela. Informe F1 e F2 manualmente, troque para Monteiro (1997) ou escolha outro método.", tipo.nome))); }
    if (metodo == "ambos" || metodo == "todos") && !temAV { avisos.push(format!("Aoki-Velloso: o tipo \"{}\" não tem F1 e F2 na tabela padrão; informe F1 e F2 ou selecione Monteiro (1997).", tipo.nome)); }
    let rpRl = match &inp.rpRl { None => tipo.rpRl, v => truthy(v) };
    let limTX = match &inp.limTX { None => true, v => truthy(v) };
    let limN = match &inp.limN { None => true, v => truthy(v) };
    let limNAV = match &inp.limNAV { None => true, v => truthy(v) };
    let ctx = Ctx { U: geo.U, Ap: geo.Ap, Deq: geo.Deq, tipo, f1, f2, desp, pct, limN, limNAV, limTX, rpRl, pp: truthy(&inp.pp), temAV: usaAV, monteiro: tabAV == "monteiro", fsL, fsP, xi: criterio == "xi", compl: truthy(&inp.compl) };
    let perf: Vec<Perfil> = furos.iter().map(|f| perfilFuro(f.camadas.as_deref().unwrap_or(&[]), &ctx)).collect();
    // profundidades candidatas: as que existem em algum furo (sem repetir, a 6 casas)
    let mut zs: Vec<String> = Vec::new();
    let mut zlist: Vec<f64> = Vec::new();
    for f in &furos { for c in f.camadas.as_deref().unwrap_or(&[]) { let key = crate::js::to_fixed(c.z, 6); if !zs.contains(&key) { zs.push(key); zlist.push(c.z); } } }
    zlist.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut linhas: Vec<Linha> = Vec::new();
    for &z in &zlist {
        let (mut per, mut perDQ, mut perTX): (Vec<(String, Q)>, Vec<(String, Q)>, Vec<(String, Q)>) = (vec![], vec![], vec![]);
        let mut primeira: Option<(f64, f64)> = None; // (L, PP) da primeira ponta
        for i in 0..furos.len() {
            let cam = furos[i].camadas.as_deref().unwrap_or(&[]);
            let k = match cam.iter().position(|c| (c.z - z).abs() < 1e-9) { Some(k) => k, None => continue };
            let pt = match &perf[i].pontas[k] { Some(p) => p, None => continue };
            let nome = furos[i].nome.clone().unwrap_or_default();
            if let Some(a) = &pt.av { per.push((nome.clone(), (a.Ql, a.Qp, a.Qu, None, a.QpCalc, a.QpLimitado, false))); }
            perDQ.push((nome.clone(), (pt.dq.Ql, pt.dq.Qp, pt.dq.Qu, Some(pt.dq.Np), pt.dq.QpCalc, pt.dq.QpLimitado, pt.dq.semAbaixo)));
            perTX.push((nome, (pt.tx.Ql, pt.tx.Qp, pt.tx.Qu, Some(pt.tx.Np), pt.tx.QpCalc, pt.tx.QpLimitado, pt.tx.semAbaixo)));
            if primeira.is_none() { primeira = Some((pt.L, pt.PP)); }
        }
        if perDQ.is_empty() { continue; }
        let (L, PP) = primeira.unwrap();
        let mut lin = Linha { z, L, n: perDQ.len(), PP, av: None, dq: None, tx: None, adot: 0.0, adotMetodo: String::new() };
        if usaAV { lin.av = Some(agregar(&per, &ctx)); }
        if usaDQ { lin.dq = Some(agregar(&perDQ, &ctx)); }
        if usaTX { lin.tx = Some(agregar(&perTX, &ctx)); }
        for m in [lin.av.as_mut(), lin.dq.as_mut(), lin.tx.as_mut()].into_iter().flatten() { m.PadmLiq = m.Padm - PP; }
        let mut cand: Vec<(&str, f64)> = Vec::new();
        if let Some(m) = &lin.av { cand.push(("Aoki-Velloso", m.PadmLiq)); }
        if let Some(m) = &lin.dq { cand.push(("Décourt-Quaresma", m.PadmLiq)); }
        if let Some(m) = &lin.tx { cand.push(("Teixeira", m.PadmLiq)); }
        cand.sort_by(|a, b| (a.1 - b.1).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        lin.adot = cand[0].1; lin.adotMetodo = cand[0].0.to_string();
        linhas.push(lin);
    }
    if linhas.is_empty() { return Err(erro(format!("Nenhuma profundidade de ponta abaixo da cota desprezada ({} m)", desp))); }

    // comprimento mínimo para a carga pedida
    let Pa: Option<f64> = match &inp.Pa { None | Some(Value::Null) => None, Some(Value::String(s)) if s.is_empty() => None, Some(v) => Some(number(v)) };
    let mut Lm: Option<Lmin> = None;
    if let Some(pa) = Pa {
        if !(pa > 0.0) { return Err(erro("A carga por estaca deve ser positiva")); }
        let mut l = Lmin { av: None, dq: None, tx: None, adot: None };
        for ln in &linhas {
            if l.av.is_none() && ln.av.as_ref().is_some_and(|m| m.PadmLiq >= pa) { l.av = Some(ln.z); }
            if l.dq.is_none() && ln.dq.as_ref().is_some_and(|m| m.PadmLiq >= pa) { l.dq = Some(ln.z); }
            if l.tx.is_none() && ln.tx.as_ref().is_some_and(|m| m.PadmLiq >= pa) { l.tx = Some(ln.z); }
            if l.adot.is_none() && ln.adot >= pa { l.adot = Some(ln.z); }
        }
        if l.adot.is_none() { avisos.push(format!("Nenhuma profundidade da sondagem atinge {} kN por estaca (carga líquida do peso próprio, pelo menor dos métodos).", pa)); }
        Lm = Some(l);
    }

    // avisos gerais
    if criterio == "fs" {
        let mut piorFS = f64::INFINITY;
        for l in &linhas { for m in [&l.av, &l.dq, &l.tx].into_iter().flatten() { if m.Qu > 0.0 && m.fsEf < piorFS { piorFS = m.fsEf; } } }
        if piorFS < 2.0 - 1e-9 { avisos.push(format!("Fator de segurança global efetivo mínimo = {} < 2,0: a NBR 6122:2022 (6.2.1.2.1) pede FS global 2,0 em método semiempírico. Com FS separados (ex.: 1,3 e 4,0 de Décourt-Quaresma) a carga pode exceder o limite da norma.", n1(piorFS, 2))); }
    } else {
        let x = xi(furos.len() as f64, ctx.compl).expect("há ao menos um perfil");
        if furos.len() == 1 { avisos.push("Com um só perfil (n = 1), ξ1 = ξ2 = 1,42: a norma o permite, mas o critério estatístico só rende com vários furos na mesma região representativa.".into()); }
        if x.extrapolado { avisos.push(format!("n = {} perfis: a Tabela 2 da NBR 6122:2022 não tem essa coluna; valem os ξ de n = 6.", furos.len())); }
        let zr: Vec<f64> = furos.iter().map(|f| f.camadas.as_deref().unwrap_or(&[]).last().map_or(f64::NAN, |c| c.z)).collect();
        let (zmin, zmax) = (zr.iter().fold(f64::INFINITY, |a, &b| jmin(a, b)), zr.iter().fold(f64::NEG_INFINITY, |a, &b| jmax(a, b)));
        if zmin != zmax { avisos.push("As sondagens têm profundidades diferentes: abaixo do fim do furo mais raso, o critério estatístico usa só os furos que alcançam a ponta (n menor).".into()); }
    }
    if rpRl && pct > 0.0 { avisos.push("Estaca com fluido ou hélice contínua: a ponta foi limitada a Rp ≤ Rl (NBR 6122:2022, 8.2.1.2). O projeto deve mencionar explicitamente que conta com a ponta e exigir os procedimentos dos Anexos J e N; se o contato da ponta não puder ser assegurado, use fração de ponta 0 % (Padm = Rl/2).".into()); }
    if !rpRl && pct > 0.0 && tipo.cat == "escavada" { avisos.push("Estaca escavada: a ponta de escavadas sofre a limpeza do fundo; verifique se o executor garante o contato efetivo antes de contar com ela.".into()); }
    if tipo.cod == 5 || tipo.cod == 7 { avisos.push(format!("Estaca {}: pela Tabela 4 (nota b / Tabela K.1) da NBR 6122:2022, o diâmetro de cálculo estrutural do fuste é o diâmetro externo do revestimento (ex.: raiz nominal de 400 mm usa 355 mm).", tipo.nome)); }
    for par in linhas.windows(2) {
        let (a, b) = (&par[0], &par[1]);
        if b.adot < a.adot - 1e-9 { avisos.push(format!("A capacidade admissível adotada cai de {} kN na cota {} m para {} kN na cota {} m: camada mais fraca em profundidade. Ponta apoiada acima dela exige garantir que a execução não passe da cota de projeto.", n1(a.adot, 1), n1(a.z, 1), n1(b.adot, 1), n1(b.z, 1))); }
    }
    let menor = furos.iter().fold(f64::INFINITY, |m, f| jmin(m, camadas(f).last().map_or(f64::NAN, |c| c.z)));
    if Lm.as_ref().and_then(|l| l.adot).is_some_and(|z| z >= menor - 1e-9) && (usaDQ || usaTX) { pendencias.push("A cota adotada é a última cota investigada: Décourt-Quaresma e Teixeira usam o N abaixo da ponta, que não foi sondado. A média usou só os metros disponíveis: status máximo Pendente até aprofundar a sondagem.".into()); }
    let tem = |f: &dyn Fn(f64) -> bool| furos.iter().any(|x| camadas(x).iter().any(|c| f(c.N)));
    if tem(&|n| n == 0.0) { avisos.push("Há camada com N = 0 (PH/PM ou solo muito mole): Aoki-Velloso dá atrito zero nela, Décourt-Quaresma e Teixeira aplicam o piso de N dos métodos (3 e 4). Verifique atrito negativo e recalque, não calculados aqui.".into()); }
    if tem(&|n| n > 50.0) { avisos.push("Há N acima de 50: os métodos limitam o N usado (Aoki-Velloso e Décourt-Quaresma a 50, Teixeira a 40) quando os limites estão ligados. Material impenetrável ao amostrador pede critério próprio.".into()); }
    avisos.push("O efeito de grupo (NBR 6122:2022, 8.3: sapata fictícia a 1/3 do embutimento), o atrito negativo, o recalque, a tração e os esforços horizontais não são calculados aqui.".into());
    if tipo.cat == "cravada" { avisos.push("Estaca cravada: nega e repique da cravação e fórmulas dinâmicas de controle não são calculados aqui; o controle executivo segue a NBR 6122:2022 e o projeto.".into()); }

    Ok(Dimensionamento { geo, tipo: *tipo, f1, f2, temAV: usaAV, usaDQ, usaTX, metodo: metodo.into(), tabAV: tabAV.into(), desp, pct, fsL, fsP, criterio: criterio.into(), rpRl,
                         limN, limNAV, limTX, pp: ctx.pp, compl: ctx.compl, n: furos.len(), linhas, perfis: perf, furos, Pa, Lmin: Lm, avisos, pendencias })
}

// ---------- verificação estrutural da seção (NBR 6122:2022, Tabela 4 e 8.6.3) ----------
struct Estrut { nome: &'static str, c12: Option<(f64, f64)>, c34: Option<(f64, f64)>, arm: f64, comp: &'static str, sigSem: Option<f64> }

fn estrut(chave: &str) -> Option<Estrut> {
    Some(match chave {
        "helice" => Estrut { nome: "Hélice / hélice de deslocamento / trado segmentado", c12: Some((30.0, 2.7)), c34: Some((40.0, 3.6)), arm: 0.4, comp: "4,0 m", sigSem: Some(6.0) },
        "escavada_sem_fluido" => Estrut { nome: "Escavada sem fluido", c12: Some((25.0, 3.1)), c34: Some((40.0, 5.0)), arm: 0.4, comp: "2,0 m", sigSem: Some(5.0) },
        "escavada_com_fluido" => Estrut { nome: "Escavada com fluido", c12: Some((30.0, 2.7)), c34: Some((40.0, 3.6)), arm: 0.4, comp: "4,0 m", sigSem: Some(6.0) },
        "strauss" => Estrut { nome: "Strauss", c12: Some((20.0, 2.5)), c34: None, arm: 0.4, comp: "2,0 m", sigSem: Some(5.0) },
        "raiz" => Estrut { nome: "Raiz", c12: Some((20.0, 1.6)), c34: Some((20.0, 1.6)), arm: 0.4, comp: "integral", sigSem: None },
        _ => return None,
    })
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct EntradaEstrutura {
    #[serde(deserialize_with = "de_texto")] pub chave: Option<String>,
    #[serde(deserialize_with = "de_valor")] pub caa: Option<Value>,
    #[serde(deserialize_with = "de_num")] pub Ac: f64,
    #[serde(deserialize_with = "de_num")] pub Nk: f64,
    pub gf: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Estrutural {
    pub nome: &'static str, pub fck: f64, pub gc: f64, pub fcd: f64, pub gf: f64, pub sigD: f64, pub sigK: f64, pub NkMax: f64, pub ok: bool,
    pub sigSem: Option<f64>, pub semArmadura: bool, pub arm: f64, pub comp: &'static str, pub As: f64,
}

pub fn verificarEstrutura(p: &EntradaEstrutura) -> Result<Estrutural, Erro> {
    let t = estrut(p.chave.as_deref().unwrap_or("")).ok_or_else(|| erro("Sem linha da Tabela 4 para este tipo de estaca (pré-moldada: NBR 16258; injetada: projeto específico)"))?;
    let caa = p.caa.as_ref().map(|v| v.as_str().unwrap_or(""));
    if !matches!(caa, None | Some("12") | Some("34")) { return Err(erro("Classe de agressividade desconhecida: use I/II ou III/IV (NBR 6118:2026)")); }
    let c = if caa == Some("34") { t.c34 } else { t.c12 };
    let (fck, gc) = c.ok_or_else(|| erro(format!("A Tabela 4 não traz {} para a classe de agressividade III ou IV", t.nome)))?;
    if !(p.Ac > 0.0) || !(p.Nk >= 0.0) { return Err(erro("Informe a área da seção e a carga")); }
    let gf = p.gf.unwrap_or(1.4);
    if !(gf > 0.0) || !gf.is_finite() { return Err(erro("O coeficiente γf deve ser positivo (NBR 6122:2022, 8.6.3: γf = 1,4)")); }
    let fcd = fck / gc;
    let sigD = gf * p.Nk / (p.Ac * 1000.0);
    let sigK = p.Nk / (p.Ac * 1000.0);
    Ok(Estrutural { nome: t.nome, fck, gc, fcd, gf, sigD, sigK, NkMax: p.Ac * 1000.0 * fcd / gf, ok: sigD <= fcd + 1e-12, sigSem: t.sigSem,
                    semArmadura: t.sigSem.is_some_and(|s| sigK <= s + 1e-12), arm: t.arm, comp: t.comp, As: t.arm / 100.0 * p.Ac * 1e4 })
}
