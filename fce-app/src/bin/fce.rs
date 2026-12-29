//! FCE: janela nativa (FLTK) com formulário de rótulos e unidades e resultado com cartões, verificações,
//! tabelas e desenhos. O resultado é composto em SVG e desenhado como imagem por CPU (sem navegador, sem OpenGL),
//! para computadores antigos. `FCE_AUTOTESTE=1` percorre os módulos sem interação e termina com 0 (ok) ou 1 (falha).
//! `FCE_CAPTURA=arquivo.png` grava uma imagem da janela depois de abrir (para conferir o leiaute).
//! Com `FCE_CAPTURA=-` a janela fica aberta no estado pedido em `FCE_PREPARO`.
//! `FCE_MEDIR=arquivo.txt` abre, desenha o 1º módulo, grava o tempo e a memória e fecha (usado por `fce-cli medir`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use fltk::{
    app,
    button::{Button, CheckButton},
    dialog,
    enums::{Align, ColorDepth, Event, Font, FrameType, Shortcut},
    frame::Frame,
    group::Scroll,
    image::RgbImage,
    input::Input,
    menu::{Choice, MenuButton, MenuFlag},
    prelude::*,
    text::{TextBuffer, TextDisplay, WrapMode},
    widget::Widget,
    window::Window,
};
use arquivos::*;
use conferir::*;
use elementos::*;
use form::{altura_texto, colar_na_tabela, construir_form, construir_form_em, escolher_linha, larg_texto, relayout, segmentos};
use fce_app::{
    doc::{self, Bloco, Uso},
    colar, figuras, fontes::fontes, impresso,
    formulario::{self, Campo, Formulario, Opcao, Tipo, Valores},
    modulos::{self, projeto as tela_proj, Modulo, Resultado},
    projeto as pj, render,
    tema::{self, Preferencias, Tema},
    unid,
};
use std::{cell::{Cell, RefCell}, rc::Rc};

#[path = "janela/pele.rs"]
mod pele;
#[path = "janela/dialogo.rs"]
mod dialogo;
#[path = "janela/calculadora.rs"]
mod calculadora;
#[path = "janela/topo.rs"]
mod topo;
#[path = "janela/form.rs"]
mod form;
#[path = "janela/vista3d.rs"]
mod vista3d;
#[path = "janela/elementos.rs"]
mod elementos;
#[path = "janela/arquivos.rs"]
mod arquivos;
#[path = "janela/conferir.rs"]
mod conferir;

/// Margem das colunas.
const MARGEM: i32 = 24;
/// Com pelo menos esta largura, o resultado tem a sua coluna à direita, do tamanho da dos dados.
const TRES_COLUNAS: i32 = 1200;
/// Largura das colunas dos lados.
fn larg_lado(janela: i32) -> i32 { if janela >= TRES_COLUNAS { (janela / 4).clamp(320, 420) } else { 336 } }
/// Altura dos campos e das linhas das tabelas de entrada.
const CAMPO: i32 = 32;
const LINHA: i32 = 34;
/// Lugar da barra de rolagem do formulário, dentro da margem.
const ROLAGEM: i32 = 18;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Aba { Resultado, Vista, Memoria, Base }
const ABAS: [Aba; 4] = [Aba::Resultado, Aba::Vista, Aba::Memoria, Aba::Base];

/// `Cabeca`: linha de uma seção que abre e fecha. `Campo`: com `titulo`, a tabela leva o título da seção.
enum Tipo2 { Titulo, Cabeca, Figuras, Croqui, Campo { c: Campo, titulo: bool }, Dica(String) }

struct Item { t: Tipo2, ws: Vec<Widget>, secao: usize }

struct Estado {
    modulos: Vec<Box<dyn Modulo>>,
    atual: usize,
    grupo: String,
    kgf: bool,
    form: Formulario,
    valores: Valores,
    abertas: Vec<bool>,
    itens: Vec<Item>,
    resultado: Option<Resultado>,
    aba: Aba,
    geracao: u64,
    texto: String,
    fim: Option<Frame>,
    /// Linha escolhida em cada tabela.
    linha: std::collections::HashMap<String, usize>,
    /// Seções com a ajuda à mostra.
    ajudas: std::collections::HashSet<usize>,
    /// Os casos prontos das bordas da laje estão à mostra.
    casos: bool,
    /// Conta os recados do pé, para só o último sair.
    recado: u64,
    /// Há um recado no pé agora.
    com_recado: bool,
    /// Valores digitados em cada módulo, para trocar de aba sem perder os dados.
    guardados: std::collections::HashMap<usize, Valores>,
    /// Elemento do projeto que está aberto em cada aba.
    abertos: std::collections::HashMap<usize, String>,
}

#[derive(Clone)]
struct Ui {
    e: Rc<RefCell<Estado>>,
    janela: Window,
    topo: topo::Topo,
    grupos: Rc<Vec<String>>,
    b_mods: Vec<Button>,
    b_avulsa: Button,
    ultima_avulsa: Rc<Cell<Option<usize>>>,
    lst_avulsa: Choice,
    bandeja_mods: Frame,
    bandeja_abas: Frame,
    m_un: MenuButton,
    m_exportar: MenuButton,
    m_caso: MenuButton,
    folha: Frame,
    calc: calculadora::Calculadora,
    prefs: Rc<Cell<Preferencias>>,
    /// O Windows aceitou o Mica nesta janela.
    mica: Rc<Cell<bool>>,
    /// O fundo da janela está transparente para o Mica.
    #[cfg_attr(not(windows), allow(dead_code))]
    vidro: Rc<Cell<bool>>,
    rol_form: Scroll,
    b_abas: [Button; 4],
    vista: vista3d::Vista,
    rol_res: Scroll,
    quadro_res: Frame,
    /// Onde está cada linha das tabelas do resultado, para o clique.
    linhas: Rc<RefCell<Vec<[f64; 2]>>>,
    /// Coluna do resultado: situação, números e uso do limite.
    rol_lat: Scroll,
    quadro_lat: Frame,
    rol_base: Scroll,
    quadro_base: Frame,
    tela_mem: TextDisplay,
    mem: TextBuffer,
    b_acoes: Vec<Button>,
    /// "Guardar em P1" e "Guardar como novo", embaixo do formulário dos módulos que entram no projeto.
    b_guardar: [Button; 2],
    /// Ações da aba Projeto.
    b_proj: Vec<Button>,
    /// Aviso de conferência ou, por alguns segundos, o que acabou de acontecer.
    rodape: Frame,
}

fn aviso(m: &str) { dialogo::aviso(m); }

/// Recado no pé da janela; depois de alguns segundos volta o aviso de conferência.
fn dizer(ui: &Ui, t: &str) {
    let mut r = ui.rodape.clone();
    r.set_label(&t.replace('@', "@@"));
    r.set_label_color(pele::tinta());
    r.redraw();
    let k = { let mut e = ui.e.borrow_mut(); e.recado += 1; e.com_recado = true; e.recado };
    let ui2 = ui.clone();
    app::add_timeout3(8.0, move |_| if ui2.e.borrow().recado == k { sem_recado(&ui2); });
}
fn sem_recado(ui: &Ui) {
    let mut r = ui.rodape.clone();
    ui.e.borrow_mut().com_recado = false;
    let e = ui.e.borrow();
    r.set_label(&e.resultado.as_ref().map(|r| r.rodape.as_str()).filter(|t| !t.is_empty()).unwrap_or(modulos::RODAPE).replace('@', "@@"));
    r.set_label_color(pele::mudo());
    r.redraw();
}

fn estilo_toggle(b: &mut Button, ativo: bool) { pele::alternar(b, ativo, pele::SEGMENTO) }

const DXF_PRANCHA: &str = "DXF em prancha…";
const DXF_SOLTO: &str = "DXF solto, em cm…";
fn escapar_menu(s: &str) -> String { s.replace('\\', "\\\\").replace('/', "\\/").replace('&', "&&") }

// ---------- cálculo e resultado ----------

fn agendar(ui: &Ui) {
    let g = { let mut e = ui.e.borrow_mut(); e.geracao += 1; e.geracao };
    let ui2 = ui.clone();
    app::add_timeout3(0.2, move |_| { if ui2.e.borrow().geracao == g { recalcular(&ui2); } });
}

fn recalcular(ui: &Ui) {
    if na_aba(ui, "proj") {
        let (p, elem, refazer) = { let e = ui.e.borrow(); (tela_proj::ler(&e.valores), e.valores.txt("elem").to_string(), tela_proj::mudou(&e.valores)) };
        if refazer { return mostrar_projeto(ui, &p, &elem); }
        ui.e.borrow_mut().valores.definir(tela_proj::DADOS, &p.to_string());
    }
    let r = { let e = ui.e.borrow(); fce_app::modulos::calcular(e.modulos[e.atual].as_ref(), &e.valores) };
    {
        let mut e = ui.e.borrow_mut();
        e.texto = format!("{}\n{}", doc::texto_simples(&r.blocos, conv(&e)), r.memoria_em(conv(&e)));
        e.resultado = Some(r);
    }
    let mem = { let e = ui.e.borrow(); e.resultado.as_ref().map(|r| r.memoria_em(conv(&e))).unwrap_or_default() };
    ui.mem.clone().set_text(&mem);
    if !ui.e.borrow().com_recado { sem_recado(ui); }
    desenhar(ui);
}

/// O desenho e o texto do relatório convertem para kgf?
fn conv(e: &Estado) -> bool { e.kgf && e.modulos[e.atual].converte() }

fn escala() -> f32 { app::screen_scale(0).max(1.0) }

/// Troca as cores do documento pelas do tema.
fn com_as_cores(svg: String) -> String {
    let p = tema::paleta();
    let svg = if tema::escuro() { tema::escurecer(&svg) } else { svg };
    svg.replace(doc::DESTAQUE, &format!("#{:06x}", p.acento_forte)).replace(doc::ESCOLHIDA, &format!("#{:06x}", p.acento_fundo))
}

/// Põe o documento, composto na largura dada, no quadro que rola.
fn mostrar(rol: &Scroll, quadro: &Frame, larg: i32, svg: String, alt: f64) {
    let (mut rol, mut quadro) = (rol.clone(), quadro.clone());
    let esc = escala();
    match render::svg_para_imagem(&com_as_cores(svg), esc) {
        Ok(img) => {
            if let Ok(mut im) = RgbImage::new(&img.rgba, img.larg as i32, img.alt as i32, ColorDepth::Rgba8) {
                if (esc - 1.0).abs() > 0.01 { im.scale(larg, alt.ceil() as i32, false, true); }
                let (px, py) = (rol.xposition(), rol.yposition());
                rol.scroll_to(0, 0);
                quadro.set_frame(FrameType::NoBox);
                quadro.resize(rol.x(), rol.y(), larg, alt.ceil() as i32);
                quadro.set_image(Some(im));
                rol.scroll_to(px, py.min((alt.ceil() as i32 - rol.h()).max(0)));
            }
        }
        Err(e) => { quadro.set_label(&format!("Erro ao desenhar: {e}")); }
    }
    rol.redraw();
}

fn tres_colunas(ui: &Ui) -> bool { ui.janela.w() >= TRES_COLUNAS }

fn desenhar(ui: &Ui) {
    let e = ui.e.borrow();
    let Some(r) = &e.resultado else { return };
    let larg = (ui.rol_res.w() - 14).max(320);
    let tres = tres_colunas(ui);
    let (lado, centro) = if tres { doc::dividir(&r.blocos) } else { (&[][..], &r.blocos[..]) };
    // sem a coluna da direita, o que é só dela vem antes do resto
    let (lado, centro) = if tres { ([lado, &r.lado].concat(), centro.to_vec()) } else { (vec![], [&r.lado, centro].concat()) };
    // com a vista 3D aberta, a coluna fica com a situação e as opções do desenho
    let na_vista = e.aba == Aba::Vista;
    if tres {
        let lado = if na_vista { &lado[..lado.iter().take_while(|b| matches!(b, Bloco::Status { .. })).count()] } else { &lado[..] };
        let usos: &[Uso] = if na_vista { &[] } else { &r.usos };
        let ll = (ui.rol_lat.w() - ROLAGEM).max(200);
        let (svg, alt) = doc::montar_lateral(lado, if r.titulo_usos.is_empty() { "Uso do limite" } else { r.titulo_usos }, usos, ll as f64, conv(&e));
        mostrar(&ui.rol_lat, &ui.quadro_lat, ll, svg, alt);
    }
    match e.aba {
        Aba::Resultado => {
            let linha = e.modulos[e.atual].grade_do_desenho().filter(|g| e.valores.linhas(g.0) > 1).map(|(g, p)| format!("{p}{}", e.linha.get(g).copied().unwrap_or(0) + 1));
            let f = doc::montar_folha(&centro, larg as f64, conv(&e), linha.as_deref(), r.marcada);
            *ui.linhas.borrow_mut() = f.linhas;
            mostrar(&ui.rol_res, &ui.quadro_res, larg, f.svg, f.alt);
        }
        Aba::Base => { let f = doc::montar_folha(&r.base, larg as f64, conv(&e), None, None); mostrar(&ui.rol_base, &ui.quadro_base, larg, f.svg, f.alt); }
        Aba::Vista => {
            let m = e.modulos[e.atual].id();
            ui.vista.definir(m, &r.json, &r.entrada, e.kgf);
            drop(e);
            arrumar_vista(ui);
        }
        Aba::Memoria => {}
    }
}

fn mudar_aba(ui: &Ui, a: Aba) {
    ui.e.borrow_mut().aba = a;
    let (mut r, mut b, mut m) = (ui.rol_res.clone(), ui.rol_base.clone(), ui.tela_mem.clone());
    r.hide(); b.hide(); m.hide();
    match a { Aba::Resultado => r.show(), Aba::Base => b.show(), Aba::Memoria => m.show(), Aba::Vista => {} }
    for (i, bt) in ui.b_abas.iter().enumerate() {
        let mut bt = bt.clone();
        estilo_toggle(&mut bt, ABAS[i] == a);
    }
    desenhar(ui);
    arrumar_vista(ui);
    ui.janela.clone().redraw();
}

/// A aba `a` existe no módulo de agora?
fn tem_aba(ui: &Ui, a: Aba) -> bool {
    let nome = { let e = ui.e.borrow(); e.modulos[e.atual].abas()[ABAS.iter().position(|x| *x == a).unwrap_or(0)] };
    !nome.is_empty() && (a != Aba::Vista || tem_vista(ui))
}
fn tem_vista(ui: &Ui) -> bool { let e = ui.e.borrow(); !fce_app::cena3d::camadas(e.modulos[e.atual].id()).is_empty() }

fn arrumar_vista(ui: &Ui) {
    let r = &ui.tela_mem;
    let mostra = ui.e.borrow().aba == Aba::Vista;
    // as opções ficam embaixo da situação, na coluna da direita, quando há a coluna
    let l = &ui.rol_lat;
    let fim = ui.folha.y() + ui.folha.h();
    let alt = if mostra { ui.quadro_lat.h().min((fim - l.y()) / 2) } else { fim - l.y() };
    if l.h() != alt { l.clone().resize(l.x(), l.y(), l.w(), alt); }
    let lado = tres_colunas(ui).then(|| { let y = l.y() + alt + 8; [l.x(), y, l.w() - ROLAGEM, fim - y] });
    ui.vista.arrumar([r.x(), r.y(), r.w(), r.h()], lado, mostra);
}

// ---------- módulos, grupos, unidades ----------

/// Contas avulsas do grupo. Com mais de uma, ficam atrás do botão "Seção avulsa".
fn avulsas(e: &Estado) -> Vec<usize> { (0..e.modulos.len()).filter(|i| e.modulos[*i].grupo() == e.grupo && e.modulos[*i].avulsa()).collect() }
/// Os módulos que têm botão em cima do formulário; com mais de uma conta avulsa no grupo, elas ficam atrás de um botão só.
fn com_botao(e: &Estado) -> Vec<usize> { (0..e.modulos.len()).filter(|i| { let m = &e.modulos[*i]; m.grupo() == e.grupo && (!m.avulsa() || avulsas(e).len() < 2) }).collect() }

fn marcar_navegacao(ui: &Ui) {
    let e = ui.e.borrow();
    ui.topo.marcar(ui.grupos.iter().position(|g| *g == e.grupo).unwrap_or(0), e.kgf);
    let mostra = |b: &Button, sim: bool| { let mut b = b.clone(); if sim { b.show(); } else { b.hide(); } };
    let (cb, av) = (com_botao(&e), avulsas(&e));
    let na_avulsa = av.len() > 1 && e.modulos[e.atual].avulsa();
    for (i, b) in ui.b_mods.iter().enumerate() { mostra(b, cb.contains(&i) && cb.len() + (av.len() > 1) as usize > 1); estilo_toggle(&mut b.clone(), i == e.atual); }
    mostra(&ui.b_avulsa, av.len() > 1);
    estilo_toggle(&mut ui.b_avulsa.clone(), na_avulsa);
    let mut l = ui.lst_avulsa.clone();
    if na_avulsa {
        l.clear();
        for i in &av { l.add_choice(&escapar_menu(e.modulos[*i].titulo())); }
        l.set_value(av.iter().position(|i| *i == e.atual).unwrap_or(0) as i32);
        l.show();
    } else { l.hide(); }
    let id = e.modulos[e.atual].id();
    if let Some(t) = rotulo_levar(id) { ui.b_acoes[7].clone().set_label(t); }
    mostra(&ui.b_acoes[7], rotulo_levar(id).is_some());
    mostra(&ui.b_acoes[8], matches!(id, "sap" | "blo"));
    let aberto = e.abertos.get(&e.atual).and_then(|x| pj::achar(&projeto_atual(&e), x).map(|x| modulos::js(x, "nome")));
    let entra = pj::modulo_da_aba(id).is_some();
    for (t, tem) in [(DXF_PRANCHA, entra), (DXF_SOLTO, entra || id == "proj")] { if let Some(mut i) = ui.m_exportar.find_item(t) { if tem { i.activate(); } else { i.deactivate(); } } }
    ui.b_guardar[0].clone().set_label(&aberto.as_ref().map_or("Guardar no projeto".to_string(), |n| format!("Guardar em {n}")));
    mostra(&ui.b_guardar[0], entra);
    mostra(&ui.b_guardar[1], entra && aberto.is_some());
    for b in &ui.b_proj { mostra(b, id == "proj"); }
    drop(e);
    sem_recado(ui);
}

fn selecionar(ui: &Ui, i: usize) {
    {
        let mut e = ui.e.borrow_mut();
        if !e.itens.is_empty() { let (a, v) = (e.atual, e.valores.clone()); e.guardados.insert(a, v); }
        e.atual = i;
        e.grupo = e.modulos[i].grupo().to_string();
        if avulsas(&e).len() > 1 && e.modulos[i].avulsa() { ui.ultima_avulsa.set(Some(i)); }
        let kgf = e.kgf;
        let guardado = e.guardados.remove(&i).map(|mut v| { v.mudar_modo(kgf); v });
        let form;
        if e.modulos[i].id() == "proj" {
            // a aba Projeto começa vazia: o exemplo só entra por "Restaurar"
            let (p, el) = guardado.map_or_else(|| (pj::novo(), String::new()), |v| (tela_proj::ler(&v), v.txt("elem").to_string()));
            let (f, v) = tela_proj::valores(&p, &el, kgf);
            form = f; e.valores = v;
        } else {
            form = e.modulos[i].formulario(kgf);
            e.valores = guardado.unwrap_or_else(|| Valores::novo(&form, kgf));
        }
        e.abertas = form.secoes.iter().map(|_| false).collect();
        e.form = form;
        e.itens.clear();
        e.linha.clear();
        e.ajudas.clear();
        e.geracao += 1;
    }
    marcar_navegacao(ui);
    // o módulo sem a aba de antes abre no resultado
    for (b, t) in ui.b_abas.iter().zip({ let e = ui.e.borrow(); e.modulos[e.atual].abas() }) { b.clone().set_label(t); }
    let aba = ui.e.borrow().aba;
    if !tem_aba(ui, aba) { mudar_aba(ui, Aba::Resultado); }
    { let e = ui.e.borrow(); ui.vista.definir(e.modulos[e.atual].id(), &serde_json::Value::Null, &serde_json::Value::Null, e.kgf); }
    ajustar(ui);
    construir_form_em(ui, false);
    recalcular(ui);
}

fn definir_unidade(ui: &Ui, kgf: bool) {
    {
        let mut e = ui.e.borrow_mut();
        if e.kgf == kgf { return; }
        e.kgf = kgf;
        e.valores.mudar_modo(kgf);
        let form = if e.modulos[e.atual].id() == "proj" { tela_proj::formulario(&tela_proj::ler(&e.valores), e.valores.txt("elem"), kgf) } else { e.modulos[e.atual].formulario(kgf) };
        e.form = form;
        e.geracao += 1;
    }
    marcar_navegacao(ui);
    construir_form(ui);
    recalcular(ui);
}

fn restaurar(ui: &Ui) {
    if na_aba(ui, "proj") { ui.e.borrow_mut().abertos.clear(); return mostrar_projeto(ui, &pj::exemplo(), ""); }
    let i = { let mut e = ui.e.borrow_mut(); e.itens.clear(); let a = e.atual; e.guardados.remove(&a); e.abertos.remove(&a); a };
    selecionar(ui, i);
}

/// O clique numa linha do resultado escolhe o elemento do projeto ou o verbete dela; o duplo abre o elemento.
fn ligar_resultado(ui: &Ui) {
    let ui2 = ui.clone();
    ui.quadro_res.clone().handle(move |q, ev| {
        if !matches!(ev, Event::Enter | Event::Move | Event::Leave | Event::Push) { return false; }
        let Ok(e) = ui2.e.try_borrow() else { return false };
        if !e.modulos[e.atual].resultado_escolhe() { return false; }
        drop(e);
        let y = (app::event_y() - q.y()) as f64;
        let r = ui2.linhas.borrow().iter().position(|l| y >= l[0] && y < l[1]);
        let mut j = ui2.janela.clone();
        j.set_cursor(if r.is_some() && ev != Event::Leave { fltk::enums::Cursor::Hand } else { fltk::enums::Cursor::Default });
        if let (Event::Push, Some(r)) = (ev, r) {
            let (ui3, abre) = (ui2.clone(), app::event_clicks());
            app::add_timeout3(0.0, move |_| escolher_no_resultado(&ui3, r, abre));
        }
        true
    });
}
fn escolher_no_resultado(ui: &Ui, r: usize, abre: bool) {
    let serve = { let mut e = ui.e.borrow_mut(); let e = &mut *e; e.modulos[e.atual].resultado_escolhido(&mut e.valores, r) };
    if !serve { return; }
    recalcular(ui);
    if abre && na_aba(ui, "proj") { ui.janela.clone().set_cursor(fltk::enums::Cursor::Default); if let Err(e) = acao_projeto(ui, "abrir", &perguntar) { aviso(&e); } }
}

// ---------- leiaute da janela ----------

fn ajustar(ui: &Ui) {
    let jan = ui.janela.clone();
    let (w, h) = (jan.w(), jan.h());
    ui.topo.w.clone().resize(0, 0, w, topo::ALT);
    const PE: i32 = 56;
    let col = larg_lado(w);
    let lc = col - 2 * MARGEM;
    let alt = (h - topo::ALT - PE).max(200);
    let y0 = topo::ALT + 16;
    let id = { let e = ui.e.borrow(); e.modulos[e.atual].id() };
    // coluna dos dados: módulos do grupo, conta avulsa e formulário
    let mut y = y0;
    let bs: Vec<Widget> = ui.b_mods.iter().chain([&ui.b_avulsa]).filter(|b| b.visible()).map(|b| b.as_base_widget()).collect();
    if bs.is_empty() { ui.bandeja_mods.clone().hide(); } else { segmentos(&ui.bandeja_mods.as_base_widget(), &bs, MARGEM, y, lc); y += 34 + 14; }
    if ui.lst_avulsa.visible() { ui.lst_avulsa.clone().resize(MARGEM, y, lc, CAMPO); y += CAMPO + 12; }
    ui.rol_form.clone().resize(MARGEM, y, lc + ROLAGEM, (topo::ALT + alt - y).max(80));
    // folha do centro
    let tres = tres_colunas(ui);
    let lf = if tres { w - 2 * col } else { w - col - 16 };
    ui.folha.clone().resize(col, topo::ALT, lf, alt);
    let vistas: Vec<Widget> = ui.b_abas.iter().zip(ABAS).filter_map(|(b, a)| { let mut b = b.clone(); if !tem_aba(ui, a) { b.hide(); return None; } b.show(); Some(b.as_base_widget()) }).collect();
    let la = (lf - 48).min(400);
    segmentos(&ui.bandeja_abas.as_base_widget(), &vistas, col + (lf - la) / 2, y0, la);
    let ry = y0 + 34 + 12;
    let rh = (topo::ALT + alt - ry - 6).max(80);
    for r in [&ui.rol_res, &ui.rol_base] { r.clone().resize(col + 7, ry, lf - 14, rh); }
    ui.tela_mem.clone().resize(col + 16, ry, lf - 24, rh);
    // coluna do resultado
    let mut lat = ui.rol_lat.clone();
    if tres { lat.show(); lat.resize(w - col + MARGEM, y0, lc + ROLAGEM, topo::ALT + alt - y0); } else { lat.hide(); }
    // pé: guardar à esquerda, aviso no meio, levar à direita
    let yb = topo::ALT + alt + (PE - 36) / 2;
    let lado_a_lado = |l: Vec<Button>, x: i32| { let n = l.len().max(1) as i32; let lw = (lc - 8 * (n - 1)) / n; for (k, mut b) in l.into_iter().enumerate() { b.resize(x + k as i32 * (lw + 8), yb, lw, 36); } };
    let ve = |l: Vec<&Button>| l.into_iter().filter(|b| b.visible()).cloned().collect::<Vec<_>>();
    lado_a_lado(if id == "proj" { vec![ui.b_proj[0].clone()] } else { ve(ui.b_guardar.iter().collect()) }, MARGEM);
    let dir = if id == "proj" { vec![ui.b_proj[1].clone()] } else { ve(vec![&ui.b_acoes[8], &ui.b_acoes[7]]) };
    let xd = w - MARGEM - lc + if tres { 0 } else { 8 };
    let sem = dir.is_empty();
    lado_a_lado(dir, xd);
    let fim = if sem && !tres { w - 16 } else { xd - 16 };
    ui.rodape.clone().resize(col + 8, topo::ALT + alt, (fim - col - 8).max(100), PE);
    arrumar_vista(ui);
    relayout(ui);
    // botões e textos que mudaram de lugar deixam restos na tela se só eles forem repintados
    ui.janela.clone().redraw();
}

/// Aplica o tema e o Mica das preferências a tudo o que já está na tela.
fn vestir(ui: &Ui) {
    let p = ui.prefs.get();
    let mudou = tema::escuro() != p.escuro();
    tema::definir(p.escuro(), p.tons());
    pele::aplicar_cores();
    #[cfg(windows)]
    if ui.janela.shown() {
        let quer = p.quer_mica();
        // liga para saber se existe; sem querer, volta ao fundo liso
        let ok = tema::vestir(ui.janela.raw_handle(), p.escuro(), true, tema::paleta().fundo);
        ui.mica.set(ok);
        if !quer { tema::vestir(ui.janela.raw_handle(), p.escuro(), false, tema::paleta().fundo); }
        ui.vidro.set(ok && quer);
    }
    ui.topo.repintar();
    ui.calc.vestir();
    if mudou { desenhar(ui); }
    ui.janela.clone().redraw();
}

fn definir_aparencia(ui: &Ui, p: Preferencias) {
    ui.prefs.set(p);
    vestir(ui);
    if !p.gravar() { dizer(ui, "Aparência só até fechar."); }
}

/// Configurações, no item "Ajustes" da barra de cima. Cada mudança vale na hora.
fn configurar(ui: &Ui) {
    const TEMAS: [Tema; 3] = [Tema::Sistema, Tema::Claro, Tema::Escuro];
    let p = ui.prefs.get();
    let tem = ui.mica.get();
    let mut ops = vec![dialogo::Opcao { nome: "Fundo Mica", nota: if tem { "O fundo da janela deixa passar a cor do papel de parede." } else { "Só no Windows 11." }, ligada: tem && p.quer_mica(), ativa: tem }];
    // só onde o sistema tem uma cor de destaque
    if let Some(t) = tema::tons_do_sistema() { ops.push(dialogo::Opcao { nome: "Usar a cor de destaque do Windows", nota: "", ligada: tema::tons() == Some(t), ativa: true }); }
    let ui2 = ui.clone();
    dialogo::configuracoes(["Do Windows", "Claro", "Escuro"], TEMAS.iter().position(|t| *t == p.tema).unwrap_or(0), &ops, move |t, k| {
        let p = ui2.prefs.get();
        definir_aparencia(&ui2, match (t, k) { (Some(i), _) => Preferencias { tema: TEMAS[i], ..p }, (None, 0) => Preferencias { mica: Some(!p.quer_mica()), ..p }, _ => Preferencias { verde: !p.verde, ..p } });
    });
}

fn main() {
    let inicio = std::time::Instant::now();
    let app = app::App::default().with_scheme(app::Scheme::Base);
    let prefs = Preferencias::ler();
    tema::definir(prefs.escuro(), prefs.tons());
    pele::instalar();
    app::set_font(Font::Helvetica);
    app::set_font_size(14);
    app::set_visible_focus(false);

    let modulos = modulos::todos();
    if modulos.is_empty() { eprintln!("nenhum módulo"); std::process::exit(1); }
    let mut grupos: Vec<String> = Vec::new();
    for m in &modulos { if !grupos.iter().any(|g| g == m.grupo()) { grupos.push(m.grupo().to_string()); } }
    let titulos: Vec<String> = modulos.iter().map(|m| m.titulo().to_string()).collect();

    // maior que o mínimo quando a tela deixa; em 1366 × 768 cabe com a barra de tarefas
    let (_, _, tw, th) = app::screen_work_area(0);
    let (larg0, alt0) = ((tw - 40).clamp(1000, 1320), (th - 60).clamp(560, 820));
    let mut janela = Window::default().with_size(larg0, alt0).with_label(&format!("FCE {} — conferência estrutural", fce_app::VERSAO));
    if let Some((d, w, h)) = fce_app::icone() { janela.set_icon(fltk::image::RgbImage::new(&d, w, h, fltk::enums::ColorDepth::Rgba8).ok()); }
    janela.set_color(pele::fundo());
    janela.size_range(1000, 560, 0, 0);

    // os menus ficam atrás da barra: ela mostra os nomes e os abre; os atalhos são deles
    let (m_caso, m_exportar, m_un) = (MenuButton::default(), MenuButton::default(), MenuButton::default());
    // a barra só diz o item; quem age é a janela, que ainda não existe por inteiro
    type Acao = Box<dyn Fn(topo::Item, i32, i32)>;
    let ao_escolher: Rc<RefCell<Option<Acao>>> = Rc::new(RefCell::new(None));
    let topo = { let a = ao_escolher.clone(); topo::Topo::novo(grupos.clone(), move |i, x, w| if let Some(f) = &*a.borrow() { f(i, x, w) }) };
    let faixa = || { let mut f = Frame::default(); f.set_frame(pele::BANDEJA); f };
    let mut folha = Frame::default();
    folha.set_frame(pele::CARTAO);
    folha.set_color(pele::fundo());
    let (mut bandeja_mods, mut bandeja_abas) = (faixa(), faixa());
    bandeja_mods.set_color(pele::fundo());
    bandeja_abas.set_color(pele::cartao());
    // são três no grupo das fundações: o botão leva só a primeira palavra, e a dica, o nome todo
    let b_mods: Vec<Button> = titulos.iter().map(|t| { let mut b = Button::default().with_label(if t.starts_with("Blocos") || t.starts_with("Estacas") { t.split(' ').next().unwrap_or(t) } else { t }); b.set_tooltip(t); b }).collect();
    let b_avulsa = Button::default().with_label("Seção avulsa");
    let mut lst_avulsa = Choice::default();
    pele::lista(&mut lst_avulsa);
    lst_avulsa.set_color(pele::no_fundo());
    lst_avulsa.set_text_size(13);

    let mut rol_form = Scroll::default();
    rol_form.set_frame(FrameType::FlatBox);
    rol_form.set_color(pele::fundo());
    rol_form.end();

    let b_abas = [Button::default().with_label("Resultado"), Button::default().with_label("Vista 3D"), Button::default().with_label("Memória"), Button::default().with_label("Norma")];

    let mut rol_res = Scroll::default();
    rol_res.set_frame(FrameType::FlatBox);
    rol_res.set_color(pele::cartao());
    let quadro_res = Frame::default();
    rol_res.end();
    let mut rol_base = Scroll::default();
    rol_base.set_frame(FrameType::FlatBox);
    rol_base.set_color(pele::cartao());
    let quadro_base = Frame::default();
    rol_base.end();
    rol_base.hide();
    let mut rol_lat = Scroll::default();
    rol_lat.set_frame(FrameType::FlatBox);
    rol_lat.set_color(pele::fundo());
    let quadro_lat = Frame::default();
    rol_lat.end();
    let mut tela_mem = TextDisplay::default();
    let mem = TextBuffer::default();
    tela_mem.set_buffer(mem.clone());
    tela_mem.set_text_font(Font::Courier);
    tela_mem.set_text_size(13);
    tela_mem.wrap_mode(WrapMode::AtBounds, 0);
    tela_mem.set_frame(FrameType::FlatBox);
    tela_mem.set_color(pele::cartao());
    tela_mem.set_text_color(pele::tinta());
    tela_mem.set_scrollbar_size(12);
    let vista = vista3d::Vista::nova();
    tela_mem.hide();
    for (r, atras) in [(&rol_form, pele::fundo()), (&rol_lat, pele::fundo()), (&rol_res, pele::cartao()), (&rol_base, pele::cartao())] {
        r.clone().set_scrollbar_size(12);
        r.clone().set_type(fltk::group::ScrollType::Vertical);
        pele::rolagem(&mut r.scrollbar(), atras);
    }

    let rotulos = ["Copiar relatório", "Copiar JSON", "Salvar imagem…", "Salvar relatório…", "Abrir caso…", "Salvar caso…", "Restaurar", "Levar à viga", "Materiais comuns"];
    let b_acoes: Vec<Button> = rotulos.iter().map(|r| Button::default().with_label(r)).collect();
    let b_guardar = [Button::default().with_label("Guardar no projeto"), Button::default().with_label("Guardar como novo")];
    let b_proj: Vec<Button> = ["Novo projeto", "Atualizar ligações"].iter().map(|r| Button::default().with_label(r)).collect();
    let mut rodape = Frame::default();
    rodape.set_align(Align::Inside | Align::Wrap);
    rodape.set_label_color(pele::mudo());
    rodape.set_label_size(12);
    // "resizable" de tamanho zero no canto: a janela cresce, mas o FLTK não mexe nos controles (ajustar() posiciona tudo)
    let sem = Frame::new(larg0, alt0, 0, 0, None);
    janela.end();
    janela.resizable(&sem);
    let calc = calculadora::Calculadora::nova(&janela);

    let form0 = modulos[0].formulario(false);
    let estado = Estado {
        valores: Valores::novo(&form0, false),
        abertas: form0.secoes.iter().map(|_| false).collect(),
        form: form0,
        atual: 0,
        grupo: modulos[0].grupo().to_string(),
        kgf: false,
        itens: Vec::new(),
        resultado: None,
        aba: Aba::Resultado,
        geracao: 0,
        texto: String::new(),
        fim: None,
        linha: Default::default(),
        ajudas: Default::default(),
        casos: false,
        recado: 0,
        com_recado: false,
        guardados: Default::default(),
        abertos: Default::default(),
        modulos,
    };
    let ui = Ui { e: Rc::new(RefCell::new(estado)), janela: janela.clone(), topo, grupos: Rc::new(grupos), b_mods, b_avulsa, ultima_avulsa: Default::default(), lst_avulsa, bandeja_mods, bandeja_abas, m_un, m_exportar, m_caso, folha, calc, prefs: Rc::new(Cell::new(prefs)), mica: Rc::new(Cell::new(false)), vidro: Rc::new(Cell::new(false)), rol_form, b_abas, vista, rol_res, quadro_res, linhas: Default::default(), rol_lat, quadro_lat, rol_base, quadro_base, tela_mem, mem, b_acoes, b_guardar, b_proj, rodape };

    {
        let ui2 = ui.clone();
        *ao_escolher.borrow_mut() = Some(Box::new(move |item, x, w| {
            let abre = |m: &MenuButton| { let mut m = m.clone(); m.resize(x, 8, w, 38); m.popup(); };
            let k = match item {
                topo::Item::Ajustes => return configurar(&ui2),
                topo::Item::Calculadora => return ui2.calc.alternar(),
                topo::Item::Arquivo => return abre(&ui2.m_caso),
                topo::Item::Exportar => return abre(&ui2.m_exportar),
                topo::Item::Unidade => return abre(&ui2.m_un),
                topo::Item::Grupo(k) => k,
            };
            let primeiro = ui2.e.borrow().modulos.iter().position(|m| m.grupo() == ui2.grupos[k]);
            if let Some(i) = primeiro { if ui2.e.borrow().grupo != ui2.grupos[k] { selecionar(&ui2, i); } }
        }));
    }
    for (i, b) in ui.b_mods.iter().enumerate() {
        let ui2 = ui.clone();
        let mut b = b.clone();
        b.set_callback(move |_| selecionar(&ui2, i));
    }
    {
        let ui2 = ui.clone();
        ui.b_avulsa.clone().set_callback(move |_| {
            let i = { let e = ui2.e.borrow(); if e.modulos[e.atual].avulsa() { return; } let l = avulsas(&e); ui2.ultima_avulsa.get().filter(|i| l.contains(i)).or(l.first().copied()) };
            if let Some(i) = i { selecionar(&ui2, i); }
        });
    }
    {
        let ui2 = ui.clone();
        ui.lst_avulsa.clone().set_callback(move |l| {
            let i = avulsas(&ui2.e.borrow()).get(l.value().max(0) as usize).copied();
            // refazer a lista dentro do próprio aviso dela não pode
            if let Some(i) = i { let ui3 = ui2.clone(); app::add_timeout3(0.0, move |_| selecionar(&ui3, i)); }
        });
    }
    for (kgf, nome) in [(false, "kN, kN·m, kPa, MPa"), (true, "kgf, kgf·m, kgf\\/m², kgf\\/cm²")] {
        let ui2 = ui.clone();
        ui.m_un.clone().add(nome, Shortcut::None, MenuFlag::Normal, move |_| definir_unidade(&ui2, kgf));
    }
    pele::menu(&mut ui.m_un.clone());
    // os menus acionam os botões de ação, que não aparecem na tela
    for (menu, itens) in [
        (&ui.m_exportar, vec![("Copiar relatório", Shortcut::None, 0), ("Copiar dados (JSON)", Shortcut::None, 1), ("Salvar imagem…", Shortcut::None, 2), ("Salvar texto…", Shortcut::None, 3)]),
        (&ui.m_caso, vec![("Abrir…", Shortcut::Ctrl | 'o', 4), ("Salvar…", Shortcut::Ctrl | 's', 5), ("Restaurar", Shortcut::None, 6)]),
    ] {
        let mut menu = menu.clone();
        pele::menu(&mut menu);
        for (nome, atalho, k) in itens {
            let b = ui.b_acoes[k].clone();
            menu.add(&escapar_menu(nome), atalho, MenuFlag::Normal, move |_| { b.clone().do_callback(); });
        }
    }
    {
        let ui2 = ui.clone();
        // primeiro item: é o que substitui a impressão
        ui.m_exportar.clone().insert(0, &escapar_menu("Relatório em PDF…"), Shortcut::Ctrl | 'p', MenuFlag::Normal, move |_| salvar_pdf(&ui2));
    }
    for (nome, prancha) in [(DXF_PRANCHA, true), (DXF_SOLTO, false)] {
        let ui2 = ui.clone();
        ui.m_exportar.clone().add(&escapar_menu(nome), Shortcut::None, MenuFlag::Normal, move |_| salvar_dxf(&ui2, prancha));
    }
    for (i, b) in ui.b_abas.iter().enumerate() {
        let ui2 = ui.clone();
        let mut b = b.clone();
        b.set_callback(move |_| mudar_aba(&ui2, ABAS[i]));
    }
    ligar_acoes(&ui);
    ligar_resultado(&ui);
    {
        // ao redimensionar: refaz o leiaute e o desenho (com pequena espera)
        let ui2 = ui.clone();
        let mut j = janela.clone();
        let ultimo = Rc::new(RefCell::new((0, 0)));
        j.resize_callback(move |_, _, _, w, h| {
            if *ultimo.borrow() == (w, h) { return; }
            *ultimo.borrow_mut() = (w, h);
            ajustar(&ui2);
            let g = { let mut e = ui2.e.borrow_mut(); e.geracao += 1; e.geracao };
            let ui3 = ui2.clone();
            app::add_timeout3(0.15, move |_| { if ui3.e.borrow().geracao == g { desenhar(&ui3); } });
        });
    }
    for b in ui.b_mods.iter().chain(&ui.b_abas).chain([&ui.b_avulsa]) { pele::botao(&mut b.clone(), FrameType::FlatBox, pele::bandeja()); }
    for b in ui.b_acoes.iter().chain(&ui.b_proj).chain([&ui.b_guardar[1]]) { pele::botao(&mut b.clone(), pele::BOTAO, pele::fundo()); }
    for b in [&ui.b_guardar[0], &ui.b_proj[0]] { pele::botao(&mut b.clone(), pele::ACENTO, pele::fundo()); }
    for b in ui.b_acoes[7..].iter().chain(&ui.b_guardar).chain(&ui.b_proj) { b.clone().set_label_font(Font::HelveticaBold); }
    for b in &ui.b_acoes[..7] { b.clone().hide(); }
    #[cfg(windows)]
    {
        let ui2 = ui.clone();
        janela.draw(move |j| {
            if !ui2.vidro.get() { return; }
            let e = escala();
            let f = |v: i32| (v as f32 * e).round() as i32;
            let c = [&ui2.folha].map(|c| [f(c.x()), f(c.y()), f(c.x() + c.w()) - f(c.x()), f(c.y() + c.h()) - f(c.y())]);
            tema::passar_vidro(app::graphics_context(), f(j.w()), f(j.h()), &c, 8.0 * e, tema::paleta().fundo);
        });
    }
    {
        // o tema e a cor do Windows podem mudar com o programa aberto: confere ao voltar para a janela
        let ui2 = ui.clone();
        janela.handle(move |_, ev| {
            if ev == Event::Focus && (ui2.prefs.get().escuro(), ui2.prefs.get().tons()) != (tema::escuro(), tema::tons()) { vestir(&ui2); }
            if ev == Event::KeyDown && app::event_key() == fltk::enums::Key::F9 { ui2.calc.alternar(); return true; }
            false
        });
        // fechar a principal fecha a calculadora, senão o programa continuaria aberto só com ela
        let c = ui.calc.clone();
        janela.set_callback(move |j| {
            // a tecla Esc não fecha o programa: levaria o que não foi salvo
            if app::event() == Event::Shortcut && app::event_key() == fltk::enums::Key::Escape { return; }
            c.esconder();
            j.hide();
        });
    }

    let mut janela = janela;
    janela.show();
    vestir(&ui);
    ajustar(&ui);
    mudar_aba(&ui, Aba::Resultado);
    selecionar(&ui, 0);

    if let Ok(arq) = std::env::var("FCE_MEDIR") {
        std::process::exit(medir(&ui, inicio, &arq));
    }
    if std::env::var("FCE_AUTOTESTE").is_ok() {
        std::process::exit(autoteste(&ui));
    }
    if let Ok(arq) = std::env::var("FCE_CAPTURA") {
        // FCE_PREPARO="kgf=1;abrir=4,5;aba=base;campo=valor;..." deixa a janela num estado antes de capturar
        if let Ok(p) = std::env::var("FCE_PREPARO") {
            for par in p.split(';').filter(|x| !x.is_empty()) {
                let (k, v) = par.split_once('=').unwrap_or((par, ""));
                match k {
                    "modulo" => { let i = ui.e.borrow().modulos.iter().position(|m| m.id() == v); if let Some(i) = i { selecionar(&ui, i); } }
                    "kgf" => definir_unidade(&ui, v == "1"),
                    "mica" => { ui.prefs.set(Preferencias { mica: Some(v == "1"), ..ui.prefs.get() }); vestir(&ui); }
                    "verde" => { ui.prefs.set(Preferencias { verde: v == "1", ..ui.prefs.get() }); vestir(&ui); }
                    "tema" => { ui.prefs.set(Preferencias { tema: if v == "escuro" { Tema::Escuro } else { Tema::Claro }, ..ui.prefs.get() }); vestir(&ui); }
                    "abrir" => { for i in v.split(',').filter_map(|x| x.parse::<usize>().ok()) { if let Some(a) = ui.e.borrow_mut().abertas.get_mut(i) { *a = true; } } }
                    "calc" => { let (u, v) = (ui.clone(), v.to_string()); u.calc.alternar(); let l: Vec<&str> = v.split(' ').filter(|x| !x.is_empty()).collect(); println!("{:?}", u.calc.testar(&l)); }
                    "dialogo" => { let (u, v) = (ui.clone(), v.to_string()); app::add_timeout3(0.8, move |_| match v.as_str() { "configuracoes" => configurar(&u), "pdf" => salvar_pdf(&u), "colar" => { app::copy("1\t5\tAreia\n2\t8\tArgila"); println!("{:?}", dialogo::colar("Colar da planilha", "Copie as linhas no Excel e cole aqui (Ctrl+V). Colunas: Prof. (m), N (SPT), Solo.", "Substituir as linhas")); } "nome" => println!("{:?}", dialogo::pedir("Nome do elemento", "V12")), "pergunta" => { perguntar("Excluir V12 do projeto, com as ligações e os valores do outro programa?"); } _ => aviso("Não achei o arquivo.") }); }
                    "linha" => { if let Some((id, r)) = v.split_once(':') { escolher_linha(&ui, id, r.parse().unwrap_or(0)); } }
                    "restaurar" => restaurar(&ui),
                    "guardar" => { if let Err(e) = guardar_no_projeto(&ui, v == "novo") { println!("{e}"); } }
                    "levar" => { if let Err(e) = levar(&ui) { println!("{e}"); } }
                    "aba" => mudar_aba(&ui, match v { "base" => Aba::Base, "memoria" => Aba::Memoria, "3d" => Aba::Vista, _ => Aba::Resultado }),
                    "grade" => { if let Some((id, t)) = v.split_once(':') { let l = t.split('/').map(|l| l.split(',').map(|c| c.replace('.', ",")).collect()).collect(); ui.e.borrow_mut().valores.def_grade(id, l); } }   // grade=Fu:2,circ,2.5,10,,30/2,ret,…
                    campo => { ui.e.borrow_mut().valores.definir(campo, v); }
                }
            }
            construir_form(&ui);
            recalcular(&ui);
        }
        if arq != "-" { capturar(&ui, &arq); std::process::exit(0); }
        // "-": fica aberta como foi preparada, para fotografar a tela por fora (é o único jeito de ver o Mica)
        println!("mica: {}; quer: {}", ui.mica.get(), ui.prefs.get().quer_mica());
    }
    app.run().unwrap();
}
