//! Controles com a aparência do Fluent Design. O FLTK desenha caixas sem suavizar os cantos; aqui cada caixa é uma imagem
//! pequena feita por `tiny-skia` (a mesma biblioteca do resultado) e guardada, então redesenhar custa só copiar a imagem.
use fltk::{app, button::{Button, CheckButton}, draw, enums::*, image::RgbImage, input::Input, menu::{Choice, MenuButton}, prelude::*, valuator::Scrollbar};
use fce_app::{icones, render, tema};
use std::{cell::RefCell, collections::HashMap};
use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

/// Cores da paleta em posições livres da tabela do FLTK: trocar o tema muda a tabela e basta repintar.
macro_rules! cores { ($($nome:ident = $i:expr),*) => { $(pub fn $nome() -> Color { Color::by_index($i) })* } }
cores!(fundo = 16, cartao = 17, controle = 18, tinta = 19, mudo = 20, acento_forte = 21, acento_tinta = 22, acento_fundo = 23, sobre = 24, no_fundo = 25, bandeja = 26, linha = 27);
// `no_fundo`: a cor dos campos quando ficam direto no fundo da janela, e não num cartão (muda só o que aparece nos cantos).

/// Os tipos de caixa do FLTK que o programa redefine.
pub const BOTAO: FrameType = FrameType::UpBox;
pub const BOTAO_SOBRE: FrameType = FrameType::ThinUpBox;
pub const BOTAO_APERTADO: FrameType = FrameType::ThinDownBox;
pub const CAMPO: FrameType = FrameType::DownBox;
pub const CAMPO_FOCO: FrameType = FrameType::BorderBox;
pub const ACENTO: FrameType = FrameType::EngravedBox;
pub const ACENTO_SOBRE: FrameType = FrameType::EmbossedBox;
pub const ABA_ATIVA: FrameType = FrameType::EngravedFrame;
pub const ABA_SOBRE: FrameType = FrameType::EmbossedFrame;
pub const SEGMENTO: FrameType = FrameType::UpFrame;
/// Faixa cinza atrás de um grupo de opções.
pub const BANDEJA: FrameType = FrameType::RoundedBox;
/// Célula de tabela: a cor do controle e um traço embaixo.
pub const CELULA: FrameType = FrameType::ShadowBox;
const CELULA_FOCO: FrameType = FrameType::RShadowBox;
pub const CARTAO: FrameType = FrameType::ThinUpFrame;
const MENU: FrameType = FrameType::ThinDownFrame;
/// O FLTK usa este tipo no polegar e, ao apertar, o par dele (que é ele mesmo).
const POLEGAR: FrameType = FrameType::DownFrame;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Forma { Botao, Sobre, Apertado, Campo, Foco, Acento, AcentoSobre, AbaAtiva, AbaSobre, Segmento, Bandeja, Escolhida, Cartao, Marca, SemMarca, Polegar, Secao(usize), SecaoAtiva(usize) }

/// Desenho das seções de viga numa área de 16 × 16.
const SECOES: [(&str, &[(f32, f32)]); 4] = [
    ("R", &[(5.0, 1.0), (11.0, 1.0), (11.0, 15.0), (5.0, 15.0)]),
    ("T", &[(1.0, 1.0), (15.0, 1.0), (15.0, 5.0), (11.0, 5.0), (11.0, 15.0), (5.0, 15.0), (5.0, 5.0), (1.0, 5.0)]),
    ("L", &[(3.0, 1.0), (14.0, 1.0), (14.0, 5.0), (9.0, 5.0), (9.0, 15.0), (3.0, 15.0)]),
    ("LI", &[(3.0, 1.0), (9.0, 1.0), (9.0, 11.0), (14.0, 11.0), (14.0, 15.0), (3.0, 15.0)]),
];
fn secao(valor: &str) -> Option<usize> { SECOES.iter().position(|s| s.0 == valor) }

fn poligono(i: usize) -> Option<Path> {
    let mut b = PathBuilder::new();
    for (k, p) in SECOES[i].1.iter().enumerate() { if k == 0 { b.move_to(p.0, p.1) } else { b.line_to(p.0, p.1) } }
    b.close();
    b.finish()
}

type Chave = (Forma, i32, i32, u32, bool, u32);
thread_local! { static GUARDADAS: RefCell<HashMap<Chave, RgbImage>> = RefCell::new(HashMap::new()); }

fn tinta_de(c: u32) -> Paint<'static> { let mut p = Paint::default(); p.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255); p.anti_alias = true; p }

fn arredondado(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * 0.5523;
    let mut b = PathBuilder::new();
    b.move_to(x + r, y); b.line_to(x + w - r, y); b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r); b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h); b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r); b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    b.close(); b.finish()
}

fn tracar(pm: &mut Pixmap, pontos: &[(f32, f32)], larg: f32, c: u32, t: Transform) {
    let mut b = PathBuilder::new();
    for (i, p) in pontos.iter().enumerate() { if i == 0 { b.move_to(p.0, p.1) } else { b.line_to(p.0, p.1) } }
    if let Some(p) = b.finish() { pm.stroke_path(&p, &tinta_de(c), &Stroke { width: larg, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() }, t, None); }
}

/// Desenha a forma sobre a cor `atras` (a do cartão ou do fundo da janela): a imagem sai opaca.
fn pintar(f: Forma, w: i32, h: i32, esc: f32, atras: u32) -> Option<RgbImage> {
    let p = tema::paleta();
    let (lw, lh) = (w as f32, h as f32);
    let (pw, ph) = ((lw * esc).round().max(1.0) as u32, (lh * esc).round().max(1.0) as u32);
    let mut pm = Pixmap::new(pw, ph)?;
    let t = Transform::from_scale(pw as f32 / lw, ph as f32 / lh);
    pm.fill_rect(Rect::from_xywh(0.0, 0.0, lw, lh)?, &tinta_de(atras), t, None);
    let mut caixa = |fundo: u32, borda: u32, r: f32| {
        if let Some(c) = arredondado(0.0, 0.0, lw, lh, r) { pm.fill_path(&c, &tinta_de(borda), FillRule::Winding, t, None); }
        if let Some(c) = arredondado(1.0, 1.0, lw - 2.0, lh - 2.0, r - 1.0) { pm.fill_path(&c, &tinta_de(fundo), FillRule::Winding, t, None); }
    };
    match f {
        Forma::Botao => caixa(p.controle, p.linha, 4.0),
        Forma::Sobre => caixa(p.sobre, p.linha, 4.0),
        Forma::Apertado => caixa(p.apertado, p.linha, 4.0),
        Forma::Acento => caixa(p.acento_forte, p.acento_forte, 4.0),
        Forma::AcentoSobre => caixa(p.acento, p.acento, 4.0),
        Forma::Cartao => caixa(p.cartao, p.linha, 8.0),
        Forma::Segmento => caixa(p.cartao, p.linha, 3.0),
        Forma::Bandeja => caixa(p.apertado, p.apertado, 4.0),
        Forma::Escolhida => caixa(p.acento_fundo, p.acento_forte, 4.0),
        Forma::AbaSobre => caixa(p.sobre, p.sobre, 4.0),
        Forma::AbaAtiva => if let Some(c) = arredondado(lw / 2.0 - 9.0, lh - 3.0, 18.0, 3.0, 1.5) { pm.fill_path(&c, &tinta_de(p.acento_forte), FillRule::Winding, t, None); },
        Forma::Campo | Forma::Foco => {
            caixa(p.controle, p.linha, 4.0);
            // traço de baixo: mais forte no repouso, na cor de destaque com o foco
            let alt = if f == Forma::Foco { 2.0 } else { 1.0 };
            let c = if f == Forma::Foco { p.acento_forte } else { p.linha_forte };
            if let Some(r) = Rect::from_xywh(3.0, lh - alt, (lw - 6.0).max(1.0), alt) { pm.fill_rect(r, &tinta_de(c), t, None); }
        }
        Forma::SemMarca => caixa(p.controle, p.linha_forte, 4.0),
        Forma::Marca => {
            caixa(p.acento_forte, p.acento_forte, 4.0);
            tracar(&mut pm, &[(4.8, 9.2), (7.8, 12.2), (13.2, 6.2)], 1.6, p.acento_tinta, t);
        }
        Forma::Secao(i) | Forma::SecaoAtiva(i) => if let Some(c) = poligono(i) {
            pm.fill_path(&c, &tinta_de(if matches!(f, Forma::Secao(_)) { p.tinta } else { p.acento_forte }), FillRule::Winding, t, None);
        },
        Forma::Polegar => if let Some(c) = arredondado(0.0, 0.0, lw, lh, lw / 2.0) { pm.fill_path(&c, &tinta_de(p.linha_forte), FillRule::Winding, t, None); },
    }
    let rgb: Vec<u8> = pm.data().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut im = RgbImage::new(&rgb, pw as i32, ph as i32, ColorDepth::Rgb8).ok()?;
    if (pw as i32, ph as i32) != (w, h) { im.scale(w, h, false, true); }
    Some(im)
}

/// O que está atrás de um campo, conforme a cor que ele usa.
fn atras_de(c: Color) -> u32 { if c.bits() == no_fundo().bits() { tema::paleta().fundo } else { tema::paleta().cartao } }
fn hexa(c: Color) -> u32 { let (r, g, b) = c.to_rgb(); (r as u32) << 16 | (g as u32) << 8 | b as u32 }

fn por(f: Forma, x: i32, y: i32, w: i32, h: i32, atras: u32) {
    if w < 3 || h < 3 { return; }
    let esc = app::screen_scale(0).max(1.0);
    let chave = (f, w, h, atras, tema::escuro(), (esc * 100.0) as u32);
    GUARDADAS.with(|g| {
        let mut g = g.borrow_mut();
        if g.len() > 400 { g.clear(); }
        if let std::collections::hash_map::Entry::Vacant(e) = g.entry(chave) { if let Some(im) = pintar(f, w, h, esc, atras) { e.insert(im); } }
        if let Some(im) = g.get_mut(&chave) { im.draw(x, y, w, h); }
    });
}

/// Cartão grande: só os cantos são imagem.
fn por_cartao(x: i32, y: i32, w: i32, h: i32, atras: Color) {
    const L: i32 = 24;
    if w < L || h < L { return; }
    let p = tema::paleta();
    draw::draw_rect_fill(x, y, w, h, Color::from_hex(p.linha));
    draw::draw_rect_fill(x + 1, y + 1, w - 2, h - 2, Color::from_hex(p.cartao));
    let m = L / 2;
    for (cx, cy, dx, dy) in [(x, y, 0, 0), (x + w - m, y, m, 0), (x, y + h - m, 0, m), (x + w - m, y + h - m, m, m)] {
        draw::push_clip(cx, cy, m, m);
        por(Forma::Cartao, cx - dx, cy - dy, L, L, hexa(atras));
        draw::pop_clip();
    }
}

/// Caixas do FLTK → formas acima. A cor recebida é a do controle: nos botões, a do que está atrás deles.
pub fn instalar() {
    macro_rules! caixa { ($t:expr, $f:expr) => { app::set_frame_type_cb($t, |x, y, w, h, c| por($f, x, y, w, h, hexa(c)), 1, 1, 2, 2) } }
    macro_rules! campo { ($t:expr, $f:expr) => { app::set_frame_type_cb($t, |x, y, w, h, c| por($f, x, y, w, h, atras_de(c)), 7, 2, 14, 4) } }
    caixa!(BOTAO, Forma::Botao); caixa!(BOTAO_SOBRE, Forma::Sobre); caixa!(BOTAO_APERTADO, Forma::Apertado);
    caixa!(ACENTO, Forma::Acento); caixa!(ACENTO_SOBRE, Forma::AcentoSobre);
    caixa!(ABA_ATIVA, Forma::AbaAtiva); caixa!(ABA_SOBRE, Forma::AbaSobre); caixa!(SEGMENTO, Forma::Segmento); caixa!(BANDEJA, Forma::Bandeja);
    app::set_frame_type_cb(CELULA, |x, y, w, h, c| { draw::draw_rect_fill(x, y, w, h, c); draw::draw_rect_fill(x, y + h - 1, w, 1, Color::from_hex(tema::paleta().linha)); }, 4, 1, 8, 2);
    app::set_frame_type_cb(CELULA_FOCO, |x, y, w, h, _| { draw::draw_rect_fill(x, y, w, h, controle()); draw::draw_rect_fill(x, y + h - 2, w, 2, acento_forte()); }, 4, 1, 8, 2);
    campo!(CAMPO, Forma::Campo); campo!(CAMPO_FOCO, Forma::Foco);
    app::set_frame_type_cb(CARTAO, por_cartao, 1, 1, 2, 2);
    app::set_frame_type_cb(POLEGAR, |x, y, w, h, c| {
        let c = hexa(c);
        draw::draw_rect_fill(x, y, w, h, Color::from_hex(c));
        // as pontas com as setas são quadradas; o polegar é mais alto que largo
        if h > w + 2 { por(Forma::Polegar, x + (w - 6) / 2, y, 6, h, c); }
    }, 0, 0, 0, 0);
    app::set_frame_type_cb(MENU, |x, y, w, h, _| {
        let p = tema::paleta();
        draw::draw_rect_fill(x, y, w, h, Color::from_hex(p.linha_forte));
        draw::draw_rect_fill(x + 1, y + 1, w - 2, h - 2, Color::from_hex(p.controle));
    }, 4, 4, 8, 8);
    // no Windows, as letras do sistema; nos outros, as que o FLTK escolher
    if cfg!(windows) {
        Font::set_font(Font::Helvetica, " Segoe UI");
        Font::set_font(Font::HelveticaBold, " Segoe UI Semibold");
        Font::set_font(Font::Courier, " Consolas");
    }
    app::set_menu_linespacing(8);
    aplicar_cores();
}

/// Passa a paleta do tema para a tabela de cores do FLTK.
pub fn aplicar_cores() {
    GUARDADAS.with(|g| g.borrow_mut().clear());
    ICONES.with(|g| g.borrow_mut().clear());
    let p = tema::paleta();
    let rgb = |c: u32| ((c >> 16) as u8, (c >> 8) as u8, c as u8);
    for (cor, c) in [(fundo(), p.fundo), (cartao(), p.cartao), (controle(), p.controle), (tinta(), p.tinta), (mudo(), p.mudo), (acento_forte(), p.acento_forte), (acento_tinta(), p.acento_tinta), (acento_fundo(), p.acento_fundo), (sobre(), p.sobre), (no_fundo(), p.controle), (bandeja(), p.apertado), (linha(), p.linha)] {
        let (r, g, b) = rgb(c); app::set_color(cor, r, g, b);
    }
    // as cores padrão, que os diálogos e os menus usam
    let (r, g, b) = rgb(p.cartao); app::background(r, g, b);
    let (r, g, b) = rgb(p.controle); app::background2(r, g, b);
    let (r, g, b) = rgb(p.tinta); app::foreground(r, g, b);
    let (r, g, b) = rgb(p.acento_forte); app::set_selection_color(r, g, b);
}

/// Botão que muda de aparência com o ponteiro em cima. `atras` é a cor do que está atrás dele.
pub fn botao(b: &mut Button, repouso: FrameType, atras: Color) {
    b.set_color(atras);
    b.set_selection_color(atras);
    b.set_label_size(13);
    b.set_frame(repouso);
    b.set_down_frame(if repouso == ACENTO { ACENTO_SOBRE } else { BOTAO_APERTADO });
    b.set_label_color(if repouso == ACENTO { acento_tinta() } else { tinta() });
    b.handle(|b, ev| {
        let troca = |b: &mut Button, pares: &[(FrameType, FrameType)]| { if let Some(p) = pares.iter().find(|p| p.0 == b.frame()) { b.set_frame(p.1); b.redraw(); } };
        match ev {
            Event::Enter if b.active() => { troca(b, &[(BOTAO, BOTAO_SOBRE), (ACENTO, ACENTO_SOBRE), (FrameType::FlatBox, ABA_SOBRE)]); true }
            Event::Leave | Event::Hide => { troca(b, &[(BOTAO_SOBRE, BOTAO), (ACENTO_SOBRE, ACENTO), (ABA_SOBRE, FrameType::FlatBox)]); ev == Event::Leave }
            _ => false,
        }
    });
}

/// Aba ou opção de um grupo: `ativa` é a caixa da escolhida (`ABA_ATIVA` ou `SEGMENTO`).
pub fn alternar(b: &mut Button, ligado: bool, ativa: FrameType) {
    b.set_frame(if ligado { ativa } else { FrameType::FlatBox });
    b.set_down_frame(if ligado { ativa } else { ABA_SOBRE });
    b.set_label_color(if ligado { acento_forte() } else { tinta() });
    b.set_label_font(if ligado { Font::HelveticaBold } else { Font::Helvetica });
    b.redraw();
}

/// Campo do formulário, direto no fundo da janela, com a unidade dentro dele à direita e, enquanto vazio, a dica em cinza.
pub fn campo_com_unidade(i: &mut Input, unid: &str, dica: &str) {
    campo(i);
    i.set_color(no_fundo());
    if unid.is_empty() && dica.is_empty() { return; }
    let (u, dica) = (unid.replace('@', "@@"), dica.replace('@', "@@"));
    i.draw(move |i| {
        draw::set_font(Font::Helvetica, 12);
        let l = if u.is_empty() { 0 } else { draw::measure(&u, false).0 };
        if !dica.is_empty() && i.value().is_empty() {
            draw::set_draw_color(mudo());
            draw::push_clip(i.x() + 8, i.y() + 3, i.w() - l - 24, i.h() - 6);
            draw::draw_text2(&dica, i.x() + 10, i.y(), i.w() - 12, i.h(), Align::Left);
            draw::pop_clip();
        }
        if u.is_empty() { return; }
        let x = i.x() + i.w() - 9 - l;
        draw::draw_rect_fill(x - 4, i.y() + 3, l + 6, i.h() - 6, controle());
        draw::set_draw_color(mudo());
        draw::draw_text2(&u, x, i.y(), l, i.h(), Align::Left);
    });
}

/// Célula de tabela: sem caixa, com o número à direita enquanto não está sendo editado.
pub fn celula(i: &mut Input, mut ao_focar: impl FnMut() + 'static) {
    i.set_frame(CELULA);
    i.set_text_color(tinta());
    i.set_cursor_color(tinta());
    i.set_selection_color(acento_forte());
    i.handle(move |i, ev| {
        match ev { Event::Focus => { i.set_frame(CELULA_FOCO); i.redraw(); ao_focar(); } Event::Unfocus => { i.set_frame(CELULA); i.redraw(); } _ => {} }
        false
    });
    i.draw(|i| {
        if i.frame() != CELULA { return; }
        let (x, y, w, h) = (i.x(), i.y(), i.w(), i.h());
        draw::draw_rect_fill(x, y, w, h - 1, i.color());
        draw::set_font(i.text_font(), i.text_size());
        draw::set_draw_color(tinta());
        draw::push_clip(x, y, w, h);
        draw::draw_text2(&i.value(), x + 4, y, w - 8, h, Align::Right);
        draw::pop_clip();
    });
}

pub fn campo<W: InputExt + WidgetBase>(i: &mut W) {
    i.set_frame(CAMPO);
    i.set_color(controle());
    i.set_text_color(tinta());
    i.set_cursor_color(tinta());
    i.set_selection_color(acento_forte());
    i.handle(|i, ev| {
        match ev { Event::Focus => { i.set_frame(CAMPO_FOCO); i.redraw(); } Event::Unfocus => { i.set_frame(CAMPO); i.redraw(); } _ => {} }
        false
    });
}

pub fn lista(c: &mut Choice) {
    c.set_color(controle());
    c.set_text_color(tinta());
    c.set_selection_color(acento_forte());
    c.set_menu_frame(MENU);
    c.set_down_frame(FrameType::FlatBox); // linha escolhida do menu
    c.super_draw(false);
    c.draw(|c| {
        let (x, y, w, h) = (c.x(), c.y(), c.w(), c.h());
        let foco = app::focus().is_some_and(|f| f.as_widget_ptr() == c.as_widget_ptr());
        let cel = c.frame() == CELULA;
        if cel { fundo_da_celula(x, y, w, h, c.color(), foco); } else { por(if foco { Forma::Foco } else { Forma::Botao }, x, y, w, h, atras_de(c.color())); }
        let m = if cel { 4 } else { 10 };
        draw::set_font(c.text_font(), c.text_size());
        draw::set_draw_color(tinta());
        draw::push_clip(x + 2, y, w - 18 - m, h);
        draw::draw_text2(&c.choice().unwrap_or_default().replace('@', "@@"), x + m, y, w - 20 - m, h, Align::Left);
        draw::pop_clip();
        icone("abaixo", x + w - 10 - m, y + (h - 12) / 2, 12, mudo(), if cel { c.color() } else { controle() });
    });
}

/// Lista de seções de viga: o desenho ao lado do nome (ou sozinho, se o nome não couber), fechada e no menu.
pub fn lista_secoes(c: &mut Choice, ops: Vec<(String, String)>) {
    thread_local! { static NO_MENU: Vec<Option<RgbImage>> = (0..SECOES.len()).map(|i| {
        // cinza médio: aparece no claro, no escuro e na linha escolhida, sem refazer o menu ao trocar o tema
        let mut pm = Pixmap::new(66, 48)?;
        pm.fill_path(&poligono(i)?, &tinta_de(0x808890), FillRule::Winding, Transform::from_scale(3.0, 3.0), None);
        let mut im = RgbImage::new(pm.data(), 66, 48, ColorDepth::Rgba8).ok()?;
        im.scale(22, 16, false, true);
        Some(im)
    }).collect(); }
    for (i, (valor, _)) in ops.iter().enumerate() {
        // o menu guarda só o endereço da imagem: ela fica viva em NO_MENU até o programa fechar
        if let (Some(k), Some(mut m)) = (secao(valor), c.at(i as i32)) { NO_MENU.with(|v| if let Some(im) = &v[k] { m.add_image(Some(im.clone()), true); }); }
    }
    c.draw(move |c| {
        let (x, y, w, h) = (c.x(), c.y(), c.w(), c.h());
        let foco = app::focus().is_some_and(|f| f.as_widget_ptr() == c.as_widget_ptr());
        if c.frame() == CELULA {
            // na tabela, só o desenho e a seta, no meio da coluna
            fundo_da_celula(x, y, w, h, c.color(), foco);
            let a = x + (w - 30) / 2;
            if let Some(k) = ops.get(c.value().max(0) as usize).and_then(|o| secao(&o.0)) { por(Forma::Secao(k), a, y + h / 2 - 8, 16, 16, hexa(c.color())); }
            return icone("abaixo", a + 18, y + (h - 12) / 2, 12, mudo(), c.color());
        }
        let p = tema::paleta();
        por(if foco { Forma::Foco } else { Forma::Botao }, x, y, w, h, atras_de(c.color()));
        icone("abaixo", x + w - 20, y + (h - 12) / 2, 12, mudo(), controle());
        let Some((valor, nome)) = ops.get(c.value().max(0) as usize) else { return };
        if let Some(k) = secao(valor) { por(Forma::Secao(k), x + 7, y + h / 2 - 8, 16, 16, p.controle); }
        draw::set_font(c.text_font(), c.text_size());
        let cabe = w - 27 - 19;
        // "L, mesa em cima" vira "L" e "Retangular", "Retang.", antes de ficar só o desenho
        let curto = nome.split(',').next().unwrap_or(nome);
        if let Some(t) = [nome.as_str(), curto, if valor == "R" { "Retang." } else { curto }].into_iter().find(|t| draw::measure(t, false).0 <= cabe) {
            draw::set_draw_color(tinta());
            draw::draw_text2(t, x + 27, y, cabe, h, Align::Left);
        }
    });
}

/// Desenho da seção à esquerda do texto de um botão de escolha.
pub fn botao_secao(b: &mut Button, valor: &str) {
    let Some(k) = secao(valor) else { return };
    b.draw(move |b| {
        draw::set_font(b.label_font(), b.label_size());
        let x = b.x() + (b.w() - draw::measure(&b.label(), false).0) / 2 - 23;
        if x < b.x() + 3 { return; }
        let p = tema::paleta();
        let (f, atras) = match b.frame() { SEGMENTO => (Forma::SecaoAtiva(k), p.cartao), ABA_SOBRE => (Forma::Secao(k), p.sobre), _ => (Forma::Secao(k), p.apertado) };
        por(f, x, b.y() + b.h() / 2 - 8, 16, 16, atras);
    });
}

/// Botão com um desenho em cima do nome. `estado` devolve o SVG (44 × 32, tema claro) e se é a opção escolhida.
pub fn figura(b: &mut Button, estado: impl Fn() -> Option<(String, bool)> + 'static) {
    botao(b, BOTAO, fundo());
    b.super_draw(false);
    let feita: RefCell<Option<((String, u32, bool, u32), RgbImage)>> = RefCell::new(None);
    b.draw(move |b| {
        let Some((svg, ligada)) = estado() else { return };
        let (x, y, w, h) = (b.x(), b.y(), b.w(), b.h());
        let p = tema::paleta();
        let (forma, atras) = if ligada { (Forma::Escolhida, p.acento_fundo) } else if b.frame() == BOTAO_SOBRE { (Forma::Sobre, p.sobre) } else { (Forma::Botao, p.controle) };
        por(forma, x, y, w, h, p.fundo);
        let esc = app::screen_scale(0).max(1.0);
        let chave = (svg, p.acento, tema::escuro(), (esc * 100.0) as u32 ^ atras << 10);
        let mut feita = feita.borrow_mut();
        if feita.as_ref().map(|f| &f.0) != Some(&chave) {
            let com_fundo = chave.0.replacen("viewBox=\"0 0 44 32\">", &format!("viewBox=\"0 0 44 32\"><rect width=\"44\" height=\"32\" fill=\"rgb({},{},{})\"/>", atras >> 16, atras >> 8 & 255, atras & 255), 1);
            // o verde do desenho segue a cor de destaque
            let base = if tema::escuro() { tema::ESCURO } else { tema::CLARO };
            let com_fundo = if tema::escuro() { tema::escurecer(&com_fundo) } else { com_fundo.replace("#d5f0e6", &format!("#{:06x}", base.acento_fundo)) };
            let com_fundo = com_fundo.replace(&format!("#{:06x}", base.acento_fundo), &format!("#{:06x}", p.acento_fundo)).replace(&format!("#{:06x}", base.acento), &format!("#{:06x}", p.acento));
            *feita = fce_app::render::svg_para_imagem(&com_fundo, esc).ok().and_then(|im| {
                let mut r = RgbImage::new(&im.rgba, im.larg as i32, im.alt as i32, ColorDepth::Rgba8).ok()?;
                if esc > 1.0 { r.scale(44, 32, false, true); }
                Some((chave, r))
            });
        }
        if let Some((_, im)) = feita.as_mut() { im.draw(x + (w - 44) / 2, y + 5, 44, 32); }
        draw::set_font(if ligada { Font::HelveticaBold } else { Font::Helvetica }, 12);
        draw::set_draw_color(if ligada { acento_forte() } else { mudo() });
        draw::draw_text2(&b.label(), x, y + 37, w, h - 40, Align::Center);
        if app::visible_focus() && b.has_focus() { draw::draw_focus_rect(x + 3, y + 3, w - 6, h - 6); }
    });
}

/// Caixa de marcar; a cor do controle é a do que está atrás dele.
pub fn marca(k: &mut CheckButton, atras: Color) {
    k.set_color(atras);
    k.super_draw(false);
    k.draw(|k| {
        draw::draw_rect_fill(k.x(), k.y(), k.w(), k.h(), k.color());
        por(if k.is_checked() { Forma::Marca } else { Forma::SemMarca }, k.x() + 1, k.y() + (k.h() - 18) / 2, 18, 18, hexa(k.color()));
        draw::set_font(k.label_font(), k.label_size());
        draw::set_draw_color(tinta());
        draw::draw_text2(&k.label(), k.x() + 27, k.y(), k.w() - 27, k.h(), Align::Left | Align::Wrap);
    });
}

/// Menu da barra de cima: quem mostra o nome é a barra; aqui fica só o menu, que abre embaixo dele.
pub fn menu(m: &mut MenuButton) {
    m.set_color(fundo());
    m.set_text_color(tinta());
    m.set_selection_color(acento_forte());
    m.set_menu_frame(MENU);
    m.set_down_frame(FrameType::FlatBox); // linha escolhida do menu
    m.super_draw(false);
}

type ChaveIcone = (String, i32, u32, u32, u32);
thread_local! { static ICONES: RefCell<HashMap<ChaveIcone, RgbImage>> = RefCell::new(HashMap::new()); }

/// Ícone de uma cor só, no lado `t`, sobre a cor `atras`.
pub fn icone(nome: &str, x: i32, y: i32, t: i32, cor: Color, atras: Color) {
    let esc = app::screen_scale(0).max(1.0);
    let (c, a) = (hexa(cor), hexa(atras));
    let chave = (nome.to_string(), t, c, a, (esc * 100.0) as u32);
    ICONES.with(|g| {
        let mut g = g.borrow_mut();
        if g.len() > 200 { g.clear(); }
        if !g.contains_key(&chave) {
            let Ok(im) = render::svg_para_imagem(&icones::solto(nome, t as f64, &format!("#{c:06x}")), esc) else { return };
            let f = [a >> 16 & 255, a >> 8 & 255, a & 255];
            let rgb: Vec<u8> = im.rgba.chunks_exact(4).flat_map(|p| { let k = 255 - p[3] as u32; [0, 1, 2].map(|i| (p[i] as u32 + (f[i] * k + 127) / 255).min(255) as u8) }).collect();
            let Ok(mut r) = RgbImage::new(&rgb, im.larg as i32, im.alt as i32, ColorDepth::Rgb8) else { return };
            if esc > 1.0 { r.scale(t, t, false, true); }
            g.insert(chave.clone(), r);
        }
        if let Some(im) = g.get_mut(&chave) { im.draw(x, y, t, t); }
    });
}

fn fundo_da_celula(x: i32, y: i32, w: i32, h: i32, c: Color, foco: bool) {
    draw::draw_rect_fill(x, y, w, h, c);
    draw::draw_rect_fill(x, y + h - 1, w, 1, Color::from_hex(tema::paleta().linha));
    if foco { draw::draw_rect_fill(x, y + h - 2, w, 2, acento_forte()); }
}

/// Comando discreto do formulário: ícone e, se houver, o nome na cor de destaque. O fundo só aparece com o ponteiro em cima.
pub fn comando(b: &mut Button, nome: &'static str) {
    botao(b, FrameType::FlatBox, fundo());
    b.super_draw(false);
    b.draw(move |b| {
        let (x, y, w, h) = (b.x(), b.y(), b.w(), b.h());
        let p = tema::paleta();
        let sobre = b.frame() == ABA_SOBRE && b.active();
        draw::draw_rect_fill(x, y, w, h, fundo());
        if sobre { por(Forma::AbaSobre, x, y, w, h, p.fundo); }
        let atras = Color::from_hex(if sobre { p.sobre } else { p.fundo });
        let t = b.label();
        let cor = if !b.active() { Color::from_hex(p.linha_forte) } else if t.is_empty() { mudo() } else { acento_forte() };
        if t.is_empty() { return icone(nome, x + (w - 16) / 2, y + (h - 16) / 2, 16, cor, atras); }
        let recuo = if nome.is_empty() { 4 } else { icone(nome, x + 4, y + (h - 14) / 2, 14, cor, atras); 22 };
        draw::set_font(Font::HelveticaBold, 12);
        draw::set_draw_color(cor);
        draw::draw_text2(&t, x + recuo, y, w - recuo, h, Align::Left);
    });
}
/// Opção de uma lista que fica aberta.
pub fn item_de_lista(b: &mut Button) {
    botao(b, FrameType::FlatBox, fundo());
    b.super_draw(false);
    b.draw(move |b| {
        let (x, y, w, h) = (b.x(), b.y(), b.w(), b.h());
        let (p, on) = (tema::paleta(), b.label_font() == Font::HelveticaBold);
        draw::draw_rect_fill(x, y, w, h, fundo());
        if on { por(Forma::Escolhida, x, y, w, h, p.fundo); } else if b.frame() == ABA_SOBRE { por(Forma::AbaSobre, x, y, w, h, p.fundo); }
        draw::set_font(b.label_font(), 13);
        draw::set_draw_color(if on { acento_forte() } else { tinta() });
        draw::draw_text2(&b.label(), x + 10, y, w - 14, h, Align::Left | Align::Clip);
    });
}
pub fn escolher_item(b: &mut Button, sim: bool) { b.set_label_font(if sim { Font::HelveticaBold } else { Font::Helvetica }); b.redraw(); }

/// Laje em planta: borda engastada em traço grosso, apoiada em traço fino e livre em tracejado. `b`: esquerda, direita, inferior e superior.
pub fn laje(x: i32, y: i32, w: i32, h: i32, b: [char; 4]) {
    draw::draw_rect_fill(x, y, w, h, fundo());
    let (lw, lh) = (w - 12, h - 12);
    let (x, y) = (x + 6, y + 6);
    draw::draw_rect_fill(x, y, lw, lh, acento_fundo());
    draw::set_draw_color(tinta());
    for (t, [x1, y1, x2, y2]) in b.into_iter().zip([[x, y, x, y + lh], [x + lw, y, x + lw, y + lh], [x, y + lh, x + lw, y + lh], [x, y, x + lw, y]]) {
        let (estilo, esp) = match t { 'E' => (draw::LineStyle::Solid, 4), 'L' => (draw::LineStyle::Dash, 1), _ => (draw::LineStyle::Solid, 1) };
        draw::set_line_style(estilo, esp);
        draw::draw_line(x1, y1, x2, y2);
    }
    draw::set_line_style(draw::LineStyle::Solid, 0);
}

/// Largura do comando com nome.
pub fn larg_comando(t: &str) -> i32 { draw::set_font(Font::HelveticaBold, 12); draw::measure(t, false).0 + 27 }

/// Linha de uma seção que abre e fecha: título, o que tem dentro e a seta. `estado` devolve se está aberta e o resumo.
pub fn dobra(b: &mut Button, estado: impl Fn() -> Option<(bool, String)> + 'static) {
    botao(b, FrameType::FlatBox, fundo());
    b.super_draw(false);
    b.draw(move |b| {
        let (x, y, w, h) = (b.x(), b.y(), b.w(), b.h());
        let p = tema::paleta();
        let sobre = b.frame() == ABA_SOBRE;
        let atras = Color::from_hex(if sobre { p.sobre } else { p.fundo });
        draw::draw_rect_fill(x, y, w, h, atras);
        draw::draw_rect_fill(x, y, w, 1, Color::from_hex(p.linha));
        let Some((aberta, resumo)) = estado() else { return };
        draw::set_font(Font::HelveticaBold, 13);
        draw::set_draw_color(tinta());
        let t = b.label();
        draw::draw_text2(&t, x, y, w - 20, h, Align::Left);
        let livre = w - draw::measure(&t, false).0 - 34;
        icone(if aberta { "abaixo" } else { "adiante" }, x + w - 16, y + (h - 14) / 2, 14, mudo(), atras);
        if aberta { return; }
        draw::set_font(Font::Helvetica, 13);
        draw::set_draw_color(mudo());
        // o resumo cede: some se não couber
        if draw::measure(&resumo, false).0 <= livre { draw::draw_text2(&resumo, x, y, w - 22, h, Align::Right); }
    });
}

/// Barra de rolagem fina: trilho da cor do que está atrás e polegar arredondado.
pub fn rolagem(s: &mut Scrollbar, atras: Color) {
    s.set_frame(FrameType::FlatBox);
    s.set_color(atras);
    s.set_selection_color(atras);
    s.set_slider_frame(POLEGAR);
    s.set_label_color(mudo());
}
