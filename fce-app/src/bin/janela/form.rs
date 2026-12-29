//! O formulário da coluna da esquerda: monta os controles de cada campo e tabela, posiciona o que está visível e guarda o que
//! se digita.
use super::*;

pub fn construir_form(ui: &Ui) { construir_form_em(ui, true) }

/// Texto de rótulo do FLTK: "@" ali é comando de símbolo.
fn rotulo(t: &str) -> String { t.replace('@', "@@") }

fn texto_mudo(t: &str) -> Frame {
    let mut r = Frame::default().with_label(&rotulo(t));
    r.set_align(Align::Left | Align::Inside | Align::Clip);
    r.set_label_color(pele::mudo());
    r.set_label_size(12);
    r
}

fn titulo_de_secao(t: &str) -> Frame {
    let mut r = Frame::default().with_label(&rotulo(t));
    r.set_align(Align::Left | Align::Inside | Align::Clip);
    r.set_label_font(Font::HelveticaBold);
    r.set_label_size(14);
    r
}

/// Monta os controles do formulário. `conservar` mantém a posição da rolagem (ao acrescentar linhas, por exemplo).
pub fn construir_form_em(ui: &Ui, conservar: bool) {
    let mut rol = ui.rol_form.clone();
    let py = if conservar { rol.yposition() } else { 0 };
    rol.scroll_to(0, 0);
    rol.clear();
    rol.begin();
    let mut itens: Vec<Item> = Vec::new();
    let form = ui.e.borrow().form.clone();
    let kgf = ui.e.borrow().kgf;
    {
        let mut e = ui.e.borrow_mut();
        let e = &mut *e;
        for c in form.campos().filter(|c| matches!(c.tipo, Tipo::Grade(_))) { let r = e.modulos[e.atual].linha_guardada(&e.valores, &c.id); if r > 0 { e.linha.entry(c.id.clone()).or_insert(r); } }
    }
    for (si, s) in form.secoes.iter().enumerate() {
        // a seção que começa por uma tabela usa a linha do título para os comandos dela
        let na_tabela = !s.recolhivel && s.campos.first().is_some_and(|c| matches!(c.tipo, Tipo::Grade(_)) && c.visivel.is_empty());
        let com_ajuda = !s.recolhivel && !s.dica.is_empty();
        if s.recolhivel {
            let mut b = Button::default().with_label(&s.titulo);
            let ui2 = ui.clone();
            pele::dobra(&mut b, move || { let e = ui2.e.try_borrow().ok()?; Some((*e.abertas.get(si)?, e.form.secoes.get(si)?.resumido(&e.valores))) });
            let ui2 = ui.clone();
            b.set_callback(move |_| { { let mut e = ui2.e.borrow_mut(); e.abertas[si] = !e.abertas[si]; } relayout(&ui2); });
            itens.push(Item { t: Tipo2::Cabeca, ws: vec![b.as_base_widget()], secao: si });
        } else {
            let mut ws = if na_tabela { vec![] } else { vec![titulo_de_secao(&s.titulo).as_base_widget()] };
            if com_ajuda {
                let mut b = Button::default();
                pele::comando(&mut b, "ajuda");
                b.set_tooltip("Ajuda desta seção");
                let ui2 = ui.clone();
                b.set_callback(move |_| { { let mut e = ui2.e.borrow_mut(); if !e.ajudas.remove(&si) { e.ajudas.insert(si); } } relayout(&ui2); });
                ws.push(b.as_base_widget());
            }
            if !ws.is_empty() { itens.push(Item { t: Tipo2::Titulo, ws, secao: si }); }
        }
        let dica = |itens: &mut Vec<Item>| if !s.dica.is_empty() {
            let mut d = texto_mudo(&s.dica);
            d.set_align(Align::Left | Align::Inside | Align::Wrap | Align::Top);
            itens.push(Item { t: Tipo2::Dica(s.dica.clone()), ws: vec![d.as_base_widget()], secao: si });
        };
        // a ajuda pedida aparece junto do título; a da seção que abre, no fim dela
        if com_ajuda && !na_tabela { dica(&mut itens); }
        for (k, c) in s.campos.iter().enumerate() {
            let figs = { let e = ui.e.borrow(); figuras::do_campo(e.modulos[e.atual].id(), &c.id) };
            if let Some(f) = figs {
                itens.push(Item { t: Tipo2::Figuras, ws: criar_figuras(ui, &f.itens), secao: si });
                if f.substitui { continue; }
                itens.push(Item { t: Tipo2::Croqui, ws: criar_croqui(ui), secao: si });
            }
            let titulo = na_tabela && k == 0;
            let ws = criar_campo(ui, c, kgf, if titulo { &s.titulo } else if s.recolhivel && s.campos.len() == 1 { "" } else { &c.rotulo }, titulo);
            itens.push(Item { t: Tipo2::Campo { c: c.clone(), titulo }, ws, secao: si });
        }
        if s.recolhivel || na_tabela { dica(&mut itens); }
    }
    let mut fim = Frame::default();
    fim.set_frame(FrameType::FlatBox);
    fim.set_color(pele::linha());
    rol.end();
    { let mut e = ui.e.borrow_mut(); e.itens = itens; e.fim = Some(fim); }
    relayout(ui);
    ui.rol_form.clone().scroll_to(0, py);
}

/// Troca as linhas da tabela pelas coladas e diz no pé o que leu.
pub fn colar_na_tabela(ui: &Ui, id: &str, g: &formulario::Grade, txt: &str) -> Result<(), String> {
    let l = colar::ler(txt, g)?;
    {
        let mut e = ui.e.borrow_mut();
        let e = &mut *e;
        let mut linhas = l.linhas;
        // nas tabelas que seguem outra (apoios, momentos por lance), o número de linhas não muda
        if g.presa { let antes = e.valores.grade(id); linhas.truncate(antes.len()); linhas.extend(antes.into_iter().skip(linhas.len())); }
        e.valores.def_grade(id, linhas);
        e.modulos[e.atual].tabela_trocada(&mut e.valores, id);
        e.modulos[e.atual].linha_escolhida(&mut e.valores, id, 0);
        e.linha.clear();
    }
    reconstruir_adiado(ui);
    dizer(ui, &l.aviso);
    Ok(())
}

/// Acrescenta uma linha no fim da tabela ou tira a escolhida; o módulo acerta o que depende dela.
fn mudar_linhas(ui: &Ui, id: &str, entra: bool) {
    {
        let mut e = ui.e.borrow_mut();
        let e = &mut *e;
        let n = e.valores.linhas(id);
        let r = e.linha.get(id).copied().unwrap_or(0).min(n.saturating_sub(1));
        if entra {
            let Some(r) = e.valores.inserir_linha(id, n.saturating_sub(1)) else { return };
            e.modulos[e.atual].linha_mudou(&mut e.valores, id, r, true);
            marcar_linha(e, id, r);
        } else {
            if !e.valores.tirar_linha(id, r) { return; }
            e.modulos[e.atual].linha_mudou(&mut e.valores, id, r, false);
            marcar_linha(e, id, r.min(n.saturating_sub(2)));
        }
    }
    reconstruir_adiado(ui);
}

/// Refaz o formulário depois que o callback do botão terminou (um widget não pode se apagar dentro do próprio callback).
fn reconstruir_adiado(ui: &Ui) {
    let ui2 = ui.clone();
    app::add_timeout3(0.0, move |_| { construir_form(&ui2); agendar(&ui2); });
}

/// As seções de viga têm desenho; as do pilar não, porque a posição do L ali é outra coisa.
fn de_secoes(ops: &[Opcao]) -> bool { ops.iter().any(|o| o.valor == "LI") }

/// Botões com desenho: a escolha preenche os campos ligados a ela e acerta as listas que os mostram.
fn criar_figuras(ui: &Ui, itens: &[figuras::Figura]) -> Vec<Widget> {
    itens.iter().map(|f| {
        let mut b = Button::default().with_label(&f.rotulo);
        b.set_tooltip(&f.dica);
        let (ui2, f2) = (ui.clone(), f.clone());
        pele::figura(&mut b, move || { let e = ui2.e.try_borrow().ok()?; Some((f2.svg(), f2.escolhida(&e.valores))) });
        let (ui2, f2) = (ui.clone(), f.clone());
        b.set_callback(move |_| {
            {
                let mut e = ui2.e.borrow_mut();
                for (id, x) in &f2.define { e.valores.definir(id, x); }
                for it in &e.itens {
                    let Tipo2::Campo { c, .. } = &it.t else { continue };
                    let (Tipo::Lista(ops), Some((_, x))) = (&c.tipo, f2.define.iter().find(|d| d.0 == c.id)) else { continue };
                    // SAFETY: o segundo controle de um campo de lista é sempre a Choice feita em `criar_campo`
                    if let Some(i) = ops.iter().position(|o| o.valor == *x) { unsafe { Choice::from_widget_ptr(it.ws[1].as_widget_ptr()) }.set_value(i as i32); }
                }
            }
            relayout(&ui2);
            agendar(&ui2);
        });
        b.as_base_widget()
    }).collect()
}

/// O contorno da laje entre as listas das quatro bordas e o comando que mostra os casos prontos.
fn criar_croqui(ui: &Ui) -> Vec<Widget> {
    let mut f = Frame::default();
    let ui2 = ui.clone();
    f.draw(move |f| {
        let Ok(e) = ui2.e.try_borrow() else { return };
        pele::laje(f.x(), f.y(), f.w(), f.h(), ["esq", "dir", "inf", "sup"].map(|b| e.valores.txt(b).chars().next().unwrap_or('A')));
    });
    let mut b = Button::default().with_label("Casos prontos");
    pele::comando(&mut b, "");
    let ui2 = ui.clone();
    b.set_callback(move |_| { { let mut e = ui2.e.borrow_mut(); e.casos = !e.casos; } relayout(&ui2); });
    vec![f.as_base_widget(), b.as_base_widget()]
}

/// Lista do formulário com as opções dadas.
fn criar_lista(ops: &[Opcao], valor: &str) -> Choice {
    let mut ch = Choice::default();
    pele::lista(&mut ch);
    ch.set_color(pele::no_fundo());
    ch.set_text_size(13);
    for o in ops { ch.add_choice(&escapar_menu(&o.rotulo)); }
    if let Some(i) = ops.iter().position(|o| o.valor == valor) { ch.set_value(i as i32); }
    if de_secoes(ops) { pele::lista_secoes(&mut ch, ops.iter().map(|o| (o.valor.clone(), o.rotulo.clone())).collect()); }
    ch
}

fn criar_numero(valor: &str, unid: &str, dica: &str) -> Input {
    let mut inp = Input::default();
    inp.set_value(valor);
    inp.set_text_size(13);
    pele::campo_com_unidade(&mut inp, unid, dica);
    inp.set_trigger(fltk::enums::CallbackTrigger::Changed);
    inp
}

fn criar_campo(ui: &Ui, c: &Campo, kgf: bool, nome: &str, titulo: bool) -> Vec<Widget> {
    let valor = ui.e.borrow().valores.txt(&c.id).to_string();
    let id = c.id.clone();
    match &c.tipo {
        Tipo::Num { unid: u, dica } => {
            let r = texto_mudo(&c.rotulo);
            let mut inp = criar_numero(&valor, &u.as_deref().map(|x| unid::rotulo(x, kgf)).unwrap_or_default(), dica);
            if !dica.is_empty() { inp.set_tooltip(dica); }
            let ui2 = ui.clone();
            inp.set_callback(move |w| { ui2.e.borrow_mut().valores.definir(&id, &w.value()); agendar(&ui2); });
            vec![r.as_base_widget(), inp.as_base_widget()]
        }
        Tipo::Lista(ops) => {
            let r = texto_mudo(&c.rotulo);
            let mut ch = criar_lista(ops, &valor);
            let (ui2, ops2) = (ui.clone(), ops.clone());
            ch.set_callback(move |w| {
                let i = w.value();
                if i >= 0 { ui2.e.borrow_mut().valores.definir(&id, &ops2[i as usize].valor); relayout(&ui2); agendar(&ui2); }
            });
            vec![r.as_base_widget(), ch.as_base_widget()]
        }
        Tipo::Alterna(ops) => {
            let mut fundo = Frame::default();
            fundo.set_frame(pele::BANDEJA);
            fundo.set_color(pele::fundo());
            let mut bs: Vec<Button> = Vec::new();
            for o in ops {
                let mut b = Button::default().with_label(&o.rotulo);
                pele::botao(&mut b, FrameType::FlatBox, pele::bandeja());
                estilo_toggle(&mut b, o.valor == valor);
                if id == "secao" { pele::botao_secao(&mut b, &o.valor); }
                bs.push(b);
            }
            let vals: Vec<String> = ops.iter().map(|o| o.valor.clone()).collect();
            for (i, b) in bs.clone().into_iter().enumerate() {
                let (ui2, id2, irmaos, vals2) = (ui.clone(), id.clone(), bs.clone(), vals.clone());
                let mut b = b;
                b.set_callback(move |_| {
                    ui2.e.borrow_mut().valores.definir(&id2, &vals2[i]);
                    for (j, o) in irmaos.iter().enumerate() { let mut o = o.clone(); estilo_toggle(&mut o, j == i); }
                    relayout(&ui2);
                    agendar(&ui2);
                });
            }
            std::iter::once(fundo.as_base_widget()).chain(bs.iter().map(|b| b.as_base_widget())).collect()
        }
        Tipo::Escolha(ops) => {
            let bs: Vec<Button> = ops.iter().map(|o| {
                let mut b = Button::default().with_label(&rotulo(&o.rotulo));
                pele::item_de_lista(&mut b);
                b
            }).collect();
            let marcar = |bs: &[Button], ops: &[Opcao], v: &str| for (b, o) in bs.iter().zip(ops) { pele::escolher_item(&mut b.clone(), o.valor == v); };
            marcar(&bs, ops, &valor);
            for (i, b) in bs.iter().enumerate() {
                let (ui2, id2, irmaos, ops2) = (ui.clone(), id.clone(), bs.clone(), ops.clone());
                b.clone().set_callback(move |_| {
                    ui2.e.borrow_mut().valores.definir(&id2, &ops2[i].valor);
                    marcar(&irmaos, &ops2, &ops2[i].valor);
                    ui2.rol_res.clone().scroll_to(0, 0);
                    agendar(&ui2);
                });
            }
            bs.iter().map(|b| b.as_base_widget()).collect()
        }
        Tipo::Nota(t) => {
            let mut r = texto_mudo(t);
            r.set_align(Align::Left | Align::Inside | Align::Wrap | Align::Top);
            vec![r.as_base_widget()]
        }
        Tipo::Acoes(l) => l.iter().map(|a| {
            let mut b = Button::default().with_label(&rotulo(&a.rotulo));
            pele::botao(&mut b, if a.principal { pele::ACENTO } else { pele::BOTAO }, pele::fundo());
            if a.principal { b.set_label_font(Font::HelveticaBold); }
            let (ui2, nome) = (ui.clone(), a.nome);
            // a ação pode refazer o formulário, com este botão dentro
            b.set_callback(move |_| { let ui3 = ui2.clone(); app::add_timeout3(0.0, move |_| if let Err(e) = acao_projeto(&ui3, nome, &perguntar) { aviso(&e); }); });
            b.as_base_widget()
        }).collect(),
        Tipo::Grade(g) => criar_tabela(ui, c, g, kgf, nome, titulo),
        Tipo::Marca => {
            let mut k = CheckButton::default().with_label(&c.rotulo);
            pele::marca(&mut k, pele::fundo());
            k.set_label_size(13);
            k.set_checked(valor == "1");
            let ui2 = ui.clone();
            k.set_callback(move |w| { ui2.e.borrow_mut().valores.definir(&id, if w.is_checked() { "1" } else { "0" }); relayout(&ui2); agendar(&ui2); });
            vec![k.as_base_widget()]
        }
    }
}

/// Onde fica cada controle de uma tabela na lista deles: nome, tirar, colar, acrescentar; os títulos das colunas; as células; e,
/// se houver colunas de detalhe, o nome da linha escolhida e um rótulo e um controle para cada uma.
struct Malha { vis: Vec<usize>, det: Vec<usize>, nl: usize }
const CAB: usize = 4;
impl Malha {
    fn nova(g: &formulario::Grade, nl: usize) -> Malha {
        let (det, vis) = (0..g.colunas.len()).partition(|c| g.colunas[*c].detalhe.is_some());
        Malha { vis, det, nl }
    }
    fn cel(&self, r: usize, k: usize) -> usize { CAB + self.vis.len() * (r + 1) + k }
    fn nome_det(&self) -> usize { self.cel(self.nl, 0) }
    fn det(&self, k: usize) -> usize { self.nome_det() + 1 + 2 * k }
}

fn criar_tabela(ui: &Ui, c: &Campo, g: &formulario::Grade, kgf: bool, nome: &str, titulo: bool) -> Vec<Widget> {
    let id = c.id.clone();
    let nl = ui.e.borrow().valores.linhas(&id);
    let m = Malha::nova(g, nl);
    let r = if titulo { titulo_de_secao(nome) } else { texto_mudo(nome) };
    let (mut menos, mut cola, mut mais) = (Button::default(), Button::default(), Button::default().with_label(&if g.linha.is_empty() { "Adicionar".into() } else { format!("Adicionar {}", g.linha.to_lowercase()) }));
    pele::comando(&mut menos, "apagar"); pele::comando(&mut cola, "colar"); pele::comando(&mut mais, "mais");
    menos.set_tooltip(&if g.linha.is_empty() { "Tirar a linha escolhida".into() } else { format!("Tirar o {} escolhido", g.linha.to_lowercase()) });
    cola.set_tooltip("Colar linhas copiadas do Excel");
    if nl >= g.max { mais.deactivate(); }
    if nl <= g.min { menos.deactivate(); }
    { let (ui2, id2) = (ui.clone(), id.clone()); mais.set_callback(move |_| mudar_linhas(&ui2, &id2, true)); }
    { let (ui2, id2) = (ui.clone(), id.clone()); menos.set_callback(move |_| mudar_linhas(&ui2, &id2, false)); }
    { let (ui2, id2, g2) = (ui.clone(), id.clone(), g.clone()); cola.set_callback(move |_| {
        let cols: Vec<String> = g2.colunas.iter().map(|co| match &co.unid { Some(u) => format!("{} ({})", co.rotulo, unid::rotulo(u, kgf)), None => co.rotulo.clone() }).collect();
        let Some(t) = dialogo::colar("Colar da planilha", &format!("Copie as linhas no Excel e cole aqui (Ctrl+V). Colunas: {}.", cols.join(", ")), "Substituir as linhas") else { return };
        if let Err(e) = colar_na_tabela(&ui2, &id2, &g2, &t) { aviso(&e); }
    }); }
    let mut ws = vec![r.as_base_widget(), menos.as_base_widget(), cola.as_base_widget(), mais.as_base_widget()];
    for ci in &m.vis {
        let mut h = texto_mudo("");
        h.set_align(Align::Inside | Align::Bottom | if g.colunas[*ci].lista.is_some() { Align::Left } else { Align::Right });
        if g.colunas[*ci].lista.as_ref().is_some_and(|o| de_secoes(o)) { h.set_align(Align::Inside | Align::Bottom); }
        ws.push(h.as_base_widget());
    }
    // o que mudar de tamanho ou de visibilidade com o valor da célula
    let mexe = g.colunas.iter().any(|co| co.nao_se.is_some());
    for ri in 0..nl {
        for &ci in &m.vis {
            let co = &g.colunas[ci];
            let txt = ui.e.borrow().valores.cel(&id, ri, ci).to_string();
            let (ui2, id2) = (ui.clone(), id.clone());
            let (ui3, id3) = (ui.clone(), id.clone());
            let escolhe = move || escolher_linha(&ui3, &id3, ri);
            if let Some(ops) = &co.lista {
                let mut ch = criar_lista(ops, &txt);
                ch.set_frame(pele::CELULA);
                let ops2 = ops.clone();
                ch.handle(move |_, ev| { if ev == Event::Push { escolhe(); } false });
                ch.set_callback(move |w| {
                    let i = w.value();
                    if i >= 0 { ui2.e.borrow_mut().valores.def_cel(&id2, ri, ci, &ops2[i as usize].valor); if mexe { relayout(&ui2); } agendar(&ui2); }
                });
                ws.push(ch.as_base_widget());
            } else {
                let mut inp = Input::default();
                inp.set_value(&txt);
                inp.set_text_size(13);
                pele::celula(&mut inp, escolhe);
                inp.set_trigger(fltk::enums::CallbackTrigger::Changed);
                inp.set_callback(move |w| { ui2.e.borrow_mut().valores.def_cel(&id2, ri, ci, &w.value()); agendar(&ui2); });
                ws.push(inp.as_base_widget());
            }
        }
    }
    if m.det.is_empty() { return ws; }
    ws.push(titulo_de_secao("").as_base_widget());
    for &ci in &m.det {
        let co = &g.colunas[ci];
        ws.push(texto_mudo(co.detalhe.as_deref().unwrap_or(&co.rotulo)).as_base_widget());
        let (ui2, id2) = (ui.clone(), id.clone());
        // o controle é um só para todas as linhas: grava na escolhida
        let grava = move |t: &str| { { let mut e = ui2.e.borrow_mut(); let r = e.linha.get(&id2).copied().unwrap_or(0); e.valores.def_cel(&id2, r, ci, t); } agendar(&ui2); };
        if let Some(ops) = &co.lista {
            let mut ch = criar_lista(ops, "");
            let ops2 = ops.clone();
            ch.set_callback(move |w| { let i = w.value(); if i >= 0 { grava(&ops2[i as usize].valor); } });
            ws.push(ch.as_base_widget());
        } else {
            let mut inp = criar_numero("", &co.unid.as_deref().map(|u| unid::rotulo(u, kgf)).unwrap_or_default(), "");
            inp.set_callback(move |w| grava(&w.value()));
            ws.push(inp.as_base_widget());
        }
    }
    ws
}

/// Guarda a linha escolhida. Verdadeiro se o resultado depende dela.
fn marcar_linha(e: &mut Estado, id: &str, r: usize) -> bool {
    e.linha.insert(id.into(), r);
    let muda = e.modulos[e.atual].linha_escolhida(&mut e.valores, id, r);
    if muda {
        let n = e.valores.linhas(id);
        for c in e.form.campos() { if matches!(c.tipo, Tipo::Grade(_)) && e.valores.linhas(&c.id) == n { e.linha.insert(c.id.clone(), r); } }
    }
    muda
}

/// Marca a linha da tabela; o detalhe e o desenho passam a ser os dela.
pub fn escolher_linha(ui: &Ui, id: &str, r: usize) {
    let muda = {
        let Ok(mut e) = ui.e.try_borrow_mut() else { return };
        if e.linha.get(id).copied().unwrap_or(0) == r { return; }
        marcar_linha(&mut e, id, r)
    };
    relayout(ui);
    if muda { return agendar(ui); }
    let no_desenho = { let e = ui.e.borrow(); e.aba == Aba::Resultado && e.modulos[e.atual].grade_do_desenho().is_some_and(|g| g.0 == id) };
    if no_desenho { let ui2 = ui.clone(); app::add_timeout3(0.0, move |_| desenhar(&ui2)); }
}

/// Largura de um texto na letra da interface.
pub fn larg_texto(t: &str, tam: f64) -> i32 { fontes().ui.largura(t, tam).ceil() as i32 }

/// Reparte `total` entre as colunas de uma tabela de entrada. Se não couber o que cada uma quer, as listas cedem primeiro
/// (até `minimo`, que é 0 nas outras colunas; a lista aberta mostra o texto inteiro) e depois todas na mesma proporção.
fn larguras_colunas(quer: &[i32], minimo: &[i32], total: i32) -> Vec<i32> {
    let mut l = quer.to_vec();
    let falta = l.iter().sum::<i32>() - total;
    let folga: i32 = l.iter().zip(minimo).filter(|x| *x.1 > 0).map(|x| (*x.0 - *x.1).max(0)).sum();
    if falta > 0 && folga > 0 {
        let tira = falta.min(folga);
        for (x, m) in l.iter_mut().zip(minimo) { if *m > 0 { *x -= ((*x - *m).max(0) * tira + folga - 1) / folga; } }
    }
    let soma = l.iter().sum::<i32>().max(1);
    let mut l: Vec<i32> = l.iter().map(|x| x * total / soma).collect();
    // as sobras do arredondamento ficam na última, para a linha escolhida ir até a margem
    let resto = total - l.iter().sum::<i32>();
    if let Some(x) = l.last_mut() { *x += resto; }
    l
}

/// Quebra o cabeçalho da coluna entre palavras, para caber na largura dela.
fn quebrar_cabecalho(t: &str, larg: i32) -> String {
    let mut s = String::new();
    let mut linha = String::new();
    for p in t.split(' ') {
        let junto = if linha.is_empty() { p.to_string() } else { format!("{linha} {p}") };
        if linha.is_empty() || larg_texto(&junto, 12.0) <= larg { linha = junto; } else { s += &linha; s.push('\n'); linha = p.to_string(); }
    }
    s + &linha
}

pub fn altura_texto(t: &str, larg: i32, tam: i32) -> i32 {
    fltk::draw::set_font(Font::Helvetica, tam);
    fltk::draw::wrap_measure(&rotulo(t), larg, false).1
}

/// Largura das listas em volta do desenho das bordas da laje.
const LADO_CRUZ: i32 = 104;

/// O campo cabe em meia largura, ao lado de outro?
fn meia_largura(c: &Campo, meia: i32) -> bool {
    if larg_texto(&c.rotulo, 12.0) > meia { return false; }
    match &c.tipo {
        Tipo::Num { .. } => true,
        Tipo::Lista(ops) => ops.iter().all(|o| larg_texto(&o.rotulo, 13.0) + 34 <= meia),
        _ => false,
    }
}

/// Posiciona os controles do formulário conforme o que está visível e aberto.
pub fn relayout(ui: &Ui) {
    let e = ui.e.borrow();
    let rol = &ui.rol_form;
    let ox = rol.x();
    // no topo o FLTK dá uma posição negativa (a folga acima do 1º controle), que empurraria tudo para baixo a cada vez
    let oy = rol.y() - rol.yposition().max(0);
    let w = (rol.w() - ROLAGEM).max(220);
    const ENTRE: i32 = 12;
    let meia = (w - ENTRE) / 2;
    let mut y = oy;
    // campo de meia largura à espera do vizinho: o começo da linha dele
    let mut par: Option<i32> = None;
    let por = |ws: &Widget, x: i32, y: i32, w: i32, h: i32| { let mut c = ws.clone(); c.show(); c.resize(x, y, w, h); };
    // o FLTK afasta 3 pontos o texto da borda do rótulo
    let escrever = |ws: &Widget, x: i32, y: i32, w: i32, h: i32| por(ws, x - 3, y, w + 6, h);
    let esconde = |ws: &[Widget]| { for w in ws { let mut w = w.clone(); w.resize(ox, oy, 0, 0); w.hide(); } };
    // rótulo em cima e controle embaixo, na meia coluna que estiver livre
    let campo = |r: &Widget, c: &Widget, cabe: bool, y: &mut i32, par: &mut Option<i32>| {
        let (x, topo, larg) = match (cabe, par.take()) {
            (true, Some(t)) => (ox + meia + ENTRE, t, meia),
            (true, None) => { *par = Some(*y); let t = *y; *y += 20 + CAMPO + 10; (ox, t, meia) }
            (false, _) => { let t = *y; *y += 20 + CAMPO + 10; (ox, t, w) }
        };
        escrever(r, x, topo, larg, 16);
        por(c, x, topo + 20, larg, CAMPO);
    };
    let mut dobras = false;
    // começo do último título e do quadro das bordas da laje
    let (mut y_titulo, mut cruz) = (oy, None);
    for (n, it) in e.itens.iter().enumerate() {
        let s = &e.form.secoes[it.secao];
        let aberta = !s.recolhivel || e.abertas[it.secao];
        if !e.valores.secao_visivel(s) { esconde(&it.ws); continue; }
        if !matches!(it.t, Tipo2::Campo { .. }) { par = None; }
        match &it.t {
            Tipo2::Titulo => {
                // só o botão de ajuda: o título está na tabela que vem a seguir
                let com_nome = it.ws.len() == 2 || s.dica.is_empty();
                if y > oy { y += 8; }
                y_titulo = y;
                let lt = fontes().ui_negrito.largura(&s.titulo, 14.0).ceil() as i32;
                if com_nome { escrever(&it.ws[0], ox, y, w - 28, 24); }
                if !s.dica.is_empty() { por(&it.ws[it.ws.len() - 1], ox + (lt + 6).min(w - 24), y, 24, 24); }
                if com_nome { y += 32; }
                dobras = false;
            }
            Tipo2::Cabeca => {
                if !dobras && y > oy { y += 6; }
                por(&it.ws[0], ox, y, w, 38);
                y += 38;
                dobras = true;
            }
            Tipo2::Dica(t) => {
                if if s.recolhivel { !aberta } else { !e.ajudas.contains(&it.secao) } { esconde(&it.ws); continue; }
                let h = altura_texto(t, w, 12) + 2;
                escrever(&it.ws[0], ox, y, w, h);
                y += h + 12;
            }
            Tipo2::Croqui => {
                let lm = pele::larg_comando(&it.ws[1].label()) - 18;
                por(&it.ws[1], ox + w - lm, y_titulo, lm, 24);
                // as listas de cima e de baixo no meio, as dos lados na altura do desenho
                por(&it.ws[0], ox + LADO_CRUZ + 8, y + 58, w - 2 * LADO_CRUZ - 16, 74);
                cruz = Some(y);
                y += 194;
            }
            Tipo2::Figuras => {
                let s_abre = e.itens.get(n + 1).is_some_and(|i| matches!(i.t, Tipo2::Croqui)) && !e.casos;
                if !aberta || it.ws.is_empty() || s_abre { esconde(&it.ws); continue; }
                let lw = (w + 8) / 3;
                for (k, b) in it.ws.iter().enumerate() { por(b, ox + k as i32 % 3 * lw, y + k as i32 / 3 * 64, lw - 8, 56); }
                y += it.ws.len().div_ceil(3) as i32 * 64 + 6;
            }
            Tipo2::Campo { c, titulo } => {
                if !aberta || !e.valores.visivel(c) { esconde(&it.ws); continue; }
                if let (Some(y0), Some((x, dy))) = (cruz, match c.id.as_str() { "sup" => Some(((w - LADO_CRUZ) / 2, 0)), "esq" => Some((0, 66)), "dir" => Some((w - LADO_CRUZ, 66)), "inf" => Some(((w - LADO_CRUZ) / 2, 136)), _ => None }) {
                    escrever(&it.ws[0], ox + x, y0 + dy, LADO_CRUZ, 16);
                    por(&it.ws[1], ox + x, y0 + dy + 18, LADO_CRUZ, CAMPO);
                    continue;
                }
                match &c.tipo {
                    Tipo::Num { .. } | Tipo::Lista(_) => {
                        // sem vizinho para dividir a linha, o campo vai até o fim dela
                        let vizinho = || e.itens[n + 1..].iter().take_while(|i| i.secao == it.secao).find_map(|i| match &i.t { Tipo2::Campo { c, .. } if e.valores.visivel(c) => Some(matches!(c.tipo, Tipo::Num { .. } | Tipo::Lista(_)) && meia_largura(c, meia)), Tipo2::Campo { .. } | Tipo2::Dica(_) => None, _ => Some(false) }).unwrap_or(false);
                        let cabe = meia_largura(c, meia) && (par.is_some() || vizinho());
                        campo(&it.ws[0], &it.ws[1], cabe, &mut y, &mut par)
                    }
                    Tipo::Escolha(_) => {
                        par = None;
                        for b in &it.ws { por(b, ox, y, w, 30); y += 30; }
                        y += 8;
                    }
                    Tipo::Nota(t) => {
                        par = None;
                        let h = altura_texto(t, w, 12) + 2;
                        escrever(&it.ws[0], ox, y, w, h);
                        y += h + 10;
                    }
                    Tipo::Acoes(_) => {
                        par = None;
                        let n = it.ws.len() as i32;
                        let l = (w - ENTRE * (n - 1)) / n.max(1);
                        for (k, b) in it.ws.iter().enumerate() { por(b, ox + k as i32 * (l + ENTRE), y, l, CAMPO); }
                        y += CAMPO + 10;
                    }
                    Tipo::Alterna(_) => {
                        par = None;
                        segmentos(&it.ws[0], &it.ws[1..], ox, y, w);
                        y += 34 + 12;
                    }
                    Tipo::Marca => {
                        par = None;
                        let h = altura_texto(&c.rotulo, w - 27, 13).max(18) + 6;
                        por(&it.ws[0], ox, y, w, h);
                        y += h + 6;
                    }
                    Tipo::Grade(g) => {
                        par = None;
                        let (id, m) = (&c.id, Malha::nova(g, e.valores.linhas(&c.id)));
                        let sel = e.linha.get(id).copied().unwrap_or(0).min(m.nl.saturating_sub(1));
                        // linha dos comandos; a tabela presa a outra só aceita colar
                        if *titulo && y > oy && s.dica.is_empty() { y += 8; }
                        let fixa = g.presa || g.min >= g.max;
                        let mut x = ox + w;
                        let lm = pele::larg_comando(&it.ws[3].label());
                        if fixa { esconde(&it.ws[3..4]); } else { x -= lm; por(&it.ws[3], x, y, lm, 24); }
                        if g.min >= g.max && !g.presa { esconde(&it.ws[2..3]); } else { x -= 28; por(&it.ws[2], x, y, 26, 24); }
                        if fixa || m.nl == 0 { esconde(&it.ws[1..2]); } else { x -= 28; por(&it.ws[1], x, y, 26, 24); }
                        let ln = if *titulo { fontes().ui_negrito.largura(&s.titulo, 14.0).ceil() as i32 + 4 } else { w };
                        escrever(&it.ws[0], ox, y, (x - ox - 4).min(ln).max(1), 24);
                        // o nome (e a ajuda ao lado dele) não cabe junto dos comandos: fica em cima deles
                        let (precisa, alto) = if *titulo { (ln + if s.dica.is_empty() { 0 } else { 28 }, 24) } else { (larg_texto(&it.ws[0].label(), 12.0), 18) };
                        if precisa > x - ox - 4 {
                            escrever(&it.ws[0], ox, y, if *titulo { ln.min(w - 28) } else { w }, alto);
                            for b in &it.ws[1..4] { if b.visible() { por(b, b.x(), y + alto, b.w(), 24); } }
                            y += alto;
                        }
                        if x < ox + w || !it.ws[0].label().is_empty() { y += 28; }
                        if m.nl == 0 { esconde(&it.ws[CAB..]); y += 6; continue; }
                        let rotulos: Vec<String> = m.vis.iter().map(|ci| { let co = &g.colunas[*ci]; match &co.unid { Some(u) => format!("{}\n{}", co.rotulo, unid::rotulo(u, e.kgf)), None => co.rotulo.clone() } }).collect();
                        // a lista de seções mostra só o desenho: cabe em menos
                        let minimo: Vec<i32> = m.vis.iter().map(|ci| match &g.colunas[*ci].lista { Some(ops) if de_secoes(ops) => 0, Some(_) => 56, None => 0 }).collect();
                        let quer: Vec<i32> = m.vis.iter().zip(&rotulos).map(|(&ci, rot)| {
                            let palavra = rot.split([' ', '\n']).map(|p| larg_texto(p, 12.0)).max().unwrap_or(0) + 8;
                            let conteudo = match &g.colunas[ci].lista {
                                Some(ops) if de_secoes(ops) => 38,
                                Some(ops) => ops.iter().map(|o| larg_texto(&o.rotulo, 13.0)).max().unwrap_or(0) + 26,
                                None => (0..m.nl).map(|r| larg_texto(e.valores.cel(id, r, ci), 13.0)).max().unwrap_or(0) + 14,
                            };
                            palavra.max(conteudo).max(34)
                        }).collect();
                        let larguras = larguras_colunas(&quer, &minimo, w);
                        let xs: Vec<i32> = larguras.iter().scan(ox, |x, l| { let a = *x; *x += l; Some(a) }).collect();
                        let cab: Vec<String> = rotulos.iter().zip(&larguras).map(|(r, l)| r.split('\n').map(|r| quebrar_cabecalho(r, *l - 8)).collect::<Vec<_>>().join("\n")).collect();
                        let hc = cab.iter().map(|t| t.lines().count()).max().unwrap_or(1) as i32 * 15 + 5;
                        for k in 0..m.vis.len() { let mut h = it.ws[CAB + k].clone(); h.set_label(&rotulo(&cab[k])); por(&h, xs[k] + 1, y, larguras[k] - 2, hc); }
                        y += hc;
                        for r in 0..m.nl {
                            for k in 0..m.vis.len() {
                                let mut cel = it.ws[m.cel(r, k)].clone();
                                cel.set_color(if r == sel && (m.nl > 1 || !m.det.is_empty()) { pele::acento_fundo() } else { pele::fundo() });
                                por(&cel, xs[k], y, larguras[k], LINHA);
                            }
                            y += LINHA;
                        }
                        y += 12;
                        if m.det.is_empty() { continue; }
                        let mut t = it.ws[m.nome_det()].clone();
                        t.set_label(&format!("{} {}", if g.linha.is_empty() { "Linha" } else { &g.linha }, sel + 1));
                        escrever(&t, ox, y, w, 24);
                        y += 30;
                        for (k, &ci) in m.det.iter().enumerate() {
                            let (r, w2) = (m.det(k), &it.ws[m.det(k) + 1]);
                            let co = &g.colunas[ci];
                            if co.nao_se.as_ref().is_some_and(|(q, x)| e.valores.cel(id, sel, *q) == x) { esconde(&it.ws[r..r + 2]); continue; }
                            let txt = e.valores.cel(id, sel, ci);
                            // SAFETY: em `criar_tabela`, a coluna com lista tem uma Choice e as outras, um Input
                            unsafe {
                                match &co.lista {
                                    Some(ops) => { if let Some(i) = ops.iter().position(|o| o.valor == txt) { Choice::from_widget_ptr(w2.as_widget_ptr()).set_value(i as i32); } }
                                    None => { let mut i = Input::from_widget_ptr(w2.as_widget_ptr()); if i.value() != txt { i.set_value(txt); } }
                                }
                            }
                            campo(&it.ws[r], w2, larg_texto(co.detalhe.as_deref().unwrap_or(""), 12.0) <= meia, &mut y, &mut par);
                        }
                        par = None;
                        y += 4;
                    }
                }
            }
        }
    }
    // o traço debaixo da última seção fechada
    if let Some(f) = &e.fim { let mut f = f.clone(); f.resize(ox, y, if dobras { w } else { 0 }, 1); }
    drop(e);
    ui.rol_form.clone().redraw();
}

/// Opções lado a lado sobre a faixa cinza.
pub fn segmentos(faixa: &Widget, bs: &[Widget], x: i32, y: i32, w: i32) {
    let mut f = faixa.clone();
    f.show();
    f.resize(x, y, w, 34);
    let n = bs.len().max(1) as i32;
    for (k, b) in bs.iter().enumerate() {
        let (a, z) = (x + 2 + (w - 4) * k as i32 / n, x + 2 + (w - 4) * (k as i32 + 1) / n);
        let mut b = b.clone();
        b.show();
        b.resize(a, y + 2, z - a, 30);
    }
}

