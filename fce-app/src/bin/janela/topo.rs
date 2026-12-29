//! Barra de cima: arquivo e projeto à esquerda, os módulos de cálculo no centro, unidades, dicionário e ajustes à direita.
//! É uma imagem só. Os menus abrem embaixo do item.
use fltk::{app, draw, enums::{ColorDepth, Event, Key}, image::RgbImage, prelude::*, widget::Widget};
use fce_app::{fontes, icones, render, tema};
use std::{cell::RefCell, rc::Rc};

pub const ALT: i32 = 56;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item { Arquivo, Exportar, Unidade, Calculadora, Ajustes, Grupo(usize) }

/// O que a barra mostra e o que o ponteiro está tocando.
#[derive(Clone, PartialEq, Default)]
struct Cena { ativo: usize, kgf: bool, sobre: Option<usize>, larg: i32, escuro: bool, esc: u32, foco: bool }

struct Lugar { item: Item, x: i32, w: i32 }
struct Dentro { grupos: Vec<String>, cena: Cena, imagem: Option<render::Imagem>, lugares: Vec<Lugar>, curto: bool }

#[derive(Clone)]
pub struct Topo { pub w: Widget, d: Rc<RefCell<Dentro>> }

fn lado(nome: &str) -> bool { matches!(nome, "Projeto" | "Dicionário") }

impl Dentro {
    fn nome(&self, i: Item) -> &str { match i { Item::Arquivo => "Arquivo", Item::Exportar => "Exportar", Item::Unidade => if self.cena.kgf { "kgf" } else { "kN" }, Item::Calculadora => "Calculadora (F9)", Item::Ajustes => "Ajustes", Item::Grupo(g) => &self.grupos[g] } }
    fn grupo(&self, nome: &str) -> Option<Item> { self.grupos.iter().position(|g| g == nome).map(Item::Grupo) }

    /// Reparte a largura: os módulos no centro da janela e os outros encostados nas margens, só com o ícone se faltar lugar.
    fn arrumar(&mut self) {
        let w = self.cena.larg;
        let f = &fontes::fontes().ui;
        let meio: Vec<Item> = (0..self.grupos.len()).filter(|g| !lado(&self.grupos[*g])).map(Item::Grupo).collect();
        let esq: Vec<Item> = [Some(Item::Arquivo), Some(Item::Exportar), self.grupo("Projeto")].into_iter().flatten().collect();
        let dir: Vec<Item> = [Some(Item::Unidade), Some(Item::Calculadora), self.grupo("Dicionário"), Some(Item::Ajustes)].into_iter().flatten().collect();
        // "kgf" e "kN" ocupam o mesmo lugar, para nada andar ao trocar
        let larg = |d: &Dentro, i: Item, curto: bool| match i { Item::Unidade => 58, Item::Calculadora => 40, _ if curto => if matches!(i, Item::Grupo(_) | Item::Ajustes) { 40 } else { 52 }, _ => f.largura(d.nome(i), 13.0).ceil() as i32 + if matches!(i, Item::Grupo(_) | Item::Ajustes) { 46 } else { 60 } };
        let soma = |d: &Dentro, l: &[Item], curto: bool| l.iter().map(|i| larg(d, *i, curto)).sum::<i32>();
        let n = meio.len() as i32;
        let maior = soma(self, &esq, false).max(soma(self, &dir, false));
        self.curto = 2 * (maior + 14) + n * 112 > w;
        let lados = 2 * (soma(self, &esq, self.curto).max(soma(self, &dir, self.curto)) + 14);
        let lm = ((w - lados) / n).clamp(100, 120);
        let mut l = Vec::new();
        let x = (w - lm * n) / 2;
        for (k, i) in meio.iter().enumerate() { l.push(Lugar { item: *i, x: x + lm * k as i32, w: lm }); }
        // cada lado se espalha até a coluna do centro, sem passar dela
        let faixa = ((w / 4).clamp(320, 420)).min(x) - 10;
        for (lista, x0) in [(&esq, 10), (&dir, w - faixa)] {
            let sobra = (faixa - soma(self, lista, self.curto)).max(0);
            let vao = (sobra / (lista.len() as i32 - 1)).min(40);
            let mut x = if x0 == 10 { 10 } else { w - 10 - soma(self, lista, self.curto) - vao * (lista.len() as i32 - 1) };
            for i in lista { let lw = larg(self, *i, self.curto); l.push(Lugar { item: *i, x, w: lw }); x += lw + vao; }
        }
        self.lugares = l;
    }

    fn svg(&self) -> String {
        let p = tema::paleta();
        let hx = |c: u32| format!("#{c:06x}");
        let f = fontes::fontes();
        let (tinta, mudo) = (hx(p.tinta), hx(p.mudo));
        let veu = if tema::escuro() { "#ffffff" } else { "#000000" };
        let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{ALT}\" viewBox=\"0 0 {0} {ALT}\">", self.cena.larg);
        for (k, l) in self.lugares.iter().enumerate() {
            let nome = self.nome(l.item);
            let (x, w) = (l.x as f64, l.w as f64);
            let ativo = l.item == Item::Grupo(self.cena.ativo);
            if self.cena.sobre == Some(k) { s += &format!("<rect x=\"{x}\" y=\"8\" width=\"{w}\" height=\"38\" rx=\"4\" fill=\"{veu}\" fill-opacity=\"0.05\"/>"); }
            if ativo && self.cena.foco { s += &format!("<rect x=\"{}\" y=\"9\" width=\"{}\" height=\"36\" rx=\"4\" fill=\"none\" stroke=\"{tinta}\" stroke-width=\"1.5\"/>", x + 1.0, w - 2.0); }
            let central = matches!(l.item, Item::Grupo(g) if !lado(&self.grupos[g]));
            let menu = matches!(l.item, Item::Arquivo | Item::Exportar | Item::Unidade);
            let icone = match l.item { Item::Arquivo => "arquivo", Item::Exportar => "exportar", Item::Unidade => "", Item::Calculadora => "calculadora", Item::Ajustes => "ajustes", Item::Grupo(g) => icones::do_grupo(&self.grupos[g]) };
            let (ti, tam) = if central { (26.0, 13.5) } else if icone.is_empty() { (0.0, 13.0) } else { (20.0, 13.0) };
            let texto = if l.item == Item::Calculadora || self.curto && !central && l.item != Item::Unidade { "" } else { nome };
            let letra = if ativo { &f.ui_negrito } else { &f.ui };
            // o lugar é o do nome em negrito, para nada andar ao trocar de aba
            let lt = if texto.is_empty() { 0.0 } else { f.ui_negrito.largura(texto, tam) };
            let vao = if ti > 0.0 && lt > 0.0 { if central { 8.0 } else { 6.0 } } else { 0.0 };
            let mut a = x + (w - ti - vao - lt - if menu { 16.0 } else { 0.0 }) / 2.0;
            if !icone.is_empty() { s += &icones::em(icone, a, 28.0 - ti / 2.0, ti, &tinta); a += ti + vao; }
            if !texto.is_empty() {
                s += &format!("<text x=\"{a:.1}\" y=\"{:.1}\" font-family=\"'{}', sans-serif\" font-size=\"{tam}\"{} fill=\"{tinta}\">{}</text>", 28.0 + tam * 0.35, letra.familia, if ativo { " font-weight=\"bold\"" } else { "" }, fontes::esc(texto));
                a += lt;
            }
            if menu { s += &icones::em("abaixo", a + 4.0, 22.5, 12.0, &mudo); }
            if ativo { s += &format!("<rect x=\"{:.1}\" y=\"47\" width=\"24\" height=\"3\" rx=\"1.5\" fill=\"{}\"/>", x + w / 2.0 - 12.0, hx(p.acento_forte)); }
        }
        s + "</svg>"
    }
}

impl Topo {
    /// `escolher` recebe o item e onde ele fica (x e largura), para os menus.
    pub fn novo(grupos: Vec<String>, escolher: impl Fn(Item, i32, i32) + 'static) -> Topo {
        let d = Rc::new(RefCell::new(Dentro { grupos, cena: Cena::default(), imagem: None, lugares: vec![], curto: false }));
        let mut w = Widget::new(0, 0, 100, ALT, None);
        {
            let d = d.clone();
            w.draw(move |w| {
                let esc = app::screen_scale(0).max(1.0);
                let mut d = d.borrow_mut();
                let foco = app::visible_focus() && app::focus().is_some_and(|f| f.as_widget_ptr() == w.as_widget_ptr());
                let cena = Cena { larg: w.w(), escuro: tema::escuro(), esc: (esc * 100.0) as u32, foco, ..d.cena.clone() };
                if d.cena != cena || d.imagem.is_none() { d.cena = cena; d.arrumar(); d.imagem = render::svg_para_imagem(&d.svg(), esc).ok(); }
                let Some(im) = &d.imagem else { return };
                // sobre a cor de fundo; com Mica, `tema::vidro` a tira depois
                let c = tema::paleta().fundo;
                let atras = [c >> 16 & 255, c >> 8 & 255, c & 255];
                let rgb: Vec<u8> = im.rgba.chunks_exact(4).flat_map(|p| { let k = 255 - p[3] as u32; [0, 1, 2].map(|i| (p[i] as u32 + (atras[i] * k + 127) / 255).min(255) as u8) }).collect();
                draw::draw_rect_fill(w.x(), w.y(), w.w(), w.h(), super::pele::fundo());
                if let Ok(mut r) = RgbImage::new(&rgb, im.larg as i32, im.alt as i32, ColorDepth::Rgb8) {
                    if (esc - 1.0).abs() > 0.01 { r.scale(w.w(), w.h(), false, true); }
                    r.draw(w.x(), w.y(), w.w(), w.h());
                }
            });
        }
        {
            let d = d.clone();
            w.handle(move |w, ev| {
                let item = || { let x = app::event_x() - w.x(); d.borrow().lugares.iter().position(|l| x >= l.x && x < l.x + l.w) };
                let toca = |w: &mut Widget, s: Option<usize>| {
                    if d.borrow().cena.sobre == s { return; }
                    let dica = { let mut d = d.borrow_mut(); d.cena.sobre = s; d.imagem = None; s.filter(|s| d.curto || d.lugares[*s].item == Item::Calculadora).map(|s| d.nome(d.lugares[s].item).to_string()).unwrap_or_default() };
                    w.set_tooltip(&dica);
                    w.redraw();
                };
                match ev {
                    Event::Enter | Event::Move => { let i = item(); toca(w, i); true }
                    Event::Leave => { toca(w, None); true }
                    Event::Push => {
                        let Some(l) = item().map(|i| { let d = d.borrow(); (d.lugares[i].item, d.lugares[i].x, d.lugares[i].w) }) else { return true };
                        escolher(l.0, l.1, l.2);
                        true
                    }
                    Event::Focus | Event::Unfocus => { w.redraw(); true }
                    Event::KeyDown => {
                        // setas: o vizinho na ordem em que aparece na tela
                        let passo = match app::event_key() { Key::Left => -1i32, Key::Right => 1, _ => return false };
                        let alvo = {
                            let d = d.borrow();
                            let mut g: Vec<(i32, Item)> = d.lugares.iter().filter(|l| matches!(l.item, Item::Grupo(_))).map(|l| (l.x, l.item)).collect();
                            g.sort_by_key(|g| g.0);
                            let k = g.iter().position(|g| g.1 == Item::Grupo(d.cena.ativo)).unwrap_or(0) as i32 + passo;
                            g.get(k.max(0) as usize).filter(|_| k >= 0).map(|g| g.1)
                        };
                        if let Some(i) = alvo { escolher(i, 0, 0); }
                        true
                    }
                    _ => false,
                }
            });
        }
        Topo { w, d }
    }

    pub fn marcar(&self, grupo: usize, kgf: bool) { { let mut d = self.d.borrow_mut(); d.cena.ativo = grupo; d.cena.kgf = kgf; d.imagem = None; } self.w.clone().redraw(); }
    pub fn repintar(&self) { self.d.borrow_mut().imagem = None; self.w.clone().redraw(); }
}
