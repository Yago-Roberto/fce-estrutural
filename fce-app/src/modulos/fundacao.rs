//! O que Sapatas, Blocos e Estacas têm em comum na tela: combinação, ligações entre módulos e materiais comuns.
//! As contas estão em `fce_core::fundacoes`.
use super::{js, vazio};
use crate::formulario::*;
use fce_core::fundacoes as fu;
use serde_json::{json, Value};

pub const CAA: [(&str, &str); 4] = [("1", "I"), ("2", "II"), ("3", "III"), ("4", "IV")];
pub fn caa() -> Campo { lista("caa", "Classe de agressividade", CAA.iter().map(|c| op(c.0, c.1)).collect(), "2") }

/// Lista de combinações e, só na personalizada, γg e γq.
pub fn combinacao() -> Vec<Campo> {
    vec![
        lista("comb", "Combinação", vec![op("agrupada", "Normal: 1,40 e 1,40 (NBR 6118)"), op("agrupada8681", "Normal: 1,35 e 1,50 (NBR 8681)"), op("separada", "Ações separadas: 1,50 e 1,50"),
            op("especial", "Especial ou de construção"), op("excepcional", "Excepcional"), op("custom", "Definir os coeficientes")], "agrupada"),
        num("gg", "γg (permanente)", None, "1,4").se("comb", "custom"), num("gq", "γq (variável)", None, "1,4").se("comb", "custom"),
    ]
}
pub const DICA_COMB: &str = "Na combinação especial a Tabela 12.1 permite γc = 1,20 e γs = 1,15; na excepcional, 1,20 e 1,00. O programa não troca γc e γs sozinho: ajuste se for o caso.";

/// γg, γq e γg favorável da combinação escolhida.
pub fn coef(v: &Valores) -> (f64, f64, f64) {
    match fu::combinacoes().iter().find(|c| c.0 == v.txt("comb")) { Some(c) => (c.1, c.2, 1.0), None => (v.num("gg"), v.num("gq"), if vazio(v, "gfav") { 1.0 } else { v.num("gfav") }) }
}

/// Situação do módulo e o tom correspondente.
pub fn tom(status: &str) -> crate::doc::Tom {
    match status { "Atende" | "Calculado" => crate::doc::Tom::Ok, "Pendente" => crate::doc::Tom::Aviso, _ => crate::doc::Tom::Ruim }
}

fn aplicar(v: &mut Valores, o: &Value) {
    for (k, x) in o.as_object().into_iter().flatten() { if let Some(t) = x.as_str() { v.definir_int(k, t); } }
}
fn recusa(o: &Value) -> Result<(), String> { match o["erro"].as_str() { Some(e) => Err(e.into()), None => Ok(()) } }
fn n(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(0.0) }

/// Pilar → sapata (`sap`) ou bloco (`blo`): ações na base do lance de baixo. `e` e `r` são a entrada e o resultado de Pilares.
pub fn do_pilar(e: &Value, r: &Value, alvo: &str, destino: &mut Valores) -> Result<String, String> {
    let c = fu::doPilar(e, r);
    recusa(&c)?;
    aplicar(destino, &if alvo == "sap" { fu::pilarParaSapata(&c) } else { fu::pilarParaBloco(&c) });
    let mut t = format!("Da base do lance {}: G {} kN{} e Q {} kN, com os momentos e a combinação do pilar.", js(&c, "nome"), fu::br(n(&c, "Ng")), if n(&c, "pp") > 0.0 { format!(" (com {} kN de peso próprio do lance)", fu::br(n(&c, "pp"))) } else { String::new() }, fu::br(n(&c, "Nq")));
    if n(&c, "pp") > 0.0 && e["lances"].as_array().map_or(0, |a| a.len()) > 1 { t += " Confira se a normal do lance de baixo já traz o peso dos lances de cima."; }
    if c["circular"] == json!(true) { t += " Pilar circular: entrou o quadrado de mesma área."; }
    if n(&c, "Hx") != 0.0 || n(&c, "Hy") != 0.0 { t += if alvo == "sap" { " O cortante entrou só no deslizamento." } else { " O cortante entrou como força no topo do bloco." }; }
    if alvo == "blo" {
        // uma ou duas estacas não têm braço para o momento fora da linha delas
        let (x, y) = (["Mxg", "Mxq", "Hy"].iter().any(|k| n(&c, k) != 0.0), ["Myg", "Myq", "Hx"].iter().any(|k| n(&c, k) != 0.0));
        let em_x = destino.txt("giro") != "90";
        if destino.txt("modo") == "1" && (x || y) { t += " Uma estaca não absorve momento: use mais estacas ou vigas de travamento."; }
        if destino.txt("modo") == "2" && (if em_x { x } else { y }) { t += &format!(" Duas estacas nessa posição não têm braço para o momento em torno de {}: gire o arranjo ou use 3 ou mais estacas.", if em_x { "x" } else { "y" }); }
    }
    Ok(crate::unid::converter_texto(&t, destino.kgf))
}

/// Estaca → bloco: carga admissível na ponta de referência e diâmetro. `linha` é a da ponta escolhida.
pub fn da_estaca(est: &Valores, linha: &Value, blo: &mut Valores) -> Result<String, String> {
    let c = fu::estacaParaBloco(&json!({ "adot": linha["adot"], "forma": est.txt("forma"), "d": est.num("d") }));
    recusa(&c)?;
    aplicar(blo, &c);
    let t = format!("Da estaca com ponta em {} m: carga admissível {} kN{}", fu::br(n(linha, "z")), js(&c, "Padm"),
        match c["phi"].as_str() { Some(d) => format!(" e diâmetro {d} cm."), None => ". A seção não é circular: o diâmetro do bloco não mudou, confira.".into() });
    Ok(crate::unid::converter_texto(&t, blo.kgf))
}

/// Bloco → estaca: a maior reação característica vira a carga por estaca.
pub fn do_bloco(json: &Value, est: &mut Valores) -> Result<String, String> {
    let c = fu::blocoParaEstaca(json);
    recusa(&c)?;
    aplicar(est, &c);
    Ok(crate::unid::converter_texto(&format!("Do bloco de {} estaca(s): maior reação característica de {} kN, usada como carga por estaca.", n(json, "n"), fu::br(n(json, "Rmax"))), est.kgf))
}

/// Plano de materiais comuns a partir de `origem` (`sap` ou `blo`), com os valores dos três módulos.
pub fn plano(origem: &str, sap: &Valores, blo: &Valores, est: &Valores) -> Value {
    let o = if origem == "blo" { blo } else { sap };
    let caa = o.num("caa");
    let min = fce_core::nucleo::cobrimento("solo", &json!(caa), false)["cnom"].as_f64().map_or(4.0, |c| c / 10.0);
    let c = if origem == "blo" { blo.num("c") } else { blo.num("c").max(min) };
    let e = |v: &Valores, ks: &[&str]| Value::Object(ks.iter().map(|k| (k.to_string(), json!(v.txt(k)))).collect());
    fu::planoMateriais(&json!({ "fck": o.num("fck"), "fyk": o.num("fyk"), "caa": caa, "c": c }),
        &json!({ "sapatas": e(sap, &["fck", "fyk", "caa", "dl"]), "blocos": e(blo, &["fck", "fyk", "caa", "c", "dl"]), "estacas": e(est, &["caa"]) }))
}
/// Texto do plano, para mostrar antes de aplicar.
pub fn plano_texto(p: &Value) -> String {
    let avisos: Vec<String> = super::jlista(p, "avisos");
    let nome = |m: &str| match m { "sapatas" => "Sapatas", "blocos" => "Blocos", _ => "Estacas" };
    let l: Vec<String> = p["linhas"].as_array().into_iter().flatten().map(|x| format!("{}: {} de {} para {}", nome(&js(x, "modulo")), js(x, "campo"), js(x, "de"), js(x, "para"))).collect();
    let corpo = if l.is_empty() { "Os três módulos já usam estes materiais.".to_string() } else { l.join("\n") };
    format!("{corpo}\n\n{}", avisos.join("\n"))
}
/// Aplica as linhas do plano que são do módulo `m` (`sapatas`, `blocos` ou `estacas`).
pub fn aplicar_plano(p: &Value, m: &str, v: &mut Valores) {
    for x in p["linhas"].as_array().into_iter().flatten().filter(|x| js(x, "modulo") == m) { v.definir_int(&js(x, "chave"), &js(x, "para")); }
}

fn renomear(o: &mut Value, pares: &[(&str, &str)]) { for (de, para) in pares { if let Some(x) = o.get(*de).cloned() { o[*para] = x; } } }
/// Casos antigos: Nk vira permanente, γf vale para as duas parcelas e os momentos do bloco trocam de eixo.
pub fn ajustar_caso(id: &str, o: &mut Value) {
    if id == "est" {
        if let Some(r) = o.get("rpRl").and_then(|x| x.as_str()).map(str::to_string) {
            let auto = fce_core::estacas::tipoPorCod(js(o, "tipo").parse().unwrap_or(3.0)).is_none_or(|t| t.rpRl);
            o["rpRl"] = json!(match r.as_str() { "sim" | "1" => "1", "auto" if auto => "1", _ => "0" });
        }
        return;
    }
    if o.get("Nk").is_none() || o.get("Ngk").is_some() { return; }
    renomear(o, &[("Nk", "Ngk"), ("gf", "gg"), ("gf", "gq")]);
    if id == "sap" { renomear(o, &[("MA", "MAg"), ("MB", "MBg")]); o["confMaj"] = json!("0"); }
    else { renomear(o, &[("My", "Mxg"), ("Mx", "Myg")]); o["eexec"] = json!("0"); o["travado"] = json!("0"); }
    o["Nqk"] = json!("0"); o["comb"] = json!("custom"); o["caa"] = json!("3");
}
