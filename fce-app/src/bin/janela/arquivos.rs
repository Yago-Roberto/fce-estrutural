//! Botões de arquivo: abrir, salvar, imagem, DXF e relatório em PDF.
use super::*;

pub(super) fn escolher_arquivo(salvar: bool, filtro: &str, nome: &str) -> Option<std::path::PathBuf> {
    use dialog::{FileDialogOptions, FileDialogType, NativeFileChooser};
    let mut d = NativeFileChooser::new(if salvar { FileDialogType::BrowseSaveFile } else { FileDialogType::BrowseFile });
    d.set_filter(filtro);
    if salvar { d.set_option(FileDialogOptions::SaveAsConfirm); d.set_preset_file(nome); }
    d.show();
    let f = d.filename();
    if f.as_os_str().is_empty() { None } else { Some(f) }
}

pub(super) fn imagem_png(ui: &Ui) -> Option<Vec<u8>> {
    let e = ui.e.borrow();
    let r = e.resultado.as_ref()?;
    if e.aba == Aba::Vista { return ui.vista.imagem()?.png().ok(); }
    let (svg, _) = doc::montar(&r.blocos, 900.0, conv(&e));
    render::svg_para_imagem(&svg, 2.0).and_then(|i| i.png()).ok()
}

/// O DXF da aba e o nome do arquivo; na aba Projeto, o do conjunto, com o aviso do que ficou de fora.
pub(super) fn dxf_da_aba(ui: &Ui, prancha: bool) -> Result<(String, String, String), String> {
    let e = ui.e.borrow();
    let id = e.modulos[e.atual].id();
    if id == "proj" {
        let p = projeto_atual(&e);
        let (t, n, fora) = pj::dxf(&p);
        let nome: String = modulos::js(&p, "nome").chars().map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { ' ' }).collect();
        let nome = nome.split_whitespace().collect::<Vec<_>>().join(" ");
        let msg = format!("{n} {} no DXF, em centímetro real.{}", if n == 1 { "desenho" } else { "desenhos" }, if fora.is_empty() { String::new() } else { format!(" Fora: {} (sem resultado para desenhar).", fora.join(", ")) });
        return t.map(|t| (t, format!("{}.dxf", if nome.is_empty() { "projeto" } else { &nome }), msg)).ok_or("Nenhum elemento tem desenho em DXF.".into());
    }
    let m = pj::modulo_da_aba(id).ok_or("Este módulo não tem desenho em DXF.")?;
    let r = e.resultado.as_ref().filter(|r| !r.recusado).ok_or("Corrija os dados para gerar o desenho.")?;
    let t = fce_app::dxf::gerar(m, &r.json, &r.entrada, prancha).ok_or(if m == "empuxo" { "Ligue a verificação do muro para gerar o desenho." } else { "Sem resultado para desenhar." })?;
    Ok((t, format!("{m}.dxf"), "DXF salvo.".into()))
}
pub(super) fn salvar_dxf(ui: &Ui, prancha: bool) {
    let (t, nome, msg) = match dxf_da_aba(ui, prancha) { Ok(x) => x, Err(e) => return aviso(&e) };
    let Some(arq) = escolher_arquivo(true, "*.dxf", &nome) else { return };
    match std::fs::write(&arq, t) { Ok(()) => dizer(ui, &msg), Err(e) => aviso(&format!("Não consegui salvar:\n{e}")) }
}

/// O PDF da aba com as opções dadas.
pub(super) fn pdf_da_aba(ui: &Ui, op: &impresso::Opcoes) -> Result<Vec<u8>, String> {
    let e = ui.e.borrow();
    let r = e.resultado.as_ref().ok_or("Calcule primeiro.")?;
    impresso::gerar(&*e.modulos[e.atual], &e.valores, r, op)
}

pub(super) fn salvar_pdf(ui: &Ui) {
    let mut op = impresso::Opcoes::ler();
    let projeto = na_aba(ui, "proj");
    {
        let e = ui.e.borrow();
        if e.resultado.as_ref().is_none_or(|r| r.recusado) { drop(e); return aviso("Corrija os dados antes de gerar o relatório."); }
        // sugere o nome do projeto e o do elemento que veio dele
        let p = projeto_atual(&e);
        if projeto { op.obra = modulos::js(&p, "nome"); }
        else if let Some(x) = e.abertos.get(&e.atual).and_then(|x| pj::achar(&p, x)) { op.elemento = modulos::js(x, "nome"); }
    }
    if !dialogo::relatorio(&mut op, projeto) { return; }
    op.gravar();
    let nome = { let e = ui.e.borrow(); impresso::nome_arquivo(&*e.modulos[e.atual], &op) };
    let Some(arq) = escolher_arquivo(true, "*.pdf", &nome) else { return };
    match pdf_da_aba(ui, &op).and_then(|p| std::fs::write(&arq, p).map_err(|e| e.to_string())) {
        Ok(()) => {
            dizer(ui, "Relatório salvo em PDF.");
            if op.abrir && std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" }).arg(&arq).spawn().is_err() { aviso("O PDF foi salvo, mas não consegui abrir. Abra pela pasta."); }
        }
        Err(e) => aviso(&format!("Não consegui salvar:\n{e}")),
    }
}

pub(super) fn ligar_acoes(ui: &Ui) {
    let nomes = ["copiar", "json", "imagem", "relatorio", "abrir", "salvar", "restaurar", "levar", "materiais"];
    for (b, nome) in ui.b_acoes.iter().zip(nomes) {
        let mut b = b.clone();
        let ui2 = ui.clone();
        b.set_callback(move |_| match nome {
            "copiar" => { app::copy(&ui2.e.borrow().texto); dizer(&ui2, "Relatório copiado."); }
            "json" => {
                let t = ui2.e.borrow().resultado.as_ref().map(|r| serde_json::to_string_pretty(&r.json).unwrap_or_default()).unwrap_or_default();
                app::copy(&t);
                dizer(&ui2, "JSON copiado.");
            }
            "imagem" => {
                let Some(png) = imagem_png(&ui2) else { return aviso("Calcule primeiro.") };
                let Some(arq) = escolher_arquivo(true, "*.png", "resultado.png") else { return };
                if let Err(e) = std::fs::write(&arq, png) { aviso(&format!("Não consegui salvar:\n{e}")); }
            }
            "relatorio" => {
                let t = ui2.e.borrow().texto.clone();
                let Some(arq) = escolher_arquivo(true, "*.txt", "relatorio.txt") else { return };
                if let Err(e) = std::fs::write(&arq, t) { aviso(&format!("Não consegui salvar:\n{e}")); }
            }
            "salvar" if na_aba(&ui2, "proj") => {
                let p = projeto_atual(&ui2.e.borrow());
                let Some(arq) = escolher_arquivo(true, "*.json", "projeto.json") else { return };
                if let Err(e) = std::fs::write(&arq, serde_json::to_string_pretty(&p).unwrap_or_default()) { aviso(&format!("Não consegui salvar:\n{e}")); }
            }
            "salvar" => {
                let (id, v) = { let e = ui2.e.borrow(); (e.modulos[e.atual].id().to_string(), e.valores.exportar()) };
                let caso = serde_json::json!({ "modulo": id, "valores": v });
                let Some(arq) = escolher_arquivo(true, "*.json", "caso.json") else { return };
                if let Err(e) = std::fs::write(&arq, serde_json::to_string_pretty(&caso).unwrap_or_default()) { aviso(&format!("Não consegui salvar:\n{e}")); }
            }
            "abrir" => {
                let Some(arq) = escolher_arquivo(false, "*.json", "") else { return };
                let txt = match std::fs::read_to_string(&arq) { Ok(t) => t, Err(e) => return aviso(&format!("Não consegui ler o arquivo:\n{e}")) };
                let Ok(caso) = serde_json::from_str::<serde_json::Value>(&txt) else { return aviso("Arquivo de caso inválido (não é JSON).") };
                if caso.get("app").is_some() || fce_app::betas::eh(&caso) || na_aba(&ui2, "proj") {
                    match abrir_externo(&ui2, &caso, &perguntar) {
                        Ok(n) if n.is_empty() => {}
                        Ok(n) => aviso(&format!("Arquivo aberto. Confira o que mudou:\n\n{}", n.join("\n\n"))),
                        Err(e) => aviso(&format!("Não consegui abrir: {e}")),
                    }
                    return;
                }
                let Some(id) = caso["modulo"].as_str() else { return aviso("Este arquivo não é um caso salvo pela janela (falta o campo \"modulo\").\nPara os casos da linha de comando, use fce-cli calcular.") };
                let Some(i) = ui2.e.borrow().modulos.iter().position(|m| m.id() == id) else { return aviso(&format!("Módulo desconhecido: {id}")) };
                selecionar(&ui2, i);
                restaurar(&ui2);
                ui2.e.borrow_mut().valores.importar(&fce_app::modulos::caso_atual(id, caso["valores"].clone()));
                construir_form(&ui2);
                recalcular(&ui2);
            }
            "levar" => { if let Err(e) = levar(&ui2) { aviso(&e); } }
            "materiais" => { if let Err(e) = materiais_comuns(&ui2, &|t| dialogo::perguntar("Materiais comuns", &format!("Mudanças nos três módulos:\n\n{t}"), "Aplicar")) { aviso(&e); } }
            _ => {
                let cheio = na_aba(&ui2, "proj") && !pj::elementos(&projeto_atual(&ui2.e.borrow())).is_empty();
                if !cheio || perguntar("Trocar o projeto pelo exemplo? O que não foi salvo em arquivo se perde.") { restaurar(&ui2); }
            }
        });
    }
    for (b, nome) in ui.b_proj.iter().zip(["novo", "atualizar"]) {
        let ui2 = ui.clone();
        b.clone().set_callback(move |_| if let Err(e) = acao_projeto(&ui2, nome, &perguntar) { aviso(&e); });
    }
    for (i, b) in ui.b_guardar.iter().enumerate() {
        let ui2 = ui.clone();
        b.clone().set_callback(move |_| if let Err(e) = guardar_no_projeto(&ui2, i == 1) { aviso(&e); });
    }
}

/// Arquivo do SCcalc em HTML ou de um beta: o projeto e o conjunto de fundações vão para a aba Projeto, e o de um módulo, para a aba dele.
/// Devolve as notas do que mudou na leitura.
pub(super) fn abrir_externo(ui: &Ui, j: &serde_json::Value, confirmar: Pergunta) -> Result<Vec<String>, String> {
    let beta = fce_app::betas::eh(j);
    let mut itens = if beta { fce_app::betas::ler(j)? } else { Vec::new() };
    let um = if itens.len() == 1 { itens.pop() } else { None };
    let m = um.as_ref().map_or_else(|| modulos::js(j, "modulo"), |x| x.modulo.to_string());
    if m == "projeto" || !pj::MODULOS.contains(&m.as_str()) {
        let (p, notas) = pj::importar(j)?;
        if !pj::elementos(&projeto_atual(&ui.e.borrow())).is_empty() && !confirmar("Abrir este projeto no lugar do atual? O que não foi salvo em arquivo se perde.") { return Ok(Vec::new()); }
        ui.e.borrow_mut().abertos.clear();
        mostrar_projeto(ui, &p, "");
        return Ok(notas);
    }
    let (d, notas) = match um { Some(x) => (x.dados, x.notas), None => (pj::dados_do_arquivo(j)?, Vec::new()) };
    let i = {
        let mut e = ui.e.borrow_mut();
        let i = pos_de(&e, pj::aba_de(&m));
        let v = pj::para_valores(&m, &d, e.kgf)?;
        if e.atual == i { e.itens.clear(); }
        e.guardados.insert(i, v); e.abertos.remove(&i);
        i
    };
    selecionar(ui, i);
    Ok(notas)
}
