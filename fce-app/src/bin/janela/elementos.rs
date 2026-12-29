//! Projeto completo na janela: abrir e guardar elementos, colar pilares, materiais comuns e levar esforços de um módulo ao outro.
use super::*;

pub(super) type Pergunta<'a> = &'a dyn Fn(&str) -> bool;
pub(super) fn perguntar(t: &str) -> bool { dialogo::perguntar("Confirmar", t, "Continuar") }

pub(super) fn na_aba(ui: &Ui, id: &str) -> bool { let e = ui.e.borrow(); e.modulos[e.atual].id() == id }
pub(super) fn pos_de(e: &Estado, id: &str) -> usize { e.modulos.iter().position(|m| m.id() == id).unwrap_or(0) }

/// O projeto como está agora: o da tela, o guardado ou um vazio.
pub(super) fn projeto_atual(e: &Estado) -> serde_json::Value {
    let i = pos_de(e, "proj");
    if e.atual == i { tela_proj::ler(&e.valores) } else { e.guardados.get(&i).map_or_else(pj::novo, tela_proj::ler) }
}

/// Mostra o projeto na aba dele, com o elemento pedido escolhido. As seções abertas continuam abertas.
pub(super) fn mostrar_projeto(ui: &Ui, p: &serde_json::Value, elem: &str) {
    if !na_aba(ui, "proj") { let i = pos_de(&ui.e.borrow(), "proj"); selecionar(ui, i); }
    {
        let mut e = ui.e.borrow_mut();
        let (f, v) = tela_proj::valores(p, elem, e.kgf);
        let abertas: Vec<String> = e.form.secoes.iter().zip(&e.abertas).filter(|(_, a)| **a).map(|(s, _)| s.titulo.clone()).collect();
        e.abertas = f.secoes.iter().map(|s| abertas.contains(&s.titulo)).collect();
        e.form = f; e.valores = v;
        e.itens.clear();
        e.geracao += 1;
    }
    construir_form(ui);
    recalcular(ui);
}

/// Dados de um elemento na aba do módulo dele, com o elemento marcado como aberto.
pub(super) fn abrir_elemento(ui: &Ui, id: &str, confirmar: Pergunta) -> Result<(), String> {
    let (i, v) = {
        let e = ui.e.borrow();
        let p = projeto_atual(&e);
        let el = pj::achar(&p, id).ok_or("Escolha um elemento.")?;
        let m = modulos::js(el, "modulo");
        let i = pos_de(&e, pj::aba_de(&m));
        // o que está na aba e não foi guardado se perderia
        if let Some(v) = e.guardados.get(&i) {
            let igual = |a: &Valores| a.exportar() == { let mut b = v.clone(); b.mudar_modo(false); b.exportar() };
            let guardado = e.abertos.get(&i).and_then(|x| pj::achar(&p, x)).and_then(|x| pj::para_valores(&m, &x["dados"], false).ok());
            let solto = !igual(&Valores::novo(&e.modulos[i].formulario(false), false)) && !guardado.is_some_and(|g| igual(&g));
            if solto && !confirmar(&format!("A aba {} tem dados que não foram guardados no projeto. Abrir {} troca esses dados.", e.modulos[i].titulo(), modulos::js(el, "nome"))) { return Ok(()); }
        }
        (i, pj::para_valores(&m, &el["dados"], e.kgf)?)
    };
    { let mut e = ui.e.borrow_mut(); e.guardados.insert(i, v); e.abertos.insert(i, id.to_string()); }
    selecionar(ui, i);
    Ok(())
}

/// Passa os dados da aba para o elemento aberto ou, com `novo`, para um elemento a mais.
pub(super) fn guardar_no_projeto(ui: &Ui, novo: bool) -> Result<(), String> {
    let msg = {
        let mut e = ui.e.borrow_mut();
        let a = e.atual;
        let m = pj::modulo_da_aba(e.modulos[a].id()).ok_or("Este módulo não entra no projeto.")?;
        let mut p = projeto_atual(&e);
        let id = e.abertos.get(&a).filter(|x| !novo && pj::achar(&p, x).is_some()).cloned();
        let (id, msg) = match id {
            Some(id) => {
                let el = pj::achar(&p, &id).unwrap();
                let (d, nome) = (pj::de_valores(m, &e.valores, &el["dados"])?, modulos::js(el, "nome"));
                let notas = pj::trocar_dados(&mut p, &id, d)?;
                (id, format!("{nome} guardado no projeto. {}", notas.join(" ")))
            }
            None => {
                let d = pj::de_valores(m, &e.valores, &pj::dados_novos(m))?;
                let id = pj::acrescentar(&mut p, m, d, if m == "pilares" { e.valores.txt("nome") } else { "" })?;
                let nome = pj::achar(&p, &id).map(|x| modulos::js(x, "nome")).unwrap_or_default();
                (id, format!("{nome} entrou no projeto."))
            }
        };
        let i = pos_de(&e, "proj");
        let v = tela_proj::valores(&p, &id, e.kgf).1;
        e.guardados.insert(i, v);
        e.abertos.insert(a, id);
        msg
    };
    marcar_navegacao(ui);
    ajustar(ui);
    dizer(ui, &msg);
    Ok(())
}

pub(super) const PILARES_DICA: &str = "Uma linha por pilar: nome, b, h, ℓe (cm), N e, se quiser, MA,x, MB,x, MA,y e MB,y.";

/// Pilares colados da planilha: os dados gerais são os da aba Pilares, ou os iniciais se ela tiver erro.
pub(super) fn importar_pilares(ui: &Ui, p: &mut serde_json::Value, txt: &str, un: &str) -> Result<String, String> {
    let novos = pj::dados_novos("pilares");
    let base = valores_de(&ui.e.borrow(), "pil").and_then(|(_, v)| pj::de_valores("pilares", &v, &novos).ok()).unwrap_or(novos);
    pj::pilares_colados(p, txt, &base, un)
}

/// Botões da aba Projeto.
pub(super) fn acao_projeto(ui: &Ui, nome: &str, confirmar: Pergunta) -> Result<(), String> {
    let (mut p, v) = { let e = ui.e.borrow(); (projeto_atual(&e), e.valores.clone()) };
    let id = v.txt("elem").to_string();
    let el = pj::achar(&p, &id).cloned();
    let msg;
    match nome {
        "novo" => {
            if !pj::elementos(&p).is_empty() && !confirmar("Começar um projeto vazio? O que não foi salvo em arquivo se perde.") { return Ok(()); }
            p = pj::novo(); ui.e.borrow_mut().abertos.clear(); msg = "Projeto vazio.".to_string();
        }
        "abrir" => return abrir_elemento(ui, &id, confirmar),
        "renomear" => {
            let el = el.ok_or("Escolha um elemento.")?;
            let Some(n) = dialogo::pedir("Nome do elemento", &modulos::js(&el, "nome")) else { return Ok(()) };
            pj::renomear(&mut p, &id, &n)?; msg = "Nome trocado.".into();
        }
        "excluir" => {
            let n = modulos::js(&el.ok_or("Escolha um elemento.")?, "nome");
            if !confirmar(&format!("Excluir {n} do projeto, com as ligações e os valores do outro programa?")) { return Ok(()); }
            let notas = pj::remover(&mut p, &id);
            ui.e.borrow_mut().abertos.retain(|_, x| *x != id);
            msg = format!("{n} saiu do projeto. {}", notas.join(" "));
        }
        "ligar" => {
            let (de, para) = (v.txt("lg_de"), v.txt("lg_para"));
            let m = |x: &str| pj::achar(&p, x).map(|e| modulos::js(e, "modulo")).unwrap_or_default();
            let t = pj::tipo_ligacao(&m(de), &m(para)).ok_or("Esses dois elementos não se ligam. A carga vai de laje para viga, de viga para pilar, de pilar para sapata ou bloco e entre bloco e estaca.")?;
            let n = |k: &str| { let x = v.num(k); if x >= 1.0 && x.fract() == 0.0 { serde_json::json!(x as usize - 1) } else { serde_json::Value::Null } };
            pj::ligar(&mut p, &serde_json::json!({ "tipo": t, "de": de, "para": para, "borda": v.txt("lg_borda"), "vao": n("lg_vao"), "no": n("lg_no"), "lance": n("lg_lance"), "abaixo": v.marcado("lg_abaixo") }))?;
            msg = "Ligação criada. Use \"Atualizar ligações\" para passar a carga.".into();
        }
        "desligar" => {
            let i: usize = v.txt("lg_qual").parse().unwrap_or(usize::MAX);
            if i >= pj::ligacoes(&p).len() { return Err("Escolha a ligação na seção Ligações.".into()); }
            let s = pj::remover_ligacao(&mut p, i, false);
            msg = format!("Ligação desfeita. {s}");
        }
        "pilares" => {
            let Some(t) = dialogo::colar("Pilares do Excel", PILARES_DICA, "Importar") else { return Ok(()) };
            msg = importar_pilares(ui, &mut p, &t, v.txt("pl_un"))?;
        }
        "atualizar" => {
            if pj::ligacoes(&p).is_empty() { return Err("O projeto não tem ligações.".into()); }
            let (m, er) = pj::atualizar(&mut p);
            msg = match m.len() { 0 => "Nada mudou.".to_string(), 1 => format!("Atualizada: {}", m[0]), n => format!("{n} ligações atualizadas.") };
            if !er.is_empty() { mostrar_projeto(ui, &p, &id); return Err(format!("{msg}\n\nFicaram como estavam:\n{}", er.join("\n"))); }
        }
        _ => {
            let er = pj::conferir_materiais(&p["materiais"]);
            if !er.is_empty() { return Err(er); }
            let l = pj::plano_materiais(&p);
            if l.is_empty() { return Err("Todos os elementos já estão com os materiais comuns.".into()); }
            let t: Vec<String> = l.iter().map(|m| format!("{}: {} de {} para {}", m.nome, m.campo, m.de, m.para)).collect();
            let resto = t.len().saturating_sub(25);
            if !confirmar(&format!("Mudanças no projeto:\n\n{}{}", t[..t.len() - resto].join("\n"), if resto > 0 { format!("\ne mais {resto}") } else { String::new() })) { return Ok(()); }
            pj::aplicar_materiais(&mut p, &l);
            msg = format!("{} mudanças aplicadas.", l.len());
        }
    }
    // um elemento aberto numa aba volta a mostrar os dados do projeto
    {
        let mut e = ui.e.borrow_mut();
        for (i, x) in e.abertos.clone() { if let Some(v) = pj::achar(&p, &x).and_then(|el| pj::para_valores(&modulos::js(el, "modulo"), &el["dados"], e.kgf).ok()) { if matches!(nome, "atualizar" | "desligar" | "excluir" | "materiais" | "pilares") { e.guardados.insert(i, v); } } }
    }
    mostrar_projeto(ui, &p, &id);
    dizer(ui, &msg);
    Ok(())
}

pub(super) fn rotulo_levar(id: &str) -> Option<&'static str> {
    match id { "laj" => Some("Levar à viga"), "viga" => Some("Levar ao pilar"), "pil" => Some("Levar à fundação"), "blo" => Some("Levar à estaca"), "est" => Some("Levar ao bloco"), "cont" => Some("Levar ao cálculo"), _ => None }
}

/// Valores de um módulo como estão agora: os da tela, os guardados ou os do exemplo.
pub(super) fn valores_de(e: &Estado, id: &str) -> Option<(usize, Valores)> {
    let i = e.modulos.iter().position(|m| m.id() == id)?;
    let mut v = if i == e.atual { e.valores.clone() } else { e.guardados.get(&i).cloned().unwrap_or_else(|| Valores::novo(&e.modulos[i].formulario(e.kgf), e.kgf)) };
    v.mudar_modo(e.kgf);
    Some((i, v))
}

/// Materiais comuns das fundações: mostra o plano e só aplica com a confirmação.
pub(super) fn materiais_comuns(ui: &Ui, confirmar: &dyn Fn(&str) -> bool) -> Result<(), String> {
    use fce_app::modulos::fundacao as fu;
    let (mut mods, p, atual) = {
        let e = ui.e.borrow();
        let ausente = "Módulo de fundações ausente.";
        let mods = [("sapatas", valores_de(&e, "sap").ok_or(ausente)?), ("blocos", valores_de(&e, "blo").ok_or(ausente)?), ("estacas", valores_de(&e, "est").ok_or(ausente)?)];
        let p = fu::plano(e.modulos[e.atual].id(), &mods[0].1 .1, &mods[1].1 .1, &mods[2].1 .1);
        (mods, p, e.atual)
    };
    let er = fce_app::modulos::jlista(&p, "erros");
    if !er.is_empty() { return Err(er.join("\n")); }
    if p["linhas"].as_array().is_none_or(|l| l.is_empty()) { return Err(fu::plano_texto(&p)); }
    if !confirmar(&fu::plano_texto(&p)) { return Ok(()); }
    {
        let mut e = ui.e.borrow_mut();
        for (nome, (i, v)) in mods.iter_mut() {
            fu::aplicar_plano(&p, nome, v);
            if *i == atual { e.valores = v.clone(); } else { e.guardados.insert(*i, v.clone()); }
        }
    }
    construir_form(ui);
    recalcular(ui);
    dizer(ui, "Materiais comuns aplicados aos três módulos.");
    Ok(())
}

/// Laje → viga → pilar → fundação e estaca ↔ bloco: passa as ações ao módulo seguinte e o abre.
pub(super) fn levar(ui: &Ui) -> Result<(), String> {
    let (iv, r, destino) = {
        let e = ui.e.borrow();
        let id = e.modulos[e.atual].id();
        let alvo = match id { "laj" => "viga", "viga" => "pil", "pil" => if e.valores.txt("lev_fund") == "blo" { "blo" } else { "sap" }, "blo" => "est", "est" => "blo",
            "cont" => match e.valores.txt("lev_alvo") { "cis" => "cis", "fl" => "fl", _ => "flex" }, _ => return Ok(()) };
        let (iv, mut destino) = valores_de(&e, alvo).ok_or("Módulo de destino ausente.")?;
        // calcula na hora: a tela pode ter um campo recém-digitado ainda não recalculado
        let json = fce_app::modulos::calcular(e.modulos[e.atual].as_ref(), &e.valores).json;
        use fce_app::modulos as m;
        let r = match id {
            "laj" => m::lajes::levar_para_viga(&e.valores, &json, &mut destino)?,
            "viga" => m::pilares::receber_da_viga(&e.valores, &json, &mut destino)?,
            "pil" => m::pilares::levar_para_fundacao(&e.valores, &json, alvo, &mut destino)?,
            "blo" => m::fundacao::do_bloco(&json, &mut destino)?,
            "cont" => m::continua::levar(&e.valores, &json, &mut destino)?,
            _ => m::fundacao::da_estaca(&e.valores, &m::estacas::linha_ref(&e.valores, &json), &mut destino)?,
        };
        (iv, r, destino)
    };
    ui.e.borrow_mut().guardados.insert(iv, destino);
    selecionar(ui, iv);
    dizer(ui, &r);
    Ok(())
}
