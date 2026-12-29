//! Viga completa (id `viga`, grupo Vigas): sobre o motor `VigaVigas.resumo`. Viga contínua de até
//! 10 vãos com balanços e seções retangular, T, L e L invertida: esforços com carga variável alternada, flexão, cortante,
//! flecha, fissura, corte e ancoragem das barras, armadura de pele, quadro de ferros e reações.
use super::{base_normativa, contagem, erros, fm, jb, jn, js, jtem, opcoes_fck, opcao_aco, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use crate::unid::{rotulo, KGF_KN};
use serde_json::{json, Value};

pub struct Viga;

fn numeros(de: u32, ate: u32) -> Vec<Opcao> { (de..=ate).map(|i| op(&i.to_string(), &i.to_string())).collect() }

fn secoes() -> Vec<Opcao> { vec![op("R", "Retangular"), op("T", "T"), op("L", "L, mesa em cima"), op("LI", "L invertida")] }

impl Modulo for Viga {
    fn id(&self) -> &'static str { "viga" }
    fn titulo(&self) -> &'static str { "Viga" }
    fn grupo(&self) -> &'static str { "Vigas" }

    fn formulario(&self, kgf: bool) -> Formulario {
        // exemplo de abertura: dois vãos e um balanço
        let vao = |l: &'static str, g: &'static str, q: &'static str| vec![l, "R", "20", "50", "80", "12", g, q, "0"];
        Formulario { secoes: vec![
            secao("Vãos", vec![
                grade("vaos", "Vãos, da esquerda para a direita", vec![
                    coluna("L", "L", Some("m")), coluna_lista("secao", "seção", secoes()), coluna("bw", "bw", Some("cm")), coluna("h", "h", Some("cm")),
                    coluna("bf", "bf", Some("cm")).detalhe("Mesa bf").nao_se(1, "R"), coluna("hf", "hf", Some("cm")).detalhe("Mesa hf").nao_se(1, "R"), coluna("g", "g", Some("kN/m")), coluna("q", "q", Some("kN/m")), coluna("topo", "topo", Some("cm")).detalhe("Topo sobre a laje"),
                ], vec![vao("4,5", "14", "8"), vao("5,5", "14", "8"), vao("1,5", "10", "6")], 1, 10).linha("Vão"),
            ], "bf e hf (mesa) só valem nas seções T, L e L invertida. g é a carga permanente sem o peso próprio; q é a variável, que entra e sai vão a vão. topo é a altura da face de cima em relação à laje: 0 no nível, −10 rebaixa 10 cm, 40 sobe 40 cm (semi-invertida)."),
            secao_fechada("Apoios", vec![
                grade("ap", "Apoios P1, P2…", vec![
                    coluna_lista("tipo", "tipo", vec![op("simples", "Simples"), op("engaste", "Engaste"), op("mola", "Mola"), op("livre", "Livre")]),
                    coluna("larg", "largura", Some("cm")), coluna("arm", "barras em cima", None),
                ], vec![vec!["simples", "20", ""], vec!["simples", "20", ""], vec!["simples", "20", ""], vec!["livre", "20", ""]], 2, 11).linha("Apoio").presa(),
            ], "Um apoio a mais que o número de vãos; entram e saem com eles. Livre só na ponta (balanço). Barras em cima em branco: o programa escolhe; para fixar, escreva como 3ø16.").com_resumo(|v| {
                let q = |t: &str| (0..v.linhas("ap")).filter(|k| v.cel("ap", *k, 0) == t).count();
                [("simples", "simples", "simples"), ("engaste", "engaste", "engastes"), ("mola", "mola", "molas"), ("livre", "livre", "livres")].iter().filter_map(|(t, um, mais)| match q(t) { 0 => None, 1 => Some(format!("1 {um}")), n => Some(format!("{n} {mais}")) }).collect::<Vec<_>>().join(", ")
            }),
            secao_fechada("Cargas concentradas", vec![
                grade("P", "Concentradas nos vãos", vec![
                    coluna_lista("v", "vão", numeros(1, 10)), coluna("x", "posição x", Some("m")), coluna("g", "G", Some("kN")), coluna("q", "Q", Some("kN")),
                ], vec![], 0, 40).linha_nova_vazia(),
            ], "A posição x é medida do apoio esquerdo do vão.").com_resumo(|v| contagem(v, "P", "nenhuma")),
            secao_fechada("Momentos aplicados", vec![
                grade("Mo", "Momentos nos vãos", vec![
                    coluna_lista("v", "vão", numeros(1, 10)), coluna("x", "posição x", Some("m")), coluna("Mg", "Mg", Some("kN·m")), coluna("Mq", "Mq", Some("kN·m")),
                ], vec![], 0, 40).linha_nova_vazia(),
            ], "Positivo no sentido horário.").com_resumo(|v| contagem(v, "Mo", "nenhum")),
            secao_fechada("Furos na alma", vec![
                grade("Fu", "Furos nos vãos", vec![
                    coluna_lista("v", "vão", numeros(1, 10)), coluna_lista("tipo", "forma", vec![op("circ", "Circular"), op("ret", "Retangular")]), coluna("x", "centro x", Some("m")),
                    coluna("b", "largura ou ø", Some("cm")), coluna("h", "altura", Some("cm")), coluna("y", "centro y", Some("cm")),
                ], vec![], 0, 40).linha_nova_vazia(),
            ], "x do começo do vão e y da face de baixo, até o centro do furo. A altura só vale no retangular.").com_resumo(|v| contagem(v, "Fu", "nenhum")),
            secao_fechada("Viga alavanca", vec![
                grade("Al", "Pilar e sapata da divisa", vec![
                    coluna_lista("v", "vão", numeros(1, 10)), coluna("g", "G", Some("kN")), coluna("q", "Q", Some("kN")), coluna("ap", "ap", Some("cm")), coluna("bp", "bp", Some("cm")),
                    coluna("A", "sapata A", Some("cm")).detalhe("Sapata A"), coluna("B", "sapata B", Some("cm")).detalhe("Sapata B"), coluna("sadm", "σ adm.", Some("kPa")).detalhe("σ admissível"),
                ], vec![], 0, 2).linha_nova_vazia(),
            ], "O vão precisa ser um balanço na ponta da viga. A ponta livre é a divisa, com o pilar encostado nela, e o apoio do balanço é o centro da sapata: o comprimento do vão é a distância entre os dois, em geral A/2. ap e A ao longo da viga.").com_resumo(|v| contagem(v, "Al", "não há")),
            secao_fechada("Torção e normal", vec![
                grade("TN", "Por vão, valores característicos", vec![
                    coluna_lista("v", "vão", numeros(1, 10)), coluna("Tg", "Tg", Some("kN·m")), coluna("Tq", "Tq", Some("kN·m")), coluna("Ng", "Ng", Some("kN")), coluna("Nq", "Nq", Some("kN")),
                ], vec![], 0, 10).linha_nova_vazia(),
            ], "Tomados constantes no vão: informe o maior. Normal positiva comprime e negativa traciona. A torção vale para os dois sentidos.").com_resumo(|v| contagem(v, "TN", "não há")),
            secao_fechada("Barras escolhidas", vec![
                grade("arm", "Barras embaixo e estribo por vão", vec![
                    coluna_lista("v", "vão", numeros(1, 10)), coluna("inf", "embaixo", None), coluna("est", "estribo", None),
                ], vec![], 0, 10).linha_nova_vazia(),
            ], "Em branco o programa escolhe. Escreva como 4ø16 (embaixo) e 5c/15 (estribo).").com_resumo(|v| if v.linhas("arm") == 0 { "automáticas".into() } else { contagem(v, "arm", "") }),
            secao_fechada("Materiais e ambiente", vec![
                num("cob", "Cobrimento", Some("cm"), "3"),
                lista("fck", "Concreto", opcoes_fck(kgf), "30"),
                lista("fyk", "Aço", vec![opcao_aco("CA-25", 250, kgf), opcao_aco("CA-50", 500, kgf), opcao_aco("CA-60", 600, kgf)], "500"),
                lista("caa", "Classe de agressividade", vec![op("I", "I, fraca"), op("II", "II, moderada"), op("III", "III, forte"), op("IV", "IV, muito forte")], "II"),
                num("dmax", "Brita (dimensão máxima)", Some("mm"), "19"),
            ], "O cobrimento não é ajustado pela classe: confira na Tabela 7.2.").com_resumo(super::materiais),
            secao_fechada("Ações e modelo", vec![
                num("gpp", "γ do peso próprio", None, "1,4"), num("gg", "γ da permanente", None, "1,4"), num("gq", "γ da variável", None, "1,4"),
                num("gfav", "γ quando favorece", None, "1"), num("psi1", "ψ1 (frequente)", None, "0,4"), num("psi2", "ψ2 (quase permanente)", None, "0,3"),
                num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"),
                marca("pp", "Incluir o peso próprio", true), marca("min1466", "Momento positivo mínimo com apoio interno engastado (14.6.6.1)", true),
                lista("modelo", "Cortante", vec![op("1", "Modelo I, θ = 45°"), op("2", "Modelo II")], "1"),
                num("theta", "Ângulo θ", Some("°"), "45").se("modelo", "2"),
                num("t0", "Idade na carga (t₀)", Some("meses"), "1"), num("alfaE", "αE (tipo de brita)", None, "1"),
                num("kr", "Rigidez da mola", Some("kN·m/rad"), "25000"),
            ], "Padrão da ABNT NBR 6118:2026, γ = 1,4. Para a NBR 8681:2025, use 1,35 nas permanentes e 1,5 na variável.").com_resumo(|v| format!("γg {}, γq {}", v.txt("gg"), v.txt("gq"))),
            secao_fechada("Levar para o pilar", vec![
                num("lev_apoio", "Apoio (P1 = 1)", None, "1"), num("lev_lance", "Lance logo abaixo da viga", None, "1"), marca("lev_abaixo", "Somar também nos lances de baixo", true),
            ], "O botão \"Levar ao pilar\", embaixo, soma a reação G na normal permanente do lance e a Q na variável, sem γ. Cada clique soma de novo.").com_resumo(|v| format!("P{}, lance {}", v.txt("lev_apoio"), v.txt("lev_lance"))),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular(v) }
    fn grade_do_desenho(&self) -> Option<(&'static str, &'static str)> { Some(("vaos", "V")) }

    /// O apoio entra e sai com o vão, e as cargas, os furos e as barras seguem o vão deles.
    fn linha_mudou(&self, v: &mut Valores, id: &str, r: usize, entrou: bool) {
        if id != "vaos" { return; }
        let n = v.linhas("vaos");
        let mut ap = v.grade("ap");
        if entrou && ap.len() == n { let larg = ap.get(r).map_or("20".into(), |l| l[1].clone()); ap.insert(r, vec!["simples".into(), larg, String::new()]); }
        // o vão que sai leva o apoio da esquerda; o último, o da direita
        if !entrou && ap.len() == n + 2 { ap.remove(if r > 0 && r == n { n + 1 } else { r }); }
        v.def_grade("ap", ap);
        for g in ["P", "Mo", "Fu", "Al", "TN", "arm"] {
            let l = v.grade(g).into_iter().filter_map(|mut l| {
                let Ok(q) = l[0].trim().parse::<usize>() else { return Some(l) };
                if !entrou && q == r + 1 { return None; }
                if q > r { l[0] = if entrou { q + 1 } else { q - 1 }.to_string(); }
                Some(l)
            }).collect();
            v.def_grade(g, l);
        }
    }

    fn tabela_trocada(&self, v: &mut Valores, id: &str) {
        if id != "vaos" { return; }
        let mut ap = v.grade("ap");
        while ap.len() < v.linhas("vaos") + 1 { let k = ap.len() - (ap.last().is_some_and(|l| l[0] == "livre")) as usize; ap.insert(k, vec!["simples".into(), "20".into(), String::new()]); }
        ap.truncate(v.linhas("vaos") + 1);
        v.def_grade("ap", ap);
    }
}

/// Projeto do motor a partir do formulário (cargas e posições em unidades internas).
pub fn projeto(v: &Valores) -> Result<Value, Vec<String>> {
    let n = v.linhas("vaos");
    let mut erros: Vec<String> = Vec::new();
    let branco = |id: &str, r: usize, c: usize| v.cel(id, r, c).trim().is_empty();
    let num0 = |id: &str, r: usize, c: usize| if branco(id, r, c) { 0.0 } else { v.cel_num(id, r, c) };
    let mut vaos: Vec<Value> = (0..n).map(|i| json!({
        "L": v.cel_num("vaos", i, 0), "secao": v.cel("vaos", i, 1), "bw": v.cel_num("vaos", i, 2), "h": v.cel_num("vaos", i, 3),
        "bf": v.cel_num("vaos", i, 4), "hf": v.cel_num("vaos", i, 5), "g": num0("vaos", i, 6), "q": num0("vaos", i, 7), "topo": num0("vaos", i, 8),
        "Tg": 0.0, "Tq": 0.0, "Ng": 0.0, "Nq": 0.0, "ps": [], "ms": [], "furos": [], "alav": null, "arm": { "inf": "", "est": "" },
    })).collect();
    let no_vao = |s: &str, erros: &mut Vec<String>, rot: &str, linha: usize| -> Option<usize> {
        let x = s.trim().parse::<usize>().unwrap_or(0);
        if x >= 1 && x <= n { Some(x - 1) } else { erros.push(format!("{rot} {}: escolha um vão de 1 a {n}.", linha + 1)); None }
    };
    for r in 0..v.linhas("P") {
        if (1..4).all(|c| branco("P", r, c)) { continue; }
        let Some(i) = no_vao(v.cel("P", r, 0), &mut erros, "Carga concentrada", r) else { continue };
        let c = json!({ "x": v.cel_num("P", r, 1), "g": num0("P", r, 2), "q": num0("P", r, 3) });
        vaos[i]["ps"].as_array_mut().unwrap().push(c);
    }
    for r in 0..v.linhas("Mo") {
        if (1..4).all(|c| branco("Mo", r, c)) { continue; }
        let Some(i) = no_vao(v.cel("Mo", r, 0), &mut erros, "Momento aplicado", r) else { continue };
        let c = json!({ "x": v.cel_num("Mo", r, 1), "Mg": num0("Mo", r, 2), "Mq": num0("Mo", r, 3) });
        vaos[i]["ms"].as_array_mut().unwrap().push(c);
    }
    for r in 0..v.linhas("Fu") {
        if (2..6).all(|c| branco("Fu", r, c)) { continue; }
        let Some(i) = no_vao(v.cel("Fu", r, 0), &mut erros, "Furo, linha", r) else { continue };
        let circ = v.cel("Fu", r, 1) != "ret";
        let b = v.cel_num("Fu", r, 3);
        let c = json!({ "tipo": if circ { "circ" } else { "ret" }, "x": v.cel_num("Fu", r, 2), "b": b, "h": if circ { b } else { v.cel_num("Fu", r, 4) }, "y": v.cel_num("Fu", r, 5) });
        vaos[i]["furos"].as_array_mut().unwrap().push(c);
    }
    for r in 0..v.linhas("Al") {
        if (1..8).all(|c| branco("Al", r, c)) { continue; }
        let Some(i) = no_vao(v.cel("Al", r, 0), &mut erros, "Viga alavanca, linha", r) else { continue };
        if !vaos[i]["alav"].is_null() { erros.push(format!("Viga alavanca: o vão {} aparece em mais de uma linha.", i + 1)); continue; }
        vaos[i]["alav"] = json!({ "g": num0("Al", r, 1), "q": num0("Al", r, 2), "ap": v.cel_num("Al", r, 3), "bp": v.cel_num("Al", r, 4), "A": v.cel_num("Al", r, 5), "B": v.cel_num("Al", r, 6), "sadm": v.cel_num("Al", r, 7) });
    }
    let mut com_tn: Vec<usize> = Vec::new();
    for r in 0..v.linhas("TN") {
        if (1..5).all(|c| branco("TN", r, c)) { continue; }
        let Some(i) = no_vao(v.cel("TN", r, 0), &mut erros, "Torção e normal, linha", r) else { continue };
        if com_tn.contains(&i) { erros.push(format!("Torção e normal: o vão {} aparece em mais de uma linha.", i + 1)); continue; }
        com_tn.push(i);
        for (k, c) in ["Tg", "Tq", "Ng", "Nq"].iter().zip(1..) { vaos[i][*k] = json!(num0("TN", r, c)); }
    }
    for r in 0..v.linhas("arm") {
        if (1..3).all(|c| branco("arm", r, c)) { continue; }
        let Some(i) = no_vao(v.cel("arm", r, 0), &mut erros, "Barras escolhidas, linha", r) else { continue };
        vaos[i]["arm"] = json!({ "inf": v.cel("arm", r, 1).trim(), "est": v.cel("arm", r, 2).trim() });
    }
    let apoios: Vec<Value> = (0..v.linhas("ap")).map(|k| json!({ "tipo": v.cel("ap", k, 0), "larg": v.cel_num("ap", k, 1), "arm": v.cel("ap", k, 2).trim() })).collect();
    if apoios.len() != n + 1 { erros.push(format!("São {n} {} e {} apoios: a viga precisa de {} apoios.", if n == 1 { "vão" } else { "vãos" }, apoios.len(), n + 1)); }
    if !erros.is_empty() { return Err(erros); }
    let nm = |id: &str| v.num(id);
    Ok(json!({
        "nome": "", "fora": [], "fck": nm("fck"), "fyk": nm("fyk"), "gc": nm("gc"), "gs": nm("gs"), "caa": v.txt("caa"), "cob": nm("cob"),
        "modelo": nm("modelo"), "theta": if v.txt("modelo") == "2" { nm("theta") } else { 45.0 }, "t0": nm("t0"), "alfaE": nm("alfaE"), "dmax": nm("dmax"),
        "kr": nm("kr"), "pp": v.marcado("pp"), "min1466": v.marcado("min1466"),
        "comb": { "gpp": nm("gpp"), "gg": nm("gg"), "gq": nm("gq"), "gfav": nm("gfav"), "psi1": nm("psi1"), "psi2": nm("psi2") },
        "vaos": vaos, "apoios": apoios,
    }))
}

fn vao(i: usize) -> String { format!("V{}", i + 1) }
fn apoio(k: usize) -> String { format!("P{}", k + 1) }
fn pct(u: f64) -> String { if u > 9.99 { ">999%".into() } else { format!("{}%", (u * 100.0).round()) } }
/// Número com vírgula, sinal de menos tipográfico, sem "−0".
fn n(x: f64, c: usize) -> String {
    let t = fm(x, c);
    let z = t.trim_start_matches('-').chars().all(|ch| ch == '0' || ch == ',');
    if t.starts_with('-') && z { t[1..].to_string() } else { t.replacen('-', "−", 1) }
}
/// Número sem zeros à direita.
fn ct(x: f64) -> String { if x.is_finite() { let r = (x * 1e6).round() / 1e6; format!("{r}").replace('.', ",") } else { String::new() } }
fn fi(phi: f64) -> String { format!("ø{}", ct(phi)) }
fn barras(a: &Value) -> String { format!("{}{}", jn(a, "n"), fi(jn(a, "phi"))) }
fn arr(x: &Value) -> Vec<Value> { x.as_array().cloned().unwrap_or_default() }
fn primeira_maiuscula(s: &str) -> String { let mut c = s.chars(); match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() } }

const ORDEM: [&str; 21] = ["mpos", "mneg", "normal", "biela", "biela_vt", "estribo", "tlong", "furo", "solo", "contato", "ancdiv", "tirante", "costura", "flecha", "wpos", "wneg", "ancora", "ancsup", "aloja", "taxa", "parede"];

/// Frase da conta de uma verificação (sem os passos).
fn frase(v: &Value) -> String {
    let (id, un) = (js(v, "id"), js(v, "un"));
    let (sol, res, uso) = (jn(v, "sol"), jn(v, "res"), jn(v, "uso"));
    let mut t = if id == "aloja" || id == "parede" { String::new() }
        else if id == "furo" { if uso > 0.0 { pct(uso) } else { String::new() } }
        else if id == "biela_vt" || (id == "normal" && res == 0.0) { pct(uso) }
        else if un == "cm²" { format!("{} de {} cm², {}", n(sol, 2), n(res, 2), pct(uso)) }
        else if crate::unid::fat(&un).is_some() { format!("{} {un} de {} {un}, {}", n(sol, 1), n(res, 1), pct(uso)) }
        else { format!("{} de {} {un}, {}", if un == "mm" { n(sol.abs(), 2) } else { n(sol, 1) }, n(res, 1), pct(uso)) };
    if jtem(v, "no") { t = format!("em {}{}", apoio(jn(v, "no") as usize), if t.is_empty() { String::new() } else { format!(", {t}") }); }
    let nota = js(v, "nota");
    if !nota.is_empty() { t += &format!("{}{}", if t.is_empty() { "" } else { ". " }, primeira_maiuscula(&nota)); }
    t
}

/// Contas de um furo na memória.
fn memoria_furo(f: &Value, h: f64, mem: &mut Vec<String>) {
    let q = &f["quadro"];
    let medida = if js(f, "tipo") == "circ" { format!("ø {}", ct(jn(f, "b"))) } else { format!("{} × {}", ct(jn(f, "b")), n(jn(f, "h"), 1)) };
    mem.push(format!("Furo {}: {medida} cm em x = {} m; {} cm em cima (mínimo {}) e {} cm embaixo (mínimo {}): {} (13.2.5.1).", jn(f, "n"), n(jn(f, "x"), 2), n(jn(f, "hs"), 1), n(jn(f, "minSup"), 1), n(jn(f, "hi"), 1), n(jn(f, "minInf"), 1), js(f, "motivo")));
    mem.push(format!("  dispensa: zona {}; até o apoio {} cm (2h = {}); até o vizinho {}; maior lado {} de {} cm: {}", if jb(f, "tracao") { "tracionada" } else { "comprimida, em parte" }, if jtem(f, "dist") { n(jn(f, "dist"), 0) } else { "–".into() }, n(2.0 * h, 0),
        if jtem(f, "folga") { format!("{} cm", n(jn(f, "folga"), 0)) } else { "não há".into() }, n(jn(f, "b").max(jn(f, "h")), 1), n((h / 3.0).min(if js(f, "tipo") == "circ" { 12.5 } else { 12.0 }), 1), if jb(f, "dispensa") { "atende" } else { "não atende" }));
    if !jtem(f, "quadro") { return; }
    mem.push(format!("  quadro: M de {} kN·m a {} kN·m no centro, z = {} cm, V = {} kN", n(jn(f, "Mmin"), 1), n(jn(f, "Mmax"), 1), n(jn(q, "z"), 1), n(jn(f, "V"), 1)));
    for (k, rot) in [("sup", "de cima"), ("inf", "de baixo")] {
        let b = &q[k];
        let bar = if jtem(b, "arr") { format!("{} junto do furo{}", barras(&b["arr"]), if jn(b, "extra") > 0.0 { format!(" e {}{} com as da viga", jn(b, "extra"), fi(jn(&b["arr"], "phi"))) } else { String::new() }) } else { "não resiste".into() };
        mem.push(format!("  banzo {rot}: N = M/z de {} kN a {} kN, V = {} kN, M = {} kN·m (o maior entre V · b/2 e, na compressão, N · (1,5 + 0,03h)), λ = {}: {bar}", n(jn(b, "Nmin"), 1), n(jn(b, "Nmax"), 1), n(jn(b, "V"), 1), n(jn(b, "M"), 1), n(jn(b, "lambda"), 0)));
        if jtem(b, "est") { let e = &b["est"]; mem.push(format!("    estribos: exige {} cm²/m, VRd2 = {} kN: {}{} c/{}", n(jn(b, "req") * 100.0, 2), n(jn(b, "VRd2"), 1), jn(e, "n"), fi(jn(e, "phi")), jn(e, "s"))); }
    }
    mem.push(format!("  suspensão: V / fywd = {} cm² de cada lado, encostados no furo, a cada 5 cm: {}", n(jn(q, "AsCost"), 2), if jtem(q, "cost") { format!("{}{} de cada lado", jn(&q["cost"], "n"), fi(jn(&q["cost"], "phi"))) } else { "não cabe".into() }));
}

fn calcular(v: &Valores) -> Resultado {
    let p = match projeto(v) { Ok(p) => p, Err(e) => return erros(&e) };
    let r = match fce_core::api::chamar("VigaVigas.resumo", std::slice::from_ref(&p)) { Ok(r) => r, Err(e) => return erros(&[e]) };
    if !jb(&r, "ok") {
        let l: Vec<String> = arr(&r["erros"]).iter().map(|e| if jtem(e, "vao") { format!("{}: {}", vao(jn(e, "vao") as usize), js(e, "texto")) } else { js(e, "texto") }).collect();
        let l = if l.is_empty() { vec!["Dados inválidos.".to_string()] } else { l };
        return erros(&l);
    }
    let vaos = arr(&r["vaos"]);
    let nv = vaos.len();
    let pv = arr(&p["vaos"]);
    let pa = arr(&p["apoios"]);
    let f = &r["ferros"];
    let estado = js(&r, "estado");

    let mut blocos: Vec<Bloco> = Vec::new();
    // faixa de status: o que não passa (ou passa com ajuste), do mais solicitado ao menos
    let mut q: Vec<(f64, String)> = Vec::new();
    for (i, rv) in vaos.iter().enumerate() {
        for x in arr(&rv["verif"]) { if js(&x, "estado") == estado && estado != "ok" { q.push((jn(&x, "uso"), format!("{}, {}", vao(i), js(&x, "nome").to_lowercase()))); } }
    }
    q.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let pior = &r["pior"];
    let fr = if let Some(x) = q.first() { format!("{}{}", x.1, if q.len() > 1 { format!(" e mais {}", q.len() - 1) } else { String::new() }) }
        else { format!("o mais solicitado é {}, {}, com {} da resistência", vao(jn(pior, "vao") as usize), js(pior, "nome").to_lowercase(), pct(jn(pior, "uso"))) };
    let (tom, rot) = match estado.as_str() { "ok" => (Tom::Ok, "Passa"), "atencao" => (Tom::Aviso, "Passa com ajuste"), _ => (Tom::Ruim, "Não passa") };
    blocos.push(Bloco::Status { chips: vec![chip(tom, rot)], texto: primeira_maiuscula(&fr) });
    blocos.push(Bloco::Kpis(vec![
        kpi("Aço", n(jn(f, "kg"), 1), Some("kg"), "sem perdas"), kpi("Concreto", n(jn(f, "vol"), 2), Some("m³"), ""),
        kpi("Taxa", n(jn(f, "taxa"), 0), Some("kg/m³"), ""), kpi("Fôrma", n(jn(f, "forma"), 1), Some("m²"), ""),
    ]));
    let avisos: Vec<Check> = arr(&r["avisos"]).iter().filter_map(|x| x.as_str()).map(|a| check(Tom::Aviso, a)).collect();
    if !avisos.is_empty() { blocos.push(Bloco::Checks(avisos)); }
    blocos.push(Bloco::Figura(Figura { svg: desenho(&r, &p, v.kgf), legenda: String::new() }));

    // o pior vão de cada verificação, para a coluna do resultado
    let mut usos: Vec<Uso> = ORDEM.iter().filter_map(|id| {
        let l: Vec<Value> = vaos.iter().flat_map(|rv| arr(&rv["verif"])).filter(|x| js(x, "id") == *id).collect();
        let x = l.iter().max_by(|a, b| jn(a, "uso").total_cmp(&jn(b, "uso")))?;
        let tom = if l.iter().any(|x| !matches!(js(x, "estado").as_str(), "ok" | "atencao")) { Tom::Ruim } else if l.iter().any(|x| js(x, "estado") == "atencao") { Tom::Aviso } else { Tom::Ok };
        let texto = match *id { "aloja" => "não cabe", "parede" => "não vale", "furo" if jn(x, "uso") == 0.0 => "dispensa", _ => "" };
        Some(Uso { nome: js(x, "nome"), uso: jn(x, "uso"), tom, texto: texto.into() })
    }).collect();
    usos.sort_by(|a, b| b.uso.total_cmp(&a.uso));

    // seções
    blocos.push(Bloco::Titulo("Seções".into()));
    let mut ls: Vec<Vec<String>> = Vec::new();
    let sup = arr(&r["sup"]);
    for (i, rv) in vaos.iter().enumerate() {
        let c = &rv["cort"];
        let zonas = arr(&c["zonas"]);
        let inf = &rv["inf"]["arr"];
        for (z, k) in [Some(i), None, Some(i + 1)].into_iter().enumerate() {
            if let Some(k) = k { if js(&pa[k], "tipo") == "livre" { continue; } }
            let topo = match k { Some(k) if z == 0 && jtem(&r["supDir"][k], "arr") => r["supDir"][k]["arr"].clone(), Some(k) if jtem(&sup[k], "arr") => sup[k]["arr"].clone(), _ => rv["porta"].clone() };
            let z1 = if zonas.is_empty() { Value::Null } else if k.is_none() { zonas[zonas.len() >> 1].clone() } else if z > 0 { zonas[zonas.len() - 1].clone() } else { zonas[0].clone() };
            let est = format!("{} c/{}{}", fi(jn(c, "phi")), jn(&z1, "s"), if jn(c, "ramos") == 4.0 { ", 4 ramos" } else { "" });
            let pele = if jtem(rv, "pele") { format!("{}{} por face", jn(&rv["pele"], "n"), fi(jn(&rv["pele"], "phi"))) } else { "–".into() };
            let baixo = if k.is_none() { barras(inf) } else { format!("{}{}", jn(&rv["corte"], "corridas"), fi(jn(inf, "phi"))) };
            ls.push(vec![format!("{}, {}", vao(i), match k { None => "no vão".to_string(), Some(k) => format!("em {}", apoio(k)) }), barras(&topo), baixo, est, pele]);
        }
    }
    blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Seção", None, false), col("Em cima", None, false), col("Embaixo", None, false), col("Estribo", None, false), col(if vaos.iter().any(|x| jtem(x, "tor")) { "Laterais" } else { "Pele" }, None, false)], linhas: ls }));

    // verificações: quanto da resistência está em uso
    blocos.push(Bloco::Titulo("Verificações: quanto da resistência está em uso".into()));
    let mut linhas: Vec<Vec<String>> = Vec::new();
    for id in ORDEM {
        let mut nome = String::new();
        let c: Vec<Option<Value>> = vaos.iter().map(|rv| { let x = arr(&rv["verif"]).into_iter().find(|x| js(x, "id") == id); if let Some(x) = &x { nome = js(x, "nome"); } x }).collect();
        if nome.is_empty() { continue; }
        let mut l = vec![nome];
        for x in &c {
            l.push(match x {
                None => "–".into(),
                Some(x) => {
                    let t = if id == "aloja" { "não cabe".to_string() } else if id == "parede" { "não vale".to_string() } else if id == "furo" && jn(x, "uso") == 0.0 { "dispensa".to_string() } else { pct(jn(x, "uso")) };
                    match js(x, "estado").as_str() { "ok" => format!("@ok {t}"), "atencao" => format!("@warn {t} *"), _ => format!("@bad {t}") }
                }
            });
        }
        linhas.push(l);
    }
    let mut cab = vec![col("Verificação", None, false)];
    for i in 0..nv { cab.push(col(&vao(i), None, true)); }
    blocos.push(Bloco::Tabela(Tabela { cab, linhas }));
    blocos.push(Bloco::Nota("O asterisco marca o que passa com um ajuste indicado na conta (veja a memória de cálculo).".into()));

    // quadro de ferros
    blocos.push(Bloco::Titulo("Quadro de ferros".into()));
    let itens = arr(&f["itens"]);
    let mut lf: Vec<Vec<String>> = itens.iter().map(|q| vec![js(q, "pos"), if js(q, "onde") == "sup" { apoio(jn(q, "vao") as usize) } else { vao(jn(q, "vao") as usize) }, js(q, "desc"),
        format!("{}", jn(q, "n")), ct(jn(q, "phi")), format!("{}", jn(q, "cm")), n(jn(q, "kg"), 1)]).collect();
    lf.push(vec!["**Total, sem perda".into(), String::new(), String::new(), String::new(), String::new(), String::new(), format!("**{}", n(jn(f, "kg"), 1))]);
    blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Posição", None, false), col("Onde", None, false), col("O que é", None, false), col("Quantidade", None, true), col("ø (mm)", None, true), col("Comprimento (cm)", None, true), col("Peso (kg)", None, true)], linhas: lf }));
    let mut por_b: Vec<(f64, f64)> = Vec::new();
    for q in &itens { let phi = jn(q, "phi"); match por_b.iter_mut().find(|x| x.0 == phi) { Some(x) => x.1 += jn(q, "kg"), None => por_b.push((phi, jn(q, "kg"))) } }
    por_b.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    blocos.push(Bloco::Nota(format!("{}. Barras com mais de 12 m precisam de emenda por traspasse, que não está somada.", por_b.iter().map(|(phi, kg)| format!("{}: {} kg", fi(*phi), n(*kg, 1))).collect::<Vec<_>>().join(". "))));

    // reações
    blocos.push(Bloco::Titulo("Reações".into()));
    let reac = arr(&r["reacoes"]);
    let elu = arr(&r["elu"]);
    let mom = pa.iter().any(|a| { let t = js(a, "tipo"); t == "engaste" || t == "mola" });
    let momento_mola = |k: usize| -> f64 {
        let e = if k == 0 { elu.first().and_then(|l| arr(l).first().cloned()) } else if k == nv { elu.last().and_then(|l| arr(l).last().cloned()) } else { None };
        e.map_or(0.0, |e| jn(&e, "Mmax").abs().max(jn(&e, "Mmin").abs()))
    };
    let lr: Vec<Vec<String>> = reac.iter().enumerate().filter(|(k, _)| js(&pa[*k], "tipo") != "livre").map(|(k, q)| {
        let t = js(&pa[k], "tipo");
        let mut l = vec![apoio(k), n(jn(q, "Gk"), 1), n(jn(q, "Qkmax"), 1), n(jn(q, "Gk") + jn(q, "Qkmax"), 1), n(jn(q, "max"), 1), n(jn(q, "min"), 1)];
        if mom { l.push(if t == "engaste" { n(jn(q, "Mmax").abs().max(jn(q, "Mmin").abs()), 1) } else if t == "mola" { n(momento_mola(k), 1) } else { "–".into() }); }
        l
    }).collect();
    let mut cr = vec![col("Apoio", None, false), col("G (kN)", Some("kN"), true), col("Q (kN)", Some("kN"), true), col("G + Q (kN)", Some("kN"), true), col("Cálculo, máx. (kN)", Some("kN"), true), col("Cálculo, mín. (kN)", Some("kN"), true)];
    if mom { cr.push(col("Momento de cálculo (kN·m)", Some("kN·m"), true)); }
    blocos.push(Bloco::Tabela(Tabela { cab: cr, linhas: lr }));
    blocos.push(Bloco::Nota("G e Q são característicos, para levar ao pilar ou à fundação. O Q já é o da posição mais desfavorável entre os vãos.".into()));

    // memória: dados e a conta de cada verificação
    let c = &p["comb"];
    let m = &r["m"];
    let mut mem: Vec<String> = Vec::new();
    mem.push("DADOS".into());
    mem.push(format!("Concreto C{}, aço {} com fyk de {} MPa, γc {} e γs {}. Classe {}, cobrimento de {} cm.", ct(jn(&p, "fck")), js(m, "categoria"), ct(jn(&p, "fyk")), n(jn(&p, "gc"), 2), n(jn(&p, "gs"), 2), js(&p, "caa"), n(jn(&p, "cob"), 1)));
    mem.push(format!("Ações com γ de {} no peso próprio, {} na permanente ({} quando favorece) e {} na variável. ψ1 {} e ψ2 {}. {}. A carga variável entra e sai vão a vão, na posição mais desfavorável.",
        n(jn(c, "gpp"), 2), n(jn(c, "gg"), 2), n(jn(c, "gfav"), 2), n(jn(c, "gq"), 2), n(jn(c, "psi1"), 1), n(jn(c, "psi2"), 1), if jb(&p, "pp") { "Peso próprio incluído" } else { "Peso próprio não incluído" }));
    mem.push(format!("fcd = {} MPa, fyd = {} MPa, Ecs = {} MPa, η1 = {} (ancoragem) e {} (fissura).", n(jn(m, "fcd") * 10.0, 2), n(jn(m, "fyd") * 10.0, 1), n(jn(m, "Ecs") * 10.0, 0), n(jn(m, "eta1"), 2), n(jn(m, "eta1Fiss"), 2)));
    for (i, x) in pv.iter().enumerate() {
        let sec = js(x, "secao");
        let forma = if sec == "R" { format!("{}×{}", ct(jn(x, "bw")), ct(jn(x, "h"))) } else { format!("{}{}×{}, mesa {}×{}", if sec == "LI" { "L invertida ".to_string() } else { format!("{sec} ") }, ct(jn(x, "bw")), ct(jn(x, "h")), ct(jn(x, "bf")), ct(jn(x, "hf"))) };
        let forma = if jn(x, "topo") != 0.0 { format!("{forma} (topo {})", sinal(jn(x, "topo"))) } else { forma };
        mem.push(format!("{}: L = {} m, seção {forma} cm, g = {} kN/m, q = {} kN/m.", vao(i), ct(jn(x, "L")), n(jn(x, "g"), 2), n(jn(x, "q"), 2)));
        if jn(x, "Tg") != 0.0 || jn(x, "Tq") != 0.0 { mem.push(format!("  torção Tg = {} kN·m e Tq = {} kN·m", n(jn(x, "Tg"), 2), n(jn(x, "Tq"), 2))); }
        for f in arr(&x["furos"]) { mem.push(format!("  furo {} cm em x = {} m e y = {} cm", if js(&f, "tipo") == "circ" { format!("ø {}", ct(jn(&f, "b"))) } else { format!("{}×{}", ct(jn(&f, "b")), ct(jn(&f, "h"))) }, ct(jn(&f, "x")), ct(jn(&f, "y")))); }
        if jtem(x, "alav") { let a = &x["alav"]; mem.push(format!("  viga alavanca: pilar {}×{} cm com G {} kN e Q {} kN, sapata {}×{} cm, σ admissível {} kPa", ct(jn(a, "ap")), ct(jn(a, "bp")), n(jn(a, "g"), 2), n(jn(a, "q"), 2), ct(jn(a, "A")), ct(jn(a, "B")), ct(jn(a, "sadm")))); }
        if jn(x, "Ng") != 0.0 || jn(x, "Nq") != 0.0 { mem.push(format!("  normal Ng = {} kN e Nq = {} kN", n(jn(x, "Ng"), 2), n(jn(x, "Nq"), 2))); }
    }
    for (i, rv) in vaos.iter().enumerate() {
        mem.push(String::new());
        mem.push(vao(i).to_uppercase());
        for x in arr(&rv["verif"]) { mem.push(format!("{}: {}.", js(&x, "nome"), frase(&x))); }
        let cort = &rv["cort"];
        mem.push(format!("Cortante: VSd = {} kN no eixo do apoio, VRd2 = {} kN, Vc = {} kN.", n(jn(cort, "Vsd"), 1), n(jn(cort, "VRd2"), 1), n(jn(cort, "Vc"), 1)));
        for z in arr(&cort["zonas"]) { mem.push(format!("  de {} a {} m: V = {} kN, {} c/{}, VRd3 = {} kN", n(jn(&z, "x0"), 2), n(jn(&z, "x1"), 2), n(jn(&z, "V"), 1), fi(jn(cort, "phi")), jn(&z, "s"), n(jn(&z, "VRd3"), 1))); }
        if jtem(rv, "tor") {
            let t = &rv["tor"];
            mem.push(format!("Torção: Td = {} kN·m, c1 = {} cm (eixo da barra de canto), he = {} cm, Ae = {} cm², ue = {} cm, TRd2 = {} kN·m; estribo + {} cm²/m por ramo; barras no contorno {} cm² (mínimo {}), {} em cada face de cima e de baixo e {} em cada lateral.",
                n(jn(t, "Td"), 1), n(jn(t, "c1"), 1), n(jn(t, "he"), 1), n(jn(t, "Ae"), 0), n(jn(t, "ue"), 0), n(jn(t, "TRd2"), 1), n(jn(t, "A90") * 100.0, 2), n(jn(t, "Asl"), 2), n(jn(t, "AslMin"), 2), n(jn(t, "aH"), 2), n(jn(t, "aV"), 2)));
        }
        if jtem(rv, "nor") {
            let x = &rv["nor"];
            mem.push(format!("Normal de cálculo: de {} kN a {} kN (compressão positiva){}.", n(jn(x, "min"), 1), n(jn(x, "max"), 1), if jn(x, "tracao") > 0.0 { "; com tração, Vc = 0 e a força soma na ancoragem do apoio extremo" } else { "" }));
        }
        for q in arr(&rv["furos"]) { memoria_furo(&q, jn(&pv[i], "h"), &mut mem); }
        if jtem(rv, "alav") {
            let a = &rv["alav"]; let (no, viz) = (jn(a, "no") as usize, jn(a, "viz") as usize); let re = &arr(&r["reacoes"])[no];
            mem.push(format!("Viga alavanca: pilar a {} m do centro da sapata; em {}, G {} kN e Q {} kN. Base com 1,05 · G + Q = {} kN (5% pelo peso da sapata e do solo; NBR 6122, 5.6), {} kPa de {} kPa.", n(jn(a, "e"), 2), apoio(no), n(jn(re, "Gk"), 1), n(jn(re, "Qkmax"), 1), n(jn(a, "R"), 1), n(jn(a, "sig"), 0), n(jn(a, "sadm"), 0)));
            mem.push(format!("  alívio em {}: {} kN, valor característico; na fundação dele, desconte só metade (NBR 6122, 5.7)", apoio(viz), n(jn(a, "alivio"), 1)));
            mem.push(format!("  nó do pilar: {} MPa, limite 0,72·αv2·fcd = {} MPa (22.3.2)", n(jn(a, "sno") * 10.0, 1), n(jn(a, "fno") * 10.0, 1)));
            mem.push(format!("  barras de cima na divisa: força de {} kN, lb = {} cm; com {} pede {} e tem {} cm (9.4.2.5)", n(jn(a, "Rs"), 1), n(jn(a, "lb"), 0), if jtem(a, "tir") { "alça horizontal ou barra transversal soldada" } else { "gancho" }, n(jn(a, "nec"), 1), n(jn(a, "disp"), 1)));
            if jtem(a, "tir") {
                let (mc, c) = (jb(a, "muitoCurto"), &a["cost"]);
                mem.push(format!("  {}: tirante (0,1 + a/d) · Fd / fyd{} = {} cm², tem {} cm² (22.5)", if mc { "consolo muito curto (a < 0,5d)" } else { "consolo curto (a ≤ d)" }, if mc { ", não menos que 0,8 · Fd / (1,4 · fyd)," } else { "" }, n(jn(a, "tir"), 2), n(jn(a, "As"), 2)));
                mem.push(format!("  costura com {} do tirante em 2/3 de d: {} cm² em estribos horizontais, {} (22.5.1.4.3)", if mc { "50%" } else { "40%" }, n(jn(c, "req"), 2), if jn(c, "n") > 0.0 { format!("{}{} c/{}, {} cm²", jn(c, "n"), fi(jn(c, "phi")), n(jn(c, "s"), 1), n(jn(c, "As"), 2)) } else { "não cabem".into() }));
            }
        }
        if jn(&rv["cort"], "susp") > 0.0 { mem.push(format!("Topo acima da laje: estribo + {} cm²/m para suspender a carga distribuída, já somado no exigido (18.3.6).", n(jn(&rv["cort"], "susp") * 100.0, 2))); }
        let fl = &rv["flecha"];
        mem.push(format!("Flecha: imediata {} cm, αf = {}, total {} cm, limite {} cm (Ma = {} kN·m, Mr = {} kN·m, Ief = {} cm⁴).", n(jn(fl, "imed"), 2), n(jn(fl, "alfaf"), 2), n(jn(fl, "total"), 2), n(jn(fl, "lim"), 2), n(jn(fl, "Ma").abs(), 1), n(jn(fl, "Mr"), 1), n(jn(fl, "Ief"), 0)));
        if jtem(rv, "pele") { let pe = &rv["pele"]; mem.push(format!("{} = {} cm² por face, espaçada de até {} cm: {}{}.", if jb(pe, "torcao") { "Barras laterais, maior entre a torção e a pele" } else { "Armadura de pele: 0,10% · bw · h" }, n(jn(pe, "req"), 2), n(jn(pe, "smax"), 1), jn(pe, "n"), fi(jn(pe, "phi")))); }
    }

    let notas = ["Cortante e momento negativo no eixo do apoio, sem redução nem arredondamento.", "A flecha usa a carga quase permanente em todos os vãos ao mesmo tempo.",
        "A largura da mesa é limitada pelo vão (14.6.2.2); a distância até a viga vizinha fica por conta do engenheiro.", "Os itens citados são da ABNT NBR 6118:2026, salvo indicação.",
        "Ainda não calcula dente Gerber, viga-parede, baldrame, transição e suspensão de cargas na aba."];
    Resultado { blocos, usos, memoria: mem.join("\n"), base: base_normativa("viga", &notas, None), json: r, entrada: p, ..Default::default() }
}

// ---------------------------------------------------------------------------------------------- desenho
// Desenho da viga (largura de 720 px): cargas e viga, envoltórias de momento e de cortante e a flecha total.
// A faixa da armadura fica de fora (a posição das barras está no quadro de ferros).

const COR_M: &str = "#1f5fae";
const COR_V: &str = "#7b4397";
const COR_F: &str = "#0b7780";

fn sinal(cm: f64) -> String { format!("{}{}", if cm > 0.0 { '+' } else { '−' }, ct(cm.abs())) }

fn desenho(r: &Value, p: &Value, kgf: bool) -> String {
    let (fm_, fv, fw) = if kgf { (KGF_KN, KGF_KN, KGF_KN) } else { (1.0, 1.0, 1.0) };
    let pv = arr(&p["vaos"]);
    let pa = arr(&p["apoios"]);
    let rv = arr(&r["vaos"]);
    let elu = arr(&r["elu"]);
    let nv = pv.len();
    let (w, mg) = (720.0, 56.0);
    let mut ini = Vec::new();
    let mut tot = 0.0;
    for x in &pv { ini.push(tot); tot += jn(x, "L"); }
    let e = (w - 2.0 * mg) / tot;
    let xx = |i: usize, x: f64| mg + (ini[i] + x) * e;
    let fx = |v: f64| format!("{v:.1}");
    let txt = |x: f64, y: f64, t: &str, anc: &str, cls: &str| format!("<text x=\"{}\" y=\"{}\" text-anchor=\"{anc}\" class=\"{cls}\">{t}</text>", fx(x), fx(y));
    let lin = |a: f64, b: f64, c: f64, d: f64, est: &str| format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" style=\"{est}\"/>", fx(a), fx(b), fx(c), fx(d));
    let curto = |s: String| s.strip_suffix(",0").map(str::to_string).unwrap_or(s);
    let mut h = String::new();

    // cargas e viga
    let wm = pv.iter().map(|x| jn(x, "g").abs() + jn(x, "q").abs()).fold(0.0, f64::max).max(1e-9);
    let tem_p = pv.iter().any(|x| !arr(&x["ps"]).is_empty() || !arr(&x["ms"]).is_empty() || jtem(x, "alav"));
    let yb = if tem_p { 104.0 } else { 84.0 };
    let hm = pv.iter().map(|x| jn(x, "h")).fold(0.0, f64::max);
    // Com topos em alturas diferentes, a elevação fica toda na mesma escala, para os degraus aparecerem no tamanho certo
    let tp = |x: &Value| x["topo"].as_f64().unwrap_or(0.0);
    let torto = pv.iter().any(|x| tp(x) != 0.0);
    let t_max = pv.iter().map(&tp).fold(f64::NEG_INFINITY, f64::max);
    let eh = 44.0 / (t_max - pv.iter().map(|x| tp(x) - jn(x, "h")).fold(f64::INFINITY, f64::min));
    let ha = |hh: f64| if torto { hh * eh } else { 14.0 + 16.0 * hh / hm };
    let yb0 = yb;
    let yt = |i: usize| if torto { yb0 + (t_max - tp(&pv[i])) * eh } else { yb0 };
    let fundo = |i: usize| yt(i) + ha(jn(&pv[i], "h"));
    for (i, x) in pv.iter().enumerate() {
        let yb = yt(i);
        let (a, b) = (xx(i, 0.0), xx(i, jn(x, "L")));
        let wq = jn(x, "g").abs() + jn(x, "q").abs();
        let al = if wq > 0.0 { 12.0 + 16.0 * wq / wm } else { 0.0 };
        let larg = b - a;
        if al > 0.0 {
            h += &format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" style=\"fill:{COR_M};fill-opacity:.13\"/>", fx(a + 1.0), fx(yb - al - 4.0), fx(larg - 2.0), fx(al));
            h += &lin(a + 1.0, yb - al - 4.0, b - 1.0, yb - al - 4.0, &format!("stroke:{COR_M};stroke-width:1"));
            let ns = ((larg / 26.0).round() as i32).max(2);
            for k in 0..=ns {
                let x0 = a + 3.0 + (larg - 6.0) * k as f64 / ns as f64;
                h += &lin(x0, yb - al - 4.0, x0, yb - 5.0, &format!("stroke:{COR_M};stroke-width:.8"));
                h += &format!("<path d=\"M{} {}l2.5 5l2.5 -5z\" style=\"fill:{COR_M}\"/>", fx(x0 - 2.5), yb - 8.0);
            }
        }
        let mut rot = format!("g {}, q {}", curto(n(jn(x, "g") * fw, 1)), curto(n(jn(x, "q") * fw, 1)));
        if larg > 150.0 { rot += &format!(" {}", rotulo("kN/m", kgf)); }
        let mut xr = (a + b) / 2.0;
        for c in arr(&x["ps"]).iter().chain(arr(&x["ms"]).iter()) { if (xx(i, jn(c, "x")) - (a + b) / 2.0).abs() < 52.0 && larg > 230.0 { xr = a + larg / 4.0; } }
        if larg > 62.0 && !(jtem(x, "alav") && jn(x, "g") == 0.0 && jn(x, "q") == 0.0) { h += &txt(xr, yb - al - 10.0, &rot, "middle", "dt halo"); }
        for (z, c) in arr(&x["ps"]).iter().enumerate() {
            let (x0, y0) = (xx(i, jn(c, "x")), 20.0 + (z % 2) as f64 * 14.0);
            h += &lin(x0, y0 + 4.0, x0, yb - 5.0, "stroke:var(--ink);stroke-width:1.6");
            h += &format!("<path d=\"M{} {}l4 8l4 -8z\" style=\"fill:var(--ink)\"/>", fx(x0 - 4.0), yb - 10.0);
            h += &txt(x0, y0, &format!("{} + {} {}", curto(n(jn(c, "g") * fv, 1)), curto(n(jn(c, "q") * fv, 1)), rotulo("kN", kgf)), "middle", "dt halo");
        }
        for c in arr(&x["ms"]) {
            let x0 = xx(i, jn(&c, "x"));
            let s = if jn(&c, "Mg") + jn(&c, "Mq") >= 0.0 { 1.0 } else { -1.0 };
            h += &format!("<path d=\"M{} {}A11 11 0 1 {} {} {}\" style=\"fill:none;stroke:var(--ink);stroke-width:1.5\"/>", fx(x0 - 9.0 * s), yb + 14.0, if s > 0.0 { 1 } else { 0 }, fx(x0 + 9.0 * s), yb + 14.0);
            h += &format!("<path d=\"M{} {}l{} 6l{} -7z\" style=\"fill:var(--ink)\"/>", fx(x0 + 5.0 * s), yb + 11.0, 4.0 * s, 3.0 * s);
            h += &txt(x0, 34.0, &format!("M {} + {}", curto(n(jn(&c, "Mg") * fm_, 1)), curto(n(jn(&c, "Mq") * fm_, 1))), "middle", "dt halo");
        }
    }
    let y_base = (0..nv).map(&fundo).fold(0.0, f64::max);
    for (i, x) in pv.iter().enumerate() {
        h += &format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" class=\"{}\" style=\"fill:var(--surface-2);stroke:#9aa7b0\"/>", fx(xx(i, 0.0)), fx(yt(i)), fx(jn(x, "L") * e), fx(ha(jn(x, "h"))), vao(i));
    }
    for (i, x) in pv.iter().enumerate() {
        let (ev, lv) = (ha(jn(x, "h")) / jn(x, "h"), jn(x, "L"));
        for (k, fu) in arr(&x["furos"]).iter().enumerate() {
            let circ = js(fu, "tipo") == "circ";
            let (a, bh, cx, cy) = ((jn(fu, "b") * e / 100.0).max(3.0), (jn(fu, if circ { "b" } else { "h" }) * ev).max(3.0), xx(i, jn(fu, "x")), fundo(i) - jn(fu, "y") * ev);
            let est = if js(&rv[i]["furos"][k], "estado") == "falha" { "fill:var(--surface);stroke:var(--bad);stroke-width:2" } else { "fill:var(--surface);stroke:var(--ink);stroke-width:1.2" };
            h += &if circ { format!("<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" style=\"{est}\"/>", fx(cx), fx(cy), fx(a / 2.0), fx(bh / 2.0)) }
                else { format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" style=\"{est}\"/>", fx(cx - a / 2.0), fx(cy - bh / 2.0), fx(a), fx(bh)) };
        }
        if !jtem(x, "alav") { continue; }
        let al = &x["alav"];
        let esq = js(&pa[i], "tipo") == "livre";
        let (x0, sg, lp, xs, ls) = (xx(i, if esq { 0.0 } else { lv }), if esq { 1.0 } else { -1.0 }, jn(al, "ap") / 100.0 * e, xx(i, if esq { lv } else { 0.0 }), jn(al, "A") / 100.0 * e);
        let (xp, y0) = (x0 + sg * lp / 2.0, yt(i));
        let est = "fill:var(--surface-2);stroke:#9aa7b0";
        h += &format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" style=\"{est}\"/>", fx(x0.min(x0 + sg * lp)), fx(y0 - 16.0), fx(lp));
        h += &lin(xp, y0 - 42.0, xp, y0 - 20.0, "stroke:var(--ink);stroke-width:1.6");
        h += &format!("<path d=\"M{} {}l4 8l4 -8z\" style=\"fill:var(--ink)\"/>", fx(xp - 4.0), fx(y0 - 25.0));
        h += &txt(if esq { (xp - 20.0).max(4.0) } else { (xp + 20.0).min(w - 4.0) }, y0 - 47.0, &format!("{} + {} {}", curto(n(jn(al, "g") * fv, 1)), curto(n(jn(al, "q") * fv, 1)), rotulo("kN", kgf)), if esq { "start" } else { "end" }, "dt halo");
        h += &format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"7\" style=\"{est}\"/>", fx(xs - ls / 2.0), fx(fundo(i)), fx(ls));
    }
    for (k, a) in pa.iter().enumerate() {
        let x0 = if k < nv { xx(k, 0.0) } else { xx(nv - 1, jn(&pv[nv - 1], "L")) };
        let j = k.min(nv - 1);
        let (yb, y0) = (yt(j), fundo(j).max(if k > 0 { fundo(k - 1) } else { 0.0 }));
        let tipo = js(a, "tipo");
        if tipo == "livre" { h += &txt(x0, y_base + 26.0, "livre", "middle", "dt"); continue; }
        if tipo == "engaste" && (k == 0 || k == nv) {
            let d = if k > 0 { 1.0 } else { -1.0 };
            h += &lin(x0, yb - 8.0, x0, y0 + 8.0, "stroke:var(--ink);stroke-width:2");
            let mut q = -6.0;
            while q < y0 + 8.0 - yb { h += &lin(x0, yb + q, x0 + 6.0 * d, yb + q + 6.0, "stroke:var(--ink);stroke-width:1"); q += 7.0; }
        } else {
            h += &format!("<path d=\"M{} {}l8 12h-16z\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.3\"/>", fx(x0), fx(y0));
            if tipo != "simples" { h += &format!("<circle cx=\"{}\" cy=\"{}\" r=\"4.5\" style=\"{};stroke:var(--ink);stroke-width:1.3\"/>", fx(x0), fx(y0), if tipo == "mola" { "fill:var(--surface)" } else { "fill:var(--ink)" }); }
        }
        h += &txt(x0, y_base + 27.0, &apoio(k), "middle", "lb");
    }
    for (i, x) in pv.iter().enumerate() {
        let lw = jn(x, "L") * e;
        let t = if lw > 130.0 { format!("{}, {} m, {}×{}{}", vao(i), ct(jn(x, "L")), ct(jn(x, "bw")), ct(jn(x, "h")), if tp(x) != 0.0 { format!(" ({})", sinal(tp(x))) } else { String::new() }) } else if lw > 105.0 { format!("{}, {} m", vao(i), ct(jn(x, "L"))) } else { vao(i) };
        h += &txt(xx(i, jn(x, "L") / 2.0), y_base + 27.0, &t, "middle", "dt");
    }
    let mut y = y_base + 42.0;

    // envoltórias
    let faixa = |h: &mut String, y: &mut f64, nome: &str, u: &str, alt: f64, cor: &str, hi: f64, lo: f64, campos: (&str, &str), inverter: bool, f: f64| -> (f64, f64, f64) {
        let y0 = *y;
        *h += &lin(0.0, *y, w, *y, "stroke:#c9ced3;stroke-width:1");
        *h += &format!("<text x=\"12\" y=\"{}\" class=\"lb\" style=\"font-weight:600\">{nome} <tspan class=\"dt\">{}</tspan></text>", fx(*y + 17.0), rotulo(u, kgf));
        *y += 26.0;
        let esc = (alt - 40.0) / (hi - lo).max(1e-6);
        let eixo = *y + 14.0 + (if inverter { -lo } else { hi }) * esc;
        let yy = |v: f64| eixo + (if inverter { v } else { -v }) * esc;
        for campo in [campos.0, campos.1] {
            let mut pt = String::new();
            for (i, l) in elu.iter().enumerate() { for q in arr(l) { pt += &format!("{}{} {}", if pt.is_empty() { "M" } else { "L" }, fx(xx(i, jn(&q, "x"))), fx(yy(jn(&q, campo)))); } }
            *h += &format!("<path d=\"{pt}L{} {}L{} {}Z\" style=\"fill:{cor};fill-opacity:.14;stroke:none\"/><path d=\"{pt}\" style=\"fill:none;stroke:{cor};stroke-width:1.5;stroke-linejoin:round\"/>", fx(xx(nv - 1, jn(&pv[nv - 1], "L"))), fx(eixo), fx(mg), fx(eixo));
        }
        *h += &lin(mg, eixo, w - mg, eixo, "stroke:#9aa7b0;stroke-width:1");
        *y = y0 + alt + 18.0;
        let _ = f;
        (eixo, esc, if inverter { 1.0 } else { -1.0 })
    };
    let mx = rv.iter().map(|x| jn(x, "Mpos")).fold(f64::NEG_INFINITY, f64::max);
    let mn = rv.iter().map(|x| jn(x, "Mneg")).fold(f64::INFINITY, f64::min);
    let (eixo, esc, sg) = faixa(&mut h, &mut y, "Momento", "kN·m", 156.0, COR_M, mx, mn, ("Mmax", "Mmin"), true, fm_);
    let ym = |v: f64| eixo + sg * v * esc;
    for (i, x) in rv.iter().enumerate() { if jn(x, "Mpos") > 0.02 * (mx - mn) { h += &txt(xx(i, jn(x, "xpos")), ym(jn(x, "Mpos")) + 13.0, &n(jn(x, "Mpos") * fm_, 1), "middle", "dt halo"); } }
    for k in 0..=nv {
        let mut l: Vec<f64> = Vec::new();
        if k > 0 { if let Some(u) = arr(&elu[k - 1]).last() { l.push(jn(u, "Mmin")); } }
        if k < nv { if let Some(u) = arr(&elu[k]).first() { l.push(jn(u, "Mmin")); } }
        let mo = l.into_iter().fold(f64::INFINITY, f64::min);
        if mo < -0.02 * (mx - mn) { h += &txt(if k < nv { xx(k, 0.0) } else { w - mg }, ym(mo) - 5.0, &n(mo * fm_, 1), "middle", "dt halo"); }
    }
    let vx = rv.iter().map(|x| jn(&x["cort"], "Vsd")).fold(0.0, f64::max);
    let (eixo, esc, sg) = faixa(&mut h, &mut y, "Cortante", "kN", 136.0, COR_V, vx, -vx, ("Vmax", "Vmin"), false, fv);
    let yv = |v: f64| eixo + sg * v * esc;
    for (i, l) in elu.iter().enumerate() {
        let l = arr(l);
        let (Some(a), Some(b)) = (l.first(), l.last()) else { continue };
        let li = jn(&pv[i], "L");
        if li * e < 84.0 {
            if jn(a, "Vmax").abs() + jn(b, "Vmin").abs() > 0.0 {
                h += &if jn(a, "Vmax").abs() >= jn(b, "Vmin").abs() { txt(xx(i, 0.0) + 7.0, yv(jn(a, "Vmax")) - 1.0, &n(jn(a, "Vmax") * fv, 0), "start", "dt halo") }
                    else { txt(xx(i, li) - 5.0, yv(jn(b, "Vmin")) + 4.0, &n(jn(b, "Vmin") * fv, 0), "end", "dt halo") };
            }
            continue;
        }
        if jn(a, "Vmax") > 0.03 * vx { h += &txt(xx(i, 0.0) + 7.0, yv(jn(a, "Vmax")) - 1.0, &n(jn(a, "Vmax") * fv, 1), "start", "dt halo"); }
        if jn(b, "Vmin") < -0.03 * vx { h += &txt(xx(i, li) - 6.0, yv(jn(b, "Vmin")) + 9.0, &n(jn(b, "Vmin") * fv, 1), "end", "dt halo"); }
    }

    // flecha total
    let (mut fmx, mut fmn) = (0.01f64, 0.0f64);
    for x in &rv { for q in arr(&x["flecha"]["curva"]) { fmx = fmx.max(jn(&q, "y")); fmn = fmn.min(jn(&q, "y")); } }
    h += &lin(0.0, y, w, y, "stroke:#c9ced3;stroke-width:1");
    h += &format!("<text x=\"12\" y=\"{}\" class=\"lb\" style=\"font-weight:600\">Flecha total <tspan class=\"dt\">cm</tspan></text>", fx(y + 17.0));
    let es = 34.0 / (fmx - fmn);
    let ex = y + 34.0 - fmn * es;
    let mut pt = String::new();
    for (i, x) in rv.iter().enumerate() { for q in arr(&x["flecha"]["curva"]) { pt += &format!("{}{} {}", if pt.is_empty() { "M" } else { "L" }, fx(xx(i, jn(&q, "x"))), fx(ex + jn(&q, "y") * es)); } }
    h += &lin(mg, ex, w - mg, ex, "stroke:#9aa7b0;stroke-width:1;stroke-dasharray:3 3");
    h += &format!("<path d=\"{pt}\" style=\"fill:none;stroke:{COR_F};stroke-width:1.8\"/>");
    for (i, x) in rv.iter().enumerate() {
        let fl = &x["flecha"];
        let li = jn(&pv[i], "L");
        let t = format!("{}{}", n(jn(fl, "total"), 2), if li * e > 110.0 { format!(" de {}", n(jn(fl, "lim"), 2)) } else { String::new() });
        let bal = js(&pa[i], "tipo") == "livre" || js(&pa[i + 1], "tipo") == "livre";
        let xf = if bal || !jtem(fl, "x") { xx(i, li / 2.0) } else { xx(i, jn(fl, "x")) };
        h += &txt(xf, y + 84.0, &t, "middle", "dt");
    }
    y += 98.0;
    format!("<svg viewBox=\"0 0 {w} {}\" width=\"{w}\">{h}</svg>", y.round())
}
