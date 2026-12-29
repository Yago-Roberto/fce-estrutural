//! Projeto completo: a lista de elementos da obra, as ligações entre eles, os materiais comuns e a comparação com outro programa, no arquivo de
//! esquema 3.0, que o SCcalc em HTML (até a 3.1) também usava. Os casos estão em tests/projeto.json. O projeto fica como JSON, para que
//! um campo que este programa não conhece não se perca ao salvar.
//! Cada elemento é calculado pelo módulo da janela; aqui só há a troca de formato dos dados (`para_valores` e `de_valores`).
use crate::{
    formulario::Valores,
    modulos::{self, estacas, jb, jn, js, lajes, pilares, vigas},
    unid::parse_br,
};
use fce_core::{fundacoes as fu, js::{jround, to_fixed}};
use serde_json::{json, Map, Value};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub const MODULOS: [&str; 7] = ["lajes", "vigas", "pilares", "sapatas", "blocos", "estacas", "empuxo"];
const MAX_ELEMENTOS: usize = 200;
const TF: f64 = 9.80665;

pub fn nome_modulo(m: &str) -> &'static str { match m { "lajes" => "Laje", "vigas" => "Viga", "pilares" => "Pilar", "sapatas" => "Sapata", "blocos" => "Bloco", "estacas" => "Estaca", _ => "Muro" } }
fn prefixo(m: &str) -> &'static str { match m { "lajes" => "L", "vigas" => "V", "pilares" => "P", "sapatas" => "S", "blocos" => "B", "estacas" => "E", _ => "M" } }
/// Aba da janela que calcula o módulo.
pub fn aba_de(m: &str) -> &'static str { match m { "lajes" => "laj", "vigas" => "viga", "pilares" => "pil", "sapatas" => "sap", "blocos" => "blo", "estacas" => "est", _ => "emp" } }
pub fn modulo_da_aba(id: &str) -> Option<&'static str> { MODULOS.iter().find(|m| aba_de(m) == id).copied() }
fn ordem(m: &str) -> usize { MODULOS.iter().position(|x| *x == m).unwrap_or(MODULOS.len()) }

fn base() -> &'static Value {
    static B: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    B.get_or_init(|| serde_json::from_str(include_str!("../projeto.json")).unwrap_or_default())
}
pub fn exemplo() -> Value { base()["exemplo"].clone() }
pub fn dados_novos(m: &str) -> Value { base()["novos"][m].clone() }
pub fn novo() -> Value {
    json!({ "app": "FCE", "modulo": "projeto", "schema": "3.0", "nome": "", "materiais": { "fck": "30", "fyk": "500", "caa": "2", "comb": "agrupada" }, "elementos": [], "ligacoes": [], "outro": { "unidade": "tf", "tolerancia": "5", "valores": {} } })
}

fn r3(v: f64) -> f64 { jround(v * 1000.0) / 1000.0 }
fn br(v: f64) -> String { fu::br(v) }
fn fx(v: f64, d: usize) -> String { to_fixed(v, d).replace('.', ",") }
fn ler0(t: &str) -> f64 { let v = parse_br(t); if v.is_finite() { v } else { 0.0 } }
/// Número guardado no arquivo como o formulário escreve.
fn txt_num(v: &Value) -> String { match v { Value::Number(n) => format!("{}", n.as_f64().unwrap_or(f64::NAN)).replace('.', ","), Value::String(s) => s.clone(), _ => String::new() } }
fn lista<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
pub fn elementos(p: &Value) -> &[Value] { lista(p, "elementos") }
pub fn ligacoes(p: &Value) -> &[Value] { lista(p, "ligacoes") }

// ---------- dados do elemento ⇄ valores do formulário ----------

fn celula(v: &Value, k: &str) -> Value { json!(txt_num(&v[k])) }

/// Valores do formulário da janela para os dados de um elemento.
pub fn para_valores(m: &str, dados: &Value, kgf: bool) -> Result<Valores, String> {
    let modulo = modulos::por_id(aba_de(m)).ok_or("módulo desconhecido.")?;
    let mut v = Valores::novo(&modulo.formulario(kgf), kgf);
    let mut o = Map::new();
    let mut g = Map::new();
    if m == "vigas" {
        let p = &dados["projeto"];
        for k in ["fck", "fyk", "gc", "gs", "caa", "cob", "modelo", "theta", "t0", "alfaE", "dmax", "kr"] { o.insert(k.into(), celula(p, k)); }
        for k in ["gpp", "gg", "gq", "gfav", "psi1", "psi2"] { o.insert(k.into(), celula(&p["comb"], k)); }
        for k in ["pp", "min1466"] { o.insert(k.into(), json!(if jb(p, k) { "1" } else { "0" })); }
        let (mut ps, mut ms, mut arm, mut tn, mut fu, mut al) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let vaos: Vec<Value> = lista(p, "vaos").iter().enumerate().map(|(i, x)| {
            let n = json!((i + 1).to_string());
            for c in lista(x, "ps") { ps.push(json!([n, celula(c, "x"), celula(c, "g"), celula(c, "q")])); }
            for c in lista(x, "ms") { ms.push(json!([n, celula(c, "x"), celula(c, "Mg"), celula(c, "Mq")])); }
            for c in lista(x, "furos") { fu.push(json!([n, c["tipo"], celula(c, "x"), celula(c, "b"), celula(c, "h"), celula(c, "y")])); }
            if x["alav"].is_object() { al.push(Value::Array(std::iter::once(n.clone()).chain(["g", "q", "ap", "bp", "A", "B", "sadm"].iter().map(|k| celula(&x["alav"], k))).collect())); }
            if ["Tg", "Tq", "Ng", "Nq"].iter().any(|k| x[*k].as_f64().is_some_and(|z| z != 0.0)) { tn.push(json!([n, celula(x, "Tg"), celula(x, "Tq"), celula(x, "Ng"), celula(x, "Nq")])); }
            let a = &x["arm"];
            if !(js(a, "inf").is_empty() && js(a, "est").is_empty()) { arm.push(json!([n, a["inf"], a["est"]])); }
            Value::Array(["L", "secao", "bw", "h", "bf", "hf", "g", "q"].iter().map(|k| celula(x, k)).chain([if x["topo"].is_number() { celula(x, "topo") } else { json!("0") }]).collect())
        }).collect();
        if vaos.is_empty() { return Err("a viga está sem vãos.".into()); }
        if fu.len() > 40 || al.len() > 2 { return Err("a viga tem mais furos ou vigas alavanca do que a janela aceita (40 furos e 2 alavancas).".into()); }
        let ap: Vec<Value> = lista(p, "apoios").iter().map(|a| json!([a["tipo"], celula(a, "larg"), celula(a, "arm")])).collect();
        for (k, x) in [("vaos", vaos), ("ap", ap), ("P", ps), ("Mo", ms), ("Fu", fu), ("Al", al), ("TN", tn), ("arm", arm)] { g.insert(k.into(), Value::Array(x)); }
    } else {
        // o que faltar no arquivo vale o valor inicial do módulo
        let mut st = dados_novos(m)["estado"].clone();
        let de = dados["estado"].as_object().ok_or("os dados do elemento não têm o estado.")?;
        for (k, x) in de { st[k.as_str()] = x.clone(); }
        for (k, x) in st.as_object().into_iter().flatten() {
            match x { Value::Bool(b) => { o.insert(k.clone(), json!(if *b { "1" } else { "0" })); } Value::Object(_) | Value::Array(_) => {} _ => { o.insert(k.clone(), json!(txt_num(x))); } }
        }
        match m {
            "lajes" => {
                for n in lajes::NOMES { o.insert(format!("X{n}"), celula(&st["X"], n)); o.insert(format!("NA{n}"), celula(&st["NA"], n)); }
                for f in lajes::FAIXAS { o.insert(format!("esc_{f}"), json!(dados["escolhas"][f].as_f64().map_or("auto".to_string(), |x| format!("{x}")))); }
                g.insert("Cg".into(), Value::Array(lista(&st, "cg").iter().map(|a| json!([js(a, "tipo"), celula(a, "a"), celula(a, "b"), celula(a, "x"), celula(a, "y"), celula(a, "g"), celula(a, "q")])).collect()));
                g.insert("Ab".into(), Value::Array(lista(&st, "ab").iter().map(|a| json!([if js(a, "tipo") == "C" { "C" } else { "R" }, celula(a, "ax"), celula(a, "ay"), celula(a, "x"), celula(a, "y")])).collect()));
            }
            "pilares" => {
                let ls = lista(&st, "lances");
                if ls.is_empty() { return Err("o pilar está sem lances.".into()); }
                let linhas = |f: &dyn Fn(&Value) -> Value| Value::Array(ls.iter().map(f).collect());
                g.insert("lances".into(), linhas(&|l| json!([l["nome"], l["secao"], celula(l, if js(l, "secao") == "C" { "D" } else { "hx" }), celula(l, "hy"), celula(l, "t"), celula(l, "L"), celula(l, "Nk_g"), celula(l, "Nk_q")])));
                g.insert("mom".into(), linhas(&|l| Value::Array(["Mx_t", "Mx_b", "My_t", "My_b", "Mxq_t", "Mxq_b", "Myq_t", "Myq_b"].iter().map(|k| celula(l, k)).collect())));
                g.insert("fla".into(), linhas(&|l| json!([celula(l, "kx"), l["vincx"], celula(l, "ky"), l["vincy"], celula(l, "phi_adot")])));
                o.insert("lance".into(), json!(format!("{}", (jn(&st, "ativo").max(0.0) as usize).min(ls.len() - 1) + 1)));
            }
            "blocos" => {
                let c: Vec<Value> = js(&st, "coords").lines().filter(|l| !l.trim().is_empty()).map(|l| {
                    let q: Vec<&str> = l.trim().split(|c: char| c == ';' || c.is_whitespace()).filter(|x| !x.is_empty()).collect();
                    // linha com mais ou menos de dois números: fica como está, e o módulo recusa
                    if q.len() == 2 { json!([q[0], q[1]]) } else { json!([l.trim(), ""]) }
                }).collect();
                if !c.is_empty() { g.insert("coords".into(), Value::Array(c)); }
            }
            "estacas" => {
                let f = lista(&st, "furos");
                if f.is_empty() || f.len() > estacas::NFUROS { return Err(format!("a estaca precisa ter de 1 a {} sondagens.", estacas::NFUROS)); }
                for (i, x) in f.iter().enumerate() { g.insert(estacas::id_furo(i), Value::Array(lista(x, "rows").iter().map(|r| json!([celula(r, "z"), celula(r, "N"), celula(r, "solo")])).collect())); }
            }
            _ => {}
        }
    }
    o.insert("#grades".into(), Value::Object(g));
    v.importar(&Value::Object(o));
    Ok(v)
}

/// Dados de um elemento com o que está no formulário. `antes` são os dados que ele tinha: o que a janela não mostra continua como estava.
pub fn de_valores(m: &str, v: &Valores, antes: &Value) -> Result<Value, String> {
    let mut d = antes.clone();
    if m == "vigas" {
        let mut p = vigas::projeto(v).map_err(|e| e.join(" "))?;
        for k in ["nome", "fora"] { if let Some(x) = antes["projeto"].get(k) { p[k] = x.clone(); } }
        // torção e normal nulas, lista de furos vazia e alavanca nula só ficam no arquivo se já estavam nele
        if let Some(l) = p["vaos"].as_array_mut() {
            for (i, x) in l.iter_mut().enumerate() {
                for k in ["topo", "Tg", "Tq", "Ng", "Nq"] { if x[k] == json!(0.0) && antes["projeto"]["vaos"][i].get(k).is_none() { x.as_object_mut().map(|o| o.remove(k)); } }
                for k in ["furos", "alav"] { if (x[k].is_null() || x[k] == json!([])) && antes["projeto"]["vaos"][i].get(k).is_none() { x.as_object_mut().map(|o| o.remove(k)); } }
            }
        }
        d["projeto"] = p;
        return Ok(d);
    }
    let x = v.exportar();
    let mut st = dados_novos(m)["estado"].clone();
    for (k, y) in antes["estado"].as_object().into_iter().flatten() { st[k.as_str()] = y.clone(); }
    let chaves: Vec<String> = st.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    for k in chaves {
        let Some(t) = x.get(&k).and_then(|t| t.as_str()) else { continue };
        if st[&k].is_boolean() { st[&k] = json!(t == "1"); } else if st[&k].is_string() { st[&k] = json!(t); }
    }
    let g = |id: &str| -> Vec<Vec<String>> { lista(&x["#grades"], id).iter().map(|l| l.as_array().into_iter().flatten().map(|c| c.as_str().unwrap_or("").to_string()).collect()).collect() };
    match m {
        "lajes" => {
            for n in lajes::NOMES { st["X"][n] = json!(js(&x, &format!("X{n}"))); st["NA"][n] = json!(js(&x, &format!("NA{n}"))); }
            let e: Map<String, Value> = lajes::FAIXAS.iter().filter_map(|f| js(&x, &format!("esc_{f}")).parse::<f64>().ok().map(|n| (f.to_string(), if n.fract() == 0.0 { json!(n as i64) } else { json!(n) }))).collect();
            d["escolhas"] = Value::Object(e);
            st["cg"] = Value::Array(g("Cg").iter().filter(|l| !l[1..].iter().all(|c| c.trim().is_empty())).map(|l| json!({ "tipo": if ["PY", "C"].contains(&l[0].as_str()) { l[0].as_str() } else { "PX" }, "x": l[3], "y": l[4], "a": l[1], "b": l[2], "g": l[5], "q": l[6] })).collect());
            st["ab"] = Value::Array(g("Ab").iter().filter(|l| !l[1..].iter().all(|c| c.trim().is_empty())).map(|l| json!({ "tipo": if l[0] == "C" { "C" } else { "R" }, "ax": l[1], "ay": l[2], "x": l[3], "y": l[4] })).collect());
        }
        "pilares" => {
            let (a, b, c) = (g("lances"), g("mom"), g("fla"));
            if b.len() != a.len() || c.len() != a.len() { return Err("O pilar precisa de uma linha por lance nas três tabelas.".into()); }
            let modelo = lista(&dados_novos(m)["estado"], "lances")[0].clone();
            let velhos = lista(&st, "lances").to_vec();
            st["lances"] = Value::Array((0..a.len()).map(|i| {
                let mut l = velhos.get(i).cloned().unwrap_or_else(|| modelo.clone());
                l["nome"] = json!(a[i][0]); l["secao"] = json!(a[i][1]);
                l[if a[i][1] == "C" { "D" } else { "hx" }] = json!(a[i][2]);
                for (k, q) in ["hy", "t", "L", "Nk_g", "Nk_q"].iter().enumerate() { l[*q] = json!(a[i][k + 3]); }
                for (k, q) in ["Mx_t", "Mx_b", "My_t", "My_b", "Mxq_t", "Mxq_b", "Myq_t", "Myq_b"].iter().enumerate() { l[*q] = json!(b[i][k]); }
                for (k, q) in ["kx", "vincx", "ky", "vincy", "phi_adot"].iter().enumerate() { l[*q] = json!(c[i][k]); }
                l
            }).collect());
            let k = v.num("lance"); st["ativo"] = json!(if k >= 1.0 && k <= a.len() as f64 { k as usize - 1 } else { 0 });
        }
        "blocos" => st["coords"] = json!(g("coords").iter().map(|l| format!("{} {}", l[0].trim(), l[1].trim()).trim().to_string()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")),
        "estacas" => {
            let f: Vec<Value> = (0..estacas::NFUROS).map(|i| (i, g(&estacas::id_furo(i)))).filter(|(i, r)| *i == 0 || r.iter().any(|l| l.iter().any(|c| !c.trim().is_empty())))
                .map(|(i, r)| json!({ "nome": st["furos"][i]["nome"].as_str().map_or(format!("SP-{}", i + 1), str::to_string), "rows": r.iter().map(|l| json!({ "z": l[0], "N": l[1], "solo": l[2] })).collect::<Vec<_>>() })).collect();
            st["furos"] = Value::Array(f); st["ativo"] = json!("0");
        }
        _ => {}
    }
    d["estado"] = st;
    Ok(d)
}

// ---------- projeto ----------

pub fn achar<'a>(p: &'a Value, id: &str) -> Option<&'a Value> { elementos(p).iter().find(|e| e["id"] == id) }
fn achar_mut<'a>(p: &'a mut Value, id: &str) -> Option<&'a mut Value> { p["elementos"].as_array_mut()?.iter_mut().find(|e| e["id"] == id) }
fn nome_de(p: &Value, id: &str) -> String { achar(p, id).map_or("?".into(), |e| js(e, "nome")) }
fn ordenar(p: &mut Value) { if let Some(a) = p["elementos"].as_array_mut() { a.sort_by_key(|e| ordem(&js(e, "modulo"))); } }

/// Acrescenta um elemento e devolve o identificador; nome em branco ou repetido ganha outro.
pub fn acrescentar(p: &mut Value, m: &str, dados: Value, nome: &str) -> Result<String, String> {
    if !MODULOS.contains(&m) { return Err("módulo desconhecido.".into()); }
    if elementos(p).len() >= MAX_ELEMENTOS { return Err(format!("o projeto já tem {MAX_ELEMENTOS} elementos.")); }
    let usado = |n: &str| elementos(p).iter().any(|e| e["nome"] == n);
    let nome = nome.trim();
    let nome = if nome.is_empty() || usado(nome) { (1..).map(|i| format!("{}{i}", prefixo(m))).find(|n| !usado(n)).unwrap_or_default() } else { nome.to_string() };
    let k = elementos(p).iter().filter_map(|e| js(e, "id").trim_start_matches('e').parse::<u32>().ok()).max().unwrap_or(0);
    let id = format!("e{}", k + 1);
    let e = json!({ "id": id, "modulo": m, "nome": nome, "dados": dados });
    p["elementos"].as_array_mut().ok_or("projeto inválido.")?.push(e);
    ordenar(p);
    Ok(id)
}

/// Pilares colados da planilha, um por linha: nome, b, h, ℓe, N e, se houver, MA,x, MB,x, MA,y e MB,y, com as cargas em `un` (kN, tf ou kgf).
/// Cada um tem um lance, sem peso próprio; o resto vem de `base`. Nome de pilar que já existe troca os dados dele. Devolve o que dizer.
pub fn pilares_colados(p: &mut Value, txt: &str, base: &Value, un: &str) -> Result<String, String> {
    let f = match un { "tf" => 10.0, "kgf" => 0.01, _ => 1.0 };
    let t = |x: f64| json!(crate::unid::fmt_limpo(x, 3));
    let (mut novos, mut trocados, mut ruins, mut notas) = (0, 0, 0, Vec::new());
    for (i, l) in txt.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let c: Vec<&str> = if l.contains('\t') { l.split('\t').collect() } else if l.contains(';') { l.split(';').collect() } else { l.split_whitespace().collect() };
        let v: Vec<f64> = c.iter().skip(1).map(|x| crate::unid::parse_br(x.trim())).collect();
        if v.len() < 4 || !v[..4].iter().all(|x| x.is_finite() && *x > 0.0) {
            // a 1ª linha sem número é o cabeçalho
            if i > 0 || v.iter().any(|x| x.is_finite()) { ruins += 1; }
            continue;
        }
        let m = |k: usize| t(v.get(k).copied().filter(|x| x.is_finite()).unwrap_or(0.0) * f);
        let mut d = base.clone();
        let mut lance = lista(&dados_novos("pilares")["estado"], "lances")[0].clone();
        for (k, x) in [("hx", t(v[0])), ("hy", t(v[1])), ("L", t(v[2])), ("Nk_g", t(v[3] * f)), ("Nk_q", json!("0")), ("Mx_t", m(4)), ("Mx_b", m(5)), ("My_t", m(6)), ("My_b", m(7))] { lance[k] = x; }
        for (k, x) in [("pp", json!(false)), ("consolo", json!(false)), ("cortante", json!(false)), ("ativo", json!(0)), ("lances", json!([lance]))] { d["estado"][k] = x; }
        let nome = c[0].trim();
        let id = match elementos(p).iter().find(|e| e["modulo"] == "pilares" && e["nome"] == nome).map(|e| js(e, "id")) {
            Some(id) => { d["estado"]["nome"] = json!(nome); notas.extend(trocar_dados(p, &id, d)?); trocados += 1; continue; }
            None => match acrescentar(p, "pilares", d, nome) { Ok(id) => id, Err(e) => { notas.push(format!("A partir de {nome}, nenhum entrou: {e}")); break; } },
        };
        novos += 1;
        let dado = nome_de(p, &id);
        if !nome.is_empty() && dado != nome { notas.push(format!("{nome} já é outro elemento: o pilar entrou como {dado}.")); }
        if let Some(e) = achar_mut(p, &id) { e["dados"]["estado"]["nome"] = json!(dado); }
    }
    if novos + trocados == 0 { return Err(notas.pop().unwrap_or("Nenhuma linha serviu: cada uma precisa de nome, b, h, ℓe e N.".into())); }
    let n = |n: usize, um: &str, mais: &str| match n { 0 => None, 1 => Some(format!("1 {um}")), n => Some(format!("{n} {mais}")) };
    let r: Vec<String> = [n(novos, "pilar entrou", "pilares entraram"), n(trocados, "foi trocado", "foram trocados"), n(ruins, "linha ignorada", "linhas ignoradas")].into_iter().flatten().collect();
    Ok(format!("{}. {}", r.join(", "), notas.join(" ")).trim().to_string())
}

pub fn renomear(p: &mut Value, id: &str, nome: &str) -> Result<(), String> {
    let nome = nome.trim();
    if nome.is_empty() { return Err("O nome não pode ficar em branco.".into()); }
    if elementos(p).iter().any(|e| e["id"] != id && e["nome"] == nome) { return Err(format!("Já existe um elemento com o nome {nome}.")); }
    achar_mut(p, id).ok_or("Elemento não encontrado.")?["nome"] = json!(nome);
    Ok(())
}

/// Remove o elemento, as ligações dele (o que somaram em outro sai) e os valores do outro programa. Devolve o que mudou.
pub fn remover(p: &mut Value, id: &str) -> Vec<String> {
    let mut notas = Vec::new();
    while let Some(i) = ligacoes(p).iter().position(|l| l["de"] == id || l["para"] == id) {
        let so = ligacoes(p)[i]["para"] == id;
        let n = remover_ligacao(p, i, so);
        if !n.is_empty() { notas.push(n); }
    }
    if let Some(a) = p["elementos"].as_array_mut() { a.retain(|e| e["id"] != id); }
    if let Some(o) = p["outro"]["valores"].as_object_mut() { o.retain(|k, _| k.split('|').next() != Some(id)); }
    notas
}

/// Troca os dados do elemento. Se a carga ficou menor que a soma das ligações, elas não estão mais lá: voltam a "Não aplicada".
pub fn trocar_dados(p: &mut Value, id: &str, dados: Value) -> Result<Vec<String>, String> {
    let e = achar_mut(p, id).ok_or("elemento não encontrado.")?;
    e["dados"] = dados;
    let e = e.clone();
    let mut notas = Vec::new();
    let mut por: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, l) in ligacoes(p).iter().enumerate() {
        if l["para"] != id || !soma(&js(l, "tipo")) || !l["valor"].is_object() { continue; }
        let a = alvo(l);
        match por.iter_mut().find(|x| x.0 == a) { Some(x) => x.1.push(i), None => por.push((a, vec![i])) }
    }
    for (_, is) in por {
        let t = |k: &str| is.iter().map(|&i| jn(&ligacoes(p)[i]["valor"], k)).sum::<f64>();
        let (g, q) = (t("g"), t("q"));
        let Some(c) = carga_atual(&e, &ligacoes(p)[is[0]]) else { continue };
        if c.0 < g - 0.002 || c.1 < q - 0.002 {
            for &i in &is { p["ligacoes"][i]["valor"] = Value::Null; }
            notas.push(format!("{}: a carga digitada é menor que a soma das ligações, então elas foram consideradas fora dela. Atualize as ligações para somar de novo.", js(&e, "nome")));
        }
    }
    Ok(notas)
}

/// O programa se chamava SCcalc até a 3.1: os arquivos daquela época continuam abrindo.
fn do_programa(j: &Value) -> bool { j["app"] == "FCE" || j["app"] == "SCcalc" }

/// Lê um projeto (esquema 3.0), o arquivo de um módulo do SCcalc em HTML ou o de um programa beta, que viram um projeto novo.
/// Devolve também as notas do que mudou na leitura, com o nome do elemento na frente.
pub fn importar(j: &Value) -> Result<(Value, Vec<String>), String> {
    if !crate::betas::eh(j) { return ler_projeto(j).map(|p| (p, Vec::new())); }
    let (mut p, mut notas) = (novo(), Vec::new());
    for x in crate::betas::ler(j)? {
        let nome = if x.modulo == "vigas" { js(&x.dados["projeto"], "nome") } else { js(&x.dados["estado"], "nome") };
        let id = acrescentar(&mut p, x.modulo, x.dados, &nome)?;
        let nome = achar(&p, &id).map_or(String::new(), |e| js(e, "nome"));
        notas.extend(x.notas.iter().map(|n| format!("{nome}: {n}")));
    }
    Ok((p, notas))
}

fn ler_projeto(j: &Value) -> Result<Value, String> {
    if !do_programa(j) { return Err("o arquivo não é um projeto do FCE.".into()); }
    let mut p = novo();
    let m = js(j, "modulo");
    if m != "projeto" {
        let d = dados_do_arquivo(j)?;
        let nome = if m == "vigas" { js(&d["projeto"], "nome") } else { js(&d["estado"], "nome") };
        acrescentar(&mut p, &m, d, &nome)?;
        return Ok(p);
    }
    if j["schema"] != "3.0" { return Err(format!("o esquema \"{}\" do projeto não é conhecido (esperado 3.0).", js(j, "schema"))); }
    let els = j["elementos"].as_array().filter(|a| a.len() <= MAX_ELEMENTOS).ok_or("a lista de elementos do projeto é inválida.")?;
    p["nome"] = json!(js(j, "nome").chars().take(120).collect::<String>());
    for k in ["fck", "fyk", "caa", "comb"] { if !j["materiais"][k].is_null() { p["materiais"][k] = json!(txt_num(&j["materiais"][k])); } }
    let me = conferir_materiais(&p["materiais"]);
    if !me.is_empty() { return Err(format!("materiais comuns: {me}")); }
    for (i, e) in els.iter().enumerate() {
        let (id, nome, m) = (js(e, "id"), js(e, "nome").trim().to_string(), js(e, "modulo"));
        let quem = format!("o elemento {}{}", i + 1, if nome.is_empty() { String::new() } else { format!(" ({nome})") });
        if !MODULOS.contains(&m.as_str()) { return Err(format!("{quem} é de um módulo desconhecido.")); }
        let n = id.strip_prefix('e').unwrap_or("");
        if n.is_empty() || n.len() > 6 || !n.bytes().all(|b| b.is_ascii_digit()) || achar(&p, &id).is_some() { return Err(format!("{quem} tem um identificador inválido ou repetido.")); }
        if nome.is_empty() || elementos(&p).iter().any(|x| x["nome"] == nome.as_str()) { return Err(format!("{quem} está sem nome ou com nome repetido.")); }
        para_valores(&m, &e["dados"], false).map_err(|er| format!("{quem}: {er}"))?;
        p["elementos"].as_array_mut().unwrap().push(json!({ "id": id, "modulo": m, "nome": nome, "dados": e["dados"] }));
    }
    ordenar(&mut p);
    for (i, l) in ligacoes(j).iter().enumerate() {
        let er = conferir_ligacao(&p, l);
        if !er.is_empty() { return Err(format!("a ligação {} é inválida: {er}", i + 1)); }
        let l = limpar_ligacao(l);
        p["ligacoes"].as_array_mut().unwrap().push(l);
    }
    // nome antigo do campo, dos projetos salvos antes da 1.0
    let (t, campo) = if j["outro"].is_object() { (&j["outro"], "outro") } else { (&j["tqs"], "tqs") };
    if t["unidade"] == "kN" { p["outro"]["unidade"] = json!("kN"); }
    let tol = txt_num(&t["tolerancia"]);
    if parse_br(&tol) >= 0.0 { p["outro"]["tolerancia"] = json!(tol); }
    for (k, v) in t["valores"].as_object().into_iter().flatten() {
        if achar(&p, k.split('|').next().unwrap_or("")).is_some() { p["outro"]["valores"][k.as_str()] = json!({ "outro": txt_num(&v[campo]), "nota": txt_num(&v["nota"]) }); }
    }
    Ok(p)
}

/// Dados de um arquivo de módulo do SCcalc em HTML (`{app, modulo, projeto | estado}`).
pub fn dados_do_arquivo(j: &Value) -> Result<Value, String> {
    let m = js(j, "modulo");
    if !do_programa(j) || !MODULOS.contains(&m.as_str()) { return Err("o arquivo é de outro módulo ou programa.".into()); }
    let mut d = Map::new();
    for k in ["projeto", "estado", "escolhas"] { if let Some(x) = j.get(k) { d.insert(k.into(), x.clone()); } }
    let d = Value::Object(d);
    para_valores(&m, &d, false)?;
    Ok(d)
}

// ---------- cálculo e resumo ----------

/// Resultado de um elemento, como a aba do módulo o calcula.
pub struct Calculo { pub valores: Option<Valores>, pub res: modulos::Resultado, pub erros: Vec<String> }

thread_local! { static CACHE: RefCell<HashMap<String, (String, String, Rc<Calculo>)>> = RefCell::new(HashMap::new()); }

/// Guarda o último resultado de cada elemento: a lista, as ligações e a comparação pedem o mesmo cálculo várias vezes.
pub fn calcular_elemento(e: &Value) -> Rc<Calculo> {
    let (id, m, d) = (js(e, "id"), js(e, "modulo"), e["dados"].to_string());
    if let Some(c) = CACHE.with(|c| c.borrow().get(&id).filter(|g| g.0 == m && g.1 == d).map(|g| g.2.clone())) { return c; }
    let c = Rc::new(match para_valores(&m, &e["dados"], false) {
        Err(er) => Calculo { valores: None, res: modulos::erros(std::slice::from_ref(&er)), erros: vec![er] },
        Ok(v) => {
            let res = modulos::por_id(aba_de(&m)).map(|x| modulos::calcular(x.as_ref(), &v)).unwrap_or_default();
            let mut erros = Vec::new();
            if res.recusado { for b in &res.blocos { if let crate::doc::Bloco::Checks(l) = b { erros.extend(l.iter().map(|x| x.texto.clone())); } } }
            Calculo { valores: Some(v), res, erros }
        }
    });
    CACHE.with(|k| k.borrow_mut().insert(id, (m, d, c.clone())));
    c
}

/// DXF do conjunto: o arquivo (se algum elemento tem desenho), quantos entraram e os nomes dos que ficaram de fora.
pub fn dxf(p: &Value) -> (Option<String>, usize, Vec<String>) {
    let (mut it, mut fora) = (Vec::new(), Vec::new());
    for e in elementos(p) {
        let (c, m, nome) = (calcular_elemento(e), js(e, "modulo"), js(e, "nome"));
        // a viga tem no arquivo o nome, que o formulário não mostra
        let mut ent = c.res.entrada.clone();
        if m == "vigas" && ent.is_object() { ent["nome"] = e["dados"]["projeto"]["nome"].clone(); }
        let d = if c.res.recusado { None } else { crate::dxf::gerar(&m, &c.res.json, &ent, false) };
        match d { Some(d) => it.push((m, nome, d)), None => fora.push(nome) }
    }
    let n = it.len();
    ((n > 0).then(|| crate::dxf::projeto::juntar(&it)), n, fora)
}

pub struct Grandeza { pub chave: String, pub nome: String, pub un: &'static str, pub valor: f64 }
pub struct Resumo { pub id: String, pub nome: String, pub modulo: String, pub status: String, pub texto: String, pub aco: Option<f64>, pub concreto: Option<f64>, pub grandezas: Vec<Grandeza>, pub erros: Vec<String> }

fn borda(n: &str) -> &'static str { match n { "esq" => "esquerda", "dir" => "direita", "inf" => "inferior", _ => "superior" } }

fn resumo_elemento(e: &Value) -> Resumo {
    let c = calcular_elemento(e);
    let m = js(e, "modulo");
    let mut o = Resumo { id: js(e, "id"), nome: js(e, "nome"), modulo: m.clone(), status: "Dados inválidos".into(), texto: String::new(), aco: None, concreto: None, grandezas: Vec::new(), erros: c.erros.clone() };
    let Some(v) = c.valores.as_ref().filter(|_| !c.res.recusado) else { o.texto = o.erros.first().cloned().unwrap_or_default(); return o };
    let r = &c.res.json;
    let mut gs: Vec<Grandeza> = Vec::new();
    let mut g = |chave: String, nome: String, un: &'static str, valor: f64| if valor.is_finite() { gs.push(Grandeza { chave, nome, un, valor }); };
    let plural = |n: usize, um: &str, mais: &str| format!("{n} {}", if n == 1 { um } else { mais });
    match m.as_str() {
        "vigas" => {
            let p = &e["dados"]["projeto"];
            let vaos = lista(p, "vaos");
            o.status = match js(r, "estado").as_str() { "ok" => "Atende", "atencao" => "Pendente", _ => "Não atende" }.into();
            o.aco = Some(jn(&r["ferros"], "kg")); o.concreto = Some(jn(&r["ferros"], "vol"));
            o.texto = format!("{}, {} m, seção {} × {} cm", plural(vaos.len(), "vão", "vãos"), fx(vaos.iter().map(|x| jn(x, "L")).sum(), 2), br(jn(&vaos[0], "bw")), br(jn(&vaos[0], "h")));
            for (i, x) in lista(r, "vaos").iter().enumerate() {
                let (q, n) = (format!("V{}", i + 1), format!("Vão {}", i + 1));
                g(format!("{q}.M"), format!("{n}, momento positivo de cálculo"), "kN·m", jn(x, "Mpos")); g(format!("{q}.As"), format!("{n}, As inferior calculada"), "cm²", jn(&x["inf"], "calc"));
                g(format!("{q}.V"), format!("{n}, cortante máximo de cálculo"), "kN", jn(&x["cort"], "Vsd")); g(format!("{q}.Asw"), format!("{n}, Asw/s calculada"), "cm²/m", jn(&x["cort"], "req") * 100.0); g(format!("{q}.f"), format!("{n}, flecha total"), "cm", jn(&x["flecha"], "total"));
            }
            for (k, q) in lista(r, "reacoes").iter().enumerate() {
                if p["apoios"][k]["tipo"] == "livre" { continue; }
                let (a, n) = (format!("A{}", k + 1), format!("Apoio {}", k + 1));
                let mm = lista(r, "vaos").iter().flat_map(|x| lista(x, "negs")).filter(|x| jn(x, "no") == k as f64).fold(0.0, |s: f64, x| s.min(jn(x, "M")));
                if mm < 0.0 { g(format!("{a}.M"), format!("{n}, momento negativo de cálculo"), "kN·m", mm); g(format!("{a}.As"), format!("{n}, As superior calculada"), "cm²", jn(&r["sup"][k], "calc").max(r["supDir"][k]["calc"].as_f64().unwrap_or(0.0))); }
                g(format!("{a}.G"), format!("{n}, reação permanente"), "kN", jn(q, "Gk")); g(format!("{a}.Q"), format!("{n}, reação variável"), "kN", jn(q, "Qkmax"));
            }
        }
        "lajes" => {
            let i = &r["entrada"];
            o.status = js(r, "status"); o.aco = Some(jn(&r["quantitativo"], "totalKg")); o.concreto = Some(jn(i, "lx") * jn(i, "ly") * jn(i, "h") / 100.0);
            o.texto = format!("{} × {} m, h = {} cm, g = {} kN/m² e q = {} kN/m²", fx(jn(i, "lx"), 2), fx(jn(i, "ly"), 2), br(jn(i, "h")), fx(jn(i, "g"), 2), fx(jn(i, "q"), 2));
            for x in lista(r, "listaFaixas") {
                let k = js(x, "nome");
                if k.starts_with("negb_") { continue; }
                let n = fce_core::lajes::nome_faixa(&k);
                g(format!("{k}.M"), format!("Momento de cálculo, faixa {n}"), "kN·m/m", jn(x, "Md")); g(format!("{k}.As"), format!("As adotada no cálculo, faixa {n}"), "cm²/m", jn(&x["escolha"], "AsAdot"));
            }
            for n in lajes::NOMES { g(format!("R.{n}"), format!("Reação média da borda {}", borda(n)), "kN/m", jn(&r["reacoes"]["R"], n)); }
            g("f".into(), "Flecha total".into(), "cm", jn(&r["els"], "wTotal") / 10.0);
        }
        "pilares" => {
            let l0 = &e["dados"]["estado"]["lances"][0];
            let ls = lista(r, "lances");
            let n = |k: &str| parse_br(&js(l0, k));
            o.status = js(r, "status"); o.aco = Some(jn(&r["quantitativo"], "kg")); o.concreto = Some(jn(&r["quantitativo"], "volume"));
            o.texto = format!("{}, base {} cm, Nk = {} kN", plural(ls.len(), "lance", "lances"), if l0["secao"] == "C" { format!("Ø{}", br(n("D"))) } else { format!("{} × {}", br(n("hx")), br(n("hy"))) }, fx(ler0(&js(l0, "Nk_g")) + ler0(&js(l0, "Nk_q")), 1));
            for (k, l) in ls.iter().enumerate() {
                let (q, n) = (format!("L{}", k + 1), js(&l["lc"], "nome"));
                g(format!("{q}.N"), format!("{n}, normal de cálculo"), "kN", jn(l, "Nd")); g(format!("{q}.lam"), format!("{n}, esbeltez λ"), "", jn(l, "lam")); g(format!("{q}.As"), format!("{n}, As adotada"), "cm²", jn(&l["sol"], "As")); g(format!("{q}.rho"), format!("{n}, taxa de armadura"), "%", jn(l, "rho"));
            }
        }
        "sapatas" => {
            o.status = js(r, "status"); o.aco = Some(jn(r, "pesoAco")); o.concreto = Some(jn(r, "volConc"));
            o.texto = format!("{} × {} × {} cm, Nk = {} kN", br(jn(r, "A")), br(jn(r, "B")), br(jn(r, "h")), fx(jn(r, "Nk"), 1));
            for (k, n, u, q) in [("A", "Lado A", "cm", "A"), ("B", "Lado B", "cm", "B"), ("h", "Altura", "cm", "h"), ("sig", "Tensão máxima no solo", "kPa", "sigMax"), ("AsA", "As calculada paralela a A", "cm²", "AsA"), ("AsB", "As calculada paralela a B", "cm²", "AsB")] { g(k.into(), n.into(), u, jn(r, q)); }
        }
        "blocos" => {
            let (a, t) = lista(r, "tirantes").iter().fold((0.0f64, 0.0f64), |s, q| (s.0.max(jn(q, "As")), s.1.max(jn(q, "T"))));
            o.status = js(r, "status"); o.aco = Some(jn(&r["quantitativo"], "massa")); o.concreto = Some(jn(&r["quantitativo"], "volume"));
            o.texto = format!("{}, {} × {} × {} cm, Nk = {} kN", plural(jn(r, "n") as usize, "estaca", "estacas"), br(jn(r, "Lx")), br(jn(r, "Ly")), br(jn(r, "h")), fx(jn(r, "Nk"), 1));
            g("Rmax".into(), "Maior reação por estaca".into(), "kN", jn(r, "Rmax")); g("Rmin".into(), "Menor reação por estaca".into(), "kN", jn(r, "Rmin"));
            if t > 0.0 { g("T".into(), "Maior tração de tirante, de cálculo".into(), "kN", t); g("As".into(), "Maior As de tirante".into(), "cm²", a); }
            g("h".into(), "Altura".into(), "cm", jn(r, "h"));
        }
        "estacas" => {
            let l = estacas::linha_ref(v, r);
            let x = estacas::entrada(v).map(|i| fu::avaliarEstaca(r, &i, &json!(v.txt("caa")))).unwrap_or(Value::Null);
            o.status = js(&x, "status");
            o.texto = format!("{}, {}, ponta a {} m, {} kN", js(&r["tipo"], "nome"), js(&r["geo"], "desc"), br(jn(&l, "z")), fx(jn(&l, "adot"), 0));
            g("Padm".into(), "Carga admissível adotada na ponta de referência".into(), "kN", jn(&l, "adot")); g("AV".into(), "Aoki-Velloso, carga admissível".into(), "kN", jn(&l["av"], "PadmLiq"));
            g("DQ".into(), "Décourt-Quaresma, carga admissível".into(), "kN", jn(&l["dq"], "PadmLiq")); g("Lmin".into(), "Profundidade mínima da ponta".into(), "m", jn(&x, "adotZ"));
        }
        _ => {
            let mu = Some(&r["muro"]).filter(|m| m.is_object() && !jb(m, "pendente"));
            let q = Some(&r["est"]).filter(|q| q["tipo"] == "L");
            let ep = &r["emp"];
            o.status = js(r, "status");
            if let Some(q) = q { o.aco = Some(jn(q, "pesoAco")); o.concreto = Some(jn(q, "volConc")); }
            o.texto = format!("H = {} m, empuxo {} kN/m{}", fx(jn(ep, "H"), 2), fx(jn(ep, "Etot"), 1), mu.map_or(String::new(), |m| format!(", base {} m", fx(jn(m, "B"), 2))));
            g("E".into(), "Empuxo total".into(), "kN/m", jn(ep, "Etot")); g("M".into(), "Momento do empuxo na base".into(), "kN·m/m", jn(ep, "Mbase"));
            if let Some(m) = mu { g("FSt".into(), "Fator de segurança ao tombamento".into(), "", jn(m, "FStomb")); g("FSd".into(), "Fator de segurança ao deslizamento".into(), "", jn(m, "FSdesl")); g("sig".into(), "Tensão máxima no solo".into(), "kPa", jn(m, "sigMax")); }
            if let Some(q) = q { g("Mf".into(), "Momento de cálculo no fuste".into(), "kN·m/m", jn(q, "MdFuste")); g("Asf".into(), "As do fuste".into(), "cm²/m", jn(&q["secFuste"], "asCalc")); }
        }
    }
    o.grandezas = gs;
    o
}

fn peso(s: &str) -> u8 { match s { "Atende" | "Calculado" => 0, "Pendente" => 1, "Revisar" => 2, "Não atende" => 3, _ => 4 } }

/// Situação do conjunto (`None` sem elementos), aço em kg e concreto em m³, somados dos módulos.
pub struct Conjunto { pub elementos: Vec<Resumo>, pub status: Option<String>, pub aco: f64, pub concreto: f64 }

pub fn resumo(p: &Value) -> Conjunto {
    let elementos: Vec<Resumo> = elementos(p).iter().map(resumo_elemento).collect();
    let mut pior: Option<&str> = None;
    for e in &elementos { if pior.is_none_or(|x| peso(&e.status) > peso(x)) { pior = Some(&e.status); } }
    let status = pior.map(|x| if x == "Calculado" { "Atende" } else { x }.to_string());
    let s = |f: &dyn Fn(&Resumo) -> Option<f64>| elementos.iter().filter_map(f).filter(|x| x.is_finite()).sum();
    let (aco, concreto) = (s(&|e| e.aco), s(&|e| e.concreto));
    Conjunto { status, aco, concreto, elementos }
}

// ---------- ligações ----------
// laje-viga e viga-pilar somam na carga do destino e guardam o que somaram: atualizar troca a parcela antiga pela nova. As outras escrevem os campos.

const ORDEM: [&str; 5] = ["laje-viga", "viga-pilar", "pilar-fundacao", "bloco-estaca", "estaca-bloco"];
fn soma(t: &str) -> bool { matches!(t, "laje-viga" | "viga-pilar") }
pub fn tipo_ligacao(de: &str, para: &str) -> Option<&'static str> {
    match (de, para) { ("lajes", "vigas") => Some("laje-viga"), ("vigas", "pilares") => Some("viga-pilar"), ("pilares", "sapatas" | "blocos") => Some("pilar-fundacao"), ("blocos", "estacas") => Some("bloco-estaca"), ("estacas", "blocos") => Some("estaca-bloco"), _ => None }
}
fn ind(l: &Value, k: &str) -> Option<usize> { l[k].as_f64().filter(|x| *x >= 0.0 && x.fract() == 0.0).map(|x| x as usize) }

fn conferir_ligacao(p: &Value, l: &Value) -> String {
    let (Some(a), Some(b)) = (achar(p, &js(l, "de")), achar(p, &js(l, "para"))) else { return "o elemento não está no projeto.".into() };
    let t = js(l, "tipo");
    if tipo_ligacao(&js(a, "modulo"), &js(b, "modulo")) != Some(t.as_str()) { return format!("{} não passa nada para {}.", js(a, "nome"), js(b, "nome")); }
    let n = |k: &str| l[k].as_f64().map_or("?".to_string(), |x| br(x + 1.0));
    if t == "laje-viga" {
        if !lajes::NOMES.contains(&js(l, "borda").as_str()) { return "borda da laje desconhecida.".into(); }
        if ind(l, "vao").is_none_or(|i| i >= lista(&b["dados"]["projeto"], "vaos").len()) { return format!("{} não tem o vão {}.", js(b, "nome"), n("vao")); }
    }
    if t == "viga-pilar" {
        let ap = lista(&a["dados"]["projeto"], "apoios");
        if ind(l, "no").and_then(|i| ap.get(i)).is_none_or(|x| x["tipo"] == "livre") { return format!("{} não tem o apoio {}.", js(a, "nome"), n("no")); }
        if ind(l, "lance").is_none_or(|i| i >= lista(&b["dados"]["estado"], "lances").len()) { return format!("{} não tem o lance {}.", js(b, "nome"), n("lance")); }
    }
    String::new()
}
fn limpar_ligacao(l: &Value) -> Value {
    let t = js(l, "tipo");
    let mut o = json!({ "tipo": t, "de": l["de"], "para": l["para"] });
    if t == "laje-viga" { o["borda"] = l["borda"].clone(); o["vao"] = json!(ind(l, "vao")); }
    if t == "viga-pilar" { o["no"] = json!(ind(l, "no")); o["lance"] = json!(ind(l, "lance")); o["abaixo"] = json!(l["abaixo"] != false); }
    let v = &l["valor"];
    o["valor"] = if !v.is_object() || (soma(&t) && !(jn(v, "g").is_finite() && jn(v, "q").is_finite())) { Value::Null } else { v.clone() };
    o
}
/// Acrescenta uma ligação, ainda sem valor: quem soma é `atualizar`.
pub fn ligar(p: &mut Value, l: &Value) -> Result<(), String> {
    let er = conferir_ligacao(p, l);
    if !er.is_empty() { return Err(er); }
    let mut l = limpar_ligacao(l);
    l["valor"] = Value::Null;
    let t = js(&l, "tipo");
    let ch: &[&str] = match t.as_str() { "laje-viga" => &["tipo", "de", "borda"], "viga-pilar" => &["tipo", "de", "no"], _ => &["tipo", "para"] };
    if ligacoes(p).iter().any(|x| ch.iter().all(|k| x[*k] == l[*k])) {
        return Err(match t.as_str() { "laje-viga" => "Essa borda da laje já está ligada.".into(), "viga-pilar" => "Esse apoio da viga já está ligado.".into(), _ => format!("{} já recebe de outro elemento.", nome_de(p, &js(&l, "para"))) });
    }
    p["ligacoes"].as_array_mut().ok_or("projeto inválido.")?.push(l);
    Ok(())
}
fn alvo(l: &Value) -> String { if l["tipo"] == "laje-viga" { format!("v{}", l["vao"]) } else { format!("l{}", l["lance"]) } }
fn carga_atual(e: &Value, l: &Value) -> Option<(f64, f64)> {
    if l["tipo"] == "laje-viga" { let v = lista(&e["dados"]["projeto"], "vaos").get(ind(l, "vao")?)?; return Some((jn(v, "g"), jn(v, "q"))); }
    let k = lista(&e["dados"]["estado"], "lances").get(ind(l, "lance")?)?;
    Some((ler0(&js(k, "Nk_g")), ler0(&js(k, "Nk_q"))))
}
fn somar(e: &mut Value, l: &Value, g: f64, q: f64) {
    if l["tipo"] == "laje-viga" {
        let v = &mut e["dados"]["projeto"]["vaos"][ind(l, "vao").unwrap_or(0)];
        let (a, b) = (jn(v, "g"), jn(v, "q"));
        v["g"] = json!(r3(a + g)); v["q"] = json!(r3(b + q));
        return;
    }
    let n = ind(l, "lance").unwrap_or(0);
    let abaixo = jb(l, "abaixo");
    for (j, x) in e["dados"]["estado"]["lances"].as_array_mut().into_iter().flatten().enumerate() {
        if j == n || (abaixo && j < n) { for (k, d) in [("Nk_g", g), ("Nk_q", q)] { let t = br(ler0(&js(x, k)) + d); x[k] = json!(t); } }
    }
}
fn valor_agora(p: &Value, l: &Value) -> Result<Value, String> {
    let (a, b) = (achar(p, &js(l, "de")).unwrap_or(&Value::Null), achar(p, &js(l, "para")).unwrap_or(&Value::Null));
    let c = calcular_elemento(a);
    let Some(v) = c.valores.as_ref().filter(|_| !c.res.recusado) else { return Err(format!("Corrija os dados de {}.", js(a, "nome"))) };
    let r = &c.res.json;
    let x = match js(l, "tipo").as_str() {
        "laje-viga" => { let x = fce_core::lajes::cargaNaViga(r, &l["borda"]); if modulos::jtem(&x, "erro") { x } else { json!({ "g": r3(jn(&x, "g")), "q": r3(jn(&x, "q")) }) } }
        "viga-pilar" => { let x = &r["reacoes"][ind(l, "no").unwrap_or(0)]; json!({ "g": r3(jn(x, "Gk")), "q": r3(jn(x, "Qkmax")) }) }
        "pilar-fundacao" => { let x = fu::doPilar(&json!(pilares::entrada(v).map_err(|e| e.join(" "))?), r); if modulos::jtem(&x, "erro") { x } else if b["modulo"] == "sapatas" { fu::pilarParaSapata(&x) } else { fu::pilarParaBloco(&x) } }
        "bloco-estaca" => fu::blocoParaEstaca(r),
        _ => fu::estacaParaBloco(&json!({ "adot": estacas::linha_ref(v, r)["adot"], "forma": v.txt("forma"), "d": v.num("d") })),
    };
    if modulos::jtem(&x, "erro") { Err(js(&x, "erro")) } else { Ok(x) }
}
fn igual_valor(l: &Value, b: &Value, v: &Value) -> bool {
    if !l["valor"].is_object() { return false; }
    if soma(&js(l, "tipo")) { return ["g", "q"].iter().all(|k| (jn(&l["valor"], k) - jn(v, k)).abs() < 1e-9); }
    v.as_object().is_some_and(|o| o.iter().all(|(k, x)| b["dados"]["estado"][k.as_str()] == *x))
}
fn texto_ligacao(p: &Value, l: &Value, v: Option<&Value>) -> String {
    let n = |k: &str| ind(l, k).unwrap_or(0);
    let par = |a: &str, b: &str, un: &str| v.map_or(String::new(), |v| format!(": {a} = {} {un} e {b} = {} {un}", br(jn(v, "g")), br(jn(v, "q"))));
    match js(l, "tipo").as_str() {
        "laje-viga" => format!("borda {} no vão {}{}", borda(&js(l, "borda")), n("vao") + 1, par("g", "q", "kN/m")),
        "viga-pilar" => {
            let nome = achar(p, &js(l, "para")).map_or(String::new(), |b| js(&b["dados"]["estado"]["lances"][n("lance")], "nome"));
            format!("apoio {} no lance {nome}{}{}", n("no") + 1, if jb(l, "abaixo") && n("lance") > 0 { " e nos de baixo" } else { "" }, par("G", "Q", "kN"))
        }
        "pilar-fundacao" => format!("base do pilar{}", v.map_or(String::new(), |v| format!(": G = {} kN e Q = {} kN, com os momentos e a seção", js(v, "Ngk"), js(v, "Nqk")))),
        "bloco-estaca" => format!("maior reação do bloco{}", v.map_or(String::new(), |v| format!(": {} kN por estaca", js(v, "Pa")))),
        _ => format!("carga admissível{}", v.map_or(String::new(), |v| format!(": {} kN{}", js(v, "Padm"), if v["phi"].is_string() { format!(", diâmetro {} cm", js(v, "phi")) } else { String::new() }))),
    }
}
fn agora(p: &Value, l: &Value) -> Result<Value, String> { let er = conferir_ligacao(p, l); if er.is_empty() { valor_agora(p, l) } else { Err(er) } }

pub struct Situacao { pub de: String, pub para: String, pub texto: String, pub estado: &'static str, pub erro: String }

pub fn situacao(p: &Value) -> Vec<Situacao> {
    ligacoes(p).iter().map(|l| {
        let (a, b) = (achar(p, &js(l, "de")), achar(p, &js(l, "para")));
        let x = agora(p, l);
        let estado = match &x { Err(_) => "Com erro", Ok(_) if !l["valor"].is_object() => "Não aplicada", Ok(v) => if igual_valor(l, b.unwrap_or(&Value::Null), v) { "Em dia" } else { "Desatualizada" } };
        Situacao { de: nome_de(p, &js(l, "de")), para: nome_de(p, &js(l, "para")), texto: if a.is_some() && b.is_some() { texto_ligacao(p, l, x.as_ref().ok()) } else { String::new() }, estado, erro: x.err().unwrap_or_default() }
    }).collect()
}

/// Recalcula as ligações na ordem em que a carga desce, da laje à fundação. Devolve o que mudou e os erros; o que dá erro fica como estava.
pub fn atualizar(p: &mut Value) -> (Vec<String>, Vec<String>) {
    let (mut mudou, mut erros) = (Vec::new(), Vec::new());
    for t in ORDEM {
        for i in 0..ligacoes(p).len() {
            let l = ligacoes(p)[i].clone();
            if l["tipo"] != t { continue; }
            let de = format!("{} → {}", nome_de(p, &js(&l, "de")), nome_de(p, &js(&l, "para")));
            let v = match agora(p, &l) { Ok(v) => v, Err(e) => { erros.push(format!("{de}: {e}")); continue } };
            let Some(b) = achar_mut(p, &js(&l, "para")) else { continue };
            if igual_valor(&l, b, &v) { continue; }
            if soma(t) {
                let v0 = |k: &str| l["valor"][k].as_f64().unwrap_or(0.0);
                somar(b, &l, jn(&v, "g") - v0("g"), jn(&v, "q") - v0("q"));
            } else { for (k, x) in v.as_object().into_iter().flatten() { b["dados"]["estado"][k.as_str()] = x.clone(); } }
            mudou.push(format!("{de}, {}.", texto_ligacao(p, &l, Some(&v))));
            p["ligacoes"][i]["valor"] = v;
        }
    }
    (mudou, erros)
}

/// Tira a ligação e o que ela somou. `so_lista` não mexe no destino, que também vai sair.
pub fn remover_ligacao(p: &mut Value, i: usize, so_lista: bool) -> String {
    let Some(l) = ligacoes(p).get(i).cloned() else { return String::new() };
    let mut n = String::new();
    if !so_lista && l["valor"].is_object() && soma(&js(&l, "tipo")) && conferir_ligacao(p, &l).is_empty() {
        let (g, q) = (jn(&l["valor"], "g"), jn(&l["valor"], "q"));
        n = format!("A parcela de {} saiu de {} ({} e {}{}).", nome_de(p, &js(&l, "de")), nome_de(p, &js(&l, "para")), br(g), br(q), if l["tipo"] == "laje-viga" { " kN/m" } else { " kN" });
        if let Some(b) = achar_mut(p, &js(&l, "para")) { somar(b, &l, -g, -q); }
    }
    if let Some(a) = p["ligacoes"].as_array_mut() { a.remove(i); }
    n
}

// ---------- materiais comuns ----------

const CAA: [&str; 5] = ["", "I", "II", "III", "IV"];
fn comb_txt(c: &str) -> Option<&'static str> { match c { "agrupada" => Some("1,40 e 1,40"), "agrupada8681" => Some("1,35 e 1,50"), _ => None } }
fn caa_n(t: &str) -> &'static str { CAA.get(t.parse::<usize>().unwrap_or(0)).copied().unwrap_or("") }

pub fn conferir_materiais(m: &Value) -> String {
    let fck = parse_br(&js(m, "fck"));
    if !(20.0..=90.0).contains(&fck) { return "fck deve estar entre 20 e 90 MPa.".into(); }
    if !["250", "500", "600"].contains(&js(m, "fyk").as_str()) { return "fyk deve ser 250, 500 ou 600 MPa.".into(); }
    if !["1", "2", "3", "4"].contains(&js(m, "caa").as_str()) { return "a classe de agressividade deve ser de 1 a 4.".into(); }
    if comb_txt(&js(m, "comb")).is_none() { return "a combinação deve ser agrupada ou agrupada8681.".into(); }
    String::new()
}

pub struct Mudanca { pub id: String, pub nome: String, pub chave: &'static str, pub campo: &'static str, pub de: String, pub para: String }
fn comb_viga(c: &str) -> (f64, f64) { fu::combinacoes().iter().find(|x| x.0 == c).map_or((f64::NAN, f64::NAN), |x| (x.1, x.2)) }

/// O que os materiais comuns mudariam em cada elemento.
pub fn plano_materiais(p: &Value) -> Vec<Mudanca> {
    let m = &p["materiais"];
    let mut out = Vec::new();
    if !conferir_materiais(m).is_empty() { return out; }
    let (fck, fyk, caa, comb) = (parse_br(&js(m, "fck")), js(m, "fyk"), js(m, "caa"), js(m, "comb"));
    let grupo = |leve: bool| if leve { "I ou II" } else { "III ou IV" }.to_string();
    for e in elementos(p) {
        let mut ad = |chave, campo, de: String, para: String| if de != para { out.push(Mudanca { id: js(e, "id"), nome: js(e, "nome"), chave, campo, de, para }); };
        let s = &e["dados"]["estado"];
        match js(e, "modulo").as_str() {
            "vigas" => {
                let q = &e["dados"]["projeto"];
                let (a, g, v) = (jn(&q["comb"], "gpp"), jn(&q["comb"], "gg"), jn(&q["comb"], "gq"));
                let (cg, cq) = comb_viga(&comb);
                ad("fck", "fck (MPa)", br(jn(q, "fck")), br(fck)); ad("fyk", "fyk (MPa)", br(jn(q, "fyk")), fyk.clone()); ad("caa", "Classe de agressividade", js(q, "caa"), caa_n(&caa).into());
                ad("comb", "Combinação", if a == g { format!("{} e {}", fx(g, 2), fx(v, 2)) } else { format!("{}, {} e {}", fx(a, 2), fx(g, 2), fx(v, 2)) }, format!("{} e {}", fx(cg, 2), fx(cq, 2)));
            }
            "estacas" => ad("caa", "Classe de agressividade", grupo(s["caa"] == "12"), grupo(caa == "1" || caa == "2")),
            "empuxo" if !jb(s, "estrOn") => {}
            _ => {
                ad("fck", "fck (MPa)", br(parse_br(&js(s, "fck"))), br(fck)); ad("fyk", "fyk (MPa)", js(s, "fyk"), fyk.clone()); ad("caa", "Classe de agressividade", caa_n(&js(s, "caa")).into(), caa_n(&caa).into());
                ad("comb", "Combinação", comb_txt(&js(s, "comb")).map_or_else(|| format!("{} e {}", js(s, "gg"), js(s, "gq")), str::to_string), comb_txt(&comb).unwrap_or("").into());
            }
        }
    }
    out
}

pub fn aplicar_materiais(p: &mut Value, plano: &[Mudanca]) {
    let m = p["materiais"].clone();
    if !conferir_materiais(&m).is_empty() { return; }
    let (fck, comb, caa) = (parse_br(&js(&m, "fck")), js(&m, "comb"), js(&m, "caa"));
    for l in plano {
        let Some(e) = achar_mut(p, &l.id) else { continue };
        let modulo = js(e, "modulo");
        if modulo == "vigas" {
            let q = &mut e["dados"]["projeto"];
            match l.chave {
                "fck" => q["fck"] = json!(fck), "fyk" => q["fyk"] = json!(parse_br(&js(&m, "fyk"))), "caa" => q["caa"] = json!(caa_n(&caa)),
                _ => { let (g, v) = comb_viga(&comb); q["comb"]["gpp"] = json!(g); q["comb"]["gg"] = json!(g); q["comb"]["gq"] = json!(v); }
            }
            continue;
        }
        let s = &mut e["dados"]["estado"];
        match l.chave {
            "caa" => s["caa"] = if modulo == "estacas" { json!(if caa == "1" || caa == "2" { "12" } else { "34" }) } else { json!(caa) },
            "comb" => {
                let Some(c) = fu::combinacoes().into_iter().find(|x| x.0 == comb) else { continue };
                s["comb"] = json!(comb);
                for (k, x) in [("gg", c.1), ("gq", c.2), ("gc", c.3), ("gs", c.4)] { s[k] = json!(br(x)); }
                if s.get("gpp").is_some() { s["gpp"] = json!(br(c.1)); }
                if s.get("gfav").is_some() { s["gfav"] = json!("1"); }
            }
            "fck" => s["fck"] = json!(format!("{fck}")),
            k => s[k] = m[k].clone(),
        }
    }
}

// ---------- comparação com outro programa ----------

/// Unidade em que o valor é digitado e o fator que leva da interna até ela.
pub fn unidade_outro(un: &str, unidade: &str) -> (String, f64) {
    if unidade != "tf" { return (un.into(), 1.0); }
    if un == "kPa" { return ("kgf/cm²".into(), 1.0 / 98.0665); }
    if un.starts_with("kN") { (un.replacen("kN", "tf", 1), 1.0 / TF) } else { (un.into(), 1.0) }
}
pub struct Comparado { pub chave: String, pub id: String, pub elemento: String, pub nome: String, pub un: String, pub fce: f64, pub outro: String, pub nota: String, pub dif: Option<f64>, pub situacao: &'static str }

/// dif = (FCE − outro)/|outro|, em %; o sinal do momento negativo não conta.
pub fn comparar(p: &Value, c: &Conjunto) -> Vec<Comparado> {
    let t = &p["outro"];
    let tol = Some(parse_br(&js(t, "tolerancia"))).filter(|x| *x >= 0.0).unwrap_or(5.0);
    c.elementos.iter().flat_map(|e| e.grandezas.iter().map(move |g| {
        let chave = format!("{}|{}", e.id, g.chave);
        let v = &t["valores"][chave.as_str()];
        let (outro, nota) = (js(v, "outro"), js(v, "nota"));
        let (un, f) = unidade_outro(g.un, &js(t, "unidade"));
        let (a, b) = (g.valor * f, parse_br(&outro));
        let mut dif = None;
        let situacao = if b.is_finite() {
            dif = if b == 0.0 { if a.abs() < 1e-9 { Some(0.0) } else { None } } else { Some((a.abs() - b.abs()) / b.abs() * 100.0) };
            if dif.is_some_and(|d| d.abs() <= tol + 1e-9) { "Confere" } else if nota.trim().is_empty() { "Explicar" } else { "Explicada" }
        } else if outro.trim().is_empty() { "Sem valor" } else { "Valor inválido" };
        Comparado { chave, id: e.id.clone(), elemento: e.nome.clone(), nome: g.nome.clone(), un, fce: a, outro, nota, dif, situacao }
    })).collect()
}
pub fn anotar_outro(p: &mut Value, chave: &str, outro: &str, nota: &str) {
    let Some(o) = p["outro"]["valores"].as_object_mut() else { return };
    if outro.trim().is_empty() && nota.trim().is_empty() { o.remove(chave); } else { o.insert(chave.into(), json!({ "outro": outro, "nota": nota })); }
}

