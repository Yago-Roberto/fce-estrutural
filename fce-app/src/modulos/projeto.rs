//! Aba do projeto completo. O projeto vai junto dos valores, como texto JSON no campo escondido "#projeto"; o formulário é montado a partir dele
//! (as listas de elementos e ligações mudam com o conteúdo). As ações (abrir, ligar, atualizar) ficam nos botões da janela.
use super::{js, opcoes_fck, Modulo, Resultado};
use crate::doc::{check, chip, col, kpi, texto_simples, Bloco, Tabela, Tom, Uso};
use crate::formulario::*;
use crate::projeto as pj;
use crate::unid::{converter_texto, fmt_br};
use serde_json::{json, Value};

pub struct Projeto;

/// Campos escondidos: o projeto e o elemento a que pertence a tabela do outro programa que está na tela.
pub const DADOS: &str = "#projeto";
const ELEM: &str = "#elem";

fn tom(s: &str) -> &'static str { match s { "Atende" | "Calculado" | "Em dia" | "Confere" => "ok", "Pendente" | "Desatualizada" | "Não aplicada" | "Explicada" => "warn", _ => "bad" } }
fn pilula(s: &str) -> String { format!("@{} {s}", tom(s)) }

/// O projeto que está junto dos valores.
fn guardado(v: &Valores) -> Value { serde_json::from_str(v.txt(DADOS)).unwrap_or_default() }

/// Formulário para o projeto `p`, com o elemento `elem` escolhido.
pub fn formulario(p: &Value, elem: &str, kgf: bool) -> Formulario {
    let els = pj::elementos(p);
    let m = &p["materiais"];
    let nomes: Vec<Opcao> = els.iter().map(|e| op(&js(e, "id"), &format!("{}, {}", js(e, "nome"), pj::nome_modulo(&js(e, "modulo")).to_lowercase()))).collect();
    let prim = |f: &dyn Fn(&Value) -> bool| els.iter().find(|e| f(e)).map(|e| js(e, "id")).unwrap_or_default();
    let ligs: Vec<Opcao> = pj::situacao(p).iter().enumerate().map(|(i, s)| op(&i.to_string(), &format!("{} → {}, {}", s.de, s.para, s.texto.split(':').next().unwrap_or("")))).collect();
    let bordas = [("esq", "Esquerda"), ("dir", "Direita"), ("inf", "Inferior"), ("sup", "Superior")].map(|(a, b)| op(a, b)).to_vec();
    let mut secoes = vec![secao("Projeto", vec![num("nome", "Nome", None, &js(p, "nome"))], "")];
    let resumo = pj::achar(p, elem).map(|e| { let c = json!({ "app": "FCE", "elementos": [e], "ligacoes": [], "outro": p["outro"] }); let r = pj::resumo(&c); (e, c, r) });
    if let Some((e, _, r)) = &resumo {
        let m = js(e, "modulo");
        let aba = super::por_id(pj::aba_de(&m)).map_or(String::new(), |m| m.titulo().to_string());
        let texto = r.elementos.first().map(|x| x.texto.clone()).unwrap_or_default();
        secoes.push(secao("Elemento", vec![
            lista("elem", "Escolhido", nomes.clone(), elem), nota(&if kgf { converter_texto(&texto, true) } else { texto }),
            acoes(&[("abrir", &format!("Abrir em {aba}"))]).principal(), acoes(&[("renomear", "Renomear…"), ("excluir", "Excluir…")]),
        ], "Escolha na lista ou na tabela do resumo. Abrir leva o elemento para a aba dele; lá, \"Guardar no projeto\" devolve os dados. Sem elemento aberto, acrescenta um novo."));
    }
    if els.len() > 1 {
        let mut c = vec![
            lista("lg_de", "De", nomes.clone(), &prim(&|_| true)), lista("lg_para", "Para", nomes, &prim(&|e| e["modulo"] != els[0]["modulo"])),
            lista("lg_borda", "Borda da laje", bordas, "dir"), num("lg_vao", "Vão da viga", None, "1"), num("lg_no", "Apoio da viga", None, "1"), num("lg_lance", "Lance do pilar", None, "1"), marca("lg_abaixo", "Somar também nos lances de baixo", true),
            acoes(&[("ligar", "Ligar")]),
        ];
        if !ligs.is_empty() { c.push(lista("lg_qual", "Desfazer a ligação", ligs, "0")); c.push(acoes(&[("desligar", "Desligar")])); }
        secoes.push(secao_fechada("Ligações", c, "Laje → viga usa a borda e o vão. Viga → pilar usa o apoio e o lance. As outras (pilar → sapata ou bloco, bloco → estaca, estaca → bloco) só pedem os dois elementos. Ligar não soma nada: quem passa as cargas é \"Atualizar ligações\", embaixo.")
            .com_resumo(|v| match pj::ligacoes(&guardado(v)).len() { 0 => "nenhuma".into(), n => n.to_string() }));
    }
    secoes.push(secao_fechada("Materiais comuns", vec![
        lista("m_fck", "Concreto", opcoes_fck(kgf), &js(m, "fck")), lista("m_fyk", "Aço", vec![op("250", "CA-25"), op("500", "CA-50"), op("600", "CA-60")], &js(m, "fyk")),
        lista("m_caa", "Agressividade", vec![op("1", "I"), op("2", "II"), op("3", "III"), op("4", "IV")], &js(m, "caa")),
        lista("m_comb", "Combinação", vec![op("agrupada", "NBR 6118: 1,40 e 1,40"), op("agrupada8681", "NBR 8681 agrupada: 1,35 e 1,50")], &js(m, "comb")),
        acoes(&[("materiais", "Aplicar aos elementos…")]),
    ], "Antes de aplicar, o programa mostra o que muda em cada elemento. O cobrimento não muda.")
        .com_resumo(|v| format!("C{}, CA-{}, {}", v.txt("m_fck"), v.txt("m_fyk").get(..2).unwrap_or(""), match v.txt("m_caa") { "1" => "I", "3" => "III", "4" => "IV", _ => "II" })));
    secoes.push(secao_fechada("Pilares do Excel", vec![
        lista("pl_un", "Unidade das cargas", vec![op("kN", "kN e kN·m"), op("tf", "tf e tf·m"), op("kgf", "kgf e kgf·m")], if kgf { "kgf" } else { "kN" }), acoes(&[("pilares", "Colar pilares…")]),
    ], "Cada linha vira um pilar de um lance, com toda a carga como permanente, sem somar o peso próprio. Nome que já existe é trocado. Materiais e o resto vêm da aba Pilares.").com_resumo(|_| String::new()));
    if let Some((e, c, r)) = &resumo {
        let l = pj::comparar(c, r);
        let n = l.len();
        let mut t = grade("outro", &format!("Valores do outro programa para {}", js(e, "nome")), vec![coluna("g", "grandeza", None), coluna("t", "outro", None), coluna("n", "explicação", None)], vec![], n, n);
        if let Tipo::Grade(g) = &mut t.tipo { g.ini = l.iter().map(|x| vec![if x.un.is_empty() { x.nome.clone() } else { format!("{} ({})", x.nome, x.un) }, x.outro.clone(), x.nota.clone()]).collect(); }
        secoes.push(secao_fechada("Comparação com outro programa", vec![
            lista("outro_un", "Unidade", vec![op("tf", "tf, tf·m e kgf/cm²"), op("kN", "kN, kN·m e kPa")], &js(&p["outro"], "unidade")), num("outro_tol", "Tolerância", Some("%"), &js(&p["outro"], "tolerancia")), t,
        ], "Digite o valor como sai no relatório do outro programa. Diferença acima da tolerância pede uma explicação.")
            .com_resumo(|v| match guardado(v)["outro"]["valores"].as_object().map_or(0, |o| o.len()) { 0 => "sem valores".into(), 1 => "1 valor".into(), n => format!("{n} valores") }));
    }
    Formulario { secoes }
}

/// Valores da aba para o projeto `p`, com o elemento pedido (ou o primeiro).
pub fn valores(p: &Value, elem: &str, kgf: bool) -> (Formulario, Valores) {
    let id = pj::achar(p, elem).or_else(|| pj::elementos(p).first()).map(|e| js(e, "id")).unwrap_or_default();
    let f = formulario(p, &id, kgf);
    let mut v = Valores::novo(&f, kgf);
    v.definir(DADOS, &p.to_string());
    v.definir(ELEM, &id);
    (f, v)
}

/// O projeto com o que está digitado no formulário (nome, materiais e valores do outro programa).
pub fn ler(v: &Valores) -> Value {
    let mut p = serde_json::from_str(v.txt(DADOS)).unwrap_or_else(|_| pj::exemplo());
    p["nome"] = json!(v.txt("nome"));
    for k in ["fck", "fyk", "caa", "comb"] { let t = v.txt(&format!("m_{k}")); if !t.is_empty() { p["materiais"][k] = json!(t); } }
    let Some(e) = pj::achar(&p, v.txt(ELEM)).cloned() else { return p };
    let un = v.txt("outro_un").to_string();
    if !un.is_empty() { p["outro"]["unidade"] = json!(un); }
    p["outro"]["tolerancia"] = json!(v.txt("outro_tol"));
    let chaves: Vec<String> = pj::resumo(&json!({ "elementos": [e] })).elementos.iter().flat_map(|r| r.grandezas.iter().map(|g| format!("{}|{}", r.id, g.chave)).collect::<Vec<_>>()).collect();
    if v.linhas("outro") == chaves.len() { for (i, k) in chaves.iter().enumerate() { pj::anotar_outro(&mut p, k, v.cel("outro", i, 1), v.cel("outro", i, 2)); } }
    p
}

/// O formulário mostra outro elemento ou outra unidade do outro programa que não a escolhida agora: precisa ser refeito.
pub fn mudou(v: &Valores) -> bool {
    let antes = guardado(v);
    v.txt("elem") != v.txt(ELEM) || (!v.txt("outro_un").is_empty() && antes["outro"]["unidade"] != v.txt("outro_un"))
}

impl Modulo for Projeto {
    fn id(&self) -> &'static str { "proj" }
    fn converte(&self) -> bool { false }
    fn titulo(&self) -> &'static str { "Projeto" }
    fn grupo(&self) -> &'static str { "Projeto" }
    fn abas(&self) -> [&'static str; 4] { ["Resumo", "", "Memória", "Norma"] }
    fn resultado_escolhe(&self) -> bool { true }
    /// A primeira tabela do resumo é a dos elementos.
    fn resultado_escolhido(&self, v: &mut Valores, r: usize) -> bool {
        let Some(id) = pj::elementos(&guardado(v)).get(r).map(|e| js(e, "id")) else { return false };
        v.definir("elem", &id);
        true
    }
    fn formulario(&self, kgf: bool) -> Formulario { let p = pj::exemplo(); let id = js(&pj::elementos(&p)[0], "id"); formulario(&p, &id, kgf) }

    fn calcular(&self, v: &Valores) -> Resultado {
        let mut v = v.clone();
        // sem projeto junto (linha de comando e testes) vale o de exemplo
        if v.txt(DADOS).is_empty() { let p = pj::exemplo(); v.definir(DADOS, &p.to_string()); v.definir(ELEM, &js(&pj::elementos(&p)[0], "id")); }
        let p = ler(&v);
        Resultado { marcada: pj::elementos(&p).iter().position(|e| js(e, "id") == v.txt("elem")), ..relatorio(&p, v.kgf) }
    }
}

/// Resumo, ligações, comparação com outro programa e as memórias de todos os elementos.
pub fn relatorio(p: &Value, kgf: bool) -> Resultado {
    let u = |t: &str| if kgf { converter_texto(t, true) } else { t.to_string() };
    let c = pj::resumo(p);
    let sit = pj::situacao(p);
    let Some(status) = &c.status else {
        return Resultado { blocos: vec![Bloco::Status { chips: vec![chip(Tom::Info, "Projeto vazio")], texto: "Nenhum elemento ainda.".into() },
            Bloco::Nota("Para começar, calcule um elemento na aba do módulo e use \"Guardar no projeto\", embaixo, à esquerda. \"Abrir caso…\" lê um projeto salvo. \"Restaurar\" traz o projeto de exemplo.".into())],
            json: p.clone(), ..Default::default() };
    };
    let pend = sit.iter().filter(|s| s.estado != "Em dia").count();
    let t = match tom(status) { "ok" => Tom::Ok, "warn" => Tom::Aviso, _ => Tom::Ruim };
    let nomes = |q: &str| { let l: Vec<&str> = c.elementos.iter().filter(|e| tom(&e.status) == q).map(|e| e.nome.as_str()).collect(); (l.len(), super::e_mais(&l)) };
    let (ruins, conferir) = (nomes("bad"), nomes("warn"));
    let mut frase = vec![match ruins.0 { 0 => String::new(), 1 => format!("{} não passa.", ruins.1), _ => format!("{} não passam.", ruins.1) }, match conferir.0 { 0 => String::new(), _ => format!("Conferir {}.", conferir.1) }];
    if ruins.0 + conferir.0 == 0 { frase.push("Todos os elementos passam.".into()); }
    frase.push(match pend { 0 if sit.is_empty() => String::new(), 0 => "As ligações estão em dia.".into(), 1 => "Uma ligação para atualizar ou corrigir.".into(), n => format!("{n} ligações para atualizar ou corrigir.") });
    let mut blocos = vec![
        Bloco::Status { chips: vec![chip(t, status)], texto: frase.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ") },
        Bloco::Kpis(vec![kpi("Aço, sem perdas", fmt_br(c.aco, 0), Some("kg"), ""), kpi("Concreto", fmt_br(c.concreto, 2), Some("m³"), ""), kpi("Aço por concreto", if c.concreto > 0.0 { fmt_br(c.aco / c.concreto, 0) } else { "—".into() }, Some("kg/m³"), "")]),
        Bloco::Tabela(Tabela { cab: vec![col("Nome", None, false), col("Elemento", None, false), col("Aço, kg", None, true), col("Concreto, m³", None, true), col("Situação", None, false)],
            linhas: c.elementos.iter().map(|e| { let n = |x: Option<f64>, d| x.filter(|x| x.is_finite()).map_or("—".to_string(), |x| fmt_br(x, d)); vec![format!("**{}", e.nome), u(&format!("{}, {}", pj::nome_modulo(&e.modulo), e.texto)), n(e.aco, 1), n(e.concreto, 2), pilula(&e.status)] }).collect() }),
    ];
    if !sit.is_empty() {
        blocos.push(Bloco::Titulo("Ligações".into()));
        blocos.push(Bloco::Tabela(Tabela { cab: vec![col("De → para", None, false), col("Situação", None, false), col("O que passa", None, false)], linhas: sit.iter().map(|s| vec![format!("**{} → {}", s.de, s.para), pilula(s.estado), u(&if s.erro.is_empty() { s.texto.clone() } else { format!("{}. {}", s.texto, s.erro) })]).collect() }));
    }
    let er: Vec<_> = c.elementos.iter().flat_map(|e| e.erros.iter().map(move |x| check(Tom::Ruim, format!("{}: {x}", e.nome)))).collect();
    if !er.is_empty() { blocos.push(Bloco::Checks(er)); }
    let cmp = pj::comparar(p, &c);
    let cheias: Vec<_> = cmp.iter().filter(|l| l.situacao != "Sem valor").collect();
    blocos.push(Bloco::Titulo("Comparação com outro programa".into()));
    if cheias.is_empty() { blocos.push(Bloco::Nota("Nenhum valor do outro programa digitado.".into())); } else {
        let falta = cheias.iter().filter(|l| l.situacao == "Explicar").count();
        blocos.push(Bloco::Nota(format!("{} de {} grandezas com valor do outro programa. {}", cheias.len(), cmp.len(), match falta { 0 => "Toda diferença acima da tolerância tem explicação.".to_string(), 1 => "Falta explicar 1 diferença.".into(), n => format!("Falta explicar {n} diferenças.") })));
        blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Grandeza", None, false), col("FCE", None, true), col("Outro", None, true), col("Dif. (%)", None, true), col("Situação", None, false)],
            linhas: cheias.iter().map(|l| vec![format!("{}: {}{}{}", l.elemento, l.nome, if l.un.is_empty() { String::new() } else { format!(" ({})", l.un) }, if l.nota.trim().is_empty() { String::new() } else { format!(". {}", l.nota.trim()) }), fmt_br(l.fce, 2), l.outro.clone(), l.dif.map_or("—".into(), |d| fmt_br(d, 1)), pilula(l.situacao)]).collect() }));
    }
    let mut mem = String::new();
    let mut base: Vec<Bloco> = Vec::new();
    let mut vistos: Vec<&str> = Vec::new();
    for (e, r) in pj::elementos(p).iter().zip(&c.elementos) {
        let k = pj::calcular_elemento(e);
        let tit = format!("{} · {}", r.nome, pj::nome_modulo(&r.modulo));
        mem += &format!("{}\n{tit}\n{}\n\n{}\n{}\n\n", "=".repeat(60), "=".repeat(60), u(&texto_simples(&k.res.blocos, false)), k.res.memoria_em(kgf));
        if !vistos.contains(&r.modulo.as_str()) && !k.res.base.is_empty() { vistos.push(&r.modulo); base.push(Bloco::Titulo(format!("{} e outros do mesmo módulo", r.nome))); base.extend(k.res.base.iter().cloned()); }
    }
    let maior = c.elementos.iter().filter_map(|e| e.aco).fold(0.0, f64::max);
    let usos = if maior > 0.0 { c.elementos.iter().filter_map(|e| e.aco.map(|a| Uso { nome: e.nome.clone(), uso: a / maior, tom: Tom::Info, texto: fmt_br(a, 1) })).collect() } else { vec![] };
    Resultado { blocos, usos, titulo_usos: "Aço por elemento, kg", memoria: mem, base, json: p.clone(), entrada: Default::default(), ..Default::default() }
}
