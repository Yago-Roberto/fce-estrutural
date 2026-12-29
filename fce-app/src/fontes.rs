//! Fontes do sistema (carregadas uma vez, quando o primeiro texto precisa) e medida de largura de texto, para
//! quebrar linhas do relatório com a mesma fonte que o desenho usa.
use fontdb::{Database, Family, Query, ID};
use std::sync::{Arc, OnceLock};

const PREF_UI: &[&str] = &["Segoe UI", "Inter", "Helvetica Neue", "Arial", "Liberation Sans", "DejaVu Sans", "Noto Sans", "Open Sans"];
const PREF_MONO: &[&str] = &["Consolas", "IBM Plex Mono", "DejaVu Sans Mono", "Liberation Mono", "Courier New", "Noto Sans Mono"];

pub struct Fonte {
    pub familia: String,
    /// Avanços (em em) dos caracteres de U+0000 a U+024F; o resto usa `media`.
    avancos: Vec<f32>,
    media: f32,
}

pub struct Fontes {
    pub db: Arc<Database>,
    pub ui: Fonte,
    pub ui_negrito: Fonte,
    pub mono: Fonte,
}

fn escolher(db: &Database, pref: &[&str], peso: fontdb::Weight, generica: Family, media: f32) -> Fonte {
    let mut achada: Option<(ID, String)> = None;
    for nome in pref {
        let q = Query { families: &[Family::Name(nome)], weight: peso, ..Default::default() };
        if let Some(id) = db.query(&q) {
            let fam = db.face(id).and_then(|f| f.families.first().map(|x| x.0.clone())).unwrap_or_else(|| nome.to_string());
            achada = Some((id, fam));
            break;
        }
    }
    if achada.is_none() {
        let q = Query { families: &[generica], weight: peso, ..Default::default() };
        if let Some(id) = db.query(&q) { achada = db.face(id).map(|f| (id, f.families.first().map(|x| x.0.clone()).unwrap_or_default())); }
    }
    let Some((id, familia)) = achada else { return Fonte { familia: "sans-serif".into(), avancos: Vec::new(), media } };
    let mut avancos = vec![media; 0x250];
    let mut m = media;
    db.with_face_data(id, |dados, idx| {
        if let Ok(face) = ttf_parser::Face::parse(dados, idx) {
            let upem = face.units_per_em() as f32;
            let mut soma = 0.0;
            let mut n = 0.0;
            for (c, slot) in avancos.iter_mut().enumerate() {
                if let Some(ch) = char::from_u32(c as u32) {
                    if let Some(g) = face.glyph_index(ch) {
                        if let Some(a) = face.glyph_hor_advance(g) { *slot = a as f32 / upem; if (0x20..0x7f).contains(&c) { soma += *slot; n += 1.0; } }
                    }
                }
            }
            if n > 0.0 { m = soma / n; }
        }
    });
    Fonte { familia, avancos, media: m }
}

impl Fonte {
    /// Largura de `texto` em pixels no tamanho `tam`.
    pub fn largura(&self, texto: &str, tam: f64) -> f64 {
        let mut w = 0.0f64;
        for c in texto.chars() {
            let a = self.avancos.get(c as usize).copied().unwrap_or(self.media);
            w += a as f64;
        }
        w * tam
    }
}

struct Risco { c: tiny_skia::PathBuilder, x: f32, y: f32, k: f32 }
impl ttf_parser::OutlineBuilder for Risco {
    fn move_to(&mut self, x: f32, y: f32) { self.c.move_to(self.x + x * self.k, self.y - y * self.k); }
    fn line_to(&mut self, x: f32, y: f32) { self.c.line_to(self.x + x * self.k, self.y - y * self.k); }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { self.c.quad_to(self.x + a * self.k, self.y - b * self.k, self.x + x * self.k, self.y - y * self.k); }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.c.cubic_to(self.x + a * self.k, self.y - b * self.k, self.x + c * self.k, self.y - d * self.k, self.x + x * self.k, self.y - y * self.k); }
    fn close(&mut self) { self.c.close(); }
}
/// Contorno do texto em negrito com a base em (x, y). Passar pelo SVG a cada quadro da vista 3D seria lento.
pub fn contorno(texto: &str, tam: f32, x: f32, y: f32) -> Option<tiny_skia::Path> {
    let f = fontes();
    let q = Query { families: &[Family::Name(&f.ui_negrito.familia), Family::SansSerif], weight: fontdb::Weight::BOLD, ..Default::default() };
    let id = f.db.query(&q)?;
    f.db.with_face_data(id, |d, i| {
        let face = ttf_parser::Face::parse(d, i).ok()?;
        let mut r = Risco { c: tiny_skia::PathBuilder::new(), x, y, k: tam / face.units_per_em() as f32 };
        for c in texto.chars() {
            if let Some(g) = face.glyph_index(c) { face.outline_glyph(g, &mut r); }
            r.x += f.ui_negrito.largura(c.encode_utf8(&mut [0; 4]), tam as f64) as f32;
        }
        r.c.finish()
    })?
}

/// No Windows, abre só os arquivos que o relatório usa: ler todas as fontes instaladas leva mais de 1 s na primeira vez.
/// Segoe UI Symbol, Cambria Math e Arial cobrem os sinais que faltam nas principais. Devolve falso se faltar uma principal.
#[cfg(windows)]
fn carregar_so_as_usadas(db: &mut Database) -> bool {
    let pasta = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    let principais = ["segoeui.ttf", "segoeuib.ttf", "consola.ttf"].iter().all(|a| db.load_font_file(pasta.join(a)).is_ok());
    if !principais { *db = Database::new(); return false; }
    for a in ["seguisb.ttf", "segoeuii.ttf", "consolab.ttf", "seguisym.ttf", "cambria.ttc", "arial.ttf"] { let _ = db.load_font_file(pasta.join(a)); }
    true
}
#[cfg(not(windows))]
fn carregar_so_as_usadas(_: &mut Database) -> bool { false }

/// Caracteres de `texto` que nenhuma fonte carregada desenha (sairiam como quadrado ou em branco).
pub fn sem_desenho(texto: &str) -> Vec<char> {
    let mut falta: Vec<char> = texto.chars().filter(|c| !c.is_ascii() && !c.is_whitespace()).collect();
    falta.sort_unstable(); falta.dedup();
    let db = &fontes().db;
    for f in db.faces() {
        if falta.is_empty() { break; }
        db.with_face_data(f.id, |d, i| if let Ok(face) = ttf_parser::Face::parse(d, i) { falta.retain(|c| face.glyph_index(*c).is_none()); });
    }
    falta
}

static FONTES: OnceLock<Fontes> = OnceLock::new();

pub fn fontes() -> &'static Fontes {
    FONTES.get_or_init(|| {
        let mut db = Database::new();
        if !carregar_so_as_usadas(&mut db) { db.load_system_fonts(); }
        let ui = escolher(&db, PREF_UI, fontdb::Weight::NORMAL, Family::SansSerif, 0.55);
        let ui_negrito = escolher(&db, PREF_UI, fontdb::Weight::BOLD, Family::SansSerif, 0.58);
        let mono = escolher(&db, PREF_MONO, fontdb::Weight::NORMAL, Family::Monospace, 0.6);
        Fontes { db: Arc::new(db), ui, ui_negrito, mono }
    })
}

/// Escapa texto para dentro de um elemento SVG ou de um atributo entre aspas.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Quebra `texto` em linhas de no máximo `larg` pixels (palavras inteiras; palavra maior que a linha fica sozinha).
pub fn quebrar(f: &Fonte, texto: &str, tam: f64, larg: f64) -> Vec<String> {
    let mut linhas = Vec::new();
    for par in texto.split('\n') {
        let mut atual = String::new();
        for palavra in par.split_whitespace() {
            let tent = if atual.is_empty() { palavra.to_string() } else { format!("{atual} {palavra}") };
            if atual.is_empty() || f.largura(&tent, tam) <= larg { atual = tent; } else { linhas.push(std::mem::take(&mut atual)); atual = palavra.to_string(); }
        }
        linhas.push(atual);
    }
    linhas
}
