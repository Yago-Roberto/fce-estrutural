//! Empuxo de terra (id `emp`, grupo Empuxo). Rankine/Coulomb, estados ativo, repouso e passivo,
//! com verificação opcional de muro (tombamento, deslizamento, terço central e tensão na base) e a armadura do muro em L.
use super::fundacao::{self, tom};
use super::sapatas::fp;
use super::{base_normativa, erros, fm, jb, jlista, jn, js, jtem, memoria, opcao_aco, opcoes_fck, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use serde_json::{json, Value};

pub struct Empuxo;

impl Modulo for Empuxo {
    fn id(&self) -> &'static str { "emp" }
    fn titulo(&self) -> &'static str { "Empuxo de terra" }
    fn grupo(&self) -> &'static str { "Empuxo" }

    fn formulario(&self, kgf: bool) -> Formulario {
        let coul = |c: Campo| c.se("teoria", "coulomb").se_nao("estado", "repouso");
        let muro = |c: Campo| c.se("muroOn", "1");
        let mut arm = vec![
            marca("estrOn", "Calcular a armadura do muro em L", false),
            lista("fck", "Concreto", opcoes_fck(kgf), "30"),
            lista("fyk", "Aço", vec![opcao_aco("CA-50", 500, kgf), opcao_aco("CA-60", 600, kgf), opcao_aco("CA-25", 250, kgf)], "500"),
            fundacao::caa(), num("cob", "Cobrimento", Some("cm"), "4,0"), num("dia", "Ø principal", Some("mm"), "12,5"), num("esp", "Espaçamento", Some("cm"), "15"),
            num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"), num("trecho", "Trecho de muro", Some("m"), "3,00"),
        ];
        arm.extend(fundacao::combinacao());
        let arm = arm.into_iter().enumerate().map(|(k, c)| if k == 0 { c } else { c.se("estrOn", "1") }).collect();
        Formulario { secoes: vec![
            secao("Empuxo", vec![
                alterna("teoria", vec![op("rankine", "Rankine"), op("coulomb", "Coulomb")], "rankine"),
                alterna("estado", vec![op("ativo", "Ativo"), op("repouso", "Repouso"), op("passivo", "Passivo")], "ativo"),
                coul(num_opc("delta", "Atrito solo-muro δ", Some("°"), "2/3·φ")), coul(num("alpha", "Paramento α", Some("°"), "90")),
            ], "Coulomb: α = 90° é parede vertical; δ em branco usa 2/3·φ (Terzaghi, 1943)."),
            secao("Muro e solo", vec![
                num("H", "Altura H", Some("m"), "4,0"), num("q", "Sobrecarga q", Some("kPa"), "20"),
                num("gamma", "Peso natural γ", Some("kN/m³"), "18"), num("gammaSat", "Peso saturado", Some("kN/m³"), "20"),
                num("phi", "Ângulo φ", Some("°"), "30"), num("c", "Coesão c", Some("kPa"), "0"),
                num("beta", "Inclinação β", Some("°"), "0"), num_opc("zNA", "Nível da água", Some("m"), "sem água"),
            ], "O nível da água é a profundidade a partir do topo do muro; em branco, não há água."),
            secao("Estabilidade", vec![
                marca("muroOn", "Verificar tombamento, deslizamento e base", false),
                muro(alterna("tipoMuro", vec![op("gravidade", "Gravidade"), op("L", "Flexão em L")], "gravidade")),
                muro(num("B", "Base B", Some("m"), "2,20")), muro(num("bTopo", "Topo ou fuste", Some("m"), "0,45")),
                muro(num("hBase", "Altura da sapata", Some("m"), "0,40")).se("tipoMuro", "L"), muro(num("ponta", "Ponta à frente", Some("m"), "0")).se("tipoMuro", "L"),
                muro(alterna("face", vec![op("solo", "Reto no solo"), op("pe", "Reto no pé")], "solo")).se("tipoMuro", "gravidade"),
            ], "NBR 11682:2009, Tabela 4 e 7.3.3.1: tombamento com FS ≥ 2,0, deslizamento com FS ≥ 1,5 e resultante no terço central, |e| ≤ B/6. O muro de gravidade tem uma face vertical: a do lado do solo ou a do lado do pé."),
            secao_fechada("Base e água no pé", vec![
                num("sigAdm", "Tensão admissível", Some("kPa"), "150"), num_opc("deltaB", "Atrito na base δb", Some("°"), "2/3·φ"),
                num("gConc", "Peso do concreto", Some("kN/m³"), "25"), num("hAguaPe", "Água no pé", Some("m"), "0"),
                marca("subpressao", "Considerar subpressão na base (quando há N.A. ou água no pé)", true),
            ], "Tensão admissível 0 ou em branco: não verifica. A água no pé é medida acima da base.").com_resumo(|v| if vazio(v, "sigAdm") || v.num("sigAdm") == 0.0 { "tensão não verificada".into() } else { super::com_unidade(v, "sigAdm", "kPa") }).se("muroOn", "1"),
            secao_fechada("Armadura do muro em L", arm, "A mesma barra vale para o fuste e as duas faces da sapata. O trecho é o comprimento de muro do quantitativo.")
                .com_resumo(|v| if v.marcado("estrOn") { super::materiais(v) } else { "não calcular".into() }).se("muroOn", "1").se("tipoMuro", "L"),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular(v) }
}

fn entrada(v: &Valores) -> Value {
    let o = |id: &str, d: f64| if vazio(v, id) { d } else { v.num(id) };
    let gamma = v.num("gamma");
    let (gg, gq, _) = fundacao::coef(v);
    json!({
        "teoria": v.txt("teoria"), "estado": v.txt("estado"), "alpha": o("alpha", 90.0),
        "delta": if vazio(v, "delta") { json!("") } else { json!(v.num("delta")) },
        "H": v.num("H"), "q": o("q", 0.0), "gamma": gamma, "gammaSat": if vazio(v, "gammaSat") { gamma } else { v.num("gammaSat") },
        "phi": v.num("phi"), "c": o("c", 0.0), "beta": o("beta", 0.0),
        "zNA": if vazio(v, "zNA") { Value::Null } else { json!(v.num("zNA")) },
        "muroOn": v.marcado("muroOn"), "tipoMuro": v.txt("tipoMuro"), "face": v.txt("face"), "B": v.num("B"), "bTopo": v.num("bTopo"), "ponta": o("ponta", 0.0), "hBase": v.num("hBase"),
        "gConc": o("gConc", 25.0), "deltaB": if vazio(v, "deltaB") { Value::Null } else { json!(v.num("deltaB")) }, "sigAdm": o("sigAdm", 0.0),
        "subpressao": v.marcado("subpressao"), "hAguaPe": o("hAguaPe", 0.0),
        "estrOn": v.marcado("estrOn"), "fck": v.num("fck"), "fyk": v.num("fyk"), "gc": v.num("gc"), "gs": v.num("gs"), "gg": gg, "gq": gq,
        "caa": v.num("caa"), "cob": v.num("cob"), "dia": v.num("dia"), "esp": v.num("esp"), "trecho": v.num("trecho"),
    })
}

/// Casos antigos: o fuste do muro em L tinha campo próprio, e δb zero valia o mesmo que vazio.
pub fn ajustar_caso(o: &mut Value) {
    if o.get("face").is_some() { return; }
    if js(o, "tipoMuro") == "L" { if let Some(b) = o.get("bFuste").cloned() { o["bTopo"] = b; } }
    if js(o, "deltaB").trim() == "0" { o["deltaB"] = json!(""); }
}

fn calcular(v: &Valores) -> Resultado {
    let p = entrada(v);
    let a = match fce_core::api::chamar("VigaEmpuxo.analisar", std::slice::from_ref(&p)) { Ok(r) => r, Err(e) => return erros(&[e]) };
    if jtem(&a, "erro") {
        let onde = match js(&a, "onde").as_str() { "muro" => "Dados do muro", "armadura" => "Dados da armadura", _ => return erros(&lista_erros(&a)) };
        return Resultado {
            blocos: vec![Bloco::Status { chips: vec![chip(Tom::Ruim, onde)], texto: js(&a, "erro") }, Bloco::Checks(lista_erros(&a).into_iter().map(|e| check(Tom::Ruim, e)).collect())],
            recusado: true, ..Default::default()
        };
    }
    let r = a["emp"].clone();
    let m = Some(a["muro"].clone()).filter(|m| m.is_object() && !jb(m, "pendente"));
    let est = Some(a["est"].clone()).filter(|e| js(e, "tipo") == "L");
    let mut blocos: Vec<Bloco> = Vec::new();
    let status = js(&a, "status");
    // estabilidade: o que a NBR 11682 pede do muro
    let mut estab: Vec<Value> = Vec::new();
    if let Some(mm) = &m {
        let mut v = |nome: &str, item: &str, valor: f64, limite: f64, un: &str, sentido: &str, ok: &str| estab.push(json!({ "nome": nome, "item": item, "valor": valor, "limite": limite, "unid": un, "sentido": sentido, "ok": jb(mm, ok) }));
        v("Tombamento", "NBR 11682:2009, Tabela 4", jn(mm, "FStomb"), 2.0, "", ">=", "tombOk");
        v("Deslizamento", "NBR 11682:2009, Tabela 4", jn(mm, "FSdesl"), 1.5, "", ">=", "deslOk");
        v("Excentricidade", "terço central, 7.3.3.1", jn(mm, "e").abs(), jn(mm, "eLim"), "m", "<=", "tercoOk");
        if jn(mm, "sigAdm") > 0.0 { v("Tensão no solo", "tensão admissível informada", jn(mm, "sigMax"), jn(mm, "sigAdm"), "kPa", "<=", "capOk"); }
    }
    let todas: Vec<Value> = estab.iter().chain(est.iter().flat_map(|e| e["verifs"].as_array().into_iter().flatten())).cloned().collect();
    let falhas = todas.iter().filter(|x| x["ok"] == false && !jb(x, "pendente")).count();
    let texto = match falhas {
        _ if todas.is_empty() => "Só o empuxo. Para conferir o muro, marque a verificação em Estabilidade.".to_string(),
        0 => format!("As {} verificações passam.", todas.len()), 1 => "Uma verificação não passa.".into(), n => format!("{n} verificações não passam."),
    };
    blocos.push(Bloco::Status { chips: vec![chip(tom(&status), if status == "Revisar" { "Não atende" } else { &status })], texto });
    let tem_ev = jn(&r, "Ev").abs() > 1e-9;
    let k = match js(&r, "estado").as_str() { "ativo" => "Coeficiente Ka", "repouso" => "Coeficiente K0", "passivo" => "Coeficiente Kp", _ => "Coeficiente K" };
    let mut ks = vec![kpi(k, fm(jn(&r, "K"), 3), None, ""), kpi(if tem_ev { "Empuxo horizontal" } else { "Empuxo total" }, fm(jn(&r, "Eh"), 1), Some("kN/m"), "")];
    if tem_ev { ks.push(kpi(if jn(&r, "Ev") < 0.0 { "Empuxo vertical, para cima" } else { "Empuxo vertical" }, fm(jn(&r, "Ev").abs(), 1), Some("kN/m"), "")); }
    if jb(&r, "temNA") { ks.push(kpi("Parcela da água", fm(jn(&r, "Ew"), 1), Some("kN/m"), "")); }
    ks.push(kpi("Momento na base", fm(jn(&r, "Mbase"), 1), Some("kN·m/m"), ""));
    ks.push(kpi("Ponto de aplicação", fm(jn(&r, "yRes"), 2), Some("m"), ""));
    blocos.push(Bloco::Kpis(ks));

    let mut ck: Vec<Check> = Vec::new();
    for a in jlista(&r, "avisos") { ck.push(check(Tom::Aviso, a)); }
    for t in jlista(&a, "pendencias") { ck.push(check(Tom::Aviso, t)); }
    if jn(&r, "q") < 20.0 - 1e-9 {
        ck.push(check(Tom::Aviso, format!("Sobrecarga q = {} kPa < 20 kPa: é a sobrecarga acidental mínima da NBR 11682:2009 (7.3.3). Um valor menor precisa de justificativa.", fm(jn(&r, "q"), 1))));
    }
    if let Some(mm) = &m {
        if jn(mm, "U") > 0.0 || jn(mm, "Efw") > 0.0 {
            ck.push(check(Tom::Aviso, format!("Água considerada: subpressão U = {} kN/m (a {} m do pé){}. W efetivo = W − U.", fm(jn(mm, "U"), 1), fm(jn(mm, "xU"), 2),
                if jn(mm, "Efw") > 0.0 { format!(" e empuxo da água do lado do pé = {} kN/m", fm(jn(mm, "Efw"), 1)) } else { String::new() })));
        }
        if jn(mm, "dh") > 0.0 {
            ck.push(check(Tom::Info, format!("Terrapleno inclinado: o empuxo do muro é o do plano no fim do talão, com {} m de altura, e vale {} kN/m na horizontal.", fm(jn(mm, "H") + jn(mm, "dh"), 2), fm(jn(mm, "Eh"), 1))));
        }
        if mm["com"].is_object() {
            ck.push(check(Tom::Info, format!("A sobrecarga sobre o talão ({} kN/m) não conta a favor no tombamento nem no deslizamento; a tensão no solo é a pior das situações, com e sem ela.", fm(jn(mm, "qTalao"), 1))));
        }
        if jb(mm, "flutua") { ck.push(check(Tom::Ruim, "A subpressão iguala ou supera o peso do muro: há flutuação.")); }
    }
    if !ck.is_empty() { blocos.push(Bloco::Checks(ck)); }
    blocos.push(Bloco::Figura(Figura { svg: fig_empuxo(&r, m.as_ref()), legenda: "Pressões horizontais do solo, da sobrecarga e da água, com a resultante no ponto de aplicação.".into() }));
    if !estab.is_empty() {
        blocos.push(Bloco::Titulo("Estabilidade do muro".into()));
        blocos.push(super::tabela_verificacoes(&estab, v.kgf, |_, un| if un == "m" { 3 } else if un == "kPa" { 1 } else { 2 }));
    }

    if let Some(e) = &est { blocos.extend(blocos_armadura(e, jn(&p, "trecho"), v.kgf)); }

    let mut mem = vec![
        "=== CÁLCULO ===".to_string(),
        format!("Teoria: {} · Estado: {}", if js(&r, "teoria") == "coulomb" { format!("Coulomb (α={}°, δ={}°)", fm(jn(&r, "alpha"), 1), fm(jn(&r, "delta"), 1)) } else { "Rankine".to_string() }, js(&r, "estado")),
        format!("Coeficiente K = {} (Ka={} · K0={} · Kp={})", fm(jn(&r, "K"), 4), fm(jn(&r, "ka"), 4), fm(jn(&r, "k0"), 4), fm(jn(&r, "kp"), 4)),
        format!("Empuxo horizontal Eh = {} kN/m{}", fm(jn(&r, "Eh"), 2),
            if tem_ev { format!(" · Vertical Ev = {} kN/m{} · Resultante E = {} kN/m", fm(jn(&r, "Ev").abs(), 2), if jn(&r, "Ev") < 0.0 { " (para cima)" } else { "" }, fm(jn(&r, "Etot"), 2)) } else { String::new() }),
        format!("Momento na base = {} kN·m/m · Ponto de aplicação y = {} m", fm(jn(&r, "Mbase"), 2), fm(jn(&r, "yRes"), 2)),
    ];
    if let Some(mm) = &m {
        mem.push(format!("Estabilidade (FS da NBR 11682:2009, Tabela 4): W_tot = {} kN/m{} · Mest = {} kN·m/m", fm(jn(mm, "Wtot"), 1),
            if jn(mm, "U") > 0.0 { format!(" · U = {} kN/m · W_ef = {} kN/m", fm(jn(mm, "U"), 1), fm(jn(mm, "Wef"), 1)) } else { String::new() }, fm(jn(mm, "Mest"), 1)));
        mem.push(format!("FStomb = {} (≥ 2,00) · FSdesl = {} (≥ 1,50) · e = {} m (|e| ≤ {} m)", fm(jn(mm, "FStomb"), 2), fm(jn(mm, "FSdesl"), 2), fm(jn(mm, "e"), 3), fm(jn(mm, "eLim"), 3)));
        mem.push(format!("Tensões na base: σmáx = {} kPa · σmín = {} kPa", fm(jn(mm, "sigMax"), 1), fm(jn(mm, "sigMin"), 1)));
    }
    if let Some(e) = &est {
        let (f, g) = (|k: &str, c: usize| fm(jn(e, k), c), |s: &str, k: &str, c: usize| fm(jn(&e[s], k), c));
        mem.push(format!("Fuste: Mk = {} kN·m/m, Md = {} kN·m/m, Vd = {} kN/m · d = {} cm · x/d = {} · As = {} cm²/m, mínima {} cm²/m · VRd1 = {} kN/m", f("Mfuste", 2), f("MdFuste", 2), f("VdFuste", 1), g("secFuste", "d", 1), g("secFuste", "xi", 3), g("secFuste", "asCalc", 2), g("secFuste", "asMin", 2), g("corFuste", "VRd1", 1)));
        mem.push(format!("Sapata: M superior = {} kN·m/m, M inferior = {} kN·m/m (característicos, γf = {}) · As superior = {} cm²/m{} · Vd = {} kN/m, VRd1 = {} kN/m", f("Msup", 2), f("Minf", 2), f("gf", 2), g("secSup", "asCalc", 2),
            if e["secInf"].is_object() { format!(", inferior = {} cm²/m", g("secInf", "asCalc", 2)) } else { String::new() }, fm(jn(e, "gf") * jn(e, "Vbase"), 1), g("corBase", "VRd1", 1)));
        for x in e["verifs"].as_array().into_iter().flatten() {
            mem.push(format!("  {}: {} {} {} {} {}, {}", js(x, "nome"), fm(jn(x, "valor"), 2), js(x, "unid"), if js(x, "tipo") == "min" { "≥" } else { "≤" }, fm(jn(x, "limite"), 2), js(x, "unid"), if jb(x, "ok") { "atende" } else if jb(x, "pendente") { "conferir" } else { "não atende" }));
        }
        mem.push(format!("Situação: {status}"));
    }
    let nota_base = ["Esforços por metro de comprimento de muro (kN/m e kN·m/m). Os fatores de segurança do muro são os da NBR 11682:2009, Tabela 4."];
    let usos = super::usos(&todas, |n| [("Tombamento", "Tombamento"), ("Deslizamento", "Deslizamento"), ("Excentricidade", "Excentricidade"), ("Tensão no solo", "Tensão no solo"), ("Armadura", "Flexão"), ("Cortante", "Cortante"),
        ("Ancoragem", "Ancoragem"), ("Cobrimento", "Cobrimento")].iter().find(|(a, _)| n.starts_with(a)).map(|x| x.1));
    Resultado { blocos, usos, memoria: memoria("emp", &mem), base: base_normativa("empuxo", &nota_base, None), json: a, entrada: p, ..Default::default() }
}

/// Verificações, armadura por seção e quantitativo do muro em L.
fn blocos_armadura(e: &Value, trecho: f64, kgf: bool) -> Vec<Bloco> {
    let un = |v: f64, u: &str| crate::unid::converter_texto(&format!("{} {u}", fm(v, 2)), kgf);
    let lista = |k: &str| e[k].as_array().cloned().unwrap_or_default();
    let mut b = vec![Bloco::Titulo("Armadura do muro em L, por metro".into()), super::tabela_verificacoes(&lista("verifs"), kgf, |_, _| 2)];
    b.push(Bloco::Tabela(Tabela {
        cab: vec![col("Seção", None, false), col("Md", None, true), col("As calc (cm²/m)", None, true), col("As mín (cm²/m)", None, true), col("As adotada (cm²/m)", None, true)],
        linhas: [("Fuste, na face da sapata", "secFuste"), ("Sapata, face superior", "secSup"), ("Sapata, face inferior", "secInf")].iter().filter(|(_, k)| e[*k].is_object()).map(|(n, k)| {
            let x = &e[*k];
            vec![n.to_string(), un(jn(x, "Md"), "kN·m/m"), fm(jn(x, "asCalc"), 2), fm(jn(x, "asMin"), 2), format!("**{}", fm(jn(e, "asProv"), 2))]
        }).collect(),
    }));
    let mut lin: Vec<Vec<String>> = lista("posicoes").iter().map(|x| vec![format!("{} · {}", js(x, "pos"), js(x, "nome")), format!("{} {} c/{} cm", fm(jn(x, "n"), 0), fp(jn(x, "phi")), fm(jn(x, "s"), 1).trim_end_matches(",0")), fm(jn(x, "comp"), 0), fm(jn(x, "massa"), 1)]).collect();
    lin.push(vec!["Aço".into(), String::new(), String::new(), format!("**{}", fm(jn(e, "pesoAco"), 1))]);
    b.push(Bloco::Titulo(format!("Quantitativo do trecho de {} m", fm(trecho, 2))));
    b.push(Bloco::Tabela(Tabela { cab: vec![col("Posição", None, false), col("Barras", None, false), col("Comprimento (cm)", None, true), col("Massa (kg)", None, true)], linhas: lin }));
    b.push(Bloco::Nota(format!("Com 10 % de perdas, {} kg. Concreto {} m³.", fm(jn(e, "pesoAcoPerdas"), 1), fm(jn(e, "volConc"), 2))));
    b
}

fn lista_erros(r: &Value) -> Vec<String> {
    let l = jlista(r, "erros");
    if l.is_empty() { vec![js(r, "erro")] } else { l }
}

/// Diagrama de pressões com o muro (se verificado) e a resultante.
fn fig_empuxo(r: &Value, m: Option<&Value>) -> String {
    let (w, hv, y0, y1, xm) = (500.0, 226.0, 24.0, 190.0, 160.0);
    let h = jn(r, "H");
    let (p0, p_na, p_h, pw) = (jn(r, "p0"), jn(r, "pNA"), jn(r, "pH"), jn(r, "pw"));
    let pmax = 1.0_f64.max(p_h + pw);
    let x = |p: f64| xm + 240.0 * p / pmax;
    let y = |z: f64| y0 + (y1 - y0) * z / h;
    let sc = (y1 - y0) / h;
    let z_na = jn(r, "zNA");
    let pts = format!("{xm},{y0} {:.1},{y0} {:.1},{:.1} {:.1},{y1} {xm},{y1}", x(p0), x(p_na), y(z_na), x(p_h + pw));
    let mut s = format!("<svg viewBox=\"0 0 {w} {hv}\" width=\"{w}\">");
    s += &format!("<polygon points=\"{pts}\" style=\"fill:var(--accent-soft);stroke:var(--accent);stroke-width:1.5\"/>");
    match m {
        Some(mm) if !jtem(mm, "erro") => {
            let bpx = (jn(mm, "bTopo") * sc).max(6.0);
            let bb = (jn(mm, "B") * sc).min(130.0);
            if js(mm, "tipo") == "gravidade" && js(mm, "face") == "pe" {
                s += &format!("<polygon points=\"{:.1},{y0} {:.1},{y0} {xm},{y1} {:.1},{y1}\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.5\"/>", xm - bb, xm - bb + bpx, xm - bb);
            } else if js(mm, "tipo") == "gravidade" {
                s += &format!("<polygon points=\"{:.1},{y0} {xm},{y0} {xm},{y1} {:.1},{y1}\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.5\"/>", xm - bpx, xm - bb);
            } else {
                let hpx = (jn(mm, "hBase") * sc).max(8.0);
                let (xt, yt) = (xm - bb, y1 - hpx);
                let k = bb / jn(mm, "B");
                let xa = xt + jn(mm, "ponta") * k;
                let xb = xa + (jn(mm, "bTopo") * k).max(6.0);
                s += &format!("<polygon points=\"{xa:.1},{y0} {xb:.1},{y0} {xb:.1},{yt:.1} {xm},{yt:.1} {xm},{y1} {xt:.1},{y1} {xt:.1},{yt:.1} {xa:.1},{yt:.1}\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.5\"/>");
            }
            s += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">B = {} m</text>", xm - bb / 2.0, y1 + 16.0, fm(jn(mm, "B"), 2));
        }
        _ => {
            s += &format!("<rect x=\"{}\" y=\"{y0}\" width=\"16\" height=\"{}\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.5\"/>", xm - 16.0, y1 - y0);
        }
    }
    if jb(r, "temNA") {
        s += &format!("<line x1=\"{xm}\" x2=\"{}\" y1=\"{:.1}\" y2=\"{:.1}\" style=\"stroke:var(--accent);stroke-dasharray:4 3\"/>", xm + 250.0, y(z_na), y(z_na));
        s += &format!("<text class=\"dt\" x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">N.A.</text>", xm + 248.0, y(z_na) - 4.0);
    }
    s += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"start\">{} kPa</text>", x(p0) + 6.0, y0 + 4.0, fm(p0, 1));
    s += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"start\">{} kPa</text>", x(p_h + pw) + 6.0, y1 + 4.0, fm(p_h + pw, 1));
    let yr = y1 - (y1 - y0) * jn(r, "yRes") / h;
    s += &format!("<line x1=\"{}\" x2=\"{}\" y1=\"{yr:.1}\" y2=\"{yr:.1}\" style=\"stroke:var(--bad);stroke-width:2\"/>", xm + 85.0, xm + 4.0);
    // o valor fica fora do diagrama, na altura da resultante
    let z = h - jn(r, "yRes");
    let p = if jb(r, "temNA") && z > z_na { p_na + (p_h + pw - p_na) * (z - z_na) / (h - z_na).max(1e-9) } else { p0 + (p_na - p0) * z / if jb(r, "temNA") { z_na.max(1e-9) } else { h } };
    s += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\" style=\"fill:var(--bad)\">E = {} kN/m</text>", x(p.max(0.0)) + 8.0, yr + 4.0, fm(jn(r, "Etot"), 1));
    s + "</svg>"
}
