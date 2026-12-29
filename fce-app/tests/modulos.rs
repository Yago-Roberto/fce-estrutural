//! Teste de fumaça: todos os módulos calculam o exemplo padrão (em kN e em kgf) e o resultado vira um desenho.
use fce_app::{doc, formulario::Valores, modulos};

#[test]
fn todos_os_modulos_calculam_o_exemplo() {
    let todos = modulos::todos();
    assert_eq!(todos.len(), 16, "esperados 16 módulos");
    let mut ids: Vec<&str> = todos.iter().map(|m| m.id()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 16, "ids repetidos");
    for m in &todos {
        for kgf in [false, true] {
            let f = m.formulario(kgf);
            let v = Valores::novo(&f, kgf);
            let r = m.calcular(&v);
            assert!(!r.recusado, "{} (kgf={kgf}): exemplo recusado", m.id());
            assert!(r.blocos.len() + r.lado.len() >= 3, "{}: poucos blocos", m.id());
            assert!(!r.memoria.is_empty(), "{}: sem memória de cálculo", m.id());
            assert!(!r.base.is_empty(), "{}: sem base normativa", m.id());
            let (svg, alt) = doc::montar(&r.blocos, 820.0, kgf);
            assert!(svg.starts_with("<svg") && alt > 100.0, "{}: desenho vazio", m.id());
        }
    }
}

/// A reação da borda da laje entra nas cargas do vão da viga, em kN e em kgf, e a viga recalcula com ela.
#[test]
fn laje_carrega_a_viga() {
    for kgf in [false, true] {
        let (laj, viga) = (modulos::por_id("laj").unwrap(), modulos::por_id("viga").unwrap());
        let vl = Valores::novo(&laj.formulario(kgf), kgf);
        let mut vv = Valores::novo(&viga.formulario(kgf), kgf);
        let r = laj.calcular(&vl);
        let antes = (vv.cel_num("vaos", 0, 6), vv.cel_num("vaos", 0, 7), viga.calcular(&vv).json);
        let msg = modulos::lajes::levar_para_viga(&vl, &r.json, &mut vv).unwrap();
        let re = &r.json["reacoes"];
        let tol = if kgf { 0.02 } else { 1e-3 };
        assert!((vv.cel_num("vaos", 0, 6) - antes.0 - re["G"]["dir"].as_f64().unwrap()).abs() < tol, "g (kgf={kgf})");
        assert!((vv.cel_num("vaos", 0, 7) - antes.1 - re["Q"]["dir"].as_f64().unwrap()).abs() < tol, "q (kgf={kgf})");
        assert!(msg.contains("Atenção"), "avisa que a borda (5 m) e o vão (4,5 m) diferem: {msg}");
        assert_eq!(msg.contains("kgf/m"), kgf);
        let depois = viga.calcular(&vv);
        assert!(!depois.recusado && depois.json != antes.2, "a viga muda");
        let mut fora = vl.clone();
        fora.definir("lev_vao", "9");
        assert!(modulos::lajes::levar_para_viga(&fora, &r.json, &mut vv).is_err());
    }
}

/// A reação de um apoio da viga soma à normal do lance e dos de baixo, em kN e em kgf.
#[test]
fn viga_carrega_o_pilar() {
    for kgf in [false, true] {
        let (viga, pil) = (modulos::por_id("viga").unwrap(), modulos::por_id("pil").unwrap());
        let mut vv = Valores::novo(&viga.formulario(kgf), kgf);
        let mut vp = Valores::novo(&pil.formulario(kgf), kgf);
        for g in ["lances", "mom", "fla"] { vp.add_linha(g); vp.add_linha(g); }
        vv.definir("lev_apoio", "2");
        vv.definir("lev_lance", "2");
        let r = viga.calcular(&vv).json;
        let (g, q) = (r["reacoes"][1]["Gk"].as_f64().unwrap(), r["reacoes"][1]["Qkmax"].as_f64().unwrap());
        let msg = modulos::pilares::receber_da_viga(&vv, &r, &mut vp).unwrap();
        assert_eq!(msg.contains("kgf"), kgf);
        let tol = if kgf { 0.02 } else { 1e-3 };
        for (l, soma) in [(0, 1.0), (1, 1.0), (2, 0.0)] {
            assert!((vp.cel_num("lances", l, 6) - 420.0 - soma * g).abs() < tol, "G no lance {l} (kgf={kgf})");
            assert!((vp.cel_num("lances", l, 7) - 180.0 - soma * q).abs() < tol, "Q no lance {l} (kgf={kgf})");
        }
        let p = pil.calcular(&vp);
        assert!(!p.recusado && p.json["lances"].as_array().unwrap().len() == 3);
        vv.definir("lev_abaixo", "0");
        modulos::pilares::receber_da_viga(&vv, &r, &mut vp).unwrap();
        assert!((vp.cel_num("lances", 0, 6) - 420.0 - g).abs() < tol, "sem somar abaixo o térreo não muda");
        vv.definir("lev_apoio", "4"); // apoio livre, na ponta do balanço
        assert!(modulos::pilares::receber_da_viga(&vv, &r, &mut vp).is_err());
        vv.definir("lev_apoio", "1");
        vv.definir("lev_lance", "4");
        assert!(modulos::pilares::receber_da_viga(&vv, &r, &mut vp).is_err());
    }
}

/// Pilar com uma linha por lance em cada tabela; caso salvo antes dos lances abre com os mesmos esforços.
#[test]
fn pilar_lances_e_caso_antigo() {
    let pil = modulos::por_id("pil").unwrap();
    let mut v = Valores::novo(&pil.formulario(false), false);
    v.add_linha("lances");
    assert!(pil.calcular(&v).recusado, "falta a linha de momentos e de flambagem do 2º lance");
    let mut caso = serde_json::json!({ "tipo": "R", "b": "25", "h": "60", "N": "1500", "MAx": "60", "MBx": "-30", "MAy": "10", "MBy": "5", "lex": "290", "ley": "435", "vincx": "biapoiado", "vincy": "transversal", "gf": "1,3", "phi": "20", "fck": "30", "fyk": "500", "cob": "3" });
    modulos::pilares::ajustar_caso(&mut caso);
    let mut v = Valores::novo(&pil.formulario(false), false);
    v.importar(&caso);
    let r = pil.calcular(&v);
    assert!(!r.recusado);
    let l = &r.json["lances"][0];
    let perto = |x: &serde_json::Value, y: f64| (x.as_f64().unwrap() - y).abs() < 1e-9 * y.abs().max(1.0);
    assert!(perto(&l["Nd"], 1.3 * 1500.0), "Nd {}", l["Nd"]);
    let c = &l["combos"][0];
    assert!(perto(&c["dx"]["MA"], 78.0) && perto(&c["dx"]["h"], 60.0) && perto(&c["dy"]["MA"], 13.0) && perto(&c["dy"]["le"], 435.0) && perto(&c["dy"]["ab"], 1.0));
    assert!(perto(&l["sol"]["phi"], 20.0));
}

/// Caso salvo antes dos coeficientes separados: o γf único vale para as três parcelas.
#[test]
fn laje_abre_caso_antigo() {
    let laj = modulos::por_id("laj").unwrap();
    let mut caso = serde_json::json!({ "lx": "4", "gf": "1,3" });
    modulos::lajes::ajustar_caso(&mut caso);
    let mut v = Valores::novo(&laj.formulario(false), false);
    v.importar(&caso);
    let r = laj.calcular(&v).json;
    assert!((r["gfEquiv"].as_f64().unwrap() - 1.3).abs() < 1e-12);
}

/// Pilar → sapata e bloco: normal com o peso do lance, momentos nos eixos certos e combinação, em kN e em kgf.
#[test]
fn pilar_carrega_a_fundacao() {
    for kgf in [false, true] {
        let (pil, sap, blo) = (modulos::por_id("pil").unwrap(), modulos::por_id("sap").unwrap(), modulos::por_id("blo").unwrap());
        let mut vp = Valores::novo(&pil.formulario(kgf), kgf);
        vp.definir("comb", "agrupada8681");
        let r = pil.calcular(&vp).json;
        let tol = if kgf { 0.02 } else { 1e-3 };
        let (n, l) = (vp.cel_num("lances", 0, 6) + r["lances"][0]["pp"].as_f64().unwrap(), |v: &Valores, a: &str, b: &str| v.num(a) + v.num(b));
        let mut vs = Valores::novo(&sap.formulario(kgf), kgf);
        let msg = modulos::pilares::levar_para_fundacao(&vp, &r, "sap", &mut vs).unwrap();
        assert_eq!(msg.contains("kgf"), kgf);
        let mut vb = Valores::novo(&blo.formulario(kgf), kgf);
        vb.definir("modo", "4");
        modulos::pilares::levar_para_fundacao(&vp, &r, "blo", &mut vb).unwrap();
        for v in [&vs, &vb] { assert!((v.num("Ngk") - n).abs() < tol, "Ngk (kgf={kgf})"); assert_eq!(v.txt("comb"), "agrupada8681"); }
        // MA da sapata é o My do pilar; MB, o Mx
        assert!((l(&vs, "MAg", "MAq") - l(&vb, "Myg", "Myq")).abs() < tol && (l(&vs, "MBg", "MBq") - l(&vb, "Mxg", "Mxq")).abs() < tol);
        assert!(!sap.calcular(&vs).recusado && !blo.calcular(&vb).recusado);
    }
}

/// Estaca ↔ bloco: carga admissível para baixo, reação para cima; seção não circular não passa o diâmetro.
#[test]
fn estaca_e_bloco_trocam_carga() {
    for kgf in [false, true] {
        let (est, blo) = (modulos::por_id("est").unwrap(), modulos::por_id("blo").unwrap());
        let mut ve = Valores::novo(&est.formulario(kgf), kgf);
        let mut vb = Valores::novo(&blo.formulario(kgf), kgf);
        let lin = modulos::estacas::linha_ref(&ve, &est.calcular(&ve).json);
        modulos::fundacao::da_estaca(&ve, &lin, &mut vb).unwrap();
        let tol = if kgf { 0.02 } else { 1e-3 };
        assert!((vb.num("Padm") - lin["adot"].as_f64().unwrap().floor()).abs() < tol, "Padm (kgf={kgf})");
        assert_eq!(vb.num("phi"), ve.num("d"));
        let r = blo.calcular(&vb).json;
        modulos::fundacao::do_bloco(&r, &mut ve).unwrap();
        assert!((ve.num("Pa") - (r["Rmax"].as_f64().unwrap() - 1e-9).ceil()).abs() < tol, "Pa (kgf={kgf})");
        ve.definir("forma", "quad");
        vb.definir("phi", "33");
        modulos::fundacao::da_estaca(&ve, &lin, &mut vb).unwrap();
        assert_eq!(vb.txt("phi"), "33");
    }
}

/// Doze sondagens: a última é a que governa quando é a mais fraca.
#[test]
fn estacas_com_doze_sondagens() {
    let est = modulos::por_id("est").unwrap();
    let mut v = Valores::novo(&est.formulario(false), false);
    let perfil = |n: &str| serde_json::Value::Array((1..=15).map(|z| serde_json::json!([z.to_string(), n, "12"])).collect());
    let mut g: serde_json::Map<String, serde_json::Value> = (1..=12).map(|i| (format!("spt{i}"), perfil("20"))).collect();
    v.importar(&serde_json::json!({ "#grades": g.clone() }));
    let antes = est.calcular(&v);
    assert!(!antes.recusado && antes.json["n"] == 12, "n = {}", antes.json["n"]);
    g.insert("spt12".into(), perfil("5"));
    v.importar(&serde_json::json!({ "#grades": g }));
    let depois = est.calcular(&v);
    let x = |r: &modulos::Resultado| r.json["linhas"][9]["adot"].as_f64().unwrap();
    assert!(!depois.recusado && x(&depois) < x(&antes), "{} < {}", x(&depois), x(&antes));
}

/// Casos antigos abrem com a mesma carga de cálculo e, no bloco, com os momentos nos mesmos eixos.
#[test]
fn fundacoes_abrem_caso_antigo() {
    let abre = |id: &str, mut caso: serde_json::Value| {
        let m = modulos::por_id(id).unwrap();
        modulos::fundacao::ajustar_caso(id, &mut caso);
        let mut v = Valores::novo(&m.formulario(false), false);
        v.importar(&caso);
        let r = m.calcular(&v);
        assert!(!r.recusado, "{id}");
        (r.json, v)
    };
    let (s, v) = abre("sap", serde_json::json!({ "ap": "20", "bp": "40", "Nk": "700", "MA": "30", "MB": "0", "gf": "1,4", "sigAdm": "250" }));
    assert!((s["Nd"].as_f64().unwrap() - 980.0).abs() < 1e-9 && v.num("MAg") == 30.0);
    // nos casos antigos, Mx carregava as estacas de x > 0
    let (b, v) = abre("blo", serde_json::json!({ "modo": "4", "Nk": "1000", "Mx": "40", "My": "0", "gf": "1,4" }));
    assert!(v.num("Myg") == 40.0 && v.num("Mxg") == 0.0 && (b["Nk"].as_f64().unwrap() - 1000.0).abs() < 1e-9);
    let (_, v) = abre("est", serde_json::json!({ "tipo": "3", "rpRl": "nao" }));
    assert!(!v.marcado("rpRl"));
}

/// Contenções: a tela usa a mesma análise do núcleo, e o caso antigo abre com o fuste no campo novo.
#[test]
fn contencoes_armadura_e_caso_antigo() {
    let emp = modulos::por_id("emp").unwrap();
    let form = emp.formulario(false);
    let mut v = Valores::novo(&form, false);
    for (k, x) in [("muroOn", "1"), ("estrOn", "1"), ("tipoMuro", "L"), ("H", "4,5"), ("B", "3,5"), ("bTopo", "0,40"), ("ponta", "0,60"), ("hBase", "0,45"), ("dia", "16"), ("deltaB", "30"), ("sigAdm", "200")] { v.definir(k, x); }
    let r = emp.calcular(&v);
    assert!(!r.recusado);
    assert_eq!(r.json["est"]["posicoes"].as_array().unwrap().len(), 4);
    assert_eq!(r.json["est"]["gf"].as_f64(), Some(1.4));
    v.definir("comb", "agrupada8681");
    assert_eq!(emp.calcular(&v).json["est"]["gf"].as_f64(), Some(1.5));
    v.definir("fyk", "400");
    assert!(emp.calcular(&v).recusado, "aço fora da lista");
    let mut caso = serde_json::json!({ "muroOn": "1", "tipoMuro": "L", "B": "3", "bTopo": "0,80", "bFuste": "0,35", "hBase": "0,40", "deltaB": "0", "H": "4" });
    modulos::empuxo::ajustar_caso(&mut caso);
    let mut v = Valores::novo(&form, false);
    v.importar(&caso);
    let m = emp.calcular(&v).json["muro"].clone();
    assert_eq!(m["bTopo"].as_f64(), Some(0.35));
    assert_eq!(m["deltaDeg"].as_f64(), Some(20.0));
    assert!(m["ponta"].as_f64() == Some(0.0) && m["face"] == "solo");
}

fn linhas(t: &[&[&str]]) -> Vec<Vec<String>> { t.iter().map(|l| l.iter().map(|c| c.to_string()).collect()).collect() }

/// O apoio entra e sai com o vão; carga, furo e barra seguem o vão deles, e as colunas não se perdem.
#[test]
fn viga_tabelas_seguem_os_vaos() {
    let viga = modulos::por_id("viga").unwrap();
    let mut v = Valores::novo(&viga.formulario(false), false);
    let cargas = linhas(&[&["1", "1", "10", "0"], &["2", "2", "20", "5"], &["3", "0,5", "30", "0"]]);
    v.def_grade("P", cargas.clone());
    v.def_grade("ap", linhas(&[&["simples", "11", "2ø10"], &["simples", "22", ""], &["simples", "33", ""], &["livre", "44", ""]]));
    // o vão do meio sai: leva o apoio da esquerda e a carga dele
    assert!(v.tirar_linha("vaos", 1));
    viga.linha_mudou(&mut v, "vaos", 1, false);
    assert_eq!(v.grade("P"), linhas(&[&["1", "1", "10", "0"], &["2", "0,5", "30", "0"]]));
    assert_eq!(v.grade("ap"), linhas(&[&["simples", "11", "2ø10"], &["simples", "33", ""], &["livre", "44", ""]]));
    assert!(!viga.calcular(&v).recusado);
    // um vão novo depois do primeiro empurra a carga do que era o segundo
    assert_eq!(v.inserir_linha("vaos", 0), Some(1));
    viga.linha_mudou(&mut v, "vaos", 1, true);
    assert_eq!(v.grade("P"), linhas(&[&["1", "1", "10", "0"], &["3", "0,5", "30", "0"]]));
    assert_eq!(v.linhas("ap"), 4);
    assert_eq!((v.cel("ap", 0, 1), v.cel("ap", 3, 0)), ("11", "livre"));
    assert!(!viga.calcular(&v).recusado);
    // o último vão leva o apoio da direita
    assert!(v.tirar_linha("vaos", 2));
    viga.linha_mudou(&mut v, "vaos", 2, false);
    assert_eq!((v.linhas("ap"), v.linhas("P"), v.cel("ap", 2, 0)), (3, 1, "simples"));
    // as tabelas dos vãos coladas do Excel acertam os apoios
    for n in [5, 2] {
        v.def_grade("vaos", vec![v.grade("vaos")[0].clone(); n]);
        viga.tabela_trocada(&mut v, "vaos");
        assert_eq!(v.linhas("ap"), n + 1);
    }
}

/// Lance que entra ou sai leva as linhas de momentos e de flambagem.
#[test]
fn pilar_tabelas_seguem_os_lances() {
    let pil = modulos::por_id("pil").unwrap();
    let mut v = Valores::novo(&pil.formulario(false), false);
    for r in 1..3 {
        assert_eq!(v.inserir_linha("lances", r - 1), Some(r));
        pil.linha_mudou(&mut v, "lances", r, true);
        v.def_cel("mom", r, 0, &format!("{}", 100 + r));
    }
    assert!(!pil.calcular(&v).recusado);
    assert!(v.tirar_linha("lances", 1));
    pil.linha_mudou(&mut v, "lances", 1, false);
    assert_eq!((v.linhas("mom"), v.linhas("fla"), v.cel("mom", 1, 0)), (2, 2, "102"));
    v.def_grade("lances", vec![v.grade("lances")[0].clone(); 4]);
    pil.tabela_trocada(&mut v, "lances");
    assert!(!pil.calcular(&v).recusado);
}

/// Na folha da janela só o vão escolhido fica marcado; a coluna do resultado leva o que vem antes dos desenhos.
#[test]
fn folha_marca_o_vao_escolhido() {
    use fce_app::doc::{self, Bloco};
    let viga = modulos::por_id("viga").unwrap();
    let r = viga.calcular(&Valores::novo(&viga.formulario(false), false));
    let (lado, centro) = doc::dividir(&r.blocos);
    assert!(!lado.is_empty() && lado.len() + centro.len() == r.blocos.len());
    assert!(lado.iter().all(|b| matches!(b, Bloco::Status { .. } | Bloco::Kpis(_) | Bloco::Checks(_))));
    let marcas = |l: Option<&str>| doc::montar_folha(centro, 600.0, false, l, None).svg.matches(doc::DESTAQUE).count();
    assert_eq!((marcas(None), marcas(Some("V2")), marcas(Some("V9"))), (0, 1, 0));
    assert!(!r.usos.is_empty() && r.usos.windows(2).all(|u| u[0].uso >= u[1].uso));
    let (svg, _) = doc::montar_lateral(lado, "Uso do limite", &r.usos, 280.0, false);
    assert!(r.usos.iter().all(|u| svg.contains(&u.nome)));
}

/// Os módulos com aba própria mostram as barras de uso em ordem, sem nome repetido, e nenhum campo do exemplo fica de fora das abas.
#[test]
fn barras_de_uso_dos_modulos() {
    for id in ["viga", "laj", "pil", "sap", "blo", "pun"] {
        let m = modulos::por_id(id).unwrap();
        let mut v = Valores::novo(&m.formulario(false), false);
        if id == "blo" { v.definir("sigAdm", "400"); }
        let r = m.calcular(&v);
        assert!(!r.usos.is_empty(), "{id}: sem barras");
        assert!(r.usos.windows(2).all(|u| u[0].uso >= u[1].uso), "{id}: fora de ordem");
        let mut nomes: Vec<&str> = r.usos.iter().map(|u| u.nome.as_str()).collect();
        nomes.sort();
        nomes.dedup();
        assert_eq!(nomes.len(), r.usos.len(), "{id}: nome repetido");
    }
}

/// O muro que tomba aparece reprovado na frase, na tabela e na barra.
#[test]
fn estabilidade_do_muro_no_resultado() {
    use fce_app::doc::Bloco;
    let m = modulos::por_id("emp").unwrap();
    let mut v = Valores::novo(&m.formulario(false), false);
    assert!(m.calcular(&v).usos.is_empty(), "sem verificar o muro não há barra");
    v.definir("muroOn", "1");
    v.definir("B", "1,00");
    let r = m.calcular(&v);
    let tomb = r.usos.iter().find(|u| u.nome == "Tombamento").expect("tombamento");
    assert!(tomb.uso > 1.0);
    let linha = r.blocos.iter().find_map(|b| match b { Bloco::Tabela(t) => t.linhas.iter().find(|l| l[0].starts_with("Tombamento")), _ => None }).expect("tabela");
    assert!(linha[3].starts_with("@bad"), "{linha:?}");
    assert!(r.blocos.iter().any(|b| matches!(b, Bloco::Status { texto, .. } if texto.contains("não passa"))));
}

/// O lance escolhido na tabela é o do resultado.
#[test]
fn lance_escolhido_na_tabela() {
    let m = modulos::por_id("pil").unwrap();
    let mut v = Valores::novo(&m.formulario(false), false);
    let mut l = v.grade("lances");
    let mut segundo = l[0].clone();
    segundo[0] = "Segundo".into();
    l.push(segundo);
    v.def_grade("lances", l);
    m.tabela_trocada(&mut v, "lances");
    for (id, r) in [("mom", 1), ("fla", 0), ("lances", 1)] {
        assert!(m.linha_escolhida(&mut v, id, r));
        assert_eq!((v.txt("lance"), m.linha_guardada(&v, id)), ((r + 1).to_string().as_str(), r));
    }
    assert!(!m.linha_escolhida(&mut v, "cons", 0));
    assert_eq!(v.txt("lance"), "2");
}

/// Sondagens além da primeira: aparecem as que têm linhas e a próxima vazia.
#[test]
fn sondagens_aparecem_uma_de_cada_vez() {
    let m = modulos::por_id("est").unwrap();
    let form = m.formulario(false);
    let mut v = Valores::novo(&form, false);
    let quais = |v: &Valores| (2..=12).filter(|i| form.secoes.iter().any(|s| s.titulo == format!("Sondagem {i}") && v.secao_visivel(s))).collect::<Vec<_>>();
    assert_eq!(quais(&v), [2]);
    let id = |t: &str| form.secoes.iter().find(|s| s.titulo == t).and_then(|s| s.campos.iter().find(|c| v.linhas(&c.id) > 0 || t != "Sondagem 1")).unwrap().id.clone();
    let (de, para) = (id("Sondagem 1"), id("Sondagem 2"));
    v.def_grade(&para, v.grade(&de));
    assert_eq!(quais(&v), [2, 3]);
}

/// A linha clicada é a que fica marcada na folha, e o que ela diz vai para a coluna da direita.
#[test]
fn linhas_do_resultado_no_dicionario() {
    use fce_app::doc::{self, Bloco};
    let m = modulos::por_id("dic").unwrap();
    let mut v = Valores::novo(&m.formulario(false), false);
    v.definir("cat", "");
    let r = m.calcular(&v);
    let f = doc::montar_folha(&r.blocos, 600.0, false, None, r.marcada);
    let total: usize = r.blocos.iter().map(|b| match b { Bloco::Tabela(t) => t.linhas.len(), _ => 0 }).sum();
    assert_eq!((r.marcada, f.linhas.len(), f.svg.matches(doc::ESCOLHIDA).count()), (Some(0), total, 1));
    assert!(f.linhas.windows(2).all(|l| l[0][1] <= l[1][0]), "linhas umas sobre as outras");
    assert!(m.resultado_escolhido(&mut v, 200) && !m.resultado_escolhido(&mut v, total));
    let r2 = m.calcular(&v);
    assert_eq!(r2.marcada, Some(200));
    let simbolo = r2.blocos.iter().filter_map(|b| match b { Bloco::Tabela(t) => Some(&t.linhas), _ => None }).flatten().nth(200).unwrap()[0].clone();
    assert!(matches!(&r2.lado[0], Bloco::Titulo(t) if *t == simbolo[2..]), "{simbolo}");
    // a busca que não tem o verbete marcado volta ao primeiro; a que não acha nada diz isso
    v.definir("busca", "tração concreto");
    assert_eq!(m.calcular(&v).marcada, Some(0));
    v.definir("busca", "xyzw");
    let r3 = m.calcular(&v);
    assert!(r3.marcada.is_none() && r3.lado.is_empty() && r3.rodape.starts_with("0 de "));
    let refs: usize = r.base.iter().map(|b| match b { Bloco::Tabela(t) => t.linhas.len(), _ => 0 }).sum();
    assert_eq!(refs, 27);
}

/// No projeto, a linha da tabela escolhe o elemento, e a coluna da direita mostra o aço de cada um.
#[test]
fn linhas_do_resultado_no_projeto() {
    use fce_app::{doc::{Bloco, Tom}, modulos::projeto};
    let m = modulos::por_id("proj").unwrap();
    let p: serde_json::Value = fce_app::projeto::exemplo();
    let form = projeto::formulario(&p, "", false);
    let mut v = Valores::novo(&form, false);
    v.definir(projeto::DADOS, &p.to_string());
    assert!(m.resultado_escolhido(&mut v, 2));
    let r = m.calcular(&v);
    assert_eq!(r.marcada, Some(2));
    let l = r.blocos.iter().find_map(|b| match b { Bloco::Tabela(t) => Some(&t.linhas), _ => None }).unwrap();
    assert_eq!(l[2][0], "**P1");
    assert!(!m.resultado_escolhido(&mut v, l.len()));
    assert!(r.titulo_usos.starts_with("Aço") && r.usos.iter().all(|u| u.tom == Tom::Info && !u.texto.is_empty() && u.uso <= 1.0));
}

/// Só esforços leva à seção avulsa o momento, o cortante e o vão, nas unidades da tela.
#[test]
fn so_esforcos_leva_ao_calculo() {
    use fce_app::modulos::continua;
    for kgf in [false, true] {
        let novo = |id: &str| { let m = modulos::por_id(id).unwrap(); let v = Valores::novo(&m.formulario(kgf), kgf); (m, v) };
        let (m, mut v) = novo("cont");
        let r = m.calcular(&v).json;
        let x = |t: &serde_json::Value| t.as_f64().unwrap();
        let perto = |a: f64, b: f64| assert!((a - b).abs() < 0.03, "kgf {kgf}: {a} e {b}");
        // apoio com momento negativo: a mesa fica tracionada
        let (mf, mut f) = novo("flex");
        f.definir("secao", "T"); f.definir("tipoM", "d"); f.definir("delta", "0,9");
        v.definir("lev_m", "a2");
        let t = continua::levar(&v, &r, &mut f).unwrap();
        perto(f.num("M"), -x(&r["apoios"][1]["S"]));
        assert!(f.txt("secao") == "R" && f.txt("tipoM") == "k" && f.txt("delta").is_empty() && t.contains("retangular") && t.contains("apoio 2"), "{t}");
        assert!(!mf.calcular(&f).recusado);
        for (q, erro) in [("a1", "nulo"), ("a5", "4 apoios"), ("v4", "3 vãos"), ("", "3 vãos")] { v.definir("lev_m", q); assert!(continua::levar(&v, &r, &mut f).unwrap_err().contains(erro), "{q}"); }
        // apoio redistribuído leva o δ
        let el = x(&r["apoios"][1]["S"]);
        v.def_grade("adot", vec![vec!["2".into(), fce_app::unid::int_para_texto(&fce_app::unid::fmt_limpo(0.8 * el, 6), "kN·m", kgf)]]);
        v.definir("lev_m", "a2");
        let r2 = m.calcular(&v).json;
        continua::levar(&v, &r2, &mut f).unwrap();
        assert_eq!(f.txt("delta"), "0,80");
        v.def_grade("adot", vec![]);
        // cortante: só a carga que chega ao apoio
        v.def_grade("Qp", vec![["2", "10", "", "0", "2"].map(String::from).to_vec()]);
        let r = m.calcular(&v).json;
        v.definir("lev_alvo", "cis"); v.definir("lev_vao", "2");
        for (lado, k, a_mais) in [("e", "VA", 10.0), ("d", "VB", 0.0)] {
            let (mc, mut c) = novo("cis");
            v.definir("lev_lado", lado);
            continua::levar(&v, &r, &mut c).unwrap();
            perto(c.num("V"), x(&r["vaos"][1][k]).abs());
            perto(c.num("q"), v.cel_num("vaos", 1, 2) + v.cel_num("vaos", 1, 3) + if kgf { a_mais / fce_app::unid::fat("kN/m").unwrap() } else { a_mais });
            assert!(c.txt("apoio") == "direto" && !mc.calcular(&c).recusado);
        }
        // flecha: o vão com as cargas dele e os momentos em g + ψ2·q
        let (mfl, mut fl) = novo("fl");
        fl.definir("pond", "1");
        v.definir("lev_alvo", "fl"); v.definir("lev_psi2", "0,4");
        continua::levar(&v, &r, &mut fl).unwrap();
        assert!(fl.linhas("Q") == 2 && fl.linhas("P") == 1 && fl.txt("L") == "6" && fl.txt("psi") == "0,4" && fl.txt("pond") == "0");
        assert!(fl.cel("Q", 0, 0) == v.cel("vaos", 1, 2) && fl.cel("P", 0, 2) == "3");
        let mut quase = v.clone();
        for l in 0..3 { let q = v.cel_num("vaos", l, 3) * 0.4; quase.def_cel("vaos", l, 3, &fce_app::unid::int_para_texto(&format!("{q}").replace('.', ","), "kN/m", kgf)); }
        let q = v.cel_num("P", 0, 2) * 0.4; quase.def_cel("P", 0, 2, &fce_app::unid::int_para_texto(&format!("{q}").replace('.', ","), "kN", kgf));
        let rq = m.calcular(&quase).json;
        perto(fl.num("MA"), x(&rq["apoios"][1]["S"]));
        perto(fl.num("MB"), x(&rq["apoios"][2]["S"]));
        assert!(!mfl.calcular(&fl).recusado);
        v.definir("lev_psi2", "2");
        assert!(continua::levar(&v, &r, &mut fl).is_err() && continua::levar(&v, &serde_json::Value::Null, &mut fl).is_err());
    }
}
