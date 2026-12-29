//! Aba "Vista 3D": o quadro que gira com o ponteiro, os botões de vista e as camadas. A cena vem de `fce_app::cena3d`.
use super::pele;
use fltk::{app, button::{Button, CheckButton}, draw, enums::{Align, ColorDepth, Cursor, Event, Font, FrameType}, frame::Frame, image::RgbImage, menu::Choice, prelude::*, widget::Widget};
use fce_app::{cena3d::{self, Camera, Pedido}, fontes, render::Imagem, tema};
use serde_json::Value;
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc};

const VISTAS: [(&str, &str); 6] = [("iso", "Isométrica"), ("planta", "Planta"), ("frente", "Frente"), ("lado", "Lado"), ("menos", "–"), ("mais", "+")];
const MAPAS: [(&str, &str); 4] = [("off", "Barras: cor única"), ("M", "Barras: cor por Md/MRd"), ("N", "Barras: cor por ν"), ("L", "Barras: cor por λ/90")];

const VAOS: [&str; 11] = ["off", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// O que se escolheu em cada módulo: volta igual ao trocar de aba.
#[derive(Clone)]
struct Escolha { cam: Camera, sem: Vec<String>, mapa: &'static str }

#[derive(Default)]
struct Dados { modulo: String, r: Value, ent: Value, kgf: bool, escolhas: HashMap<String, Escolha>, pronta: Option<(RgbImage, i32, i32)>, ponto: (i32, i32) }

impl Dados {
    fn escolha(&mut self) -> &mut Escolha {
        let m = self.modulo.clone();
        self.escolhas.entry(m.clone()).or_insert_with(|| Escolha { cam: Camera::vista(&m, "iso"), sem: vec![], mapa: "off" })
    }
    fn cena(&mut self, w: i32, h: i32) -> cena3d::Desenho {
        let e = self.escolha().clone();
        let ped = Pedido { cam: e.cam, larg: w as f64, alt: h as f64, kgf: self.kgf, sem: &e.sem, mapa: e.mapa, medir: &|t| fontes::fontes().ui_negrito.largura(t, 11.0) };
        cena3d::desenhar(&self.modulo, &self.r, &self.ent, &ped)
    }
}

#[derive(Clone)]
pub struct Vista { d: Rc<RefCell<Dados>>, quadro: Frame, nota: Frame, titulo: Frame, faixa: Frame, vistas: Vec<Button>, camadas: Vec<CheckButton>, mapa: Choice, area: Rc<Cell<([i32; 4], Option<[i32; 4]>)>> }

impl Vista {
    pub fn nova() -> Vista {
        let d = Rc::new(RefCell::new(Dados::default()));
        let mut quadro = Frame::default();
        let mut nota = Frame::default();
        nota.set_align(Align::Left | Align::Inside | Align::Wrap | Align::Top);
        nota.set_label_size(12);
        nota.set_frame(FrameType::FlatBox);
        nota.set_color(pele::cartao());
        nota.set_label_color(pele::mudo());
        {
            let d = d.clone();
            quadro.draw(move |q| {
                let Ok(mut d) = d.try_borrow_mut() else { return };
                let (w, h) = (q.w(), q.h());
                if !matches!(d.pronta, Some((_, a, b)) if (a, b) == (w, h)) {
                    let esc = app::screen_scale(0).max(1.0);
                    let cena = d.cena(w, h);
                    d.pronta = cena3d::pintar(&cena, w as f64, h as f64, esc, tema::paleta().cartao)
                        .and_then(|i| RgbImage::new(&i.rgba, i.larg as i32, i.alt as i32, ColorDepth::Rgba8).ok())
                        .map(|mut i| { i.scale(w, h, false, true); (i, w, h) });
                }
                if let Some((i, ..)) = &mut d.pronta { i.draw(q.x(), q.y(), w, h); }
            });
        }
        {
            let d = d.clone();
            quadro.handle(move |q, ev| {
                let p = app::event_coords();
                let muda = |f: &dyn Fn(&mut Escolha, &str)| { let mut d = d.borrow_mut(); let m = d.modulo.clone(); f(d.escolha(), &m); d.pronta = None; };
                match ev {
                    Event::Enter => { draw::set_cursor(Cursor::Hand); true }
                    Event::Leave => { draw::set_cursor(Cursor::Default); true }
                    Event::Push => { d.borrow_mut().ponto = p; true }
                    Event::Drag => {
                        let a = std::mem::replace(&mut d.borrow_mut().ponto, p);
                        muda(&|e, _| e.cam.girar((p.0 - a.0) as f64, (p.1 - a.1) as f64));
                        q.redraw();
                        true
                    }
                    Event::MouseWheel => {
                        let dy = app::event_dy_value();
                        if dy != 0 { muda(&|e, m| e.cam.aproximar(m, dy < 0)); q.redraw(); }
                        true
                    }
                    _ => false,
                }
            });
        }
        let mut titulo = Frame::default().with_label("Mostrar");
        titulo.set_align(Align::Left | Align::Inside);
        titulo.set_label_font(Font::HelveticaBold);
        titulo.set_label_size(14);
        let mut faixa = Frame::default();
        faixa.set_frame(pele::BANDEJA);
        faixa.set_color(pele::cartao());
        let vistas = VISTAS.iter().map(|(id, nome)| {
            let mut b = Button::default().with_label(nome);
            if nome.chars().count() > 1 { pele::botao(&mut b, FrameType::FlatBox, pele::bandeja()); } else { pele::botao(&mut b, pele::BOTAO, pele::cartao()); }
            let (d, mut q) = (d.clone(), quadro.clone());
            b.set_callback(move |_| {
                { let mut d = d.borrow_mut(); let m = d.modulo.clone(); let e = d.escolha(); match *id { "mais" => e.cam.aproximar(&m, true), "menos" => e.cam.aproximar(&m, false), v => e.cam = Camera::vista(&m, v) } d.pronta = None; }
                q.redraw();
            });
            b
        }).collect();
        let mut v = Vista { d: d.clone(), quadro: quadro.clone(), nota: nota.clone(), titulo, faixa, vistas, camadas: vec![], mapa: Choice::default(), area: Rc::default() };
        for i in 0..8 {
            let mut k = CheckButton::default();
            pele::marca(&mut k, pele::cartao());
            k.set_label_size(13);
            let v2 = v.clone();
            k.set_callback(move |k| {
                {
                    let mut d = v2.d.borrow_mut();
                    let Some((id, _)) = cena3d::camadas(&d.modulo).get(i) else { return };
                    let liga = k.is_checked();
                    let e = d.escolha();
                    e.sem.retain(|x| x != id);
                    if !liga { e.sem.push(id.to_string()); }
                }
                v2.refazer();
            });
            v.camadas.push(k);
        }
        pele::lista(&mut v.mapa);
        let v2 = v.clone();
        v.mapa.set_callback(move |c| { { let mut d = v2.d.borrow_mut(); let i = c.value().max(0) as usize; let viga = d.modulo == "viga"; d.escolha().mapa = if viga { VAOS[i.min(10)] } else { MAPAS[i.min(3)].0 }; } v2.refazer(); });
        v
    }

    fn todos(&self) -> Vec<Widget> {
        let mut t: Vec<Widget> = vec![self.titulo.as_base_widget(), self.faixa.as_base_widget(), self.quadro.as_base_widget(), self.nota.as_base_widget(), self.mapa.as_base_widget()];
        t.extend(self.vistas.iter().map(|b| b.as_base_widget()));
        t.extend(self.camadas.iter().map(|b| b.as_base_widget()));
        t
    }
    /// Põe a aba na área dada; `mostra` falso esconde tudo.
    pub fn arrumar(&self, area: [i32; 4], lado: Option<[i32; 4]>, mostra: bool) {
        let [x, y, w, h] = area;
        self.area.set((area, lado));
        if !mostra { for mut t in self.todos() { t.hide(); } return; }
        let (modulo, e, nv) = {
            let mut d = self.d.borrow_mut();
            let nv = d.ent["vaos"].as_array().map_or(0, |v| v.len());
            // o vão escolhido foi apagado: volta à viga inteira
            if d.modulo == "viga" && d.escolha().mapa.parse::<usize>().is_ok_and(|i| i >= nv) { d.escolha().mapa = "off"; }
            (d.modulo.clone(), d.escolha().clone(), nv)
        };
        // vistas no pé, no meio; aproximar e afastar ao lado
        let lv = (w - 92).min(400);
        let xv = x + (w - lv) / 2;
        let bs: Vec<Widget> = self.vistas[..4].iter().map(|b| b.as_base_widget()).collect();
        super::segmentos(&self.faixa.as_base_widget(), &bs, xv, y + h - 40, lv);
        for (k, b) in self.vistas[4..].iter().enumerate() { let mut b = b.clone(); b.resize(xv + lv + 8 + 36 * k as i32 - if lv < 400 { 6 } else { 0 }, y + h - 39, 32, 32); b.show(); }
        let atras = if lado.is_some() { pele::fundo() } else { pele::cartao() };
        let mut m = self.mapa.clone();
        m.set_color(if lado.is_some() { pele::no_fundo() } else { pele::controle() });
        let nomes: Vec<String> = match modulo.as_str() { "pil" => MAPAS.iter().map(|q| q.1.replace('/', "\\/")).collect(), "viga" => std::iter::once("Viga inteira".to_string()).chain((1..=nv.min(10)).map(|i| format!("Só V{i}"))).collect(), _ => vec![] };
        if !nomes.is_empty() {
            m.clear();
            for x in &nomes { m.add_choice(x); }
            m.set_value(if modulo == "viga" { VAOS.iter().position(|q| *q == e.mapa) } else { MAPAS.iter().position(|q| q.0 == e.mapa) }.unwrap_or(0) as i32);
            m.show();
        } else { m.hide(); }
        let mut titulo = self.titulo.clone();
        let mut yy = y;
        let (mut lx, mut ly) = (x, y);
        if let Some([bx, by, bw, _]) = lado {
            titulo.resize(bx - 3, by, bw, 24);
            titulo.show();
            ly = by + 30;
            if m.visible() { m.resize(bx, ly, bw, 32); ly += 42; }
        } else {
            titulo.hide();
            if m.visible() { m.resize(x, y, 186, 30); lx += 198; }
        }
        for (i, k) in self.camadas.iter().enumerate() {
            let mut k = k.clone();
            let Some((id, nome)) = cena3d::camadas(&modulo).get(i) else { k.hide(); continue };
            k.set_label(nome);
            k.set_color(atras);
            k.set_checked(!e.sem.iter().any(|s| s == id));
            if let Some([bx, _, bw, _]) = lado {
                k.resize(bx, ly, bw, 28);
                ly += 30;
            } else {
                let lw = super::larg_texto(nome, 13.0) + 40;
                if lx + lw > x + w { lx = x; ly += 28; }
                k.resize(lx, ly + 2, lw, 26);
                lx += lw + 4;
                yy = ly + 32;
            }
            k.show();
        }
        // a nota da laje é longa quando nem todas as barras cabem no desenho; o quadro cede a altura
        let nota = self.d.borrow_mut().cena(w, h).nota;
        let hn = (super::altura_texto(&nota, w, 12) + 4).clamp(19, (h / 3).max(19));
        let (mut q, mut n) = (self.quadro.clone(), self.nota.clone());
        n.set_label(&nota);
        q.resize(x, yy, w, (y + h - 48 - hn - 6 - yy).max(120));
        n.resize(x, y + h - 48 - hn, w, hn);
        q.show();
        n.show();
        self.d.borrow_mut().pronta = None;
        q.redraw();
        n.redraw();
    }
    /// Troca o que está sendo mostrado.
    pub fn definir(&self, modulo: &str, r: &Value, ent: &Value, kgf: bool) {
        let mut d = self.d.borrow_mut();
        d.modulo = modulo.into(); d.r = r.clone(); d.ent = ent.clone(); d.kgf = kgf;
    }
    pub fn refazer(&self) { let (a, l) = self.area.get(); self.arrumar(a, l, true); }
    /// A vista atual como imagem, para salvar.
    pub fn imagem(&self) -> Option<Imagem> {
        let (w, h) = (self.quadro.w(), self.quadro.h());
        let c = self.d.borrow_mut().cena(w, h);
        cena3d::pintar(&c, w as f64, h as f64, 2.0, cena3d::FUNDO)
    }
    pub fn tracos(&self) -> usize { let (w, h) = (self.quadro.w(), self.quadro.h()); self.d.borrow_mut().cena(w, h).tracos.len() }
    pub fn vista(&self, i: usize) { self.vistas[i].clone().do_callback(); }
}
