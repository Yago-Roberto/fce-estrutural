//! Fundações: ligações pilar → sapata ou bloco e estaca ↔ bloco, situação da estaca e plano de materiais comuns.
//! Os campos que as ligações devolvem são textos com vírgula decimal, em kN e cm, como nos formulários.
use crate::js::{jround, to_fixed};
use crate::{estacas, nucleo as N};
use serde_json::{json, Map, Value};

/// Combinações: nome, γg, γq, γc e γs (Tabela 12.1). A permanente favorável entra com 1,00.
pub fn combinacoes() -> [(&'static str, f64, f64, f64, f64); 5] {
    let c = |nome: &'static str, regra: &str, tipo: &str| {
        let (gg, gq) = N::coef_agrupada(regra, tipo).unwrap_or((f64::NAN, f64::NAN));
        let g = N::gamas(Some(tipo), false);
        (nome, gg, gq, f(&g, "gc"), f(&g, "gs"))
    };
    [c("agrupada", "nbr6118", "normal"), c("agrupada8681", "nbr8681", "normal"), ("separada", 1.5, 1.5, 1.4, 1.15), c("especial", "nbr8681", "especial"), c("excepcional", "nbr8681", "excepcional")]
}

fn f(v: &Value, k: &str) -> f64 { v.get(k).and_then(|x| x.as_f64()).unwrap_or(f64::NAN) }
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(|x| x.as_str()).unwrap_or("") }
/// Número com até três casas e vírgula decimal.
pub fn br(v: f64) -> String { format!("{}", jround(v * 1000.0) / 1000.0 + 0.0).replace('.', ",") }
fn erro(t: &str) -> Value { json!({ "erro": t }) }
/// O cortante do pilar é uma triagem em módulo: recebe o sinal do momento da base para que M e H·h se somem.
fn com_sinal(v: f64, m: f64) -> f64 { if m == 0.0 { v } else { m.signum() * v.abs() } }

/// Ações características na base do lance de baixo. `e` é a entrada de Pilares e `r`, o resultado.
pub fn doPilar(e: &Value, r: &Value) -> Value {
    let (Some(l), Some(lr)) = (e["lances"].get(0), r["lances"].get(0)) else { return erro("Corrija antes os dados do pilar.") };
    let secao = s(l, "secao");
    if secao == "L" || secao == "T" { return erro("Pilar em L ou T não passa: a sapata e o bloco são calculados para pilar retangular ou circular."); }
    let circ = secao == "C";
    let q = std::f64::consts::PI.sqrt() / 2.0 * f(l, "D"); // quadrado de mesma área
    let (gg, gq, gfav) = (f(e, "gg"), f(e, "gq"), f(e, "gfav"));
    let comb = combinacoes().iter().find(|c| c.1 == gg && c.2 == gq && gfav == 1.0).map_or("custom", |c| c.0);
    let ct = |k: &str| if e["cortante"].is_object() { f(&e["cortante"], k) } else { 0.0 };
    json!({ "nome": l["nome"], "ap": if circ { q } else { f(l, "hx") }, "bp": if circ { q } else { f(l, "hy") }, "circular": circ, "Ng": f(l, "Nk_g") + f(lr, "pp"), "Nq": f(l, "Nk_q"), "pp": f(lr, "pp"),
            "Mxg": f(l, "Mx_b"), "Mxq": f(l, "Mxq_b"), "Myg": f(l, "My_b"), "Myq": f(l, "Myq_b"),
            "Hx": com_sinal(ct("Vx"), f(l, "My_b") + f(l, "Myq_b")), "Hy": com_sinal(ct("Vy"), f(l, "Mx_b") + f(l, "Mxq_b")),
            "phi": lr["sol"]["phi"], "comb": comb, "gg": gg, "gq": gq, "gfav": gfav })
}

fn campos(c: &Value, pares: &[(&str, &str)]) -> Map<String, Value> {
    let mut o: Map<String, Value> = pares.iter().map(|(k, de)| (k.to_string(), json!(br(f(c, de))))).collect();
    o.insert("comb".into(), c["comb"].clone());
    o
}
/// Campos da sapata: o lado A fica paralelo a hx, com MA = My e MB = Mx.
pub fn pilarParaSapata(c: &Value) -> Value {
    let mut o = campos(c, &[("ap", "ap"), ("bp", "bp"), ("Ngk", "Ng"), ("Nqk", "Nq"), ("MAg", "Myg"), ("MAq", "Myq"), ("MBg", "Mxg"), ("MBq", "Mxq"), ("gg", "gg"), ("gq", "gq")]);
    o.insert("Hk".into(), json!(br(f(c, "Hx").hypot(f(c, "Hy")))));
    if f(c, "phi").is_finite() { o.insert("phiArr".into(), json!(br(f(c, "phi")))); }
    Value::Object(o)
}
/// Campos do bloco: mesmos eixos do pilar.
pub fn pilarParaBloco(c: &Value) -> Value {
    Value::Object(campos(c, &[("ap", "ap"), ("bp", "bp"), ("Ngk", "Ng"), ("Nqk", "Nq"), ("Mxg", "Mxg"), ("Mxq", "Mxq"), ("Myg", "Myg"), ("Myq", "Myq"), ("Hx", "Hx"), ("Hy", "Hy"), ("gfav", "gfav"), ("gg", "gg"), ("gq", "gq")]))
}

/// `{adot, forma, d}`: carga admissível na cota escolhida (kN) e diâmetro (cm), que só passa em seção circular.
pub fn estacaParaBloco(o: &Value) -> Value {
    let (adot, d) = (f(o, "adot"), f(o, "d"));
    if !(adot > 0.0) { return erro("A carga admissível da estaca nessa cota não é positiva."); }
    let mut r = json!({ "Padm": br(adot.floor()) });
    if s(o, "forma") == "circ" && d > 0.0 { r["phi"] = json!(br(d)); }
    r
}
/// Maior reação característica do bloco vira a carga por estaca, arredondada para cima.
pub fn blocoParaEstaca(r: &Value) -> Value {
    let m = f(r, "Rmax");
    if !(m > 0.0) { return erro("Corrija antes os dados do bloco."); }
    json!({ "Pa": br((m - 1e-9).ceil()) })
}

/// Situação da estaca, com a verificação do fuste. `r` é o resultado, sem erro, de `VigaEstacas.dimensionar(inp)`.
pub fn avaliarEstaca(r: &Value, inp: &Value, caa: &Value) -> Value {
    let v = |x: f64, c: usize| to_fixed(x, c).replace('.', ",");
    let mut pend: Vec<String> = r["pendencias"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let mut falhas: Vec<String> = Vec::new();
    let adot = r["Lmin"]["adot"].as_f64();
    let mut estr = Value::Null;
    let linhas = r["linhas"].as_array().cloned().unwrap_or_default();
    let maxPadm = linhas.iter().fold(0.0, |m: f64, l| m.max(f(l, "adot")));
    let lin = adot.and_then(|z| linhas.iter().find(|l| (f(l, "z") - z).abs() < 1e-9));
    let met = lin.map(|l| &l[match s(l, "adotMetodo") { "Aoki-Velloso" => "av", "Décourt-Quaresma" => "dq", _ => "tx" }]).filter(|m| m.is_object());
    let tipo = &r["tipo"];
    let pa = r["Pa"].as_f64();
    if let Some(p) = pa {
        if adot.is_none() { falhas.push(format!("Nenhuma profundidade da sondagem chega a {} kN pela carga admissível adotada.", v(p, 1))); }
        if let Some(chave) = tipo["estr"].as_str().filter(|c| !c.is_empty()) {
            let e: Result<estacas::EntradaEstrutura, _> = serde_json::from_value(json!({ "chave": chave, "Ac": r["geo"]["Ap"], "Nk": p, "caa": caa }));
            match e.map_err(|e| e.to_string()).and_then(|e| estacas::verificarEstrutura(&e).map_err(|e| e.erro)) {
                Err(t) => falhas.push(format!("Verificação do fuste: {t}.")),
                Ok(x) => {
                    if !x.ok { falhas.push(format!("Fuste (NBR 6122:2022, Tabela 4): σd = {} MPa acima de fcd = {} MPa.", v(x.sigD, 2), v(x.fcd, 2))); }
                    estr = json!(x);
                }
            }
        } else { pend.push(format!("Fuste não verificado: \"{}\" não tem linha na Tabela 4 da NBR 6122:2022.", s(tipo, "nome"))); }
    }
    if let Some(m) = met.filter(|m| s(r, "criterio") == "fs" && f(m, "fsEf") < 2.0 - 1e-9) { falhas.push(format!("FS global efetivo de {} na profundidade adotada, abaixo de 2,0 (NBR 6122:2022, 6.2.1.2.1).", v(f(m, "fsEf"), 2))); }
    if tipo["rpRl"] == json!(true) && inp["rpRl"] != json!(true) && f(inp, "pct") > 0.0 { pend.push("Limite Rp ≤ Rl desligado em um tipo de estaca que a NBR 6122:2022 (8.2.1.2) manda limitar.".into()); }
    if met.is_some_and(|m| m["QpLimitado"] == json!(true)) { pend.push("Na profundidade adotada a ponta foi limitada ao atrito lateral (8.2.1.2): o projeto deve dizer que conta com a ponta.".into()); }
    if inp.get("f1").is_some() || inp.get("f2").is_some() { pend.push("F1 e F2 informados à mão: confira a fonte dos coeficientes.".into()); }
    let status = if !falhas.is_empty() { "Não atende" } else if !pend.is_empty() { "Pendente" } else if pa.is_none() { "Calculado" } else { "Atende" };
    json!({ "status": status, "falhas": falhas, "pendencias": pend, "adotZ": adot, "maxPadm": maxPadm, "estr": estr })
}

/// Materiais comuns: o plano, mostrado antes de aplicar. `mat` = {fck, fyk, caa, c}; `estados` = textos de cada módulo.
pub fn planoMateriais(mat: &Value, estados: &Value) -> Value {
    let nb = |t: &str| { let t = t.trim().replace(',', "."); if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) } };
    let txt = |v: &Value| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
    let (fck, fyk, c) = (f(mat, "fck"), f(mat, "fyk"), f(mat, "c"));
    let mut erros: Vec<String> = Vec::new();
    if !(fck >= 20.0 && fck <= 90.0) { erros.push("fck deve estar entre 20 e 90 MPa.".into()); }
    if ![250.0, 500.0, 600.0].contains(&fyk) { erros.push("fyk deve ser 250, 500 ou 600 MPa.".into()); }
    match N::cobrimento("solo", &mat["caa"], false)["cnom"].as_f64() {
        None => erros.push("A classe de agressividade deve ser de 1 a 4.".into()),
        Some(cn) => if !(c >= cn / 10.0 - 1e-9 && c <= 10.0) { erros.push(format!("O cobrimento deve ficar entre {} cm (Tabela 7.2, em contato com o solo) e 10 cm.", br(cn / 10.0))); }
    }
    if !erros.is_empty() { return json!({ "erros": erros, "linhas": [], "avisos": [] }); }
    let mut linhas: Vec<Value> = Vec::new();
    let mut p = |m: &str, k: &str, campo: &str, para: String| {
        let de = txt(&estados[m][k]);
        if nb(&de) != nb(&para) { linhas.push(json!({ "modulo": m, "chave": k, "campo": campo, "de": de, "para": para })); }
    };
    for m in ["sapatas", "blocos"] {
        p(m, "fck", "fck (MPa)", format!("{fck}")); p(m, "fyk", "fyk (MPa)", format!("{fyk}")); p(m, "caa", "Classe de agressividade", format!("{}", f(mat, "caa")));
    }
    p("blocos", "c", "Cobrimento (cm)", br(c));
    p("estacas", "caa", "Classe de agressividade (grupo)", if f(mat, "caa") <= 2.0 { "12" } else { "34" }.into());
    let mut avisos: Vec<String> = Vec::new();
    for (m, nome) in [("sapatas", "Sapatas"), ("blocos", "Blocos")] {
        let dl = txt(&estados[m]["dl"]);
        if nb(&dl) < c + 0.5 { avisos.push(format!("d' de {nome} ({dl} cm) é menor que o cobrimento mais 0,5 cm: aumente d'.")); }
    }
    avisos.push("Estacas não recebe fck nem fyk: a verificação do fuste usa a Tabela 4 da NBR 6122:2022.".into());
    json!({ "erros": [], "linhas": linhas, "avisos": avisos })
}
