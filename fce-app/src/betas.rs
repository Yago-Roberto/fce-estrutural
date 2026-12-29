//! Arquivos salvos pelos programas beta (Vigas, Lajes, Pilares, Fundações e Contenções) e pelo conjunto de fundações do SCcalc em HTML:
//! viram os dados de um elemento do projeto, com notas do que mudou. Repete as rotinas `importar` de `src/motores/`.
use crate::{modulos::{jb, js}, projeto::{dados_novos, para_valores}};
use fce_core::nucleo;
use serde_json::{json, Map, Value};

/// Um elemento lido do arquivo.
pub struct Item { pub modulo: &'static str, pub dados: Value, pub notas: Vec<String> }

/// Texto de um valor como o JavaScript escreve (`String(v)`).
fn st(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Number(n) => format!("{}", n.as_f64().unwrap_or(f64::NAN)), Value::Bool(b) => b.to_string(), _ => String::new() } }
fn tx(v: &Value) -> String { st(v).trim().to_string() }
fn nb(t: &str) -> f64 { let t = t.trim().replace(',', "."); if t.is_empty() { 0.0 } else { t.parse().unwrap_or(f64::NAN) } }
fn nbv(v: &Value) -> f64 { if v.is_null() { f64::NAN } else { nb(&st(v)) } }
fn br(v: f64) -> String { format!("{}", (v * 1000.0).round() / 1000.0).replace('.', ",") }
fn limpa(t: &str) -> String { let v = nb(t); if v.is_finite() { format!("{v}") } else { t.trim().to_string() } }
fn tem(v: &Value) -> bool { !v.is_null() }
fn campos(j: &Value) -> Result<&Value, String> { if j["fields"].is_object() { Ok(&j["fields"]) } else { Err("o arquivo não tem os campos.".into()) } }
fn levar(e: &mut Value, f: &Value, mapa: &str) -> Result<(), String> {
    for p in mapa.split_whitespace() {
        let (k, de) = p.split_once(':').unwrap();
        let v = &f[de];
        if v.is_null() { continue; }
        if v.is_object() || v.is_array() { return Err(format!("o campo {de} é inválido.")); }
        e[k] = if v.is_boolean() { v.clone() } else { json!(tx(v)) };
    }
    Ok(())
}
fn esquema(j: &Value, vale: &[&str]) -> Result<(), String> {
    let s = js(j, "schema");
    if vale.contains(&s.as_str()) { Ok(()) } else { Err(format!("o esquema \"{s}\" do arquivo não é conhecido (esperado {}).", vale.join(" ou "))) }
}
fn estado(m: &str) -> Value { dados_novos(m)["estado"].clone() }
const FY600: &str = "CA-60: a ancoragem usa η1 = 1,00 (Tabela 8.2), e o beta usava 2,25.";

/// O arquivo é de um beta (ou o conjunto de fundações)?
pub fn eh(j: &Value) -> bool {
    let (a, m) = (js(j, "app"), js(j, "module"));
    a == "VigasClaude" || a == "SCcalc_VigaHub" || a == "SCcalc_Pilares" || a == "SCcalc_PilarHub" || (a == "SCcalc" && j["modulo"] == "fundacoes") || m.starts_with("SCcalc_") || j["state"]["spans"].is_array()
}

/// Lê o arquivo. Erro sem resultado parcial se algo não servir.
pub fn ler(j: &Value) -> Result<Vec<Item>, String> {
    let (a, m) = (js(j, "app"), js(j, "module"));
    let itens = if a == "SCcalc" && j["modulo"] == "fundacoes" {
        FUND.iter().map(|m| Ok(Item { modulo: m, dados: json!({ "estado": j["estados"][*m] }), notas: vec![] })).collect::<Result<Vec<_>, String>>()?
    } else if m == "SCcalc_Fundações" {
        if j["schema"] != "1.0" || !j["modulos"].is_object() { return Err("o conjunto do Fundações beta está incompleto.".into()); }
        FUND.iter().map(|m| { let x = fundacao(&j["modulos"][*m])?; if x.modulo == *m { Ok(x) } else { Err("o conjunto do Fundações beta tem um módulo trocado.".into()) } }).collect::<Result<Vec<_>, String>>()?
    } else {
        vec![if a == "VigasClaude" { Item { modulo: "vigas", dados: json!({ "projeto": j["projeto"] }), notas: vec![] } }
            else if j["state"]["spans"].is_array() { viga(j)? }
            else if a == "SCcalc_Pilares" || a == "SCcalc_PilarHub" { pilar(j)? }
            else if m == "SCcalc_Lajes" || m == "SCcalc_LajeHub" { laje(j)? }
            else if m == "SCcalc_Contencoes" || m == "SCcalc_ContencaoHub" { muro(j)? }
            else { fundacao(j)? }]
    };
    for x in &itens { para_valores(x.modulo, &x.dados, false).and_then(|v| conferir(x.modulo, &v))?; }
    Ok(itens)
}
const FUND: [&str; 3] = ["sapatas", "blocos", "estacas"];

/// Texto que não é número, ou opção que não existe, recusa o arquivo.
fn conferir(m: &str, v: &crate::formulario::Valores) -> Result<(), String> {
    use crate::formulario::Tipo;
    let f = crate::modulos::por_id(crate::projeto::aba_de(m)).ok_or("módulo desconhecido.")?.formulario(false);
    for c in f.campos() {
        let t = v.txt(&c.id);
        match &c.tipo {
            Tipo::Num { .. } if c.id != "nome" && !t.trim().is_empty() && v.num(&c.id).is_nan() => return Err(format!("número inválido no campo {}: \"{t}\".", c.rotulo)),
            Tipo::Lista(l) | Tipo::Alterna(l) | Tipo::Escolha(l) if !l.iter().any(|o| o.valor == t) => return Err(format!("valor \"{t}\" inválido no campo {}.", c.rotulo)),
            _ => {}
        }
    }
    Ok(())
}

// ---------- fundações ----------

fn fundacao(j: &Value) -> Result<Item, String> {
    type Le = fn(&Value, &mut Vec<String>) -> Result<Value, String>;
    let (m, le): (_, Le) = match js(j, "module").as_str() {
        "SCcalc_Sapatas" | "SCcalc_SapataHub" => ("sapatas", sapata), "SCcalc_Blocos" | "SCcalc_BlocosHub" => ("blocos", bloco), "SCcalc_Estacas" | "SCcalc_EstacaHub" => ("estacas", estaca),
        _ => return Err("o arquivo é de outro módulo ou programa.".into()),
    };
    esquema(j, &["1.0", "2.0"])?;
    let mut notas = vec![];
    let e = le(j, &mut notas)?;
    Ok(Item { modulo: m, dados: json!({ "estado": e }), notas })
}
/// Coeficientes do arquivo: a combinação do programa que os tem, ou "custom".
fn combinacao(e: &mut Value, gg: f64, gq: f64, fav: Option<f64>) {
    e["gg"] = json!(br(gg)); e["gq"] = json!(br(gq));
    if let Some(f) = fav { e["gfav"] = json!(br(f)); }
    let c = [("agrupada8681", 1.35, 1.5), ("agrupada", 1.4, 1.4)].iter().find(|c| (c.1 - gg).abs() < 1e-9 && (c.2 - gq).abs() < 1e-9 && fav.is_none_or(|f| (f - 1.0).abs() < 1e-9)).map_or("custom", |c| c.0);
    e["comb"] = json!(c);
}
fn acima_c50(e: &Value, notas: &mut Vec<String>) { if nbv(&e["fck"]) > 50.0 { notas.push("Acima de C50 a resistência à tração segue a 8.2.5; a ancoragem muda de 1 a 2 %.".into()); } }
fn limpar(e: &mut Value, ks: &[&str]) { for k in ks { e[*k] = json!(limpa(&st(&e[*k]))); } }

fn sapata(j: &Value, notas: &mut Vec<String>) -> Result<Value, String> {
    let (f, mut e) = (campos(j)?, estado("sapatas"));
    levar(&mut e, f, "ap:in_ap bp:in_bp A:in_A B:in_B h:in_h h0:in_h0 dl:in_dl fatPP:in_fatPP phiArr:in_phiArr Ngk:in_Nk MAg:in_MA MBg:in_MB Hk:in_Hk mu:in_mu sigAdm:in_sigAdm majoracao:in_majoracao confMaj:in_confMaj fck:in_fck fyk:in_fyk gc:in_gc gs:in_gs")?;
    if f["in_Nk"].is_null() || f["in_sigAdm"].is_null() { return Err("o arquivo de Sapatas está incompleto.".into()); }
    e["Nqk"] = json!("0"); e["caa"] = json!("3");
    limpar(&mut e, &["majoracao", "fck", "fyk"]);
    let gf = if f["in_gf"].is_null() { 1.4 } else { nbv(&f["in_gf"]) };
    combinacao(&mut e, gf, gf, None);
    notas.push(format!("O arquivo tem um Nk só: ele entrou inteiro como permanente, com o γf do arquivo ({}). Separe Ngk e Nqk se quiser usar as duas parcelas.", br(gf)));
    if f["in_combMode"] == "especial" { notas.push("Combinação especial: o beta usava γc = 1,30 e γs = 1,10; a Tabela 12.1 dá 1,20 e 1,15. Os valores do arquivo foram mantidos: confira.".into()); }
    notas.push("O arquivo não traz a classe de agressividade: entrou CAA III, que mantém o cobrimento de 4,0 cm do beta.".into());
    acima_c50(&e, notas);
    Ok(e)
}

fn bloco(j: &Value, notas: &mut Vec<String>) -> Result<Value, String> {
    let (f, mut e, p) = (campos(j)?, estado("blocos"), &j["preset"]);
    let n = p["n"].as_f64().filter(|n| (1.0..=8.0).contains(n) && n.fract() == 0.0).ok_or("o arranjo das estacas do arquivo é inválido.")?;
    levar(&mut e, f, "e:in_e phi:in_phi giro:in_giro ev:in_ev Padm:in_padm ap:in_ap bp:in_bp h:in_h dl:in_dl Lx:in_Lx Ly:in_Ly c:in_c maj:in_maj fck:in_fck fyk:in_fyk gc:in_gc gs:in_gs")?;
    e["modo"] = json!(format!("{n}"));
    if n == 3.0 { e["forma3"] = json!(if p["forma"] == "linha" { "linha" } else { "tri" }); }
    if n == 6.0 { e["forma6"] = json!(if p["forma"] == "hex" { "hex" } else { "ret" }); }
    limpar(&mut e, &["fck", "fyk"]);
    e["pp"] = json!(j["pp"] != false); e["travado"] = json!(j["travado"] == true);
    if j["schema"] == "1.0" {
        if f["in_Nk"].is_null() { return Err("o arquivo de Blocos está incompleto.".into()); }
        levar(&mut e, f, "Ngk:in_Nk Mxg:in_Myk Myg:in_Mxk")?;
        for (k, v) in [("Nqk", "0"), ("eexec", "0"), ("caa", "3")] { e[k] = json!(v); }
        let gf = if f["in_gf"].is_null() { 1.4 } else { nbv(&f["in_gf"]) };
        combinacao(&mut e, gf, gf, Some(1.0));
        notas.push("Arquivo do esquema 1.0: Nk entrou como permanente, com o γf do arquivo, e os momentos foram trocados para a convenção atual (Mx em torno de x, My em torno de y).".into());
    } else {
        if f["in_Ngk"].is_null() { return Err("o arquivo de Blocos está incompleto.".into()); }
        levar(&mut e, f, "Ngk:in_Ngk Nqk:in_Nqk Mxg:in_Mxgk Mxq:in_Mxqk Myg:in_Mygk Myq:in_Myqk Hx:in_Hxk Hy:in_Hyk eexec:in_eexec caa:in_caa")?;
        let t = st(&f["in_phiTir"]);
        e["phiTir"] = json!(if t.is_empty() || t == "0" && f["in_phiTir"].is_number() { "auto".into() } else { t });
        let (gg, gq) = (nbv(&f["in_gg"]), nbv(&f["in_gq"]));
        combinacao(&mut e, gg, gq, Some(nbv(&f["in_ggfav"])));
        if e["comb"] != "agrupada" { notas.push(format!("A combinação do arquivo foi mantida ({} e {}). O padrão deste programa é 1,40 e 1,40.", br(gg), br(gq))); }
    }
    notas.push("A excentricidade executiva passou a ser uma envoltória dos quadrantes e a suspensão é pedida já acima de 3 diâmetros da estaca: a armadura pode aumentar.".into());
    acima_c50(&e, notas);
    Ok(e)
}

fn estaca(j: &Value, notas: &mut Vec<String>) -> Result<Value, String> {
    let (f, mut e, v1) = (campos(j)?, estado("estacas"), j["schema"] == "1.0");
    if f["in_spt"].is_null() || f["in_tipo"].is_null() { return Err("o arquivo de Estacas está incompleto.".into()); }
    if v1 { e["pp"] = json!(false); notas.push("Arquivo do esquema 1.0: seção circular, tabela clássica de Aoki-Velloso, CAA I ou II, peso próprio não descontado e limites de N ligados.".into()); }
    levar(&mut e, f, "tipo:in_tipo d:in_diam desp:in_desp metodo:in_metodo criterio:in_criterio fsL:in_fsL fsP:in_fsP pct:in_pct")?;
    if !v1 { levar(&mut e, f, "forma:in_forma lado:in_lado b:in_b h:in_h tabAV:in_tabAV f1:in_f1 f2:in_f2 caa:in_caa pp:in_pp rpRl:in_rpRl limNAV:in_limNAV limN:in_limN limTX:in_limTX compl:in_compl")?; }
    let pa = &f["in_Nk"];
    e["Pa"] = json!(if pa.is_null() || nbv(pa) == 0.0 { String::new() } else { tx(pa) });
    // "z; N; solo" por linha, "---" entre sondagens e "# nome"
    let mut furos: Vec<(String, Vec<Value>)> = vec![];
    let mut aberto = false;
    for l in st(&f["in_spt"]).lines().map(str::trim).filter(|l| !l.is_empty()) {
        if l.len() >= 3 && l.chars().all(|c| c == '-') { aberto = false; continue; }
        let novo = |n: &str, k: usize| (if n.is_empty() { format!("SP-{}", k + 1) } else { n.to_string() }, vec![]);
        if let Some(n) = l.strip_prefix('#') {
            let n = n.trim();
            if aberto && furos.last().is_some_and(|x| x.1.is_empty()) { if !n.is_empty() { furos.last_mut().unwrap().0 = n.into(); } } else { furos.push(novo(n, furos.len())); aberto = true; }
            continue;
        }
        if !aberto { furos.push(novo("", furos.len())); aberto = true; }
        let p: Vec<&str> = l.split(';').map(str::trim).collect();
        if p.len() < 3 { return Err(format!("linha da sondagem inválida: \"{l}\".")); }
        let solo = fce_core::estacas::parseSolo(&json!(p[2])).map_or(String::new(), |c| c.to_string());
        furos.last_mut().unwrap().1.push(json!({ "z": p[0], "N": p[1], "solo": solo }));
    }
    furos.retain(|x| !x.1.is_empty());
    if furos.is_empty() { return Err("o arquivo não tem sondagem.".into()); }
    if furos.len() > 12 { return Err("o arquivo tem mais de 12 sondagens.".into()); }
    if let Some(i) = furos.iter().position(|x| x.1.len() > 60) { return Err(format!("a sondagem {} é inválida (de 1 a 60 linhas).", i + 1)); }
    e["furos"] = furos.into_iter().map(|(n, r)| json!({ "nome": n, "rows": r })).collect();
    Ok(e)
}

// ---------- contenções ----------

fn muro(j: &Value) -> Result<Item, String> {
    let v1 = j["module"] == "SCcalc_ContencaoHub" && j["schema"] == "1.0";
    if !v1 { if j["module"] != "SCcalc_Contencoes" { return Err("o arquivo é de outro módulo ou programa.".into()); } esquema(j, &["2.0"])?; }
    let (f, mut e) = (&j["fields"], estado("empuxo"));
    if f["in_H"].is_null() || f["in_B"].is_null() { return Err("o arquivo de Contenções está incompleto.".into()); }
    for (k, v) in [("muroOn", json!(true)), ("estrOn", json!(true)), ("face", json!("pe")), ("delta", json!("20")), ("deltaB", json!("20"))] { e[k] = v; }
    for k in ["teoria", "estado", "H", "gamma", "phi", "c", "q", "beta", "alpha", "delta", "zNA", "gammaSat", "tipoMuro", "gConc", "B", "bTopo", "hBase", "sigAdm", "deltaB", "fck", "fyk", "cob", "dia", "esp", "trecho"] {
        let v = &f[format!("in_{k}")];
        if tem(v) && !(v1 && v == "") {
            if !v.is_string() && !v.is_number() { return Err(format!("o campo {k} é inválido.")); }
            e[k] = json!(if k == "fck" || k == "fyk" { limpa(&st(v)) } else { tx(v) });
        }
    }
    if j["temNA"] == false || (v1 && j["temNA"].is_null() && f["in_zNA"].is_null()) { e["zNA"] = json!(""); }
    let mut notas: Vec<String> = vec![];
    if v1 { notas.push("Arquivo do esquema 1.0: o que ele não traz (trecho, δb, materiais, bitola e espaçamento) entrou com o valor inicial. Confira.".into()); }
    notas.push("O beta não tem classe de agressividade: entrou CAA II.".into());
    notas.push(if e["tipoMuro"] == "gravidade" { "Muro de gravidade com a face vertical do lado do pé, como no beta. O peso do solo sobre a face inclinada não entra." }
        else { "A sobrecarga sobre o talão não ajuda mais no tombamento nem no deslizamento, e o cortante segue a 19.4.1: os resultados mudam em relação ao beta." }.into());
    Ok(Item { modulo: "empuxo", dados: json!({ "estado": e }), notas })
}

// ---------- lajes ----------

fn laje(j: &Value) -> Result<Item, String> {
    esquema(j, &["1.0", "1.1"])?;
    let (f, mut e, mut notas) = (campos(j)?, estado("lajes"), Vec::<String>::new());
    levar(&mut e, f, "lx:in_lx ly:in_ly h:in_h c:in_c apoio:in_apoio g:in_g q:in_q fck:in_fck fyk:in_fyk gc:in_gc gs:in_gs gpp:in_gpp gg:in_gg gq:in_gq t0:in_t0 psi1:in_psi1 psi2:in_psi2 metodo:in_metodo uso:in_uso comb:in_combMode alphaE:in_alphaE caa:in_caa modo:in_rupModo r:in_rupR")?;
    for (n, m) in [("esq", "Esq"), ("dir", "Dir"), ("inf", "Inf"), ("sup", "Sup")] {
        for (k, p) in [("X", "x"), ("NA", "neg")] { let v = &f[format!("in_{p}{m}")]; if tem(v) { e[k][n] = json!(tx(v)); } }
        if !matches!(js(&j["bordas"], n).as_str(), "A" | "E" | "L") { return Err(format!("borda {} inválida.", match n { "esq" => "esquerda", "dir" => "direita", "inf" => "inferior", _ => "superior" })); }
        e[n] = j["bordas"][n].clone();
    }
    limpar(&mut e, &["alphaE", "fck", "fyk"]);
    e["pp"] = json!(jb(j, "pp")); e["p45"] = json!(jb(j, "padrao45"));
    let (p1, p2) = (nbv(&e["psi1"]), nbv(&e["psi2"]));
    e["acao"] = json!([("residencial", 0.4, 0.3), ("comercial", 0.6, 0.4), ("biblioteca", 0.7, 0.6)].iter().find(|a| a.1 == p1 && a.2 == p2).map_or("custom", |a| a.0));
    if j["schema"] == "1.0" {
        let g = if tem(&f["in_gf"]) { st(&f["in_gf"]) } else { "1,4".into() };
        for k in ["gpp", "gg", "gq"] { e[k] = json!(g); }
        e["comb"] = json!("custom");
        notas.push("Arquivo do esquema 1.0: o coeficiente único foi usado no peso próprio, na permanente e na variável.".into());
    }
    notas.push("No Lajes beta, Lx e Ly eram vãos livres entre faces; aqui são vãos entre eixos dos apoios. Os números foram mantidos: some a largura do apoio se quiser o vão entre eixos.".into());
    if e["caa"] == "3" { notas.push("Classe III: o limite de abertura de fissura passou de 0,2 mm (beta) para 0,3 mm (Tabela 13.4).".into()); }
    if e["fyk"] == "600" { notas.push(FY600.into()); }
    let mut esc = Map::new();
    for (k, v) in j["escolhas"].as_object().into_iter().flatten() {
        let v = nbv(v);
        if crate::modulos::lajes::FAIXAS.contains(&k.as_str()) && fce_core::lajes::BITOLAS.contains(&v) { esc.insert(k.clone(), json!(v)); }
    }
    Ok(Item { modulo: "lajes", dados: json!({ "estado": e, "escolhas": esc }), notas })
}

// ---------- pilares ----------

fn pilar(j: &Value) -> Result<Item, String> {
    esquema(j, &["1.0", "2.0"])?;
    let (f, c, v1) = (&j["inputs"], &j["checks"], j["schema"] == "1.0");
    if !f.is_object() { return Err("o arquivo não tem os campos do pilar.".into()); }
    let (mut e, mut notas) = (estado("pilares"), Vec::<String>::new());
    let novo = e["lances"][0].clone();
    for (k, v) in [("gg", "1,35"), ("gq", "1,5"), ("dl", "4,5")] { e[k] = json!(v); }
    levar(&mut e, f, "fck:in_fck fyk:in_fyk gc:in_gc gs:in_gs gg:in_gg gq:in_gq gfav:in_ggfav cob:in_cob dl:in_dl phiFl:in_phiFl co_Vk:co_Vk co_Hk:co_Hd co_a:co_a co_h:co_h co_b:co_b ct_Vx:ct_Vx ct_Vy:ct_Vy")?;
    for (k, de) in [("pp", "in_pp"), ("arranque", "opt_arranque"), ("grampos", "opt_cinta"), ("consolo", "opt_consolo"), ("cortante", "opt_cort")] { if tem(&c[de]) { e[k] = json!(c[de] == true); } }
    if tem(&f["in_caa"]) { let t = tx(&f["in_caa"]); e["caa"] = json!(match t.to_uppercase().as_str() { "I" => "1", "II" => "2", "III" => "3", "IV" => "4", _ => &t }); }
    let md = { let t = st(&f["in_combMode"]); if t.is_empty() { "agrupada".to_string() } else { t } };
    e["comb"] = json!(if md == "agrupada" { "agrupada8681" } else { &md });
    e["gpp"] = e["gg"].clone();
    if md == "separada" { e["gpp"] = json!("1,35"); e["gg"] = json!("1,5"); }
    let par = match md.as_str() { "agrupada" => Some(["1.35", "1.35", "1.5", "1"]), "separada" => Some(["1.35", "1.5", "1.5", "1"]), "especial" => Some(["1.25", "1.25", "1.3", "1"]), "excepcional" => Some(["1.15", "1.15", "1", "1"]), _ => None };
    if par.is_some_and(|p| ["gpp", "gg", "gq", "gfav"].iter().zip(p).any(|(k, x)| (nbv(&e[*k]) - nb(x)).abs() > 1e-9)) { e["comb"] = json!("custom"); }
    if md == "agrupada" { notas.push("A combinação do arquivo foi mantida (NBR 8681: 1,35 e 1,50). O padrão deste programa é 1,40 e 1,40.".into()); }
    limpar(&mut e, &["fck", "fyk"]);
    let le = j["state"]["lances"].as_array().filter(|l| !l.is_empty()).ok_or("o arquivo não tem lances.")?;
    if le.len() > 20 { return Err("o arquivo tem mais de 20 lances.".into()); }
    let mut lances = vec![];
    for (i, l) in le.iter().enumerate() {
        if !l.is_object() { return Err(format!("o lance {} é inválido.", i + 1)); }
        let mut d = novo.clone();
        d["nome"] = json!(format!("Lance {}", i + 1));
        for k in ["Mxq_t", "Mxq_b", "Myq_t", "Myq_b"] { d[k] = json!("0"); }
        for (k, v) in d.as_object_mut().unwrap() {
            let x = &l[k.as_str()];
            if tem(x) { *v = json!(if x.is_number() && k != "phi_adot" { st(x).replace('.', ",") } else if k == "phi_adot" { st(x).replace(',', ".") } else { tx(x) }); }
        }
        for (k, ops) in [("secao", &["R", "C", "L", "T"][..]), ("vincx", &["biapoiado", "transversal", "balanco"]), ("vincy", &["biapoiado", "transversal", "balanco"]), ("phi_adot", &["0", "10", "12.5", "16", "20", "25", "32"])] {
            if !ops.contains(&js(&d, k).as_str()) { return Err(format!("valor \"{}\" inválido no campo {k} do lance {}.", js(&d, k), js(&d, "nome"))); }
        }
        for (k, v) in d.as_object().unwrap() { if !matches!(k.as_str(), "nome" | "secao" | "vincx" | "vincy") && (st(v).is_empty() || nbv(v).is_nan()) { return Err(format!("número inválido no campo {k} do lance {}: \"{}\".", js(&d, "nome"), st(v))); } }
        lances.push(d);
    }
    if v1 {
        e["co_Hk"] = json!(br(0.2 * nbv(&e["co_Vk"])));
        if tem(&le[0]["hx"]) { e["co_b"] = lances[0]["hx"].clone(); }
        notas.push("Arquivo do esquema 1.0: momentos variáveis zerados, seções L e T com 20 cm de espessura quando não informada, consolo com H de 20 % de V.".into());
    }
    if nbv(&e["fck"]) > 40.0 { notas.push("Acima de C40 a resistência do concreto leva o fator ηc (8.2.10.1), que o beta não aplicava: a armadura pode aumentar.".into()); }
    if e["fyk"] == "600" { notas.push(FY600.into()); }
    notas.push("A flexão oblíqua é calculada de outra forma. O beta superestimava a resistência em seções alongadas: confira a armadura.".into());
    e["ativo"] = json!((nbv(&j["state"]["activeLance"]).max(0.0).floor() as usize).min(lances.len() - 1));
    e["lances"] = json!(lances);
    Ok(Item { modulo: "pilares", dados: json!({ "estado": e }), notas })
}

// ---------- vigas ----------

fn viga(j: &Value) -> Result<Item, String> {
    let (i, c, s) = (&j["inputs"], &j["checks"], &j["state"]);
    let (Some(vs), Some(aps)) = (s["spans"].as_array(), s["supports"].as_array()) else { return Err("Este arquivo não é um projeto do Vigas.".into()) };
    if vs.is_empty() || aps.len() != vs.len() + 1 { return Err("O arquivo está incompleto.".into()); }
    // número do começo do texto, com ponto de milhar e vírgula decimal
    let num = |id: &str, pad: f64| {
        if i[id].is_null() { return pad; }
        let t = st(&i[id]).replace('.', "").replacen(',', ".", 1);
        let t = t.trim();
        let k = t.char_indices().find(|(k, c)| !(c.is_ascii_digit() || *c == '.' || (*k == 0 && matches!(c, '-' | '+')))).map_or(t.len(), |x| x.0);
        t[..k].parse().unwrap_or(pad)
    };
    let liga = |k: &str| c[k] == true;
    let ou = |v: &Value, p: f64| v.as_f64().unwrap_or(p);
    let vg = |v: f64| format!("{v}").replace('.', ",");
    let mut av: Vec<String> = vec![];
    let comb = match st(&i["in_combMode"]).as_str() { "agrupada" => [1.35, 1.35, 1.5], "separada" => [1.35, 1.5, 1.5], "especial" => [1.25, 1.25, 1.3], "excepcional" => [1.15, 1.15, 1.0], _ => [num("in_gg", 1.35), num("in_gg", 1.35), num("in_gq", 1.5)] };
    let uso: Vec<f64> = { let t = st(&i["in_uso"]); (if t.is_empty() { "0,5;0,4;0,3" } else { &t }).split(';').map(nb).collect() };
    let alv = if liga("opt_baldrame") { num("ba_qalv", 0.0) } else { 0.0 };
    if alv > 0.0 { av.push("Baldrame: a alvenaria entrou como carga permanente. A reação do solo e a sapata corrida não são calculadas aqui.".into()); }
    if liga("opt_torcao") { av.push("Torção: o projeto usa. Informe o momento de torção de cada vão em Torção e normal.".into()); }
    if liga("opt_fc") { av.push("Flexão composta: o projeto usa. Informe a força normal de cada vão em Torção e normal.".into()); }
    for (k, n) in [("opt_gerber", "Dente Gerber"), ("opt_parede", "Viga-parede")] { if liga(k) { av.push(format!("{n}: o projeto usa, mas esta beta não calcula.")); } }
    let novo = dados_novos("vigas")["projeto"].clone();
    let lista = |v: &Value, k: &str| v[k].as_array().cloned().unwrap_or_default();
    let mut vaos = vec![];
    for (n, s) in vs.iter().enumerate() {
        let nome = format!("V{}", n + 1);
        let mut v = novo["vaos"][0].clone();
        let mut ps: Vec<Value> = lista(s, "ps").iter().map(|c| json!({ "x": c["x"], "g": c["g"], "q": c["q"] })).collect();
        if s["hasPilares"] == true && !lista(s, "pilares").is_empty() {
            for c in lista(s, "pilares") { ps.push(json!({ "x": c["x"], "g": c["Nk"], "q": 0 })); }
            av.push(format!("{nome}: o pilar que nasce na viga entrou como carga concentrada permanente. As verificações de transição ficaram de fora."));
        }
        if s["hasAlav"] == true && s["alav"].is_object() {
            ps.push(json!({ "x": s["alav"]["e"], "g": s["alav"]["Nk"], "q": 0 }));
            av.push(format!("{nome}: a carga da viga alavanca entrou como concentrada permanente. Para verificar a sapata e a ancoragem, monte o balanço da divisa em Viga alavanca."));
        }
        let furos: Vec<Value> = if s["hasFuros"] == true { lista(s, "furos").iter().map(|f| { let c = f["forma"] == "circ"; json!({ "tipo": if c { "circ" } else { "ret" }, "x": f["x"], "b": f["a"], "h": if c { &f["a"] } else { &f["hf"] }, "y": f["y"] }) }).collect() } else { vec![] };
        if !furos.is_empty() { av.push(format!("{nome}: os furos vieram com a altura do centro medida da face de baixo. Confira.")); }
        let reb = ou(&s["rebaixo"], 0.0);
        if reb != 0.0 { av.push(format!("{nome}: o rebaixo de {} cm veio como topo abaixo da laje. Confira as barras de cima nos apoios.", vg(reb))); }
        if ou(&s["tor"]["g"], 0.0) != 0.0 || ou(&s["tor"]["q"], 0.0) != 0.0 || !lista(s, "torPts").is_empty() { av.push(format!("{nome}: as cargas de torção não vieram. Informe o momento de torção do vão em Torção e normal.")); }
        let sec = { let t = js(s, "secao"); if t.is_empty() { "R".to_string() } else { t } };
        if sec != "R" && sec != "T" && (ou(&s["ll"]["qAba"], 0.0) != 0.0 || ou(&s["ll"]["qAbaQ"], 0.0) != 0.0) { av.push(format!("{nome}: a carga na aba foi ignorada.")); }
        for k in ["L", "bw", "h", "q"] { v[k] = s[k].clone(); if !v[k].is_number() { return Err(format!("{nome}: o campo {k} é inválido.")); } }
        v["secao"] = json!(sec);
        v["bf"] = json!(ou(&s["bf"], 80.0)); v["hf"] = json!(ou(&s["hf"], 12.0));
        v["topo"] = json!(if reb != 0.0 { -reb } else { 0.0 });
        v["g"] = json!(ou(&s["g"], 0.0) + alv);
        v["ps"] = json!(ps); v["furos"] = json!(furos);
        v["ms"] = lista(s, "ms").iter().map(|c| json!({ "x": c["x"], "Mg": c["Mg"], "Mq": c["Mq"] })).collect();
        vaos.push(v);
    }
    let mut p = novo.clone();
    let dois = i["in_modCis"] == "2";
    for (k, v) in [("fck", num("in_fck", 30.0)), ("fyk", num("in_fyk", 500.0)), ("gc", num("in_gc", 1.4)), ("gs", num("in_gs", 1.15)), ("cob", num("in_cob", 3.0)), ("modelo", if dois { 2.0 } else { 1.0 }), ("theta", if dois { 30.0 } else { 45.0 }), ("t0", num("in_t0", 1.0)), ("alfaE", num("in_agg", 1.0)), ("kr", num("in_kr", 25000.0))] { p[k] = json!(v); }
    let caa = st(&i["in_caa"]);
    p["caa"] = json!(if ["I", "II", "III", "IV"].contains(&caa.as_str()) { caa.as_str() } else { "II" });
    p["pp"] = json!(c["in_pp"] != false);
    p["comb"] = json!({ "gpp": comb[0], "gg": comb[1], "gq": comb[2], "gfav": num("in_ggfav", 1.0), "psi1": uso.get(1), "psi2": uso.get(2) });
    p["vaos"] = json!(vaos);
    p["apoios"] = aps.iter().enumerate().map(|(k, t)| { let l = ou(&s["supWidths"][k], 0.0); json!({ "tipo": t, "larg": if l != 0.0 { l } else { 20.0 }, "arm": "" }) }).collect();
    p["fora"] = json!(av);
    if comb != [1.4, 1.4, 1.4] {
        av.push(format!("A combinação do arquivo (γ de {} no peso próprio, na permanente e na variável) foi mantida. O padrão do programa é o da {}, γ = 1,4; troque em Ações e modelo, se quiser.", comb.map(vg).join(", "), nucleo::rotulo("nbr6118")));
    }
    Ok(Item { modulo: "vigas", dados: json!({ "projeto": p }), notas: av })
}
