//! Caixas de diálogo com a mesma aparência da janela: aviso, pergunta, pedido de texto e configurações.
use super::pele;
use fltk::{app, button::{Button, CheckButton}, draw, enums::*, frame::Frame, group::Group, input::Input, prelude::*, window::Window};
#[cfg(windows)]
use fce_app::tema;
use std::{cell::Cell, rc::Rc};

const MARGEM: i32 = 24;
const LARG: i32 = 440;
const RODAPE: i32 = 68;

/// Janela modal com título e rodapé. Quem chama põe o conteúdo entre `cabeca` e a faixa dos botões.
fn moldura(titulo: &str, w: i32, h: i32) -> Window {
    let pai = app::first_window().map(|j| (j.x(), j.y(), j.w(), j.h()));
    // montar o formulário deixa a janela principal como grupo atual; sem isto, a caixa nasceria dentro dela e não receberia cliques
    Group::set_current(None::<&Group>);
    let mut j = Window::default().with_size(w, h).with_label("FCE");
    if let Some((x, y, pw, ph)) = pai { j.set_pos(x + (pw - w) / 2, y + ((ph - h) / 2).max(0)); } else { j = j.center_screen(); }
    j.set_color(pele::cartao());
    let mut t = Frame::new(MARGEM, 18, w - 2 * MARGEM, 28, None).with_align(Align::Left | Align::Inside | Align::Wrap);
    t.set_label(&titulo.replace('@', "@@"));
    t.set_label_font(Font::HelveticaBold); t.set_label_size(18); t.set_label_color(pele::tinta());
    let mut f = Frame::new(0, h - RODAPE, w, RODAPE, None);
    f.set_frame(FrameType::FlatBox); f.set_color(pele::fundo());
    j
}

fn texto(t: &str, y: i32, w: i32, cor: Color) -> i32 {
    draw::set_font(Font::Helvetica, 14);
    let (_, h) = draw::wrap_measure(t, w, false);
    let mut f = Frame::new(MARGEM, y, w, h + 6, None).with_align(Align::Left | Align::Top | Align::Inside | Align::Wrap);
    f.set_label(&t.replace('@', "@@")); f.set_label_size(14); f.set_label_color(cor);
    h + 6
}

/// Botões da direita para a esquerda, o principal primeiro. Devolve o número do que foi apertado (0 = principal).
fn botoes(j: &Window, nomes: &[&str], saida: &Rc<Cell<Option<usize>>>) {
    let mut x = j.w() - MARGEM;
    for (i, n) in nomes.iter().enumerate() {
        draw::set_font(Font::Helvetica, 13);
        let lw = (draw::measure(n, false).0 + 36).max(104);
        x -= lw;
        let mut b = Button::new(x, j.h() - RODAPE + 17, lw, 34, None).with_label(n);
        pele::botao(&mut b, if i == 0 { pele::ACENTO } else { pele::BOTAO }, pele::fundo());
        if i == 0 { b.set_shortcut(Shortcut::from_key(Key::Enter)); }
        x -= 8;
        let (s, mut j2) = (saida.clone(), j.clone());
        b.set_callback(move |_| { s.set(Some(i)); j2.hide(); });
    }
}

fn abrir(mut j: Window) {
    j.end();
    j.make_modal(true);
    j.show();
    vestir(&j);
    while j.shown() { if !app::wait() { break; } }
    app::delete_widget(j);
}

/// A barra de título da caixa segue o tema.
pub fn vestir(_j: &Window) {
    #[cfg(windows)]
    if _j.shown() { tema::vestir(_j.raw_handle(), tema::escuro(), false, tema::paleta().cartao); }
}

fn caixa(titulo: &str, corpo: &str, nomes: &[&str], inicial: Option<&str>) -> (Option<usize>, String) {
    let w = LARG;
    draw::set_font(Font::Helvetica, 14);
    let alt = if corpo.is_empty() { 0 } else { draw::wrap_measure(corpo, w - 2 * MARGEM, false).1 + 6 };
    let h = 58 + alt + if inicial.is_some() { 50 } else { 0 } + 14 + RODAPE;
    let j = moldura(titulo, w, h);
    let mut y = 56;
    if alt > 0 { y += texto(corpo, y, w - 2 * MARGEM, pele::tinta()); }
    let lido = Rc::new(std::cell::RefCell::new(inicial.unwrap_or("").to_string()));
    if let Some(t) = inicial {
        let mut i = Input::new(MARGEM, y + 6, w - 2 * MARGEM, 34, None);
        pele::campo(&mut i); i.set_value(t); i.set_text_size(14);
        let _ = i.set_position(t.len() as i32); let _ = i.set_mark(0); let _ = i.take_focus();
        // guarda o texto a cada tecla: depois de fechada a caixa, o campo já não vale
        let l = lido.clone();
        i.set_trigger(CallbackTrigger::Changed);
        i.set_callback(move |i| *l.borrow_mut() = i.value());
    }
    let saida = Rc::new(Cell::new(None));
    botoes(&j, nomes, &saida);
    abrir(j);
    let t = lido.borrow().clone();
    (saida.get(), t)
}

pub fn aviso(t: &str) { caixa("Atenção", t, &["Fechar"], None); }
/// Para o autoteste: abre um aviso, confere que é uma janela própria (dentro da principal não receberia cliques) e fecha.
pub fn conferir() -> bool {
    let ok = Rc::new(Cell::new(false));
    let o = ok.clone();
    app::add_timeout3(0.2, move |_| if let Some(mut j) = app::modal() { o.set(j.parent().is_none()); j.hide(); });
    aviso("Teste.");
    ok.get()
}
pub fn perguntar(titulo: &str, t: &str, sim: &str) -> bool { caixa(titulo, t, &[sim, "Cancelar"], None).0 == Some(0) }
pub fn pedir(titulo: &str, inicial: &str) -> Option<String> { let (b, t) = caixa(titulo, "", &["Salvar", "Cancelar"], Some(inicial)); if b == Some(0) { Some(t) } else { None } }

/// Caixa grande para colar linhas da planilha; já vem com o que estiver copiado. `dica` diz as colunas, e `sim`, o que o botão faz.
pub fn colar(titulo: &str, dica: &str, sim: &str) -> Option<String> {
    let w = LARG + 120;
    draw::set_font(Font::Helvetica, 14);
    let alt = draw::wrap_measure(dica, w - 2 * MARGEM, false).1 + 6;
    let j = moldura(titulo, w, 58 + alt + 8 + 230 + 14 + RODAPE);
    texto(dica, 56, w - 2 * MARGEM, pele::mudo());
    let mut c = fltk::input::MultilineInput::new(MARGEM, 56 + alt + 8, w - 2 * MARGEM, 230, None);
    pele::campo(&mut c); c.set_text_size(13); c.set_text_font(Font::Courier);
    let _ = c.take_focus();
    let lido = Rc::new(std::cell::RefCell::new(String::new()));
    let l = lido.clone();
    c.set_trigger(CallbackTrigger::Changed);
    c.set_callback(move |c| *l.borrow_mut() = c.value());
    app::add_timeout3(0.1, move |_| if !c.was_deleted() && c.value().is_empty() { app::paste_text(&c); });
    let saida = Rc::new(Cell::new(None));
    botoes(&j, &[sim, "Cancelar"], &saida);
    abrir(j);
    let t = lido.borrow().clone();
    if saida.get() == Some(0) { Some(t) } else { None }
}

/// Relatório em PDF: identificação e o que entra. `projeto`: a caixa não pergunta o elemento. Devolve se confirmaram.
pub fn relatorio(op: &mut fce_app::impresso::Opcoes, projeto: bool) -> bool {
    let w = LARG;
    let campos: Vec<(&str, String)> = [("Obra ou projeto", op.obra.clone()), ("Elemento", op.elemento.clone()), ("Responsável", op.responsavel.clone())].into_iter().filter(|c| !(projeto && c.0 == "Elemento")).collect();
    let marcas = [("Dados de entrada", op.dados), ("Memória de cálculo", op.memoria), ("Base normativa", op.base), ("Abrir depois de salvar (para imprimir)", op.abrir)];
    let j = moldura("Relatório em PDF", w, 58 + campos.len() as i32 * 62 + 6 + marcas.len() as i32 * 34 + 10 + RODAPE);
    let lido = Rc::new(std::cell::RefCell::new(op.clone()));
    let mut y = 56;
    for (i, (nome, valor)) in campos.into_iter().enumerate() {
        texto(nome, y, w - 2 * MARGEM, pele::mudo());
        let mut c = Input::new(MARGEM, y + 22, w - 2 * MARGEM, 32, None);
        pele::campo(&mut c); c.set_value(&valor); c.set_text_size(14);
        if i == 0 { let _ = c.take_focus(); }
        let l = lido.clone();
        c.set_trigger(CallbackTrigger::Changed);
        c.set_callback(move |c| { let mut o = l.borrow_mut(); match nome { "Elemento" => o.elemento = c.value(), "Responsável" => o.responsavel = c.value(), _ => o.obra = c.value() } });
        y += 62;
    }
    y += 6;
    for (k, (nome, ligada)) in marcas.into_iter().enumerate() {
        let mut c = CheckButton::new(MARGEM, y, w - 2 * MARGEM, 30, None).with_label(nome);
        c.set_label_size(14); pele::marca(&mut c, pele::cartao()); c.set_checked(ligada);
        let l = lido.clone();
        c.set_callback(move |c| { let mut o = l.borrow_mut(); *match k { 0 => &mut o.dados, 1 => &mut o.memoria, 2 => &mut o.base, _ => &mut o.abrir } = c.is_checked(); });
        y += 34;
    }
    let saida = Rc::new(Cell::new(None));
    botoes(&j, &["Salvar PDF…", "Cancelar"], &saida);
    abrir(j);
    *op = lido.borrow().clone();
    saida.get() == Some(0)
}

/// Uma opção das configurações: nome, explicação (vazia se não houver), ligada, disponível.
pub struct Opcao { pub nome: &'static str, pub nota: &'static str, pub ligada: bool, pub ativa: bool }

/// Configurações: o tema em segmentos e as opções de marcar. Tudo vale na hora.
/// `mudou(Some(i), _)` = tema i; `mudou(None, k)` = opção k trocada.
pub fn configuracoes(temas: [&'static str; 3], tema_atual: usize, opcoes: &[Opcao], mudou: impl Fn(Option<usize>, usize) + 'static) {
    let w = LARG;
    let alt = |o: &Opcao| if o.nota.is_empty() { 36 } else { 54 };
    let h = 58 + 26 + 38 + 16 + opcoes.iter().map(alt).sum::<i32>() + 10 + RODAPE;
    let j = moldura("Configurações", w, h);
    let mudou = Rc::new(mudou);
    let mut y = 56;
    texto("Tema", y, w - 2 * MARGEM, pele::mudo());
    y += 26;
    let lw = (w - 2 * MARGEM - 8) / 3;
    let mut seg: Vec<Button> = Vec::new();
    for (i, t) in temas.iter().enumerate() {
        let mut b = Button::new(MARGEM + i as i32 * (lw + 4), y, lw, 34, None).with_label(t);
        pele::botao(&mut b, FrameType::FlatBox, pele::cartao());
        pele::alternar(&mut b, i == tema_atual, pele::SEGMENTO);
        seg.push(b);
    }
    for (i, b) in seg.iter().enumerate() {
        let (todos, m, mut j2) = (seg.clone(), mudou.clone(), j.clone());
        b.clone().set_callback(move |_| {
            m(Some(i), 0);
            for (k, b) in todos.iter().enumerate() { pele::alternar(&mut b.clone(), k == i, pele::SEGMENTO); }
            vestir(&j2); j2.redraw();
        });
    }
    y += 38 + 16;
    for (k, o) in opcoes.iter().enumerate() {
        let mut c = CheckButton::new(MARGEM, y, w - 2 * MARGEM, 30, None).with_label(o.nome);
        c.set_label_size(14);
        pele::marca(&mut c, pele::cartao());
        c.set_checked(o.ligada);
        if !o.nota.is_empty() {
            let mut f = Frame::new(MARGEM + 27, y + 27, w - 2 * MARGEM - 27, 20, None).with_align(Align::Left | Align::Inside);
            f.set_label(o.nota); f.set_label_size(12); f.set_label_color(pele::mudo());
        }
        if !o.ativa { c.deactivate(); }
        let (m, mut j2) = (mudou.clone(), j.clone());
        c.set_callback(move |_| { m(None, k); vestir(&j2); j2.redraw(); });
        y += alt(o);
    }
    let saida = Rc::new(Cell::new(None));
    botoes(&j, &["Fechar"], &saida);
    abrir(j);
}
