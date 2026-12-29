//! Calculadora: janela pequena que fica aberta ao lado da principal. A conta é digitada ou montada nas teclas; o resultado aparece
//! enquanto se digita. A conta em si está em `fce_app::calculadora`.
use super::{dialogo, pele};
use fltk::{app, browser::SelectBrowser, button::Button, draw, enums::*, frame::Frame, group::Group, input::Input, prelude::*, window::Window};
use fce_app::calculadora::{apagar_de, continua, Fita};
use std::{cell::{Cell, RefCell}, rc::Rc};

const LARG: i32 = 336;
const MARGEM: i32 = 16;
const TECLA: i32 = 34;
const VAO: i32 = 6;
const LISTA: i32 = 92;

/// Rótulo e o que a tecla escreve; vazio: a tecla faz outra coisa (ver `apertar`).
const TECLAS: [[(&str, &str); 5]; 7] = [
    [("sen", "sen("), ("cos", "cos("), ("tan", "tan("), ("ln", "ln("), ("Inv", "")],
    [("√", "√("), ("x²", "²"), ("xʸ", "^"), ("log", "log("), ("π", "π")],
    [("(", "("), (")", ")"), ("!", "!"), ("%", "%"), ("C", "")],
    [("7", "7"), ("8", "8"), ("9", "9"), ("÷", "÷"), ("⌫", "")],
    [("4", "4"), ("5", "5"), ("6", "6"), ("×", "×"), ("1/x", "^(−1)")],
    [("1", "1"), ("2", "2"), ("3", "3"), ("−", "−"), ("Ans", "Ans")],
    [("0", "0"), (",", ","), ("±", ""), ("+", "+"), ("=", "")],
];
/// Com "Inv" ligado, estas teclas trocam de função.
const INVERSAS: [(&str, &str, &str); 5] = [("sen", "asen", "asen("), ("cos", "acos", "acos("), ("tan", "atan", "atan("), ("ln", "eˣ", "exp("), ("log", "10ˣ", "10^(")];

#[derive(Clone)]
pub struct Calculadora {
    j: Window,
    conta: Input,
    saida: Frame,
    lista: SelectBrowser,
    medida: [Button; 2],
    teclas: Rc<Vec<(Button, &'static str, &'static str)>>,
    fita: Rc<RefCell<Fita>>,
    inversa: Rc<Cell<bool>>,
    /// O campo mostra o resultado da última conta: um número começa outra, um sinal continua.
    feita: Rc<Cell<bool>>,
}

impl Calculadora {
    /// Cria a janela ao lado direito da `mae`, ainda escondida.
    pub fn nova(mae: &Window) -> Calculadora {
        Group::set_current(None::<&Group>);
        let util = LARG - 2 * MARGEM;
        let y_teclas = 12 + LISTA + 8 + 36 + 40 + 34 + 12;
        let alt = y_teclas + TECLAS.len() as i32 * (TECLA + VAO) - VAO + MARGEM;
        let mut j = Window::default().with_size(LARG, alt).with_label("Calculadora");
        j.set_pos((mae.x() + mae.w() - LARG - 24).max(0), (mae.y() + 80).max(0));
        j.set_color(pele::fundo());
        let mut lista = SelectBrowser::new(MARGEM, 12, util, LISTA, None);
        lista.set_frame(FrameType::FlatBox);
        lista.set_color(pele::fundo());
        lista.set_selection_color(pele::acento_forte());
        lista.set_text_size(13);
        lista.set_scrollbar_size(12);
        lista.set_tooltip("Clique para trazer o resultado.");
        let y = 12 + LISTA + 8;
        let mut conta = Input::new(MARGEM, y, util, 36, None);
        pele::campo(&mut conta);
        conta.set_color(pele::no_fundo());
        conta.set_text_size(16);
        conta.set_trigger(CallbackTrigger::Changed);
        let mut saida = Frame::new(MARGEM, y + 36, util, 40, None).with_align(Align::Right | Align::Inside | Align::Clip);
        saida.set_label_font(Font::HelveticaBold);
        let y = y + 36 + 40;
        let mut bandeja = Frame::new(MARGEM, y, util, 34, None);
        bandeja.set_frame(pele::BANDEJA);
        bandeja.set_color(pele::fundo());
        let lm = (util - 8) / 2;
        let medida = [("Graus", 0), ("Radianos", 1)].map(|(t, k)| {
            let mut b = Button::new(MARGEM + 3 + k * (lm + 2), y + 3, lm, 28, None).with_label(t);
            pele::botao(&mut b, FrameType::FlatBox, pele::bandeja());
            b.clear_visible_focus();
            b
        });
        let lt = (util - 4 * VAO) / 5;
        let mut teclas = Vec::new();
        for (r, linha) in TECLAS.iter().enumerate() {
            for (c, (nome, texto)) in linha.iter().enumerate() {
                let mut b = Button::new(MARGEM + c as i32 * (lt + VAO), y_teclas + r as i32 * (TECLA + VAO), lt, TECLA, None).with_label(nome);
                pele::botao(&mut b, if *nome == "=" { pele::ACENTO } else { pele::BOTAO }, pele::fundo());
                if r > 2 && c < 3 || *nome == "=" { b.set_label_font(Font::HelveticaBold); }
                b.clear_visible_focus();
                match *nome { "C" => b.set_tooltip("Limpar"), "⌫" => b.set_tooltip("Apagar"), "Inv" => b.set_tooltip("Funções inversas"), "Ans" => b.set_tooltip("Último resultado"), _ => {} }
                teclas.push((b, *nome, *texto));
            }
        }
        j.end();
        j.make_modal(false);   // fica na frente da principal, sem travá-la
        let c = Calculadora { j, conta, saida, lista, medida, teclas: Rc::new(teclas), fita: Default::default(), inversa: Default::default(), feita: Default::default() };
        c.ligar();
        c.medir_em(true);
        c.mostrar();
        c
    }

    fn ligar(&self) {
        for (b, nome, texto) in self.teclas.iter() {
            let (c, nome, texto) = (self.clone(), *nome, *texto);
            b.clone().set_callback(move |_| c.apertar(nome, texto));
        }
        for (b, graus) in self.medida.iter().zip([true, false]) {
            let c = self.clone();
            b.clone().set_callback(move |_| { c.medir_em(graus); c.mostrar(); });
        }
        let c = self.clone();
        self.conta.clone().set_callback(move |_| c.mostrar());
        let c = self.clone();
        self.lista.clone().set_callback(move |l| {
            // a lista pode ter mudado de tamanho: vale a linha que está nela
            let r = usize::try_from(l.value() - 1).ok().and_then(|i| c.fita.borrow().contas.get(i).map(|x| x.1.clone()));
            l.deselect(l.value());
            if let Some(r) = r { c.escrever(&r); }
        });
        let c = self.clone();
        self.conta.clone().handle(move |i, ev| {
            match ev {
                Event::Focus => { i.set_frame(pele::CAMPO_FOCO); i.redraw(); }
                Event::Unfocus => { i.set_frame(pele::CAMPO); i.redraw(); }
                Event::KeyDown => {
                    let t = app::event_text();
                    if app::event_key() == Key::F9 { c.esconder(); return true; }
                    if t == "=" || matches!(app::event_key(), Key::Enter | Key::KPEnter) { c.igual(); return true; }
                    if app::event_key() == Key::Delete && !app::event_state().contains(Shortcut::Shift) && c.feita.get() { c.limpar(); return true; }
                    if !t.is_empty() { c.preparar(&t); }
                }
                _ => {}
            }
            false
        });
    }

    fn medir_em(&self, graus: bool) {
        self.fita.borrow_mut().graus = graus;
        for (b, g) in self.medida.iter().zip([true, false]) { pele::alternar(&mut b.clone(), g == graus, pele::SEGMENTO); }
    }
    fn inverter(&self, sim: bool) {
        self.inversa.set(sim);
        for (b, nome, _) in self.teclas.iter() {
            let mut b = b.clone();
            if let Some(i) = INVERSAS.iter().find(|i| i.0 == *nome) { b.set_label(if sim { i.1 } else { i.0 }); }
            if *nome == "Inv" { b.set_label_color(if sim { pele::acento_forte() } else { pele::tinta() }); b.set_label_font(if sim { Font::HelveticaBold } else { Font::Helvetica }); b.redraw(); }
        }
    }

    /// Depois do "=", o resultado está todo selecionado: o que se digita o substitui, menos um sinal, que continua a conta.
    fn preparar(&self, t: &str) {
        if self.feita.replace(false) && continua(t) { let mut i = self.conta.clone(); let n = i.value().len() as i32; let _ = i.set_position(n); }
    }
    fn escrever(&self, t: &str) {
        self.preparar(t);
        let mut i = self.conta.clone();
        let (a, b) = (i.position(), i.mark());
        let _ = i.replace(a.min(b), a.max(b), t);
        let _ = i.take_focus();
        self.mostrar();
    }
    fn trocar(&self, t: &str) {
        let mut i = self.conta.clone();
        i.set_value(t);
        let _ = i.set_position(t.len() as i32);
        let _ = i.take_focus();
        self.feita.set(false);
        self.mostrar();
    }
    fn limpar(&self) { self.trocar(""); }

    fn apertar(&self, nome: &str, texto: &str) {
        let conta = self.conta.value();
        match nome {
            "=" => self.igual(),
            "C" => self.limpar(),
            "Inv" => self.inverter(!self.inversa.get()),
            "±" => { if !conta.trim().is_empty() { self.trocar(&format!("−({conta})")); } }
            "⌫" => {
                let mut i = self.conta.clone();
                let (a, b) = (i.position().min(i.mark()), i.position().max(i.mark()));
                let de = if a < b { a } else { apagar_de(&conta[..b as usize]) as i32 };
                self.feita.set(false);
                let _ = i.replace(de, b, "");
                let _ = i.take_focus();
                self.mostrar();
            }
            _ => {
                let inv = INVERSAS.iter().find(|i| i.0 == nome).filter(|_| self.inversa.get());
                self.escrever(inv.map_or(texto, |i| i.2));
                if inv.is_some() { self.inverter(false); }
            }
        }
    }

    fn igual(&self) {
        let conta = self.conta.value();
        if conta.trim().is_empty() || self.feita.get() { return; }
        let r = self.fita.borrow_mut().igual(&conta);
        match r {
            Err(e) => self.dizer(&e, false),
            Ok(r) => {
                self.listar();
                let mut i = self.conta.clone();
                i.set_value(&r);
                let _ = i.set_position(r.len() as i32);
                let _ = i.set_mark(0);
                let _ = i.take_focus();
                self.dizer(&r, true);
                self.feita.set(true);
            }
        }
    }
    fn listar(&self) {
        let mut l = self.lista.clone();
        l.clear();
        for (c, r) in &self.fita.borrow().contas { l.add(&format!("@r@C{}@.{c} = {r}", pele::mudo().bits())); }
        l.bottom_line(l.size());
    }
    /// O resultado do que está digitado.
    fn mostrar(&self) {
        self.feita.set(false);
        let t = self.conta.value();
        let r = self.fita.borrow().previa(&t);
        self.dizer(&r.unwrap_or_else(|| if t.trim().is_empty() { "0".into() } else { String::new() }), true);
    }
    fn dizer(&self, t: &str, numero: bool) {
        let mut s = self.saida.clone();
        draw::set_font(Font::HelveticaBold, 24);
        s.set_label_size(if !numero { 13 } else if draw::measure(t, false).0 > s.w() - 8 { 17 } else { 24 });
        s.set_label_color(if numero && !t.is_empty() && t != "0" { pele::tinta() } else { pele::mudo() });
        s.set_label(t);
        // o texto antigo pode ser mais largo que o novo
        self.j.clone().redraw();
    }

    /// Abre, ou fecha se já é a janela em uso.
    pub fn alternar(&self) {
        let mut j = self.j.clone();
        if j.shown() && j.visible() { j.hide(); return; }
        j.show();
        self.vestir();
        let _ = self.conta.clone().take_focus();
    }
    pub fn esconder(&self) { self.j.clone().hide(); }
    pub fn vestir(&self) { dialogo::vestir(&self.j); self.j.clone().redraw(); }

    /// Para o autoteste: aperta as teclas e devolve o que o campo e o resultado mostram.
    pub fn testar(&self, teclas: &[&str]) -> (String, String) {
        for t in teclas {
            let k = self.teclas.iter().find(|k| k.1 == *t || k.2 == *t);
            if let Some((b, ..)) = k { b.clone().do_callback(); }
        }
        (self.conta.value(), self.saida.label())
    }
}
