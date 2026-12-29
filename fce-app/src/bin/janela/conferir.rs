//! Modos sem interação: medir, capturar a tela e o autoteste.
use super::*;

/// Tempo até o 1º resultado aparecer, tempo para passar por todos os módulos e memória. Devolve o código de saída.
pub(super) fn medir(ui: &Ui, inicio: std::time::Instant, arq: &str) -> i32 {
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
    // o formulário e o resultado são montados por temporizadores curtos: espera o resultado chegar
    let pronto = |ui: &Ui| { let t = std::time::Instant::now(); while ui.e.borrow().resultado.is_none() && t.elapsed().as_secs() < 30 { app::wait_for(0.005).ok(); } app::check(); app::flush(); ui.e.borrow().resultado.is_some() };
    if !pronto(ui) { return 1; }
    let abrir = ms(inicio);
    let mem = fce_app::medir::memoria();
    let n = ui.e.borrow().modulos.len();
    let mut pior: (f64, String) = (0.0, String::new());
    for i in 1..n {
        let t = std::time::Instant::now();
        ui.e.borrow_mut().resultado = None;
        selecionar(ui, i);
        if !pronto(ui) { return 1; }
        let d = ms(t);
        if d > pior.0 { pior = (d, ui.e.borrow().modulos[i].titulo().to_string()); }
    }
    let m = |x: Option<(f64, f64)>, pico: bool| x.map(|(a, p)| format!("{:.0} MB", if pico { p } else { a })).unwrap_or("não informada".into());
    let txt = format!("1º resultado na tela em {abrir:.0} ms; memória ao abrir {}, pico {} depois de passar pelos {n} módulos; troca de módulo mais lenta: {} ({:.0} ms).", m(mem, false), m(fce_app::medir::memoria(), true), pior.1, pior.0);
    if std::fs::write(arq, txt).is_ok() { 0 } else { 1 }
}

/// Grava uma imagem do que a janela mostra (para conferir o leiaute fora do computador do usuário).
pub(super) fn capturar(ui: &Ui, arq: &str) {
    for _ in 0..5 { app::wait_for(0.05).ok(); app::check(); }
    let mut j = ui.janela.clone();
    if let Ok(img) = fltk::draw::capture_window(&mut j) {
        let (w, h) = (img.data_w() as u32, img.data_h() as u32);
        let dados = img.to_rgb_data();
        if let Some(mut pm) = tiny_skia::Pixmap::new(w, h) {
            for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
                let (r, g, b) = (dados[i * 3], dados[i * 3 + 1], dados[i * 3 + 2]);
                *px = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, 255).unwrap_or(*px);
            }
            let _ = pm.save_png(arq);
        }
    }
}

/// Percorre os módulos como o usuário faria: escolhe, calcula, troca de unidade, edita um campo, muda de aba.
pub(super) fn autoteste(ui: &Ui) -> i32 {
    let mut falhas = 0;
    let mut confere = |ok: bool, msg: String| { println!("{} {msg}", if ok { "ok  " } else { "FALHA" }); if !ok { falhas += 1; } };
    let n = ui.e.borrow().modulos.len();
    for i in 0..n {
        selecionar(ui, i);
        if na_aba(ui, "proj") { restaurar(ui); }
        let (id, nb, recus, tem_img) = {
            let e = ui.e.borrow();
            let r = e.resultado.as_ref().unwrap();
            (e.modulos[i].id(), r.blocos.len() + r.lado.len(), r.recusado, ui.quadro_res.image().is_some())
        };
        confere(nb >= 3 && !recus && tem_img, format!("{id}: exemplo calculado ({nb} blocos, imagem na tela: {tem_img})"));
        // kgf: muda e volta
        let antes = ui.e.borrow().texto.clone();
        definir_unidade(ui, true);
        let kgf_txt = ui.e.borrow().texto.clone();
        let mem_kgf = ui.mem.text();
        confere(!mem_kgf.contains("kN") && !mem_kgf.contains("MPa"), format!("{id}: memória em kgf"));
        confere((kgf_txt != antes || id == "dic") && !ui.e.borrow().resultado.as_ref().unwrap().recusado, format!("{id}: kgf muda os textos do resultado"));
        definir_unidade(ui, false);
        // kN → kgf → kN arredonda os textos dos campos: exige resultado válido e parecido, não idêntico
        let volta = ui.e.borrow().texto.clone();
        let parecido = volta.len().abs_diff(antes.len()) <= antes.len() / 10 + 8;
        confere(parecido && !ui.e.borrow().resultado.as_ref().unwrap().recusado, format!("{id}: voltar para kN reproduz o resultado (aprox.)"));
        // abas
        for a in [Aba::Base, Aba::Memoria, Aba::Resultado] { mudar_aba(ui, a); }
        let mem = ui.mem.length();
        let base_img = ui.quadro_base.image().is_some();
        confere(mem > 100 && base_img, format!("{id}: memória ({mem} caracteres) e base normativa desenhada"));
        let pdf = pdf_da_aba(ui, &Default::default());
        confere(pdf.as_ref().is_ok_and(|p| p.starts_with(b"%PDF") && p.len() > 20_000), format!("{id}: relatório em PDF"));
        let (folha, solto) = (dxf_da_aba(ui, true), dxf_da_aba(ui, false));
        let certo = |d: &Result<(String, String, String), String>| d.as_ref().is_ok_and(|d| d.0.ends_with("EOF\r\n") && !d.0.contains("NaN"));
        if id == "proj" || (id != "emp" && pj::modulo_da_aba(id).is_some()) { confere(certo(&folha) && certo(&solto), format!("{id}: DXF em prancha e solto")); } else { confere(folha.is_err() && solto.is_err(), format!("{id}: sem DXF, com aviso")); }
        if tem_vista(ui) {
            // o exemplo de Empuxo vem sem muro, e sem muro não há o que desenhar
            if id == "emp" { ui.e.borrow_mut().valores.definir("muroOn", "1"); recalcular(ui); }
            if id == "emp" { confere(certo(&dxf_da_aba(ui, true)), "emp: DXF do muro".into()); }
            mudar_aba(ui, Aba::Vista);
            app::check();
            let n = ui.vista.tracos();
            confere(n > 20, format!("{id}: vista 3D com {n} traços"));
            for k in 0..6 { ui.vista.vista(k); app::check(); }
            confere(imagem_png(ui).is_some_and(|p| p.len() > 5000), format!("{id}: vista 3D vira imagem"));
            if id == "emp" { ui.e.borrow_mut().valores.definir("muroOn", "0"); recalcular(ui); }
            mudar_aba(ui, Aba::Resultado);
        }
        // edita um campo numérico: o resultado muda
        let campo = { let e = ui.e.borrow(); let r = e.form.campos().find_map(|c| match &c.tipo { Tipo::Num { .. } if !c.padrao.is_empty() && e.valores.visivel(c) && e.valores.num(&c.id).is_finite() && !(e.modulos[i].id() == "proj") => Some(c.id.clone()), _ => None }); r };
        if let Some(cid) = campo {
            let dobro = { let e = ui.e.borrow(); e.valores.num(&cid) * 1.5 };
            let t = fce_app::unid::fmt_br(dobro, 3);
            let antes = ui.e.borrow().texto.clone();
            ui.e.borrow_mut().valores.definir(&cid, &t);
            recalcular(ui);
            let depois = ui.e.borrow().texto.clone();
            confere(depois != antes, format!("{id}: editar {cid} muda o resultado"));
        }
    }
    // a laje carrega a viga e os dados de cada módulo ficam guardados ao trocar de aba
    let pos = |id: &str| ui.e.borrow().modulos.iter().position(|m| m.id() == id).unwrap();
    selecionar(ui, pos("viga")); restaurar(ui);
    let g0 = ui.e.borrow().valores.cel_num("vaos", 0, 6);
    selecionar(ui, pos("laj")); restaurar(ui);
    ui.e.borrow_mut().valores.definir("lx", "4,2");
    recalcular(ui);
    let gl = ui.e.borrow().resultado.as_ref().unwrap().json["reacoes"]["G"]["dir"].as_f64().unwrap_or(f64::NAN);
    let levou = levar(ui);
    let g1 = ui.e.borrow().valores.cel_num("vaos", 0, 6);
    confere(levou.is_ok() && (g1 - g0 - gl).abs() < 1e-3 && ui.e.borrow().modulos[ui.e.borrow().atual].id() == "viga", format!("laje carrega a viga (g: {g0} → {g1})"));
    selecionar(ui, pos("laj"));
    confere(ui.e.borrow().valores.txt("lx") == "4,2", "voltar à laje mantém os dados".into());
    // a viga carrega o pilar
    selecionar(ui, pos("pil")); restaurar(ui);
    let n0 = ui.e.borrow().valores.cel_num("lances", 0, 6);
    selecionar(ui, pos("viga")); restaurar(ui);
    let gk = ui.e.borrow().resultado.as_ref().unwrap().json["reacoes"][0]["Gk"].as_f64().unwrap_or(f64::NAN);
    let levou = levar(ui);
    let n1 = ui.e.borrow().valores.cel_num("lances", 0, 6);
    confere(levou.is_ok() && (n1 - n0 - gk).abs() < 1e-3 && ui.e.borrow().modulos[ui.e.borrow().atual].id() == "pil", format!("viga carrega o pilar (N: {n0} → {n1})"));
    // o pilar carrega a sapata e o bloco; a estaca e o bloco trocam carga
    let n1 = n1 + ui.e.borrow().resultado.as_ref().unwrap().json["lances"][0]["pp"].as_f64().unwrap_or(f64::NAN);
    for alvo in ["sap", "blo"] {
        selecionar(ui, pos(alvo)); restaurar(ui);
        if alvo == "blo" { ui.e.borrow_mut().valores.definir("modo", "4"); }
        selecionar(ui, pos("pil"));
        ui.e.borrow_mut().valores.definir("lev_fund", alvo);
        let levou = levar(ui);
        let (n, id, rec) = { let e = ui.e.borrow(); (e.valores.num("Ngk"), e.modulos[e.atual].id(), e.resultado.as_ref().unwrap().recusado) };
        confere(levou.is_ok() && id == alvo && !rec && (n - n1).abs() < 1e-3, format!("pilar carrega {alvo} (Ngk = {n})"));
    }
    // só esforços leva o momento, o cortante e o vão às seções avulsas
    for (alvo, campo, a, b) in [("flex", "M", "", ""), ("cis", "V", "lev_vao", "2"), ("fl", "MB", "", "")] {
        selecionar(ui, pos("cont")); restaurar(ui);
        ui.e.borrow_mut().valores.definir("lev_alvo", alvo);
        if !a.is_empty() { ui.e.borrow_mut().valores.definir(a, b); }
        let r = ui.e.borrow().resultado.as_ref().unwrap().json.clone();
        let esperado = match alvo { "flex" => r["vaos"][0]["Mmax"]["M"].as_f64(), "cis" => r["vaos"][1]["VA"].as_f64().map(f64::abs), _ => None };
        let levou = levar(ui);
        let (x, id, rec) = { let e = ui.e.borrow(); (e.valores.num(campo), e.modulos[e.atual].id(), e.resultado.as_ref().unwrap().recusado) };
        confere(levou.is_ok() && id == alvo && !rec && esperado.map_or(x < 0.0, |y| (x - y).abs() < 0.006), format!("só esforços leva a {alvo} ({campo} = {x})"));
        restaurar(ui);
    }
    // sondagem colada da planilha: troca o perfil e muda o resultado
    selecionar(ui, pos("est")); restaurar(ui);
    let g = { let e = ui.e.borrow(); let g = e.form.campos().find_map(|c| match &c.tipo { Tipo::Grade(g) if c.id == "spt1" => Some(g.clone()), _ => None }); g.unwrap() };
    let antes = ui.e.borrow().texto.clone();
    let colou = colar_na_tabela(ui, "spt1", &g, "Prof.\tN\tSolo\n1\t4\tAreia\n2\t9\tAreia siltosa\n3\t15\tArgila\n4\t30\tAreia\n5\t40\tAreia\n6\t40\tAreia");
    recalcular(ui);
    let (nl, n2, mudou) = { let e = ui.e.borrow(); (e.valores.linhas("spt1"), e.valores.cel("spt1", 1, 1).to_string(), e.texto != antes) };
    confere(colou.is_ok() && nl == 6 && n2 == "9" && mudou, format!("sondagem colada da planilha ({nl} linhas)"));
    restaurar(ui);
    let levou = levar(ui);
    let p = ui.e.borrow().valores.num("Padm");
    confere(levou.is_ok() && p > 0.0 && ui.e.borrow().modulos[ui.e.borrow().atual].id() == "blo", format!("estaca leva a carga admissível ao bloco ({p} kN)"));
    let rmax = ui.e.borrow().resultado.as_ref().unwrap().json["Rmax"].as_f64().unwrap_or(f64::NAN);
    let levou = levar(ui);
    let pa = ui.e.borrow().valores.num("Pa");
    confere(levou.is_ok() && pa >= rmax - 1e-6 && pa < rmax + 1.0, format!("bloco leva a maior reação à estaca ({pa} kN)"));
    selecionar(ui, pos("blo"));
    ui.e.borrow_mut().valores.definir("caa", "3");
    let (nao, sim) = (materiais_comuns(ui, &|_| false), ui.e.borrow().guardados.get(&pos("est")).map(|v| v.txt("caa").to_string()));
    let apl = materiais_comuns(ui, &|t| t.contains("Estacas"));
    selecionar(ui, pos("est"));
    confere(nao.is_ok() && sim.as_deref() == Some("12") && apl.is_ok() && ui.e.borrow().valores.txt("caa") == "34", "materiais comuns só mudam com a confirmação".into());
    // projeto: abrir um elemento, mudar, guardar, atualizar as ligações e voltar
    let nao = |_: &str| false; let sim = |_: &str| true;
    selecionar(ui, pos("proj")); restaurar(ui);
    let p0 = projeto_atual(&ui.e.borrow());
    let elem = |p: &serde_json::Value, n: &str| pj::elementos(p).iter().find(|e| e["nome"] == n).cloned().unwrap_or_default();
    let idl = modulos::js(&elem(&p0, "L1"), "id");
    ui.e.borrow_mut().guardados.clear();
    let ab = abrir_elemento(ui, &idl, &nao);
    confere(ab.is_ok() && na_aba(ui, "laj") && ui.b_guardar[0].label() == "Guardar em L1", "projeto: abrir o elemento leva à aba do módulo".into());
    ui.e.borrow_mut().valores.definir("q", "4"); recalcular(ui);
    let g = guardar_no_projeto(ui, false);
    selecionar(ui, pos("proj"));
    let p1 = projeto_atual(&ui.e.borrow());
    let velha = pj::situacao(&p1).iter().any(|s| s.estado == "Desatualizada");
    let at = acao_projeto(ui, "atualizar", &nao);
    let p2 = projeto_atual(&ui.e.borrow());
    confere(g.is_ok() && at.is_ok() && velha && pj::situacao(&p2).iter().all(|s| s.estado == "Em dia") && elem(&p2, "V1")["dados"]["projeto"]["vaos"][0]["q"].as_f64() > elem(&p0, "V1")["dados"]["projeto"]["vaos"][0]["q"].as_f64(), "projeto: mudar a laje e atualizar as ligações leva a carga à viga".into());
    selecionar(ui, pos("laj"));
    let novo = guardar_no_projeto(ui, true);
    confere(novo.is_ok() && pj::elementos(&projeto_atual(&ui.e.borrow())).len() == pj::elementos(&p0).len() + 1 && ui.b_guardar[0].label() == "Guardar em L2", "projeto: guardar como novo acrescenta um elemento".into());
    ui.e.borrow_mut().valores.definir("h", "15"); recalcular(ui);
    selecionar(ui, pos("proj"));
    let ab = abrir_elemento(ui, &idl, &nao);
    confere(ab.is_ok() && na_aba(ui, "proj"), "projeto: abrir não apaga dados não guardados sem confirmação".into());
    ui.e.borrow_mut().valores.definir("m_fck", "40");
    ui.e.borrow_mut().valores.def_cel("outro", 0, 1, "1,5"); recalcular(ui);
    let mt = acao_projeto(ui, "materiais", &sim);
    let p3 = projeto_atual(&ui.e.borrow());
    confere(mt.is_ok() && elem(&p3, "P1")["dados"]["estado"]["fck"] == "40" && p3["outro"]["valores"].as_object().map_or(0, |o| o.len()) == 1, "projeto: materiais comuns e valor do outro programa ficam no projeto".into());
    let mut px = p3.clone();
    let imp = importar_pilares(ui, &mut px, "P90;20;50;330;80\nP91;30;60;280;120", "tf");
    confere(imp.is_ok() && elem(&px, "P90")["dados"]["estado"]["lances"][0]["Nk_g"] == "800" && pj::elementos(&px).len() == pj::elementos(&p3).len() + 2, "projeto: pilares colados do Excel".into());
    definir_unidade(ui, true); definir_unidade(ui, false);
    confere(projeto_atual(&ui.e.borrow()) == p3, "projeto: trocar kN e kgf não muda os dados".into());
    let outro = pj::elementos(&p3).last().map(|e| modulos::js(e, "id")).unwrap_or_default();
    ui.e.borrow_mut().valores.definir("elem", &outro); recalcular(ui);
    confere(ui.e.borrow().valores.linhas("outro") > 0 && projeto_atual(&ui.e.borrow()) == p3, "projeto: escolher outro elemento troca a tabela do outro programa e guarda a anterior".into());
    escolher_no_resultado(ui, pj::elementos(&p3).iter().position(|e| e["nome"] == "P1").unwrap_or(99), false);
    let nota = |ui: &Ui| ui.e.borrow().form.campos().any(|c| matches!(&c.tipo, Tipo::Nota(t) if t.contains("lances")));
    confere(ui.e.borrow().valores.txt("elem") == modulos::js(&elem(&p3, "P1"), "id") && nota(ui), "projeto: clicar na linha da tabela escolhe o elemento".into());
    ui.e.borrow_mut().valores.definir("elem", &outro); recalcular(ui);
    let ex = acao_projeto(ui, "excluir", &sim);
    let (rei, vz) = (abrir_externo(ui, &p3, &sim), pj::elementos(&projeto_atual(&ui.e.borrow())).len());
    confere(ex.is_ok() && rei.is_ok() && vz == pj::elementos(&p3).len(), "projeto: excluir e reabrir o arquivo".into());
    let mut arq = elem(&p3, "S1")["dados"].clone(); arq["app"] = "SCcalc".into(); arq["modulo"] = "sapatas".into();
    let r = abrir_externo(ui, &arq, &nao);
    confere(r.is_ok() && na_aba(ui, "sap") && ui.b_guardar[0].label() == "Guardar no projeto", "arquivo de módulo do HTML abre na aba do módulo".into());
    let beta = serde_json::json!({ "schema": "1.0", "module": "SCcalc_ContencaoHub", "fields": { "in_H": "4,25", "in_B": "2,5", "in_delta": "" } });
    let r = abrir_externo(ui, &beta, &nao);
    confere(r.is_ok_and(|n| n.len() == 3) && na_aba(ui, "emp") && ui.e.borrow().valores.txt("H") == "4,25", "arquivo de um beta abre na aba do módulo, com as notas".into());
    selecionar(ui, pos("dic"));
    { let mut e = ui.e.borrow_mut(); e.valores.definir("cat", ""); e.valores.definir("busca", "TRACAO concreto"); }
    recalcular(ui);
    confere(ui.e.borrow().texto.contains("para \"TRACAO concreto\"") && ui.e.borrow().resultado.as_ref().unwrap().blocos.len() > 2, "dicionário: busca sem acento".into());
    escolher_no_resultado(ui, 1, false);
    confere(ui.e.borrow().resultado.as_ref().unwrap().marcada == Some(1), "dicionário: a linha clicada fica marcada".into());
    selecionar(ui, 0);
    ui.calc.alternar();
    let t1 = ui.calc.testar(&["C", "2", "0", "×", "5", "0", "^", "3", "÷", "1", "2", "="]);
    let t2 = ui.calc.testar(&["×", "2"]);
    let t3 = ui.calc.testar(&["=", "7", "±", "⌫", "⌫"]);
    let t4 = ui.calc.testar(&["C", "Inv", "sen", "0", ",", "5"]);
    let t5 = ui.calc.testar(&["C", "sen", "⌫", "8", "÷", "0", "="]);
    confere(t1.0 == "208333,333333" && t2 == ("208333,333333×2".into(), "416666,666666".into()) && t3.0 == "−(" && t4 == ("asen(0,5".into(), "30".into()) && t5.1 == "Divisão por zero", format!("calculadora: {t1:?} {t2:?} {t3:?} {t4:?} {t5:?}"));
    ui.calc.esconder();
    confere(dialogo::conferir(), "caixa de diálogo abre como janela própria".into());
    // leiaute: o resultado acompanha a largura da janela
    let mut j = ui.janela.clone();
    j.resize(j.x(), j.y(), 1000, 700);
    app::check();
    ajustar(ui);
    confere(!ui.rol_lat.visible() && ui.folha.x() + ui.folha.w() < 1000, "janela estreita junta o resultado na folha".into());
    let w0 = ui.rol_res.w();
    j.resize(j.x(), j.y(), 1300, 760);
    app::check();
    ajustar(ui);
    confere(ui.rol_res.w() > w0, format!("leiaute acompanha a janela ({} → {})", w0, ui.rol_res.w()));
    println!("{}", if falhas == 0 { "AUTOTESTE: tudo certo" } else { "AUTOTESTE: FALHOU" });
    if falhas == 0 { 0 } else { 1 }
}
