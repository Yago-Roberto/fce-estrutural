//! Modelo do resultado (cartões, verificações, tabelas, desenhos) e sua composição em um SVG com a mesma aparência
//! em qualquer lugar. A janela mostra esse SVG como imagem; o mesmo SVG vira PNG e as folhas do PDF.
use crate::fontes::{esc, fontes, quebrar, Fonte};
use crate::unid;

pub const INK: &str = "#171c21";
pub const MUTED: &str = "#5e6265";
pub const LINE: &str = "#dfe1e3";
pub const SURFACE2: &str = "#e8edf3";
pub const ACCENT: &str = "#059669";
pub const ACCENT_STRONG: &str = "#047857";
/// Na aparência da janela, a cor de destaque e o fundo da linha escolhida: quem mostra troca pelas cores do tema.
pub const DESTAQUE: &str = "@DESTAQUE@";
pub const ESCOLHIDA: &str = "@ESCOLHIDA@";
/// Fundo da janela, sobre o qual fica a coluna do resultado.
pub const FUNDO: &str = "#f3f5f7";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tom { Ok, Aviso, Ruim, Info, Mudo }

impl Tom {
    fn cor(self) -> &'static str { match self { Tom::Ok => "#0d7a5f", Tom::Aviso => "#94560a", Tom::Ruim => "#c42b1c", Tom::Info => "#1a5c9c", Tom::Mudo => MUTED } }
    fn fundo(self) -> &'static str { match self { Tom::Ok => "#dcf1e9", Tom::Aviso => "#fbeacb", Tom::Ruim => "#fde7e9", Tom::Info => "#dce8f5", Tom::Mudo => SURFACE2 } }
}

#[derive(Clone, Debug)]
pub struct Chip { pub tom: Tom, pub texto: String }

#[derive(Clone, Debug)]
pub struct Kpi { pub rotulo: String, pub valor: String, pub unid: Option<String>, pub sub: String }

/// Quanto do limite está em uso numa verificação (1 = no limite), para a coluna do resultado.
#[derive(Clone, Debug)]
pub struct Uso {
    pub nome: String,
    pub uso: f64,
    pub tom: Tom,
    /// No lugar da porcentagem, quando o número não diz nada. Só com `Tom::Info`, que é quantidade e não limite, vem junto da barra.
    pub texto: String,
}

#[derive(Clone, Debug)]
pub struct Check { pub tom: Tom, pub texto: String }

/// Desenho em SVG (`<svg viewBox="0 0 W H" ...>`), com as cores da paleta (use `tema` e as constantes deste módulo).
#[derive(Clone, Debug)]
pub struct Figura { pub svg: String, pub legenda: String }

#[derive(Clone, Debug)]
pub struct Col { pub titulo: String, /// unidade (em kN) dos números da coluna, para o modo kgf
    pub unid: Option<String>, pub direita: bool }

#[derive(Clone, Debug)]
pub struct Tabela { pub cab: Vec<Col>, pub linhas: Vec<Vec<String>> }

#[derive(Clone, Debug)]
pub enum Bloco {
    Status { chips: Vec<Chip>, texto: String },
    Kpis(Vec<Kpi>),
    Checks(Vec<Check>),
    Figura(Figura),
    Titulo(String),
    Tabela(Tabela),
    Nota(String),
    /// Duas colunas lado a lado (empilha em largura pequena).
    Colunas(Vec<Bloco>, Vec<Bloco>),
}

pub fn chip(tom: Tom, t: &str) -> Chip { Chip { tom, texto: t.to_string() } }
pub fn check(tom: Tom, t: impl Into<String>) -> Check { Check { tom, texto: t.into() } }
pub fn kpi(rotulo: &str, valor: impl Into<String>, unid: Option<&str>, sub: impl Into<String>) -> Kpi { Kpi { rotulo: rotulo.into(), valor: valor.into(), unid: unid.map(str::to_string), sub: sub.into() } }
pub fn col(titulo: &str, unid: Option<&str>, direita: bool) -> Col { Col { titulo: titulo.into(), unid: unid.map(str::to_string), direita } }

/// Troca as variáveis de cor de CSS dos desenhos (`var(--ink)`...) pelas cores da paleta.
pub fn tema(svg: &str) -> String {
    svg.replace("var(--ink)", INK).replace("var(--accent-strong)", ACCENT_STRONG).replace("var(--accent-soft)", "#d5f0e6").replace("var(--accent)", ACCENT)
        .replace("var(--surface-2)", SURFACE2).replace("var(--surface)", "#ffffff").replace("var(--muted)", MUTED).replace("var(--line)", "#c9ced3")
        .replace("var(--ok-soft)", "#dcf1e9").replace("var(--ok)", "#0d7a5f").replace("var(--warn-soft)", "#fbeacb").replace("var(--warn)", "#94560a")
        .replace("var(--bad-soft)", "#fde7e9").replace("var(--bad)", "#c42b1c").replace("var(--info)", "#1a5c9c")
}

/// Estilos que os desenhos esperam: `.ln`, `.dm`, `.dt`, `.halo`, `.gd`.
pub(crate) fn estilos() -> String {
    let f = fontes();
    format!(
        "<style>.ln{{stroke:{ACCENT_STRONG}}}.dgl{{fill:none;stroke:{ACCENT};stroke-width:1.6;stroke-linejoin:round}}.dm{{stroke:{MUTED};fill:none;stroke-width:1}}.dt{{fill:{MUTED};font-family:'{m}',monospace;font-size:11px}}.halo{{paint-order:stroke;stroke:{SURFACE2};stroke-width:3px;stroke-linejoin:round}}.gd{{stroke:#c9ced3;stroke-dasharray:2 3;stroke-width:1}}.ar{{stroke:{INK};fill:none;stroke-width:1.2}}.lb{{fill:{INK}}}.bz{{stroke:{MUTED};stroke-width:1}}.dgf{{fill:#059669;fill-opacity:.16;stroke:none}}svg svg text{{font-family:'{m}',monospace;font-size:11px;fill:{INK}}}</style>",
        m = f.mono.familia)
}

/// `denso`: linhas de tabela mais baixas, para o papel.
/// `folha`: aparência da janela, com os desenhos direto na folha branca, as letras da interface e a linha escolhida marcada.
/// `marcada`: a linha marcada, contada em todas as tabelas. `linhas`: onde ficou cada uma.
struct Ctx<'a> { kgf: bool, denso: bool, folha: bool, linha: Option<&'a str>, marcada: Option<usize>, linhas: std::cell::RefCell<Vec<[f64; 2]>> }

impl Ctx<'_> {
    fn t(&self, s: &str) -> String { unid::converter_texto(s, self.kgf) }
    /// O número e a unidade de um cartão, no modo de unidades atual.
    fn numero(&self, k: &Kpi) -> (String, String) {
        match &k.unid {
            Some(u) if self.kgf && unid::fat(u).is_some() => (unid::conv_celula(&k.valor, u, true).unwrap_or_else(|| k.valor.clone()), unid::rotulo(u, true)),
            Some(u) => (k.valor.clone(), u.clone()),
            None => (k.valor.clone(), String::new()),
        }
    }
}

fn lista_fonte<'a>(mono: bool, negrito: bool) -> &'a Fonte {
    let f = fontes();
    if mono { &f.mono } else if negrito { &f.ui_negrito } else { &f.ui }
}

pub(crate) fn texto_svg(x: f64, y: f64, s: &str, tam: f64, cor: &str, mono: bool, negrito: bool, ancora: &str) -> String {
    let f = lista_fonte(mono, negrito);
    format!("<text x=\"{x:.1}\" y=\"{y:.1}\" font-family=\"'{}', {}\" font-size=\"{tam}\" fill=\"{cor}\"{}{}>{}</text>",
        f.familia, if mono { "monospace" } else { "sans-serif" }, if negrito { " font-weight=\"bold\"" } else { "" },
        if ancora == "start" { String::new() } else { format!(" text-anchor=\"{ancora}\"") }, esc(s))
}

/// Linhas quebradas e desenhadas; devolve (svg, altura).
fn paragrafo(x: f64, y: f64, larg: f64, s: &str, tam: f64, cor: &str, entre: f64) -> (String, f64) {
    let linhas = quebrar(&fontes().ui, s, tam, larg);
    let mut o = String::new();
    for (i, l) in linhas.iter().enumerate() { o += &texto_svg(x, y + tam + i as f64 * entre, l, tam, cor, false, false, "start"); }
    (o, linhas.len() as f64 * entre)
}

fn icone(tom: Tom, cx: f64, cy: f64) -> String {
    let (c, f) = (tom.cor(), tom.fundo());
    let glifo = match tom {
        Tom::Ok => format!("<path d=\"M{:.1} {:.1}l3 3l5-6\" fill=\"none\" stroke=\"{c}\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>", cx - 4.0, cy),
        Tom::Ruim => format!("<path d=\"M{:.1} {:.1}l7 7M{:.1} {:.1}l-7 7\" fill=\"none\" stroke=\"{c}\" stroke-width=\"1.8\" stroke-linecap=\"round\"/>", cx - 3.5, cy - 3.5, cx + 3.5, cy - 3.5),
        Tom::Aviso => format!("<path d=\"M{cx:.1} {:.1}v5\" stroke=\"{c}\" stroke-width=\"2\" stroke-linecap=\"round\"/><circle cx=\"{cx:.1}\" cy=\"{:.1}\" r=\"1.2\" fill=\"{c}\"/>", cy - 5.0, cy + 4.0),
        Tom::Info => format!("<path d=\"M{cx:.1} {:.1}v5\" stroke=\"{c}\" stroke-width=\"2\" stroke-linecap=\"round\"/><circle cx=\"{cx:.1}\" cy=\"{:.1}\" r=\"1.2\" fill=\"{c}\"/>", cy - 1.0, cy - 4.5),
        Tom::Mudo => format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"2.4\" fill=\"{c}\"/>"),
    };
    format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"9\" fill=\"{f}\"/>{glifo}")
}

fn viewbox(svg: &str) -> Option<(f64, f64)> {
    let i = svg.find("viewBox=\"")? + 9;
    let fim = svg[i..].find('"')?;
    let n: Vec<f64> = svg[i..i + fim].split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if n.len() == 4 { Some((n[2], n[3])) } else { None }
}

/// Converte o svg da figura num elemento aninhado na posição (x, y) com a largura máxima dada. Devolve (svg, largura, altura).
fn figura_aninhada(svg: &str, x: f64, y: f64, max_w: f64) -> (String, f64, f64) {
    let Some((vw, vh)) = viewbox(svg) else { return (String::new(), 0.0, 0.0) };
    let esc_ = (max_w / vw).min(1.0);
    let (w, h) = (vw * esc_, vh * esc_);
    // troca o <svg ...> de abertura por um com posição e tamanho
    let ab = svg.find("<svg").unwrap_or(0);
    let fim_tag = svg[ab..].find('>').map(|p| ab + p).unwrap_or(0);
    let vb_ini = svg.find("viewBox=\"").unwrap_or(0);
    let vb_fim = svg[vb_ini + 9..].find('"').map(|p| vb_ini + 9 + p).unwrap_or(0);
    let vb = &svg[vb_ini + 9..vb_fim];
    let corpo = &svg[fim_tag + 1..];
    let corpo = corpo.rfind("</svg>").map(|p| &corpo[..p]).unwrap_or(corpo);
    (format!("<svg x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" viewBox=\"{vb}\">{corpo}</svg>"), w, h)
}

const PAD_FIG: f64 = 10.0;

fn bloco(b: &Bloco, x: f64, y: f64, w: f64, c: &Ctx) -> (String, f64) {
    match b {
        Bloco::Status { chips, texto } => {
            let mut o = String::new();
            let mut cx = x;
            for ch in chips {
                let t = c.t(&ch.texto);
                let tw = fontes().ui_negrito.largura(&t, 13.0) + 20.0;
                o += &format!("<rect x=\"{cx:.1}\" y=\"{y:.1}\" width=\"{tw:.1}\" height=\"24\" rx=\"{}\" fill=\"{}\"/>", if c.folha { 4 } else { 12 }, ch.tom.fundo());
                o += &texto_svg(cx + 10.0, y + 17.0, &t, 13.0, ch.tom.cor(), false, true, "start");
                cx += tw + 8.0;
            }
            let t = c.t(texto);
            let tw = fontes().ui.largura(&t, 14.0);
            if cx + tw <= x + w { o += &texto_svg(cx + 4.0, y + 17.0, &t, 14.0, MUTED, false, false, "start"); (o, 32.0) }
            else { let (p, h) = paragrafo(x, y + 30.0, w, &t, 14.0, MUTED, 20.0); (o + &p, 32.0 + h) }
        }
        // na folha: sem quadro, com um traço embaixo
        Bloco::Kpis(ks) if c.folha => {
            let f = fontes();
            let por_linha = ((w / 140.0).floor() as usize).clamp(1, 4).min(ks.len().max(1));
            let cw = w / por_linha as f64;
            let (mut o, mut yy) = (String::new(), y);
            for l in ks.chunks(por_linha) {
                let mut alt = 0.0f64;
                for (i, k) in l.iter().enumerate() {
                    let kx = x + i as f64 * cw;
                    let (valor, unid) = c.numero(k);
                    let lu = if unid.is_empty() { 0.0 } else { f.ui.largura(&unid, 12.0) + 5.0 };
                    let tam = (20.0 * (cw - lu - 16.0) / f.ui_negrito.largura(&valor, 20.0).max(1.0)).clamp(12.5, 20.0);
                    o += &texto_svg(kx, yy + 12.0, &c.t(&k.rotulo), 12.0, MUTED, false, false, "start");
                    o += &texto_svg(kx, yy + 36.0, &valor, tam, INK, false, true, "start");
                    if lu > 0.0 { o += &texto_svg(kx + f.ui_negrito.largura(&valor, tam) + 5.0, yy + 36.0, &unid, 12.0, MUTED, false, false, "start"); }
                    let (s, h) = if k.sub.is_empty() { (String::new(), 0.0) } else { paragrafo(kx, yy + 41.0, cw - 16.0, &c.t(&k.sub), 12.0, MUTED, 16.0) };
                    o += &s;
                    alt = alt.max(48.0 + h);
                }
                yy += alt + 8.0;
                o += &format!("<path d=\"M{x:.1} {:.1}h{w:.1}\" stroke=\"{LINE}\"/>", yy - 4.0);
            }
            (o, yy - y)
        }
        Bloco::Kpis(ks) => {
            let por_linha = ((w / 132.0).floor() as usize).clamp(1, 4).min(ks.len().max(1));
            let linhas = ks.len().div_ceil(por_linha);
            let cw = w / por_linha as f64;
            // altura: depende do maior "sub" quebrado
            let subs: Vec<Vec<String>> = ks.iter().map(|k| quebrar(&fontes().ui, &c.t(&k.sub), 12.0, cw - 28.0)).collect();
            let mut o = String::new();
            let mut yy = y;
            let mut alt_total = 0.0;
            for l in 0..linhas {
                let ini = l * por_linha;
                let fim = (ini + por_linha).min(ks.len());
                let nsub = subs[ini..fim].iter().map(|s| s.len()).max().unwrap_or(1).max(1);
                let alt = 74.0 + nsub as f64 * 15.0;
                o += &format!("<rect x=\"{x:.1}\" y=\"{yy:.1}\" width=\"{w:.1}\" height=\"{alt:.1}\" rx=\"14\" fill=\"{SURFACE2}\" stroke=\"{LINE}\"/>");
                for (i, k) in ks[ini..fim].iter().enumerate() {
                    let kx = x + (i as f64) * cw + 16.0;
                    if i > 0 { o += &format!("<path d=\"M{:.1} {:.1}v{:.1}\" stroke=\"{LINE}\"/>", x + i as f64 * cw, yy + 8.0, alt - 16.0); }
                    o += &texto_svg(kx, yy + 22.0, &c.t(&k.rotulo), 12.0, INK, false, true, "start");
                    let (valor, unid) = match &k.unid {
                        Some(u) if c.kgf && unid::fat(u).is_some() => (unid::conv_celula(&k.valor, u, true).unwrap_or_else(|| k.valor.clone()), Some(unid::rotulo(u, true))),
                        Some(u) => (k.valor.clone(), Some(u.clone())),
                        None => (k.valor.clone(), None),
                    };
                    // número longo (kgf): diminui a letra para caber na coluna
                    let lu = unid.as_ref().map_or(0.0, |u| fontes().mono.largura(u, 13.0) + 4.0);
                    let tam = (30.0 * (cw - 24.0 - lu) / fontes().mono.largura(&valor, 30.0).max(1.0)).clamp(16.0, 30.0);
                    o += &texto_svg(kx, yy + 54.0, &valor, tam, INK, true, false, "start");
                    if let Some(u) = unid { let vw = fontes().mono.largura(&valor, tam); o += &texto_svg(kx + vw + 4.0, yy + 54.0, &u, 13.0, MUTED, true, false, "start"); }
                    for (j, s) in subs[ini + i].iter().enumerate() { o += &texto_svg(kx, yy + 72.0 + j as f64 * 15.0, s, 12.0, MUTED, false, false, "start"); }
                }
                yy += alt + 8.0;
                alt_total += alt + 8.0;
            }
            (o, alt_total)
        }
        Bloco::Checks(cs) => {
            let mut o = String::new();
            let mut yy = y;
            for ch in cs {
                let linhas = quebrar(&fontes().ui, &c.t(&ch.texto), 14.0, w - 30.0);
                o += &icone(ch.tom, x + 9.0, yy + 10.0);
                for (i, l) in linhas.iter().enumerate() { o += &texto_svg(x + 28.0, yy + 15.0 + i as f64 * 20.0, l, 14.0, INK, false, false, "start"); }
                yy += (linhas.len() as f64 * 20.0).max(20.0) + 8.0;
            }
            (o, yy - y)
        }
        Bloco::Figura(f) => {
            let mut svg = c.t(&tema(&f.svg));
            if c.folha {
                if let Some(l) = c.linha { svg = svg.replace(&format!("class=\"{l}\" style=\"fill:{SURFACE2};stroke:#9aa7b0\""), &format!("fill=\"{ESCOLHIDA}\" stroke=\"{DESTAQUE}\" stroke-width=\"1.6\"")); }
                svg = svg.replace(&format!("style=\"fill:{SURFACE2};stroke:#9aa7b0\""), &format!("style=\"fill:#ffffff;stroke:{MUTED}\""));
                let (fig, fw, fh) = figura_aninhada(&svg, 0.0, 0.0, w);
                let mut o = fig.replacen("x=\"0.0\" y=\"0.0\"", &format!("x=\"{:.1}\" y=\"{y:.1}\"", x + (w - fw) / 2.0), 1);
                let leg = if f.legenda.trim().is_empty() { Vec::new() } else { quebrar(&fontes().ui, &c.t(&f.legenda), 12.5, w) };
                for (i, l) in leg.iter().enumerate() { o += &texto_svg(x + w / 2.0, y + fh + 19.0 + i as f64 * 17.0, l, 12.5, MUTED, false, false, "middle"); }
                return (o, fh + if leg.is_empty() { 0.0 } else { 8.0 + leg.len() as f64 * 17.0 });
            }
            let (fig, fw, fh) = figura_aninhada(&svg, 0.0, 0.0, w - 2.0 * PAD_FIG);
            let leg = if f.legenda.trim().is_empty() { Vec::new() } else { quebrar(&fontes().ui, &c.t(&f.legenda), 12.5, w - 2.0 * PAD_FIG) };
            let alt = if leg.is_empty() { PAD_FIG + fh + PAD_FIG } else { PAD_FIG + fh + 6.0 + leg.len() as f64 * 17.0 + PAD_FIG - 2.0 };
            let mut o = format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{alt:.1}\" rx=\"10\" fill=\"{SURFACE2}\" stroke=\"{LINE}\"/>");
            let fx = x + (w - fw) / 2.0;
            let fig = fig.replacen("x=\"0.0\" y=\"0.0\"", &format!("x=\"{fx:.1}\" y=\"{:.1}\"", y + PAD_FIG), 1);
            o += &fig;
            for (i, l) in leg.iter().enumerate() { o += &texto_svg(x + w / 2.0, y + PAD_FIG + fh + 6.0 + 13.0 + i as f64 * 17.0, l, 12.5, MUTED, false, false, "middle"); }
            (o, alt)
        }
        Bloco::Titulo(t) if c.folha => (texto_svg(x, y + 18.0, &c.t(t), 14.0, INK, false, true, "start"), 20.0),
        Bloco::Titulo(t) => (texto_svg(x, y + 14.0, &c.t(&t.to_uppercase()), 12.5, MUTED, false, true, "start").replace("<text ", "<text letter-spacing=\"1\" "), 26.0),
        Bloco::Nota(t) => { let (o, h) = paragrafo(x, y, w, &c.t(t), 12.5, MUTED, 17.0); (o, h + 6.0) }
        Bloco::Tabela(t) => { let (o, h, _) = tabela(t, x, y, w, c, 0, f64::INFINITY); (o, h) }
        Bloco::Colunas(esq, dir) => {
            if w < 700.0 {
                let mut o = String::new();
                let mut yy = y;
                for b in esq.iter().chain(dir.iter()) { let (s, h) = bloco(b, x, yy, w, c); o += &s; yy += h + 12.0; }
                (o, yy - y - 12.0)
            } else {
                let lw = (w * 0.46).floor();
                let rw = w - lw - 20.0;
                let (mut o, mut hl, mut hr) = (String::new(), 0.0, 0.0);
                for b in esq { let (s, h) = bloco(b, x, y + hl, lw, c); o += &s; hl += h + 12.0; }
                for b in dir { let (s, h) = bloco(b, x + lw + 20.0, y + hr, rw, c); o += &s; hr += h + 12.0; }
                (o, hl.max(hr) - 12.0)
            }
        }
    }
}

/// Célula de tabela com marca: "@ok texto" (e @warn, @bad, @info) desenha uma pílula colorida; "**texto" põe em negrito.
#[derive(Clone, Copy, PartialEq)]
enum Marca { Nada, Negrito, Pilula(Tom) }

fn marca(s: &str) -> (Marca, &str) {
    for (p, t) in [("@ok ", Tom::Ok), ("@warn ", Tom::Aviso), ("@bad ", Tom::Ruim), ("@info ", Tom::Info)] {
        if let Some(r) = s.strip_prefix(p) { return (Marca::Pilula(t), r); }
    }
    if let Some(r) = s.strip_prefix("**") { return (Marca::Negrito, r); }
    (Marca::Nada, s)
}

/// Desenha a tabela a partir da linha `de`, até onde couber em `max`. Devolve (svg, altura, linha seguinte); as colunas têm sempre a
/// largura da tabela inteira, para a continuação na outra página sair alinhada.
fn tabela(t: &Tabela, x: f64, y: f64, w: f64, c: &Ctx, de: usize, max: f64) -> (String, f64, usize) {
    let fu = &fontes().ui;
    let fm = if c.folha { fu } else { &fontes().mono };
    let cel = |ci: usize, s: &str| -> String {
        match t.cab.get(ci).and_then(|co| co.unid.as_deref()) {
            Some(u) if c.kgf && unid::fat(u).is_some() => {
                // a marca de realce ("@bad ", "**") fica de fora da conversão e volta depois
                let (pre, corpo) = if let Some(r) = s.strip_prefix("**") { ("**", r) }
                    else if s.starts_with('@') { match s.find(' ') { Some(i) => (&s[..=i], &s[i + 1..]), None => ("", s) } }
                    else { ("", s) };
                unid::conv_celula(corpo, u, true).map(|v| format!("{pre}{v}")).unwrap_or_else(|| c.t(s))
            }
            _ => c.t(s),
        }
    };
    let n = t.cab.len();
    if n == 0 { return (String::new(), 0.0, t.linhas.len()); }
    let soltas = t.cab.iter().filter(|c| !c.direita).count();
    // largura natural de cada coluna (texto numa linha só)
    let mut nat: Vec<f64> = t.cab.iter().map(|co| fu.largura(&c.t(&co.titulo), 12.5) + 20.0).collect();
    for l in &t.linhas {
        for (i, s) in l.iter().enumerate().take(n) {
            let (mk, s) = marca(s);
            let f = if mk == Marca::Negrito { &fontes().ui_negrito } else if t.cab[i].direita { fm } else { fu };
            let extra = if let Marca::Pilula(_) = mk { 16.0 } else { 0.0 };
            nat[i] = nat[i].max(f.largura(&cel(i, s), 13.5) + 20.0 + extra);
        }
    }
    // um nome comprido não pode tomar o lugar da explicação dele
    if soltas > 1 && t.linhas.iter().any(|l| l.first().is_some_and(|s| marca(s).0 == Marca::Negrito)) { nat[0] = nat[0].min(w * 0.3); }
    let soma: f64 = nat.iter().sum();
    let mut larg = nat.clone();
    if soma > w {
        // colunas numéricas ficam com a largura natural; as de texto dividem o resto (enchimento por nível)
        let fixo: f64 = (0..n).filter(|&i| t.cab[i].direita).map(|i| nat[i]).sum();
        let mut livre: Vec<usize> = (0..n).filter(|&i| !t.cab[i].direita).collect();
        // colunas numéricas largas demais para o espaço: encolhem todas na mesma proporção, deixando 70 px por coluna de texto
        let reserva = 70.0 * livre.len() as f64;
        if fixo + reserva > w && fixo > 0.0 {
            let k = ((w - reserva) / fixo).clamp(0.55, 1.0);
            for i in 0..n { if t.cab[i].direita { larg[i] = nat[i] * k; } }
        }
        let fixo: f64 = (0..n).filter(|&i| t.cab[i].direita).map(|i| larg[i]).sum();
        let mut resto = (w - fixo).max(60.0 * livre.len() as f64);
        livre.sort_by(|&a, &b| nat[a].partial_cmp(&nat[b]).unwrap());
        let mut k = livre.len();
        for &i in &livre {
            let parte = resto / k as f64;
            let v = nat[i].min(parte).max(60.0);
            larg[i] = v; resto -= v; k -= 1;
        }
    }
    let soma2: f64 = larg.iter().sum();
    let extra = ((w - soma2) / n as f64).max(0.0);
    let mut xs = Vec::new();
    let mut ax = x;
    for l in &larg { xs.push(ax); ax += l + extra; }
    let total = soma2 + extra * n as f64;
    let mut o = String::new();
    // sem títulos (pares de dado e valor), a tabela começa direto nas linhas
    let cab: Vec<Vec<String>> = t.cab.iter().enumerate().map(|(i, co)| { let s = c.t(&co.titulo); if fu.largura(&s, 12.5) > larg[i] + extra - 8.0 { quebrar(&fontes().ui_negrito, &s, 12.5, larg[i] + extra - 12.0) } else { vec![s] } }).collect();
    let nc = cab.iter().map(Vec::len).max().unwrap_or(1);
    let topo = if t.cab.iter().all(|co| co.titulo.is_empty()) { 0.0 } else { 26.0 + (nc - 1) as f64 * 15.0 };
    for (i, co) in t.cab.iter().enumerate().filter(|x| !x.1.titulo.is_empty()) {
        let (px, anc) = if co.direita { (xs[i] + larg[i] + extra - 10.0, "end") } else { (xs[i] + 10.0, "start") };
        for (k, l) in cab[i].iter().enumerate() { o += &texto_svg(px, y + 18.0 + (nc - cab[i].len() + k) as f64 * 15.0, l, 12.5, MUTED, false, !c.folha, anc); }
    }
    o += &format!("<path d=\"M{x:.1} {:.1}h{total:.1}\" stroke=\"{LINE}\"/>", y + topo);
    let mut yy = y + topo;
    let mut ate = de;
    for l in t.linhas.iter().skip(de) {
        let marcas: Vec<Marca> = (0..n).map(|i| l.get(i).map(|s| marca(s).0).unwrap_or(Marca::Nada)).collect();
        let celulas: Vec<Vec<String>> = (0..n).map(|i| {
            let s = l.get(i).map(|s| cel(i, marca(s).1)).unwrap_or_default();
            if t.cab[i].direita || matches!(marcas[i], Marca::Pilula(q) if q != Tom::Ok) { vec![s] } else { quebrar(if marcas[i] == Marca::Negrito { &fontes().ui_negrito } else { fu }, &s, 13.5, larg[i] + extra - 20.0) }
        }).collect();
        let nl = celulas.iter().map(|v| v.len()).max().unwrap_or(1).max(1);
        let (base, folga) = if c.denso { (17.0, 7.0) } else { (21.0, 14.0) };
        let alt = nl as f64 * 18.0 + folga;
        if ate > de && yy + alt - y > max { break; }
        ate += 1;
        let marcada = c.marcada == Some(c.linhas.borrow().len());
        c.linhas.borrow_mut().push([yy, yy + alt]);
        if marcada || c.linha.is_some_and(|q| l.first().is_some_and(|s| s.strip_prefix(q).is_some_and(|r| r.is_empty() || r.starts_with(',')))) { o += &format!("<rect x=\"{x:.1}\" y=\"{yy:.1}\" width=\"{total:.1}\" height=\"{alt:.1}\" fill=\"{ESCOLHIDA}\"/>"); }
        for (i, linhas) in celulas.iter().enumerate() {
            let (px, anc) = if t.cab[i].direita { (xs[i] + larg[i] + extra - 10.0, "end") } else { (xs[i] + 10.0, "start") };
            for (j, txt) in linhas.iter().enumerate() {
                let by = yy + base + j as f64 * 18.0;
                match marcas[i] {
                    // etiqueta colorida é para a exceção; o que atende fica em texto discreto
                    Marca::Pilula(Tom::Ok) => o += &texto_svg(px, by, txt, 13.5, MUTED, false, false, anc),
                    Marca::Pilula(tom) => {
                        let tw = fu.largura(txt, 12.5) + 16.0;
                        let rx = if anc == "end" { px - tw } else { px };
                        o += &format!("<rect x=\"{rx:.1}\" y=\"{:.1}\" width=\"{tw:.1}\" height=\"20\" rx=\"{}\" fill=\"{}\"/>", by - 15.0, if c.folha { 4 } else { 10 }, tom.fundo());
                        o += &texto_svg(rx + 8.0, by - 1.0, txt, 12.5, tom.cor(), false, true, "start");
                    }
                    Marca::Negrito => o += &texto_svg(px, by, txt, 13.5, INK, t.cab[i].direita && !c.folha, true, anc),
                    Marca::Nada => o += &texto_svg(px, by, txt, 13.5, INK, t.cab[i].direita && !c.folha, false, anc),
                }
            }
        }
        yy += alt;
        o += &format!("<path d=\"M{x:.1} {yy:.1}h{total:.1}\" stroke=\"{LINE}\"/>");
    }
    (o, yy - y + 4.0, ate)
}

/// Compõe os blocos num SVG de largura `larg`. Devolve (svg, altura).
pub fn montar(blocos: &[Bloco], larg: f64, kgf: bool) -> (String, f64) {
    let c = Ctx { kgf, denso: false, folha: false, linha: None, marcada: None, linhas: Default::default() };
    let (mx, my) = (16.0, 16.0);
    let w = larg - 2.0 * mx;
    let mut corpo = String::new();
    let mut y = my;
    for b in blocos { let (s, h) = bloco(b, mx, y, w, &c); corpo += &s; y += h + 14.0; }
    let alt = (y + my).max(60.0);
    (format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{larg:.0}\" height=\"{alt:.0}\" viewBox=\"0 0 {larg:.0} {alt:.0}\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>{}{corpo}</svg>", estilos()), alt)
}

/// Divide o resultado para a janela: a situação, os números e os avisos do começo ficam na coluna da direita; o resto, na folha.
pub fn dividir(blocos: &[Bloco]) -> (&[Bloco], &[Bloco]) {
    blocos.split_at(blocos.iter().take_while(|b| matches!(b, Bloco::Status { .. } | Bloco::Kpis(_) | Bloco::Checks(_))).count())
}

/// Desenho do miolo da janela, com o começo e o fim de cada linha das tabelas, na ordem em que aparecem.
pub struct Folha { pub svg: String, pub alt: f64, pub linhas: Vec<[f64; 2]> }

/// O miolo da janela: como `montar`, com a aparência de folha. `linha` é a classe do trecho escolhido no desenho e o começo das linhas dele.
pub fn montar_folha(blocos: &[Bloco], larg: f64, kgf: bool, linha: Option<&str>, marcada: Option<usize>) -> Folha {
    let c = Ctx { kgf, denso: false, folha: true, linha, marcada, linhas: Default::default() };
    let mx = 24.0;
    let (mut corpo, mut y) = (String::new(), 8.0);
    for (i, b) in blocos.iter().enumerate() {
        if i > 0 && matches!(b, Bloco::Titulo(_)) { y += 10.0; }
        let (s, h) = bloco(b, mx, y, larg - 2.0 * mx, &c); corpo += &s; y += h + 12.0;
    }
    let alt = (y + 12.0).max(60.0);
    let f = &fontes().ui.familia;
    // depois de `estilos`: vale a última regra
    let letras = format!("<style>.dt{{font-family:'{f}',sans-serif;font-size:12.5px}}.halo{{stroke:#ffffff}}svg svg text{{font-family:'{f}',sans-serif;font-size:12.5px}}</style>");
    Folha { svg: format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{larg:.0}\" height=\"{alt:.0}\" viewBox=\"0 0 {larg:.0} {alt:.0}\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>{}{letras}{corpo}</svg>", estilos()), alt, linhas: c.linhas.into_inner() }
}

/// A coluna do resultado: situação e frase, números e, debaixo de `titulo`, quanto do limite está em uso.
pub fn montar_lateral(blocos: &[Bloco], titulo: &str, usos: &[Uso], larg: f64, kgf: bool) -> (String, f64) {
    let c = Ctx { kgf, denso: false, folha: true, linha: None, marcada: None, linhas: Default::default() };
    let f = fontes();
    let mut o = String::new();
    let mut y = 0.0;
    // os avisos podem ser longos: vêm depois das barras, menos o que impede de passar
    let depois = |b: &&Bloco| matches!(b, Bloco::Checks(l) if !l.iter().any(|c| c.tom == Tom::Ruim));
    for b in blocos.iter().filter(|b| !depois(b)) {
        match b {
            Bloco::Status { chips, texto } => {
                let mut x = 0.0;
                for ch in chips {
                    let t = c.t(&ch.texto);
                    let nome = match ch.tom { Tom::Ok => "ok", Tom::Aviso => "atencao", Tom::Ruim => "nao", _ => "" };
                    let ti = if nome.is_empty() { 10.0 } else { 27.0 };
                    let tw = f.ui_negrito.largura(&t, 13.0) + ti + 10.0;
                    if x > 0.0 && x + tw > larg { x = 0.0; y += 30.0; }
                    o += &format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{tw:.1}\" height=\"24\" rx=\"4\" fill=\"{}\"/>", ch.tom.fundo());
                    if !nome.is_empty() { o += &crate::icones::em(nome, x + 8.0, y + 5.0, 14.0, ch.tom.cor()); }
                    o += &texto_svg(x + ti, y + 16.5, &t, 13.0, ch.tom.cor(), false, true, "start");
                    x += tw + 6.0;
                }
                if !chips.is_empty() { y += 32.0; }
                if !texto.is_empty() { let (s, h) = paragrafo(0.0, y, larg, &c.t(texto), 13.5, INK, 20.0); o += &s; y += h; }
                y += 14.0;
            }
            Bloco::Kpis(ks) => {
                for k in ks {
                    let (valor, unid) = c.numero(k);
                    let lu = if unid.is_empty() { 0.0 } else { f.ui.largura(&unid, 12.0) + 5.0 };
                    let rot = c.t(&k.rotulo);
                    let (lr, sub) = (f.ui.largura(&rot, 13.0), c.t(&k.sub));
                    // valor comprido (várias bitolas, por exemplo) diminui até caber
                    let tam = (18.0 * (larg - lr - lu - 12.0) / f.ui_negrito.largura(&valor, 18.0).max(1.0)).clamp(12.5, 18.0);
                    let livre = larg - lr - lu - f.ui_negrito.largura(&valor, tam) - 12.0;
                    let junto = !sub.is_empty() && f.ui.largura(&format!(", {sub}"), 13.0) <= livre;
                    o += &texto_svg(0.0, y + 23.0, &if junto { format!("{rot}, {sub}") } else { rot }, 13.0, MUTED, false, false, "start");
                    o += &texto_svg(larg - lu, y + 24.0, &valor, tam, INK, false, true, "end");
                    if lu > 0.0 { o += &texto_svg(larg, y + 24.0, &unid, 12.0, MUTED, false, false, "end"); }
                    y += 36.0;
                    if !junto && !sub.is_empty() { let (s, h) = paragrafo(0.0, y - 6.0, larg, &sub, 12.0, MUTED, 16.0); o += &s; y += h; }
                    o += &format!("<path d=\"M0 {:.1}h{larg:.1}\" stroke=\"{LINE}\"/>", y - 0.5);
                }
                y += 20.0;
            }
            // nome do que está escolhido
            Bloco::Titulo(t) => { o += &texto_svg(0.0, y + 24.0, &c.t(t), 24.0, INK, false, true, "start"); y += 44.0; }
            b => { let (s, h) = bloco(b, 0.0, y, larg, &c); o += &s; y += h + 14.0; }
        }
    }
    if !usos.is_empty() {
        o += &texto_svg(0.0, y + 14.0, titulo, 14.0, INK, false, true, "start");
        y += 26.0;
        const BARRA: f64 = 76.0;
        for u in usos {
            let passa = u.tom != Tom::Ruim;
            let barra = u.texto.is_empty() || u.tom == Tom::Info;
            let t = if !u.texto.is_empty() { u.texto.clone() } else if u.uso > 9.99 { ">999%".into() } else { format!("{:.0}%", u.uso * 100.0) };
            let cor = if passa { INK } else { Tom::Ruim.cor() };
            let xb = larg - 42.0 - BARRA;
            let mut l = quebrar(&f.ui, &u.nome, 13.0, if barra { xb - 8.0 } else { larg - 80.0 });
            l.truncate(2);
            for (i, s) in l.iter().enumerate() { o += &texto_svg(0.0, y + 17.0 + i as f64 * 16.0, s, 13.0, INK, false, false, "start"); }
            if barra {
                o += &format!("<rect x=\"{xb:.1}\" y=\"{:.1}\" width=\"{BARRA}\" height=\"5\" rx=\"2.5\" fill=\"#e2e7ec\"/>", y + 10.0);
                let lb = (BARRA * u.uso.clamp(0.0, 1.0)).max(3.0);
                o += &format!("<rect x=\"{xb:.1}\" y=\"{:.1}\" width=\"{lb:.1}\" height=\"5\" rx=\"2.5\" fill=\"{}\"/>", y + 10.0, match u.tom { Tom::Ruim => Tom::Ruim.cor(), Tom::Aviso => "#c77700", _ => DESTAQUE });
            }
            o += &texto_svg(larg, y + 17.0, &t, 13.0, cor, false, !passa, "end");
            y += 27.0 + (l.len() - 1) as f64 * 16.0;
        }
    }
    if !usos.is_empty() { y += 18.0; }
    for b in blocos.iter().filter(depois) { let (s, h) = bloco(b, 0.0, y, larg, &c); o += &s; y += h + 14.0; }
    let alt = (y + 8.0).max(20.0);
    (format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{larg:.0}\" height=\"{alt:.0}\" viewBox=\"0 0 {larg:.0} {alt:.0}\"><rect width=\"100%\" height=\"100%\" fill=\"{FUNDO}\"/>{o}</svg>"), alt)
}

/// Pedaço de um documento em páginas.
pub enum Parte<'a> {
    /// Blocos e se os números vão em kgf.
    Blocos(&'a [Bloco], bool),
    /// Texto em fonte de largura fixa.
    Memoria(&'a str),
    /// Parágrafo corrido, com `**negrito**`. A marca ("•", "1.") fica à esquerda do texto recuado.
    Texto { marca: &'a str, texto: &'a str },
    Secao(String),
    /// Começa em página nova, salvo se a atual estiver vazia.
    NovaPagina,
}

/// Distribui as partes em páginas de largura `larg` e altura útil `alt`; a primeira começa em `inicio`. Tabela, lista de verificações e
/// memória continuam na página seguinte; desenho, quadro e nota ficam inteiros, e título não fica sozinho no pé.
pub fn paginas(partes: &[Parte], larg: f64, alt: f64, inicio: f64) -> Vec<String> {
    let mut p = Paginas { feitas: vec![], atual: String::new(), y: inicio, topo: inicio, alt };
    for parte in partes {
        match parte {
            Parte::NovaPagina => if p.y > p.topo { p.virar(); },
            Parte::Secao(t) => {
                p.caber(170.0);
                if p.y > p.topo { p.y += 10.0; }
                let y = p.y;
                p.por(&format!("{}<path d=\"M0 {:.1}h{larg:.1}\" stroke=\"{ACCENT}\" stroke-width=\"1.5\"/>", texto_svg(0.0, y + 17.0, t, 17.0, ACCENT_STRONG, false, true, "start"), y + 26.0), 40.0);
            }
            Parte::Memoria(t) => {
                const TAM: f64 = 11.5;
                let max = (larg / fontes().mono.largura("0", TAM)).floor() as usize;
                for l in t.trim_end().lines() {
                    let l: Vec<char> = l.chars().collect();
                    let recuo = l.iter().take_while(|c| **c == ' ').count().min(max / 2);
                    let mut resto = &l[..];
                    let mut primeira = true;
                    loop {
                        let pad = if primeira { 0 } else { recuo + 2 };
                        let cabe = max - pad;
                        let k = if resto.len() <= cabe { resto.len() } else { resto[..cabe].iter().rposition(|c| *c == ' ').filter(|k| *k > recuo + 8).unwrap_or(cabe) };
                        p.caber(15.0);
                        let (y, x) = (p.y, pad as f64 * fontes().mono.largura("0", TAM));
                        // o SVG junta os espaços: o recuo vira posição
                        let vazios = resto[..k].iter().take_while(|c| **c == ' ').count();
                        let linha: String = resto[vazios..k].iter().map(|c| if *c == ' ' { '\u{a0}' } else { *c }).collect();
                        p.por(&texto_svg(x + vazios as f64 * fontes().mono.largura("0", TAM), y + 11.0, &linha, TAM, INK, true, false, "start"), 15.0);
                        resto = &resto[k..];
                        while resto.first() == Some(&' ') { resto = &resto[1..]; }
                        if resto.is_empty() { break; }
                        primeira = false;
                    }
                }
                p.y += 10.0;
            }
            Parte::Texto { marca, texto } => {
                const TAM: f64 = 13.5;
                let (x0, espaco) = (if marca.is_empty() { 0.0 } else { 22.0 }, fontes().ui.largura(" ", TAM));
                // palavras com o peso de cada uma; cada linha leva os trechos de mesmo peso num texto só
                let palavras = texto.split("**").enumerate().flat_map(|(i, t)| t.split_inclusive(' ').map(move |q| (i % 2 == 1, q)));
                let mut linhas: Vec<Vec<(bool, f64, String)>> = vec![vec![]];
                let mut x = x0;
                for (neg, q) in palavras.filter(|q| !q.1.is_empty()) {
                    let l = if neg { &fontes().ui_negrito } else { &fontes().ui }.largura(q.trim_end(), TAM);
                    if x + l > larg && x > x0 { linhas.push(vec![]); x = x0; }
                    match linhas.last_mut().unwrap() { v if v.last().is_some_and(|u| u.0 == neg) => v.last_mut().unwrap().2.push_str(q), v => v.push((neg, x, q.to_string())) }
                    x += l + if q.ends_with(' ') { espaco } else { 0.0 };
                }
                for (i, l) in linhas.iter().enumerate() {
                    p.caber(if i == 0 && linhas.len() > 1 { 38.0 } else { 19.0 });
                    let mut s = if i == 0 { texto_svg(6.0, p.y + 13.0, marca, TAM, MUTED, false, false, "start") } else { String::new() };
                    for (neg, x, t) in l { s += &texto_svg(*x, p.y + 13.0, t.trim_end(), TAM, INK, false, *neg, "start"); }
                    p.por(&s, 19.0);
                }
                p.y += if marca.is_empty() { 9.0 } else { 3.0 };
            }
            Parte::Blocos(blocos, kgf) => {
                let c = Ctx { kgf: *kgf, denso: true, folha: false, linha: None, marcada: None, linhas: Default::default() };
                fn soltar<'a>(b: &'a [Bloco], o: &mut Vec<&'a Bloco>) { for b in b { if let Bloco::Colunas(e, d) = b { soltar(e, o); soltar(d, o); } else { o.push(b); } } }
                let mut l = vec![]; soltar(blocos, &mut l);
                for (i, b) in l.iter().enumerate() {
                    match b {
                        Bloco::Tabela(t) => {
                            let mut de = 0;
                            loop {
                                p.caber(100.0);
                                let (s, h, ate) = tabela(t, 0.0, p.y, larg, &c, de, p.alt - p.y - 4.0);
                                p.por(&s, h);
                                de = ate;
                                if de >= t.linhas.len() { break; }
                                p.virar();
                            }
                            p.y += 14.0;
                        }
                        Bloco::Checks(cs) => { for k in cs { let k = [Bloco::Checks(vec![k.clone()])]; let h = bloco(&k[0], 0.0, 0.0, larg, &c).1; p.caber(h); let s = bloco(&k[0], 0.0, p.y, larg, &c).0; p.por(&s, h); } p.y += 6.0; }
                        _ => {
                            let h0 = bloco(b, 0.0, 0.0, larg, &c).1;
                            // desenho mais alto que a página: diminui e fica no meio
                            let w = if h0 > alt { larg * (alt - 60.0) / h0 } else { larg };
                            let h = if w < larg { bloco(b, 0.0, 0.0, w, &c).1 } else { h0 };
                            let junto = if let (Bloco::Titulo(_), Some(q)) = (b, l.get(i + 1)) { match q { Bloco::Titulo(_) | Bloco::Tabela(_) | Bloco::Checks(_) => 110.0, q => bloco(q, 0.0, 0.0, larg, &c).1.min(alt - 80.0) } } else { 0.0 };
                            p.caber(h + junto);
                            let s = bloco(b, (larg - w) / 2.0, p.y, w, &c).0;
                            p.por(&s, h + if matches!(b, Bloco::Titulo(_)) { 2.0 } else { 14.0 });
                        }
                    }
                }
            }
        }
    }
    p.virar();
    p.feitas
}
struct Paginas { feitas: Vec<String>, atual: String, y: f64, topo: f64, alt: f64 }
impl Paginas {
    fn virar(&mut self) { self.feitas.push(std::mem::take(&mut self.atual)); self.y = 0.0; self.topo = 0.0; }
    fn caber(&mut self, h: f64) { if self.y + h > self.alt && self.y > self.topo { self.virar(); } }
    fn por(&mut self, s: &str, h: f64) { self.atual.push_str(s); self.y += h; }
}

/// Versão em texto simples dos blocos (para copiar e colar em e-mail, memorial, planilha).
pub fn texto_simples(blocos: &[Bloco], kgf: bool) -> String {
    let c = Ctx { kgf, denso: false, folha: false, linha: None, marcada: None, linhas: Default::default() };
    let mut o = String::new();
    fn rec(b: &Bloco, c: &Ctx, o: &mut String) {
        match b {
            Bloco::Status { chips, texto } => {
                let cs: Vec<String> = chips.iter().map(|x| x.texto.clone()).collect();
                o.push_str(&format!("{} — {}\n\n", cs.join(" · "), c.t(texto)));
            }
            Bloco::Kpis(ks) => {
                for k in ks {
                    let (v, u) = c.numero(k);
                    let sub = if k.sub.is_empty() { String::new() } else { format!(" ({})", c.t(&k.sub)) };
                    o.push_str(&format!("{}: {v} {u}", c.t(&k.rotulo)).trim_end().replace("  ", " "));
                    o.push_str(&format!("{sub}\n"));
                }
                o.push('\n');
            }
            Bloco::Checks(cs) => {
                for k in cs {
                    let m = match k.tom { Tom::Ok => "[ok]", Tom::Aviso => "[atenção]", Tom::Ruim => "[não atende]", Tom::Info => "[nota]", Tom::Mudo => "-" };
                    o.push_str(&format!("{m} {}\n", c.t(&k.texto)));
                }
                o.push('\n');
            }
            Bloco::Figura(f) => o.push_str(&format!("({})\n\n", c.t(&f.legenda))),
            Bloco::Titulo(t) => o.push_str(&format!("{}\n", c.t(&t.to_uppercase()))),
            Bloco::Nota(t) => o.push_str(&format!("{}\n\n", c.t(t))),
            Bloco::Tabela(t) => {
                o.push_str(&t.cab.iter().map(|x| c.t(&x.titulo)).collect::<Vec<_>>().join("\t"));
                o.push('\n');
                for l in &t.linhas {
                    let cel: Vec<String> = l.iter().map(|s| marca(s).1).enumerate().map(|(i, s)| match t.cab.get(i).and_then(|x| x.unid.as_deref()) {
                        Some(u) if c.kgf && unid::fat(u).is_some() => unid::conv_celula(s, u, true).unwrap_or_else(|| c.t(s)),
                        _ => c.t(s),
                    }).collect();
                    o.push_str(&cel.join("\t"));
                    o.push('\n');
                }
                o.push('\n');
            }
            Bloco::Colunas(a, b) => { for x in a.iter().chain(b.iter()) { rec(x, c, o); } }
        }
    }
    for b in blocos { rec(b, &c, &mut o); }
    o
}
