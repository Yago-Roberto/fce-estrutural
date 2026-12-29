//! O projeto completo repete os casos de tests/projeto.json.
use fce_app::projeto as pj;
use serde_json::{json, Value};

fn casos() -> Vec<Value> { serde_json::from_str(include_str!("projeto.json")).unwrap() }

/// Mesmo conteúdo, com folga de 1e-9 nos números.
fn igual(a: &Value, b: &Value, onde: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => { let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap()); assert!((x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0), "{onde}: {x} e {y}"); }
        (Value::Array(x), Value::Array(y)) => { assert_eq!(x.len(), y.len(), "{onde}: tamanhos diferentes\n{a}\n{b}"); for (i, (p, q)) in x.iter().zip(y).enumerate() { igual(p, q, &format!("{onde}[{i}]")); } }
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) { igual(a.get(k).unwrap_or(&Value::Null), b.get(k).unwrap_or(&Value::Null), &format!("{onde}.{k}")); }
        }
        _ => assert_eq!(a, b, "{onde}"),
    }
}

fn resumo_json(p: &Value) -> Value {
    let c = pj::resumo(p);
    json!({ "status": c.status, "aco": c.aco, "concreto": c.concreto, "elementos": c.elementos.iter().map(|e| json!({ "id": e.id, "nome": e.nome, "modulo": e.modulo, "status": e.status, "texto": e.texto, "aco": e.aco, "concreto": e.concreto,
        "grandezas": e.grandezas.iter().map(|g| json!({ "chave": g.chave, "nome": g.nome, "un": g.un, "valor": g.valor })).collect::<Vec<_>>() })).collect::<Vec<_>>() })
}

#[test]
fn repete_o_programa_em_html() {
    for c in casos() {
        let nome = c["nome"].as_str().unwrap();
        let mut p = c["projeto"].clone();
        let a = &c["acao"];
        let id = a["id"].as_str().unwrap_or("");
        let saida = match a["tipo"].as_str().unwrap() {
            "atualizar" => { let (m, e) = pj::atualizar(&mut p); json!({ "mudou": m, "erros": e }) }
            "materiais" => { let l = pj::plano_materiais(&p); pj::aplicar_materiais(&mut p, &l); json!(l.iter().map(|m| json!({ "id": m.id, "nome": m.nome, "chave": m.chave, "campo": m.campo, "de": m.de, "para": m.para })).collect::<Vec<_>>()) }
            "remover" => json!(pj::remover(&mut p, id)),
            "desligar" => json!(pj::remover_ligacao(&mut p, a["i"].as_u64().unwrap() as usize, false)),
            "trocar" => json!(pj::trocar_dados(&mut p, id, a["dados"].clone()).unwrap()),
            _ => Value::Null,
        };
        igual(&saida, &c["saida"], &format!("{nome}: saída"));
        igual(&p, &c["depois"], &format!("{nome}: projeto"));
        let mut r = c["resumo"].clone();
        r.as_object_mut().unwrap().remove("contagem");
        for e in r["elementos"].as_array_mut().unwrap() {
            let o = e.as_object_mut().unwrap();
            // o texto de um elemento recusado é a mensagem de erro, que cada tela escreve do seu jeito
            if o.remove("erros").is_some_and(|x| x != json!([])) { o.remove("texto"); }
        }
        let mut meu = resumo_json(&p);
        for e in meu["elementos"].as_array_mut().unwrap() { if e["status"] == "Dados inválidos" { assert!(!e["texto"].as_str().unwrap().is_empty()); e.as_object_mut().unwrap().remove("texto"); } }
        igual(&meu, &r, &format!("{nome}: resumo"));
        let s: Vec<Value> = pj::situacao(&p).iter().map(|s| json!({ "de": s.de, "para": s.para, "texto": s.texto, "estado": s.estado, "erro": s.erro })).collect();
        igual(&json!(s), &c["situacao"], &format!("{nome}: ligações"));
        let l: Vec<Value> = pj::comparar(&p, &pj::resumo(&p)).iter().map(|l| json!({ "chave": l.chave, "id": l.id, "elemento": l.elemento, "nome": l.nome, "un": l.un, "fce": l.fce, "outro": l.outro, "nota": l.nota, "dif": l.dif, "situacao": l.situacao })).collect();
        igual(&json!(l), &c["comparar"]["linhas"], &format!("{nome}: comparação"));
    }
}

#[test]
fn dados_vao_ao_formulario_e_voltam() {
    let mut n = 0;
    for c in casos() {
        if c["nome"] == "dados inválidos" { continue; }
        for e in pj::elementos(&c["projeto"]) {
            let m = e["modulo"].as_str().unwrap();
            let v = pj::para_valores(m, &e["dados"], false).unwrap();
            let mut quero = e["dados"].clone();
            // modelo I: a janela grava o ângulo de 45° que o cálculo usa
            if m == "vigas" && quero["projeto"]["modelo"] == 1 { quero["projeto"]["theta"] = json!(45); }
            igual(&pj::de_valores(m, &v, &e["dados"]).unwrap(), &quero, &format!("{}: {}", c["nome"], e["nome"]));
            n += 1;
        }
    }
    assert!(n > 80);
}

#[test]
fn em_kgf_o_elemento_volta_com_o_mesmo_resultado_aproximado() {
    for e in pj::elementos(&pj::exemplo()) {
        let m = e["modulo"].as_str().unwrap();
        let v = pj::para_valores(m, &e["dados"], true).unwrap();
        let mut e2 = e.clone();
        e2["dados"] = pj::de_valores(m, &v, &e["dados"]).unwrap();
        let c = |e: &Value| { let mut p = pj::novo(); p["elementos"] = json!([e]); pj::resumo(&p) };
        let (a, b) = (c(e), c(&e2));
        for (x, y) in a.elementos[0].grandezas.iter().zip(&b.elementos[0].grandezas) { assert!((x.valor - y.valor).abs() <= 0.005 * x.valor.abs().max(1.0), "{m} {}: {} e {}", x.nome, x.valor, y.valor); }
    }
}

#[test]
fn abre_salva_e_recusa() {
    let p = pj::exemplo();
    igual(&pj::importar(&p).unwrap().0, &p, "reabrir");
    // projeto salvo quando o programa se chamava SCcalc: abre igual e passa a ser do FCE
    // com o nome antigo do campo da comparação
    let mut p2 = p.clone(); pj::anotar_outro(&mut p2, "e1|x", "1,5", "nota"); p2["outro"]["unidade"] = json!("kN");
    let mut antigo = p2.clone(); antigo["app"] = json!("SCcalc"); antigo.as_object_mut().unwrap().remove("outro");
    antigo["tqs"] = json!({ "unidade": "kN", "tolerancia": "5", "valores": { "e1|x": { "tqs": "1,5", "nota": "nota" } } });
    igual(&pj::importar(&antigo).unwrap().0, &p2, "projeto do SCcalc");
    assert_eq!(p["app"], "FCE");
    let com = |f: &dyn Fn(&mut Value)| { let mut q = p.clone(); f(&mut q); pj::importar(&q).err().unwrap_or_else(|| "aceitou".into()) };
    assert!(com(&|q| q["schema"] = json!("4.0")).contains("esquema"));
    assert!(com(&|q| q["elementos"][0]["modulo"] = json!("telhado")).contains("desconhecido"));
    assert!(com(&|q| q["elementos"][1]["id"] = json!("e1")).contains("repetido"));
    assert!(com(&|q| q["elementos"][1]["nome"] = q["elementos"][0]["nome"].clone()).contains("nome repetido"));
    assert!(com(&|q| q["elementos"][0]["dados"] = Value::Null).contains("estado"));
    assert!(com(&|q| q["ligacoes"][0]["vao"] = json!(7)).contains("vão 8"));
    assert!(com(&|q| q["materiais"]["fck"] = json!("15")).contains("fck"));
    assert!(com(&|q| q["app"] = json!("outro")).contains("não é um projeto"));
    // arquivo de um módulo do programa em HTML
    let e = &pj::elementos(&p)[3];
    let mut arq = e["dados"].clone();
    arq["app"] = json!("SCcalc"); arq["modulo"] = e["modulo"].clone();
    let q = pj::importar(&arq).unwrap().0;
    assert_eq!(pj::elementos(&q)[0]["nome"], "S1");
}

#[test]
fn ligar_nome_e_exclusao() {
    let mut p = pj::exemplo();
    let (l, v) = (pj::elementos(&p)[0]["id"].clone(), pj::elementos(&p)[1]["id"].clone());
    let nova = json!({ "tipo": "laje-viga", "de": l, "para": v, "borda": "dir", "vao": 1 });
    assert!(pj::ligar(&mut p, &nova).unwrap_err().contains("já está ligada"));
    let nova = json!({ "tipo": "laje-viga", "de": l, "para": v, "borda": "esq", "vao": 1 });
    pj::ligar(&mut p, &nova).unwrap();
    assert_eq!(pj::situacao(&p).last().unwrap().estado, "Não aplicada");
    let (mudou, erros) = pj::atualizar(&mut p);
    assert!(erros.is_empty() && mudou[0].starts_with("L1 → V1"), "{mudou:?} {erros:?}");
    assert!(pj::atualizar(&mut p).0.is_empty(), "atualizar de novo não soma outra vez");
    assert!(pj::renomear(&mut p, l.as_str().unwrap(), "V1").is_err());
    pj::renomear(&mut p, l.as_str().unwrap(), "L101").unwrap();
    assert_eq!(pj::acrescentar(&mut p, "lajes", pj::dados_novos("lajes"), "L101").map(|id| pj::achar(&p, &id).unwrap()["nome"].clone()).unwrap(), "L1");
}

#[test]
fn dicionario_filtra_como_a_tela_em_html() {
    use fce_app::modulos::dicionario::{filtrar, limpo};
    assert_eq!(filtrar("", "", "").len(), 291);
    assert_eq!(limpo("b_{w} e f^{2}"), "bw e f2");
    assert_eq!(filtrar("TRACAO", "", "").len(), filtrar("tração", "", "").len());
    assert!(!filtrar("bw", "v", "").is_empty() && filtrar("bw", "", "emp").is_empty() && filtrar("zzzz", "", "").is_empty());
}

#[test]
fn texto_copiado_nao_leva_as_marcas_do_desenho() {
    let r = fce_app::modulos::projeto::relatorio(&pj::exemplo(), true);
    let t = fce_app::doc::texto_simples(&r.blocos, false);
    assert!(!t.contains('@') && !t.contains("**") && t.lines().any(|l| l.starts_with("L1\t") && l.ends_with("\tPendente")) && !t.contains("()") && t.contains("kgf") && !t.contains("kN"), "{t}");
}

/// Em kgf, os dois números de "g = … e q = …" são convertidos.
#[test]
fn descricoes_convertem_todos_os_numeros() {
    let t = fce_app::doc::texto_simples(&fce_app::modulos::projeto::relatorio(&pj::exemplo(), true).blocos, true);
    let l: Vec<&str> = t.lines().filter(|l| l.contains(" e q = ") || l.contains(" e Q = ")).collect();
    assert!(l.len() >= 4, "{t}");
    for x in l {
        let antes = x.split(if x.contains(" e q = ") { " e q = " } else { " e Q = " }).next().unwrap();
        assert!(antes.ends_with("kgf") || antes.ends_with("kgf/m") || antes.ends_with("kgf/m²"), "{x}");
    }
}

#[test]
fn torcao_e_normal_da_viga_vao_e_voltam() {
    let p = pj::exemplo();
    let mut d = pj::elementos(&p).iter().find(|e| e["modulo"] == "vigas").unwrap()["dados"].clone();
    let sem = fce_core::api::chamar("VigaVigas.resumo", &[d["projeto"].clone()]).unwrap();
    for (k, x) in [("topo", -15.0), ("Tg", 4.5), ("Tq", -1.0), ("Ng", -30.0), ("Nq", 12.0)] { d["projeto"]["vaos"][0][k] = json!(x); }
    let v = pj::para_valores("vigas", &d, false).unwrap();
    let volta = pj::de_valores("vigas", &v, &d).unwrap();
    igual(&volta["projeto"]["vaos"], &d["projeto"]["vaos"], "vãos");
    let com = fce_core::api::chamar("VigaVigas.resumo", &[volta["projeto"].clone()]).unwrap();
    assert!(sem["vaos"][0].get("tor").is_none_or(|x| x.is_null()) && com["vaos"][0]["tor"]["Td"].as_f64().unwrap() > 0.0);
    let r = fce_app::modulos::por_id("viga").unwrap().calcular(&v);
    assert!(r.memoria.contains("TRd2") && r.memoria.contains("Normal de cálculo"));
}

#[test]
fn furos_e_viga_alavanca_vao_e_voltam() {
    let vao = |l: f64, g: f64| json!({ "L": l, "secao": "R", "bw": 40.0, "h": 80.0, "bf": 60.0, "hf": 10.0, "topo": 0.0, "g": g, "q": 0.0, "ps": [], "ms": [], "Tg": 0.0, "Tq": 0.0, "Ng": 0.0, "Nq": 0.0, "arm": { "inf": "", "est": "" }, "furos": [], "alav": null });
    let p = pj::exemplo();
    let mut d = pj::elementos(&p).iter().find(|e| e["modulo"] == "vigas").unwrap()["dados"].clone();
    let (mut a, mut b) = (vao(0.8, 0.0), vao(5.0, 20.0));
    a["alav"] = json!({ "g": 200.0, "q": 50.0, "ap": 50.0, "bp": 20.0, "A": 160.0, "B": 160.0, "sadm": 200.0 });
    b["furos"] = json!([{ "tipo": "circ", "x": 2.0, "b": 10.0, "h": 10.0, "y": 30.0 }, { "tipo": "ret", "x": 3.1, "b": 30.0, "h": 20.0, "y": 40.0 }]);
    d["projeto"]["vaos"] = json!([a, b]);
    d["projeto"]["apoios"] = json!([{ "tipo": "livre", "larg": 20.0, "arm": "" }, { "tipo": "simples", "larg": 160.0, "arm": "" }, { "tipo": "simples", "larg": 30.0, "arm": "" }]);
    for kgf in [false, true] {
        let v = pj::para_valores("vigas", &d, kgf).unwrap();
        let volta = pj::de_valores("vigas", &v, &d).unwrap();
        if !kgf { igual(&volta["projeto"]["vaos"], &d["projeto"]["vaos"], "vãos"); }
        let r = fce_app::modulos::por_id("viga").unwrap().calcular(&v);
        assert!(!r.recusado, "{}", r.memoria);
        for t in ["Furo 1: ø 10 cm", "Furo 2: 30 × 20,0 cm", "banzo de cima", "suspensão: V / fywd", "viga alavanca: pilar 50×20", "nó do pilar", "barras de cima na divisa"] { assert!(r.memoria.contains(t), "falta \"{t}\" na memória"); }
    }
    // sem furos nem alavanca, os campos não aparecem num arquivo que não os tinha
    for x in d["projeto"]["vaos"].as_array_mut().unwrap() { let o = x.as_object_mut().unwrap(); o.remove("furos"); o.remove("alav"); }
    let volta = pj::de_valores("vigas", &pj::para_valores("vigas", &d, false).unwrap(), &d).unwrap();
    igual(&volta["projeto"]["vaos"], &d["projeto"]["vaos"], "vãos antigos");
}

/// Pilares do Excel: cabeçalho pulado, unidade da carga, nome repetido troca os dados e o resto vem da base.
#[test]
fn pilares_colados_da_planilha() {
    let mut p = pj::exemplo();
    let n = pj::elementos(&p).len();
    let mut base = pj::dados_novos("pilares");
    base["estado"]["fck"] = json!("40");
    let t = "nome\tb\th\tle\tN\nP7\t20\t50\t330\t80,5\t1,2\t-0,6\nP1\t30\t60\t280\t120\nP8\t0\t50\t330\t80\n\t25\t25\t300\t40\r\nV1\t20\t40\t300\t50\n";
    let msg = pj::pilares_colados(&mut p, t, &base, "tf").unwrap();
    assert!(msg.starts_with("3 pilares entraram, 1 foi trocado, 1 linha ignorada.") && msg.contains("V1 já é outro elemento"), "{msg}");
    let e = |p: &Value, n: &str| pj::elementos(p).iter().find(|e| e["nome"] == n).cloned().unwrap();
    let st = e(&p, "P7")["dados"]["estado"].clone();
    let l = &st["lances"][0];
    assert_eq!((&st["fck"], &st["pp"], &st["nome"], st["lances"].as_array().unwrap().len()), (&json!("40"), &json!(false), &json!("P7"), 1));
    assert_eq!(["hx", "hy", "L", "Nk_g", "Nk_q", "Mx_t", "Mx_b", "My_t"].map(|k| l[k].as_str().unwrap()), ["20", "50", "330", "805", "0", "12", "-6", "0"]);
    assert_eq!(e(&p, "P1")["dados"]["estado"]["lances"][0]["Nk_g"], "1200");
    assert_eq!(pj::elementos(&p).len(), n + 3);
    for x in pj::elementos(&p) { assert!(!pj::calcular_elemento(x).res.recusado, "{}", x["nome"]); }
    // espaços, ponto e vírgula e kgf
    pj::pilares_colados(&mut p, "P20 20 50 330 80000", &base, "kgf").unwrap();
    pj::pilares_colados(&mut p, "P21 A; 20; 50; 330; 800", &base, "kN").unwrap();
    assert!(e(&p, "P20")["dados"]["estado"]["lances"][0]["Nk_g"] == "800" && e(&p, "P21 A")["dados"]["estado"]["lances"][0]["Nk_g"] == "800");
    let antes = p.clone();
    assert!(pj::pilares_colados(&mut p, "nome;b;h\nP1;20;30", &base, "kN").is_err() && p == antes);
    // o projeto tem limite de elementos: entra o que cabe, com aviso
    let muitos: String = (0..300).map(|i| format!("Q{i};20;50;330;800\n")).collect();
    let msg = pj::pilares_colados(&mut p, &muitos, &base, "kN").unwrap();
    assert!(pj::elementos(&p).len() == 200 && msg.contains("nenhum entrou"), "{msg}");
}
