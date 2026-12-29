//! SVG para PDF, em vetor. As letras viram fontes Type 3 com só os caracteres usados, então o texto pode ser buscado e copiado, e o arquivo
//! não leva a fonte do sistema. Cobre o que os relatórios desenham: linhas, preenchimentos, transparência, recorte, hachura e texto.
use crate::fontes::fontes;
use std::collections::HashMap;
use std::fmt::Write;
use usvg::{tiny_skia_path::{Path, PathSegment}, Group, LineCap, LineJoin, Node, Paint, PaintOrder, Transform};

/// Folha A4 em pontos.
const A4: [f64; 2] = [595.28, 841.89];

#[derive(Default)]
struct Glifo { desenho: String, avanco: f32, texto: String }
struct Fonte { em: f32, glifos: Vec<Glifo> }
/// Tamanho do arquivo da fonte, índice da face e começo do arquivo (tem as somas das tabelas): a chave do usvg só vale dentro de um SVG, e a mesma fonte aparece em todas as páginas.
type Face = (usize, u32, Vec<u8>);
#[derive(Default)]
struct Pdf { fontes: Vec<Fonte>, de: HashMap<(Face, u16), (usize, u8)>, aberta: HashMap<Face, usize>, alfas: Vec<u32> }

fn n(v: f32) -> String {
    let t = format!("{v:.4}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-0" { "0".into() } else { t.into() }
}
fn matriz(t: Transform) -> String { [t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(n).join(" ") }
fn caminho(o: &mut String, p: &Path) {
    let mut u = (0.0, 0.0);
    for s in p.segments() {
        match s {
            PathSegment::MoveTo(a) => { let _ = write!(o, "{} {} m ", n(a.x), n(a.y)); u = (a.x, a.y); }
            PathSegment::LineTo(a) => { let _ = write!(o, "{} {} l ", n(a.x), n(a.y)); u = (a.x, a.y); }
            PathSegment::QuadTo(q, a) => {
                let c = |p: f32, q: f32| n(p + 2.0 / 3.0 * (q - p));
                let _ = write!(o, "{} {} {} {} {} {} c ", c(u.0, q.x), c(u.1, q.y), c(a.x, q.x), c(a.y, q.y), n(a.x), n(a.y)); u = (a.x, a.y);
            }
            PathSegment::CubicTo(b, c, a) => { let _ = write!(o, "{} {} {} {} {} {} c ", n(b.x), n(b.y), n(c.x), n(c.y), n(a.x), n(a.y)); u = (a.x, a.y); }
            PathSegment::Close => o.push_str("h "),
        }
    }
}

struct Contorno(String, (f32, f32));
impl ttf_parser::OutlineBuilder for Contorno {
    fn move_to(&mut self, x: f32, y: f32) { let _ = write!(self.0, "{} {} m ", n(x), n(y)); self.1 = (x, y); }
    fn line_to(&mut self, x: f32, y: f32) { let _ = write!(self.0, "{} {} l ", n(x), n(y)); self.1 = (x, y); }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let (u, c) = (self.1, |p: f32, q: f32| p + 2.0 / 3.0 * (q - p));
        self.curve_to(c(u.0, a), c(u.1, b), c(x, a), c(y, b), x, y);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { let _ = write!(self.0, "{} {} {} {} {} {} c ", n(a.round()), n(b.round()), n(c.round()), n(d.round()), n(x), n(y)); self.1 = (x, y); }
    fn close(&mut self) { self.0.push_str("h "); }
}

impl Pdf {
    fn alfa(&mut self, o: &mut String, a: f32) {
        let k = (a.clamp(0.0, 1.0) * 100.0).round() as u32;
        if k == 100 { return; }
        if !self.alfas.contains(&k) { self.alfas.push(k); }
        let _ = write!(o, "/A{k} gs ");
    }

    /// Fonte e código do glifo no PDF; cada fonte Type 3 leva até 255.
    fn glifo(&mut self, arv: &usvg::Tree, g: &usvg::layout::PositionedGlyph) -> Option<(usize, u8)> {
        let d = arv.font(g.font)?;
        let qual: Face = (d.as_bytes().len(), d.index, d.as_bytes()[..d.as_bytes().len().min(64)].to_vec());
        let id = u16::try_from(g.id.0).ok()?;
        let ch = (qual.clone(), id);
        if let Some(x) = self.de.get(&ch) { return Some(*x); }
        let face = ttf_parser::Face::parse(d.as_bytes(), d.index).ok()?;
        let id = ttf_parser::GlyphId(id);
        let mut c = Contorno(String::new(), (0.0, 0.0));
        face.outline_glyph(id, &mut c);
        let f = match self.aberta.get(&qual) {
            Some(f) if self.fontes[*f].glifos.len() < 255 => *f,
            _ => { self.fontes.push(Fonte { em: face.units_per_em() as f32, glifos: vec![] }); self.aberta.insert(qual, self.fontes.len() - 1); self.fontes.len() - 1 }
        };
        self.fontes[f].glifos.push(Glifo { desenho: c.0, avanco: face.glyph_hor_advance(id).unwrap_or(0) as f32, texto: g.text.replace('\u{a0}', " ") });
        let x = (f, self.fontes[f].glifos.len() as u8);
        self.de.insert(ch, x);
        Some(x)
    }

    fn grupo(&mut self, o: &mut String, arv: &usvg::Tree, g: &Group, ts: Transform, alfa: f32) {
        for no in g.children() {
            match no {
                Node::Group(g) => {
                    let (t, a) = (ts.pre_concat(g.transform()), alfa * g.opacity().get());
                    let corta = g.clip_path().is_some();
                    if let Some(c) = g.clip_path() {
                        o.push_str("q ");
                        fn juntar(o: &mut String, g: &Group, ts: Transform) { for no in g.children() { match no { Node::Group(g) => juntar(o, g, ts.pre_concat(g.transform())), Node::Path(p) => if let Some(p) = p.data().clone().transform(ts) { caminho(o, &p) }, _ => {} } } }
                        juntar(o, c.root(), t.pre_concat(c.transform()));
                        o.push_str("W n\n");
                    }
                    self.grupo(o, arv, g, t, a);
                    if corta { o.push_str("Q\n"); }
                }
                Node::Path(p) if p.is_visible() => {
                    let cheio = |s: &mut Pdf, o: &mut String| if let Some(f) = p.fill() { s.preencher(o, arv, p.data(), f, ts, alfa) };
                    if p.paint_order() == PaintOrder::FillAndStroke { cheio(self, o); }
                    if let Some(s) = p.stroke() { self.riscar(o, p.data(), s, ts, alfa); }
                    if p.paint_order() != PaintOrder::FillAndStroke { cheio(self, o); }
                }
                Node::Text(t) => {
                    // letra com contorno (rótulo sobre desenho) sai como desenho
                    if t.layouted().iter().any(|s| s.stroke.is_some()) { self.grupo(o, arv, t.flattened(), ts, alfa); continue; }
                    for s in t.layouted().iter().filter(|s| s.visible) {
                        let Some(f) = &s.fill else { continue };
                        o.push_str("q "); self.alfa(o, alfa * f.opacity().get());
                        let _ = write!(o, "{} rg BT ", cor(f.paint()));
                        let mut atual = usize::MAX;
                        for g in &s.positioned_glyphs {
                            let Some((k, c)) = self.glifo(arv, g) else { continue };
                            if k != atual { let _ = write!(o, "/F{k} 1 Tf "); atual = k; }
                            let em = self.fontes[k].em;
                            let _ = writeln!(o, "{} Tm <{c:02X}> Tj", matriz(ts.pre_concat(g.outline_transform()).pre_scale(em, em)));
                        }
                        o.push_str("ET Q\n");
                    }
                }
                _ => {}
            }
        }
    }

    fn preencher(&mut self, o: &mut String, arv: &usvg::Tree, p: &Path, f: &usvg::Fill, ts: Transform, alfa: f32) {
        let par = f.rule() == usvg::FillRule::EvenOdd;
        let _ = write!(o, "q {} cm ", matriz(ts));
        if let Paint::Pattern(h) = f.paint() {
            // hachura: recorta na forma e repete o ladrilho
            caminho(o, p); o.push_str(if par { "W* n\n" } else { "W n\n" });
            let (r, b) = (h.rect(), p.bounds());
            if let Some(b) = h.transform().invert().and_then(|i| b.transform(i)) {
                let (i0, i1) = (((b.left() - r.x()) / r.width()).floor() as i32, ((b.right() - r.x()) / r.width()).ceil() as i32);
                let (j0, j1) = (((b.top() - r.y()) / r.height()).floor() as i32, ((b.bottom() - r.y()) / r.height()).ceil() as i32);
                if (i1 - i0) as i64 * (j1 - j0) as i64 <= 20000 {
                    for i in i0..i1 { for j in j0..j1 { self.grupo(o, arv, h.root(), h.transform().pre_translate(r.x() + i as f32 * r.width(), r.y() + j as f32 * r.height()), alfa * f.opacity().get()); } }
                }
            }
        } else {
            self.alfa(o, alfa * f.opacity().get());
            let _ = write!(o, "{} rg ", cor(f.paint()));
            caminho(o, p); o.push_str(if par { "f* " } else { "f " });
        }
        o.push_str("Q\n");
    }

    fn riscar(&mut self, o: &mut String, p: &Path, s: &usvg::Stroke, ts: Transform, alfa: f32) {
        let _ = write!(o, "q {} cm ", matriz(ts)); self.alfa(o, alfa * s.opacity().get());
        let _ = write!(o, "{} RG {} w {} J {} j {} M ", cor(s.paint()), n(s.width().get()), match s.linecap() { LineCap::Butt => 0, LineCap::Round => 1, LineCap::Square => 2 },
            match s.linejoin() { LineJoin::Round => 1, LineJoin::Bevel => 2, _ => 0 }, n(s.miterlimit().get()));
        if let Some(d) = s.dasharray() { let _ = write!(o, "[{}] {} d ", d.iter().map(|x| n(*x)).collect::<Vec<_>>().join(" "), n(s.dashoffset())); }
        caminho(o, p); o.push_str("S Q\n");
    }
}
fn cor(p: &Paint) -> String {
    let c = match p { Paint::Color(c) => *c, Paint::LinearGradient(g) => g.stops()[0].color(), Paint::RadialGradient(g) => g.stops()[0].color(), Paint::Pattern(_) => usvg::Color::new_rgb(128, 128, 128) };
    [c.red, c.green, c.blue].map(|x| n(x as f32 / 255.0)).join(" ")
}
fn utf16(t: &str) -> String { t.encode_utf16().map(|c| format!("{c:04X}")).collect() }

/// Uma página A4 por SVG, cada um na proporção da folha.
pub fn montar(paginas: &[String], titulo: &str) -> Result<Vec<u8>, String> {
    let db = fontes().db.clone();
    let res = usvg::FontdbResolver::new(move || db);
    let mut pdf = Pdf::default();
    let mut conteudos = vec![];
    for svg in paginas {
        let arv = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers { font: &res, ..Default::default() }).map_err(|e| format!("SVG inválido: {e}"))?;
        let e = A4[0] as f32 / arv.size().width();
        let mut o = format!("{} 0 0 {} 0 {} cm\n", n(e), n(-e), A4[1]);
        pdf.grupo(&mut o, &arv, arv.root(), Transform::identity(), 1.0);
        conteudos.push(o);
    }

    let mut a: Vec<u8> = b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut pos: Vec<usize> = vec![];
    // objetos: 1 catálogo, 2 páginas, 3 dados, 4 recursos; depois duas por página; depois os das fontes
    let np = conteudos.len();
    let f0 = 5 + 2 * np;
    let mut ini_f = vec![]; let mut k = f0;
    for f in &pdf.fontes { ini_f.push(k); k += 2 + f.glifos.len(); }
    let mut obj = |a: &mut Vec<u8>, dic: &str, fluxo: Option<&[u8]>| {
        pos.push(a.len());
        a.extend(format!("{} 0 obj\n", pos.len()).as_bytes());
        match fluxo {
            None => a.extend(dic.as_bytes()),
            Some(d) => { let z = miniz_oxide::deflate::compress_to_vec_zlib(d, 6); a.extend(format!("<</Length {}/Filter/FlateDecode>>stream\n", z.len()).as_bytes()); a.extend(&z); a.extend(b"\nendstream"); }
        }
        a.extend(b"\nendobj\n");
    };
    obj(&mut a, "<</Type/Catalog/Pages 2 0 R/Lang(pt-BR)/ViewerPreferences<</DisplayDocTitle true>>>>", None);
    obj(&mut a, &format!("<</Type/Pages/Count {np}/Kids[{}]>>", (0..np).map(|i| format!("{} 0 R", 5 + 2 * i)).collect::<Vec<_>>().join(" ")), None);
    obj(&mut a, &format!("<</Title<FEFF{}>/Producer<FEFF{}>>>", utf16(titulo), utf16(&format!("FCE {}", crate::VERSAO))), None);
    obj(&mut a, &format!("<</Font<<{}>>/ExtGState<<{}>>>>", ini_f.iter().enumerate().map(|(i, k)| format!("/F{i} {k} 0 R")).collect::<String>(),
        pdf.alfas.iter().map(|k| format!("/A{k}<</ca {0}/CA {0}>>", *k as f64 / 100.0)).collect::<String>()), None);
    for (i, c) in conteudos.iter().enumerate() {
        obj(&mut a, &format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources 4 0 R/Contents {} 0 R>>", A4[0], A4[1], 6 + 2 * i), None);
        obj(&mut a, "", Some(c.as_bytes()));
    }
    for (f, k) in pdf.fontes.iter().zip(&ini_f) {
        let q = f.glifos.len();
        obj(&mut a, &format!("<</Type/Font/Subtype/Type3/FontBBox[0 0 0 0]/FontMatrix[{0:.8} 0 0 {0:.8} 0 0]/FirstChar 1/LastChar {q}/Widths[{1}]/CharProcs<<{2}>>/Encoding<</Type/Encoding/Differences[1{3}]>>/Resources<<>>/ToUnicode {4} 0 R>>",
            1.0 / f.em, f.glifos.iter().map(|g| n(g.avanco)).collect::<Vec<_>>().join(" "), (1..=q).map(|i| format!("/g{i} {} 0 R", k + 1 + i)).collect::<String>(), (1..=q).map(|i| format!("/g{i}")).collect::<String>(), k + 1), None);
        let mut m = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CMapName /FCE def\n/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n");
        for (i, l) in f.glifos.chunks(100).enumerate() {
            let l: Vec<_> = l.iter().enumerate().filter(|g| !g.1.texto.is_empty()).collect();
            let _ = writeln!(m, "{} beginbfchar", l.len());
            for (j, g) in l { let _ = writeln!(m, "<{:02X}> <{}>", i * 100 + j + 1, utf16(&g.texto)); }
            m.push_str("endbfchar\n");
        }
        m.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        obj(&mut a, "", Some(m.as_bytes()));
        for g in &f.glifos {
            let e = f.em;
            obj(&mut a, "", Some(format!("{} 0 {} {} {} {} d1 {}{}", n(g.avanco), n(-e), n(-e), n(3.0 * e), n(2.0 * e), g.desenho, if g.desenho.is_empty() { "" } else { "f" }).as_bytes()));
        }
    }
    let x = a.len();
    a.extend(format!("xref\n0 {}\n0000000000 65535 f \n", pos.len() + 1).as_bytes());
    for p in &pos { a.extend(format!("{p:010} 00000 n \n").as_bytes()); }
    a.extend(format!("trailer\n<</Size {}/Root 1 0 R/Info 3 0 R>>\nstartxref\n{x}\n%%EOF\n", pos.len() + 1).as_bytes());
    Ok(a)
}
