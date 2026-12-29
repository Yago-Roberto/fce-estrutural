//! Laje · Lajes maciças (NBR 6118).
use super::{base_normativa, erros, erros_do_motor, fm, jb, jlista, jn, js, jtem, memoria, opcoes_fck, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use serde_json::{json, Map, Value};

pub struct Lajes;

pub const NOMES: [&str; 4] = ["esq", "dir", "inf", "sup"];
pub const FAIXAS: [&str; 10] = ["pos_x", "pos_y", "neg_esq", "neg_dir", "neg_inf", "neg_sup", "negb_esq", "negb_dir", "negb_inf", "negb_sup"];
const BITOLAS: [&str; 6] = ["5", "6.3", "8", "10", "12.5", "16"];

fn rot(n: &str) -> &'static str { match n { "esq" => "esquerda", "dir" => "direita", "inf" => "inferior", _ => "superior" } }
fn rotc(n: &str) -> &'static str { match n { "esq" => "Esquerda (x = 0)", "dir" => "Direita (x = Lx)", "inf" => "Inferior (y = 0)", _ => "Superior (y = Ly)" } }
fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
fn tipo_rot(t: &str) -> &'static str { match t { "SS" => "apoiada nas duas pontas", "EA" => "engastada em uma ponta", _ => "engastada nas duas pontas" } }
fn fp(p: f64) -> String { format!("{}", (p * 10.0).round() / 10.0).replace('.', ",") }
pub(crate) fn nome_faixa(n: &str) -> String {
    if let Some((k, f)) = fce_core::lajes::ref_abertura(n) {
        return match f.split_once('_') { Some(("pos", d)) => format!("Reforço da abertura {k} · embaixo, em {d}"), Some((_, b)) => format!("Reforço da abertura {k} · em cima, borda {}", rot(b)), None => n.into() };
    }
    match n {
        "pos_x" => "Positiva em x (vão Lx)".into(),
        "pos_y" => "Positiva em y (vão Ly)".into(),
        _ => match n.strip_prefix("negb_") { Some(b) => format!("Mínima de borda · {}", rot(b)), None => format!("Negativa · borda {}", rot(&n[4..])) },
    }
}
/// Nome da faixa na tabela de armaduras, que já diz do que se trata.
fn nome_tabela(n: &str) -> String {
    match n { "pos_x" => "Positiva em x".into(), "pos_y" => "Positiva em y".into(), _ if fce_core::lajes::ref_abertura(n).is_some() => nome_faixa(n), _ => match n.strip_prefix("negb_") { Some(b) => format!("Mínima, {}", rot(b)), None => format!("Negativa, {}", rot(&n[4..])) } }
}
fn nome_curto(n: &str) -> String {
    let ab = |b: &str| match b { "esq" => "esq.", "dir" => "dir.", "inf" => "inf.", _ => "sup." };
    match n { "pos_x" => "Pos. x".into(), "pos_y" => "Pos. y".into(), _ => match n.strip_prefix("negb_") { Some(b) => format!("Borda {}", ab(b)), None => format!("Neg. {}", ab(&n[4..])) } }
}
/// Coeficientes (γ do peso próprio, da permanente e da variável) da combinação escolhida; `None` = personalizada.
fn gamas(comb: &str) -> Option<(f64, f64, f64)> {
    let c = |regra: &str, tipo: &str| fce_core::nucleo::coef_agrupada(regra, tipo).map(|(g, q)| (g, g, q));
    match comb { "agrupada" => c("nbr6118", "normal"), "agrupada8681" => c("nbr8681", "normal"), "separada" => Some((1.35, 1.5, 1.5)), "especial" => c("nbr8681", "especial"), "excepcional" => c("nbr8681", "excepcional"), _ => None }
}
fn conta_pd(inp: &Value) -> String {
    let pp = jn(inp, "ppVal");
    format!("{}{} × {} kN/m² + {} × {} kN/m²", if pp > 0.0 { format!("{} × {} kN/m² + ", fm(jn(inp, "gpp"), 2), fm(pp, 2)) } else { String::new() }, fm(jn(inp, "gg"), 2), fm(jn(inp, "g") - pp, 2), fm(jn(inp, "gq"), 2), fm(jn(inp, "q"), 2))
}

/// Soma a reação da borda escolhida às cargas do vão escolhido da Viga completa. `json` é o resultado de `calcular`.
pub fn levar_para_viga(v: &Valores, json: &Value, viga: &mut Valores) -> Result<String, String> {
    let borda = v.txt("lev_borda");
    let c = fce_core::lajes::cargaNaViga(json, &json!(borda));
    if jtem(&c, "erro") { return Err("Corrija os dados da laje antes de levar a carga.".into()); }
    let n = viga.linhas("vaos");
    let i = v.txt("lev_vao").trim().parse::<usize>().unwrap_or(0);
    if i < 1 || i > n { return Err(format!("A viga tem {n} {}: escolha um vão de 1 a {n}.", if n == 1 { "vão" } else { "vãos" })); }
    for (col, k) in [(6, "g"), (7, "q")] {
        let atual = if viga.cel("vaos", i - 1, col).trim().is_empty() { 0.0 } else { viga.cel_num("vaos", i - 1, col) };
        if !atual.is_finite() { return Err(format!("A carga {k} do vão V{i} da viga não é um número.")); }
        let soma = format!("{}", ((atual + jn(&c, k)) * 1000.0).round() / 1000.0).replace('.', ",");
        let t = crate::unid::int_para_texto(&soma, "kN/m", viga.kgf);
        viga.def_cel("vaos", i - 1, col, &t);
    }
    let l = viga.cel_num("vaos", i - 1, 0);
    let dif = if (l - jn(&c, "comp")).abs() > 0.01 { format!(" Atenção: a borda tem {} m e o vão, {} m.", fm(jn(&c, "comp"), 2), fm(l, 2)) } else { String::new() };
    Ok(crate::unid::converter_texto(&format!("V{i} recebeu G {} kN/m e Q {} kN/m da borda {}.{dif}", fm(jn(&c, "g"), 2), fm(jn(&c, "q"), 2), rot(borda)), viga.kgf))
}

/// Casos antigos têm um γf único: passa para a combinação personalizada.
pub fn ajustar_caso(valores: &mut Value) {
    if let (Some(gf), true) = (valores.get("gf").cloned(), valores.get("comb").is_none()) {
        for k in ["gpp", "gg", "gq"] { valores[k] = gf.clone(); }
        valores["comb"] = json!("custom");
    }
}

fn rot_op(phi: f64, s: f64) -> String { format!("Ø{} c/{}", fp(phi), s as i64) }

impl Modulo for Lajes {
    fn id(&self) -> &'static str { "laj" }
    fn titulo(&self) -> &'static str { "Lajes" }
    fn grupo(&self) -> &'static str { "Lajes" }

    fn formulario(&self, kgf: bool) -> Formulario {
        let ut = |t: &str| crate::unid::converter_texto(t, kgf);
        let borda = |id: &str, pad: &str| lista(id, rotc(id), vec![op("A", "Apoiada"), op("E", "Engastada"), op("L", "Livre")], pad);
        let xcampo = |n: &str| num(&format!("X{n}"), &format!("X {}", rot(n)), Some("kN·m/m"), "").se("metodo", "ruptura").se("modo", "imposto").se(n, "E");
        let nacampo = |n: &str| num_opc(&format!("NA{n}"), &format!("Negativo {}", rot(n)), Some("kN·m/m"), "calculado").se(n, "E");
        let esc = |n: &str| {
            let mut ops = vec![op("auto", "Automática (★ sugerida)")];
            for b in BITOLAS { ops.push(op(b, &format!("Ø{}", b.replace('.', ",")))); }
            let mut c = lista(&format!("esc_{n}"), &nome_faixa(n), ops, "auto");
            if let Some(b) = n.strip_prefix("neg_") { c = c.se(b, "E"); }
            if let Some(b) = n.strip_prefix("negb_") { c = c.se(b, "A"); }
            c
        };
        let esc_campos: Vec<Campo> = FAIXAS.iter().map(|n| esc(n)).collect();
        Formulario { secoes: vec![
            secao("Laje", vec![num("lx", "Lx, horizontal", Some("m"), "4"), num("ly", "Ly, vertical", Some("m"), "5"), num("h", "Altura h", Some("cm"), "12"), num("c", "Cobrimento", Some("cm"), "2,5")],
                "Vãos entre eixos dos apoios. Cobrimento até a face da barra."),
            secao("Bordas", vec![borda("sup", "E"), borda("esq", "A"), borda("dir", "E"), borda("inf", "A"), num("apoio", "Largura dos apoios", Some("cm"), "20")],
                "Borda livre pede o método MEF (elementos finitos)."),
            secao_fechada("Cargas", vec![
                num("g", "Permanente g", Some("kN/m²"), "1,5"), num("q", "Variável q", Some("kN/m²"), "2"),
                marca("pp", &ut("Somar o peso próprio (25 kN/m³ × h)"), true),
            ], "g inclui revestimento, contrapiso e as paredes que não entram em \"Cargas localizadas\".").com_resumo(|v| super::par_gq(v, "g", "q", ["g", "q"], "kN/m²")),
            secao_fechada("Cargas localizadas", vec![
                grade("Cg", "Paredes e cargas", vec![
                    coluna_lista("tipo", "tipo", vec![op("PX", "Parede em x"), op("PY", "Parede em y"), op("C", "Concentrada")]), coluna("a", "comprimento em m, ou lado x em cm", None).detalhe("Comprimento (m) ou lado x (cm)"), coluna("b", "espessura ou lado y", Some("cm")).detalhe("Espessura ou lado y"),
                    coluna("x", "x", Some("m")), coluna("y", "y", Some("m")), coluna("g", "g", Some("kN")), coluna("q", "q", Some("kN")),
                ], vec![], 0, fce_core::lajes::MAX_CARGAS).linha("Carga").linha_nova_vazia(),
            ], "x e y vão dos eixos dos apoios esquerdo e inferior até o centro da carga. Na parede, g e q são por metro: espessura × altura × peso específico.").com_resumo(|v| super::contagem(v, "Cg", "nenhuma")),
            secao_fechada("Aberturas", vec![
                grade("Ab", "Aberturas na laje", vec![
                    coluna_lista("tipo", "forma", vec![op("R", "Retang."), op("C", "Circular")]), coluna("ax", "lado x ou ø", Some("cm")), coluna("ay", "lado y", Some("cm")),
                    coluna("x", "x", Some("m")), coluna("y", "y", Some("m")),
                ], vec![], 0, fce_core::lajes::MAX_ABERTURAS).linha("Abertura").linha_nova_vazia(),
            ], "x e y vão dos eixos dos apoios esquerdo e inferior até o centro da abertura. O lado y só vale na retangular.").com_resumo(|v| super::contagem(v, "Ab", "nenhuma")),
            secao_fechada("Materiais e ações", vec![
                lista("fck", "Concreto", opcoes_fck(kgf), "25"),
                lista("fyk", "Aço", vec![op("500", "CA-50"), op("600", "CA-60"), op("250", "CA-25")], "500"),
                num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"),
                lista("caa", "Agressividade", vec![op("1", "I"), op("2", "II"), op("3", "III"), op("4", "IV")], "2"), num("t0", "Início da carga", Some("meses"), "1"),
                lista("comb", "Combinação última", vec![op("agrupada", "NBR 6118: 1,40 e 1,40"), op("agrupada8681", "NBR 8681 agrupada: 1,35 e 1,50"), op("separada", "Separada: 1,35 pp, 1,50 g e 1,50 q"),
                    op("especial", "Especial ou construção: 1,25 e 1,30"), op("excepcional", "Excepcional: 1,15 e 1,00"), op("custom", "Personalizada")], "agrupada"),
                num("gpp", "γ peso próprio", None, "1,4").se("comb", "custom"), num("gg", "γg", None, "1,4").se("comb", "custom"), num("gq", "γq", None, "1,4").se("comb", "custom"),
                lista("acao", "Uso para ψ1 e ψ2", vec![op("residencial", "Residencial (0,4 e 0,3)"), op("comercial", "Comercial, público (0,6 e 0,4)"), op("biblioteca", "Depósito, garagem (0,7 e 0,6)"), op("custom", "Personalizada")], "residencial"),
                num("psi1", "ψ1, frequente", None, "0,4").se("acao", "custom"), num("psi2", "ψ2, quase perm.", None, "0,3").se("acao", "custom"),
                lista("alphaE", "Agregado (αE)", vec![op("1.2", "1,2 basalto, diabásio"), op("1", "1,0 granito, gnaisse"), op("0.9", "0,9 calcário"), op("0.8", "0,8"), op("0.7", "0,7 arenito")], "1"),
            ], &ut("As barras de 5,0 mm são sempre CA-60 (600 MPa); as demais usam o aço escolhido. A classe define o cobrimento mínimo (Tabela 7.2) e o limite de fissura (Tabela 13.4).")).com_resumo(super::materiais),
            secao_fechada("Método e espessura mínima", vec![
                alterna("metodo", vec![op("marcus", "Marcus"), op("czerny", "Czerny"), op("ruptura", "Ruptura"), op("mef", "MEF")], "marcus"),
                alterna("modo", vec![op("razao", "Razão borda/vão"), op("imposto", "Valores impostos")], "razao").se("metodo", "ruptura"),
                num("r", "r = Xborda / Mvão", None, "2").se("metodo", "ruptura").se("modo", "razao"),
                xcampo("esq"), xcampo("dir"), xcampo("inf"), xcampo("sup"),
                num_opc("K", "K = Mmaior / Mmenor", None, "padrão (menor/maior)²").se("metodo", "ruptura"),
                marca("p45", "Padrão fixo a 45°", false).se("metodo", "ruptura"),
                lista("uso", "Uso da laje", vec![
                    op("piso", "Piso (h ≥ 8 cm)"), op("cobertura", "Cobertura (h ≥ 7 cm)"),
                    op("veiculo_leve", &ut("Veículos ≤ 30 kN (h ≥ 10 cm)")), op("veiculo_pesado", &ut("Veículos > 30 kN (h ≥ 12 cm)")),
                ], "piso"),
            ], "K é a razão entre os momentos dos dois vãos. Ruptura exige x/d ≤ 0,25 até C50 (0,15 acima) e razão borda/vão de pelo menos 1,5 (14.7.4). Valores impostos: momentos de cálculo, sem sinal.")
                .com_resumo(|v| match v.txt("metodo") { "czerny" => "Czerny", "ruptura" => "ruptura", "mef" => "MEF", _ => "Marcus" }.into()),
            secao_fechada("Negativos adotados", vec![nacampo("esq"), nacampo("dir"), nacampo("inf"), nacampo("sup")],
                "Compatibilização com lajes vizinhas (14.7.6.2): informe o momento de cálculo adotado na borda, que só pode ser maior que o calculado. Em branco vale o calculado. Só vale para bordas engastadas.")
                .com_resumo(|v| match NOMES.iter().filter(|n| v.txt(n) == "E" && !vazio(v, &format!("NA{n}"))).count() { 0 => "calculados".into(), n => n.to_string() }),
            secao_fechada("Bitola por faixa", esc_campos,
                "Automática: a opção de menor área efetiva (★). A bitola escolhida na faixa do vão menor define d' da faixa do outro vão (camada interna).")
                .com_resumo(|v| match FAIXAS.iter().filter(|n| v.txt(&format!("esc_{n}")) != "auto").count() { 0 => "automática".into(), 1 => "1 escolhida".into(), n => format!("{n} escolhidas") }),
            secao_fechada("Situação de incêndio", vec![
                lista("trrf", "TRRF", vec![op("0", "Não verificar"), op("30", "30 min"), op("60", "60 min"), op("90", "90 min"), op("120", "120 min"), op("180", "180 min")], "0"),
            ], "NBR 15200:2024, Tabelas 6 (sem engastes) e 7 (contínua, com uma borda engastada ou mais): confere h mín e c1 ≈ c + 5 mm.").com_resumo(super::incendio),
            secao_fechada("Levar para a viga", vec![
                lista("lev_borda", "Borda da laje", NOMES.iter().map(|n| op(n, rotc(n))).collect(), "dir"), num("lev_vao", "Vão da viga", None, "1"),
            ], "O botão \"Levar à viga\", embaixo, soma a reação G na carga permanente do vão e a Q na variável. Cada clique soma de novo.").com_resumo(|v| format!("borda {}, vão {}", rot(v.txt("lev_borda")), v.txt("lev_vao"))),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado {
        let h = v.num("h");
        let pp = if v.marcado("pp") && h.is_finite() { 25.0 * h / 100.0 } else { 0.0 };
        let m = |k: &str| if vazio(v, k) { 0.0 } else { v.num(k) };
        let metodo = v.txt("metodo").to_string();
        let eng = |n: &str| v.txt(n) == "E";
        let mut x = Map::new();
        let mut neg_adot = Map::new();
        for n in NOMES {
            let xs = format!("X{n}");
            x.insert(n.into(), if eng(n) { if vazio(v, &xs) { Value::Null } else { json!(v.num(&xs)) } } else { json!(0.0) });
            let na = format!("NA{n}");
            if eng(n) && !vazio(v, &na) { neg_adot.insert(n.into(), json!(v.num(&na))); }
        }
        let mut escolhas = Map::new();
        for fx in FAIXAS {
            let t = v.txt(&format!("esc_{fx}"));
            if t.is_empty() || t == "auto" { continue; }
            if let Some(b) = fx.strip_prefix("neg_") { if !eng(b) { continue; } }
            if let Some(b) = fx.strip_prefix("negb_") { if v.txt(b) != "A" { continue; } }
            if let Ok(phi) = t.replace(',', ".").parse::<f64>() { escolhas.insert(fx.into(), json!(phi)); }
        }
        let (gpp, gg, gq) = gamas(v.txt("comb")).unwrap_or((v.num("gpp"), v.num("gg"), v.num("gq")));
        let (psi1, psi2) = fce_core::nucleo::psi_tab(v.txt("acao")).map_or((v.num("psi1"), v.num("psi2")), |t| (t.2, t.3));
        let sel = |k: &str| v.txt(k).parse::<f64>().unwrap_or(f64::NAN);
        let mut inp = json!({
            "metodo": metodo, "lx": v.num("lx"), "ly": v.num("ly"), "g": m("g") + pp, "q": m("q"), "gpp": gpp, "gg": gg, "gq": gq, "ppVal": pp, "h": h, "c": v.num("c"),
            "fck": v.num("fck"), "fyk": v.num("fyk"), "gc": v.num("gc"), "gs": v.num("gs"), "uso": v.txt("uso"),
            "bordas": { "esq": v.txt("esq"), "dir": v.txt("dir"), "inf": v.txt("inf"), "sup": v.txt("sup") },
            "modo": v.txt("modo"), "r": v.num("r"), "X": x, "padrao45": v.marcado("p45"), "negAdot": neg_adot, "escolhas": escolhas,
            "apoio": v.num("apoio"), "vaoEixos": true, "caa": sel("caa"), "alphaE": sel("alphaE"), "t0": v.num("t0"), "psi1": psi1, "psi2": psi2,
        });
        let ab: Vec<Value> = (0..v.linhas("Ab")).filter(|r| (1..5).any(|c| !v.cel("Ab", *r, c).trim().is_empty())).map(|r| {
            let circ = v.cel("Ab", r, 0) == "C";
            json!({ "tipo": if circ { "C" } else { "R" }, "ax": v.cel_num("Ab", r, 1), "ay": v.cel_num("Ab", r, if circ { 1 } else { 2 }), "x": v.cel_num("Ab", r, 3), "y": v.cel_num("Ab", r, 4) })
        }).collect();
        if !ab.is_empty() { inp["aberturas"] = json!(ab); }
        let cg: Vec<Value> = (0..v.linhas("Cg")).filter(|r| (1..7).any(|c| !v.cel("Cg", *r, c).trim().is_empty())).map(|r| {
            let n = |c: usize| v.cel_num("Cg", r, c);
            let carga = |c: usize| if v.cel("Cg", r, c).trim().is_empty() { 0.0 } else { n(c) };
            match v.cel("Cg", r, 0) {
                "C" => json!({ "tipo": "C", "x": n(3), "y": n(4), "ax": n(1), "ay": n(2), "g": carga(5), "q": carga(6) }),
                t => json!({ "tipo": "P", "dir": if t == "PY" { "y" } else { "x" }, "x": n(3), "y": n(4), "comp": n(1), "esp": n(2), "g": carga(5), "q": carga(6) }),
            }
        }).collect();
        if !cg.is_empty() { inp["cargas"] = json!(cg); }
        if !vazio(v, "K") { inp["K"] = json!(v.num("K")); }
        let r = match fce_core::api::chamar("VigaLajes.dimensionar", &[inp.clone()]) { Ok(r) => r, Err(e) => return erros(&[e]) };
        if jtem(&r, "erros") { return erros(&erros_do_motor(&r)); }

        let (lx, ly, hh, c) = (jn(&inp, "lx"), jn(&inp, "ly"), jn(&inp, "h"), jn(&inp, "c"));
        let gf = jn(&r, "gfEquiv");
        let (fck, fyk) = (jn(&inp, "fck"), jn(&inp, "fyk"));
        let bordas = |n: &str| v.txt(n).to_string();

        let mut neg_max = 0.0;
        let mut b_max = "";
        for n in NOMES { if eng(n) && jn(&r["negAdot"], n) > neg_max + 1e-12 { neg_max = jn(&r["negAdot"], n); b_max = n; } }
        let mut blocos: Vec<Bloco> = Vec::new();
        let status = js(&r, "status");
        let verif = r["verificacoes"].as_array().cloned().unwrap_or_default();
        let ruins: Vec<String> = verif.iter().filter(|x| js(x, "status") == "Revisar").map(|x| { let n = js(x, "nome"); let mut c = n.chars(); c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect();
        let np = jlista(&r, "pendencias").len();
        blocos.push(Bloco::Status { chips: vec![chip(match status.as_str() { "Atende" => Tom::Ok, "Pendente" => Tom::Aviso, _ => Tom::Ruim }, &status)],
            texto: if !ruins.is_empty() { format!("Não passa: {}.", ruins.join("; ")) } else { format!("As {} verificações passam.{}", verif.len(), if np > 0 { format!(" Há {np} {} para conferir.", if np > 1 { "avisos" } else { "aviso" }) } else { String::new() }) } });
        let (els, qt) = (&r["els"], &r["quantitativo"]);
        let tem_vao = !r["faixas"][js(&r, "gov")]["escolha"].is_null();
        let uma_dir = jb(&r, "umaDir");
        let (mef, livre) = (r["mef"].is_object(), NOMES.iter().any(|n| v.txt(n) == "L"));
        blocos.push(Bloco::Kpis(vec![
            kpi("Momento positivo em x", fm(jn(&r, "Mx"), 2), Some("kN·m/m"), ""),
            kpi("Momento positivo em y", fm(jn(&r, "My"), 2), Some("kN·m/m"), ""),
            kpi(&if neg_max > 0.0 { format!("Negativo, borda {}", rot(b_max)) } else { "Negativo".into() }, if neg_max > 0.0 { fm(neg_max, 2) } else { "não há".into() }, if neg_max > 0.0 { Some("kN·m/m") } else { None }, ""),
            kpi("Flecha", if tem_vao { fm(jn(els, "wTotal"), 1) } else { "—".into() }, Some("mm"), format!("limite {}", fm(jn(els, "wLim"), 1))),
            kpi(if mef && jb(&r["mef"], "bal") { "Em balanço, λ" } else if uma_dir { "Em uma direção, λ" } else { "Em duas direções, λ" }, fm(jn(&r, "lambda"), 2), None, ""),
            kpi("Aço com perdas", fm(jn(qt, "totalComPerdas"), 1), Some("kg"), if jb(qt, "incompleto") { "incompleto" } else { "" }),
        ]));

        // verificações
        let mut ck: Vec<Check> = Vec::new();
        if uma_dir && !livre { ck.push(check(Tom::Info, "λ > 2: a laje trabalha em uma direção. A principal é a do vão menor; a secundária (distribuição) tem pelo menos 20 % da principal e 0,9 cm²/m (Tabela 19.1).")); }
        for a in jlista(&r, "pendencias") { ck.push(check(Tom::Aviso, a)); }
        for f in r["listaFaixas"].as_array().cloned().unwrap_or_default() {
            if f["escolha"].is_null() {
                ck.push(check(Tom::Ruim, format!("{}: nenhuma bitola resolve; o momento passa do limite de x/d ou o espaçamento fica menor que 7 cm. Aumente h.", nome_faixa(&js(&f, "nome")))));
            }
        }
        // incêndio (opcional)
        let trrf = v.num("trrf");
        let continua = NOMES.iter().any(|n| eng(n));
        let inc = if trrf > 0.0 {
            fce_core::api::chamar("VigaNormasExtra.verificarLaje", &[json!({ "trrf": v.txt("trrf"), "h_mm": hh * 10.0, "c1_mm": c * 10.0 + 5.0, "continua": continua, "livre": livre, "lx": lx, "ly": ly })]).ok().filter(|x| !x.is_null())
        } else { None };
        if let Some(i) = &inc {
            let okf = jb(i, "ok");
            ck.push(check(if okf { Tom::Ok } else { Tom::Ruim }, format!("Incêndio TRRF {} min (NBR 15200:2024, {}): h = {} mm (mín {} mm), c1 ≈ {} mm (mín {} mm).",
                fm(jn(i, "trrf"), 0), js(i, "tabela"), fm(jn(i, "h"), 0), fm(jn(i, "hmin"), 0), fm(jn(i, "c1"), 0), fm(jn(i, "c1min"), 0))));
        }
        let fig = Bloco::Figura(Figura { svg: planta(&r, lx, ly, &|n| bordas(n), v.kgf), legenda: format!("Traço grosso: borda engastada.{} R: reação média", if !mef { " Tracejado: área que descarrega em cada apoio." } else if livre { " Tracejado: borda livre." } else { "" }) });
        if !ck.is_empty() { blocos.push(Bloco::Checks(ck)); }
        blocos.push(fig);

        // armaduras por faixa
        let faixas = r["listaFaixas"].as_array().cloned().unwrap_or_default();
        blocos.push(Bloco::Titulo("Armaduras".into()));
        let linhas: Vec<Vec<String>> = faixas.iter().map(|f| {
            let e = &f["escolha"];
            let nome = js(f, "nome");
            if e.is_null() {
                vec![nome_tabela(&nome), fm(jn(f, "Md"), 2), "@bad sem solução".into(), "—".into(), "—".into(), "—".into()]
            } else {
                let estrela = if !jb(f, "deUsuario") { " ★" } else { "" };
                vec![nome_tabela(&nome), fm(jn(f, "Md"), 2), format!("**{}{}", rot_op(jn(e, "phi"), jn(e, "s")), estrela), fm(jn(e, "Asef"), 2), fm(jn(e, "As").max(jn(e, "AsMin")), 2), fm(jn(e, "xi"), 2)]
            }
        }).collect();
        blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Faixa", None, false), col("Md (kN·m/m)", Some("kN·m/m"), true), col("Armadura", None, false), col("As (cm²/m)", None, true), col("Pedida", None, true), col("x/d", None, true)], linhas }));
        blocos.push(Bloco::Nota("★ marca a opção de menor área. Pedida: a maior entre a calculada e a mínima.".into()));
        blocos.push(Bloco::Titulo("Verificações".into()));
        blocos.push(super::tabela_verificacoes(&verif, v.kgf, |id, un| if id != "fissura" && matches!(un, "cm" | "mm") { 1 } else { 2 }));

        // opções por faixa
        if let Some(f0) = faixas.first() {
            let ops0 = f0["opcoes"].as_array().cloned().unwrap_or_default();
            let mut cab = vec![col("Faixa", None, false)];
            for o in &ops0 { cab.push(col(&format!("Ø{}", fp(jn(o, "phi"))), None, true)); }
            let ln: Vec<Vec<String>> = faixas.iter().map(|f| {
                let e = &f["escolha"];
                let mut l = vec![nome_curto(&js(f, "nome"))];
                for o in f["opcoes"].as_array().cloned().unwrap_or_default() {
                    let cel = if jb(&o, "ok") { format!("{} · {}", jn(&o, "s") as i64, fm(jn(&o, "Asef"), 2)) } else { "—".into() };
                    let escolhida = !e.is_null() && jn(e, "phi") == jn(&o, "phi");
                    l.push(if escolhida { format!("**{cel}") } else { cel });
                }
                l
            }).collect();
            blocos.push(Bloco::Titulo("Opções de bitola por faixa".into()));
            blocos.push(Bloco::Tabela(Tabela { cab, linhas: ln }));
            blocos.push(Bloco::Nota("Cada célula: espaçamento c/ (cm) · As,ef (cm²/m). Em negrito, a opção adotada. \"—\": a bitola não atende (limite de x/d, Ø ≤ h/8 ou espaçamento ≥ 7 cm). Para escolher outra, use \"Bitola por faixa\" nos dados.".into()));
        }

        // aberturas
        let ab = r["aberturas"].as_array().cloned().unwrap_or_default();
        if !ab.is_empty() {
            let mut la = vec![];
            for a in &ab { for (j, x) in jlista_v(a, "reforcos").iter().enumerate() {
                let ok = jb(x, "ok");
                la.push(vec![if j == 0 { format!("{}, {}", jn(a, "n"), rot_ab(a)) } else { String::new() }, nome_faixa(&js(x, "faixa")), fm(jn(x, "AsInt"), 2), if ok { rot_ref(x) } else { format!("@bad {}", rot_ref(x)) }, if ok { fm((jn(x, "comp") - 1e-6).ceil(), 0) } else { "—".into() }]);
            } }
            blocos.push(Bloco::Titulo("Aberturas".into()));
            blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Abertura", None, false), col("Barras interrompidas", None, false), col("As cortada (cm²)", None, true), col("Reforço", None, false), col("Compr. (cm)", None, true)], linhas: la }));
            let disp = ab.iter().map(|a| format!("Abertura {}: {}.", jn(a, "n"), if jb(a, "dispensa") { "com dispensa (13.2.5.2)".into() } else { format!("sem dispensa: {}", jlista(a, "motivos").join("; ")) })).collect::<Vec<_>>().join(" ");
            blocos.push(Bloco::Nota(format!("{disp} Barras a cada 5 cm, junto da abertura. Faltam as barras dos cantos (21.3.1), que ficam com o projetista.")));
        }

        // reações e cortante
        blocos.push(Bloco::Titulo("Reações e cortante nas bordas".into()));
        let re = &r["reacoes"];
        let lc: Vec<Vec<String>> = NOMES.iter().filter(|n| v.txt(n) != "L").map(|n| {
            let cz = &r["cortante"][*n];
            let mut l = vec![format!("{}{}", cap(rot(n)), if eng(n) { " (eng.)" } else { "" })];
            for k in ["G", "Q", "R", "Rpico"] { l.push(fm(jn(&re[k], n), 2)); }
            l.push(if cz.is_null() { "—".into() } else { fm(jn(cz, "VSd"), 2) });
            l.push(if cz.is_null() { "—".into() } else { fm(jn(cz, "VRd1"), 1) });
            l
        }).collect();
        let kn = |t: &str| col(&format!("{t} (kN/m)"), Some("kN/m"), true);
        blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Borda", None, false), kn("G"), kn("Q"), kn("R"), kn("Pico"), kn("VSd"), kn("VRd1")], linhas: lc }));
        blocos.push(Bloco::Nota("G, Q e R são característicos e médios na borda (14.7.6.1). VSd usa o pico.".into()));

        // quantitativo
        let lq: Vec<Vec<String>> = qt["itens"].as_array().cloned().unwrap_or_default().iter().map(|x| {
            let nome = nome_faixa(&js(x, "faixa"));
            if jb(x, "semSolucao") { vec![nome, "@bad sem solução".into(), "—".into(), "—".into(), "—".into(), "—".into(), "—".into()] }
            else { vec![nome, fm(jn(x, "n"), 0), fp(jn(x, "phi")), fm(jn(x, "s"), 0), fm((jn(x, "compUnit") - 1e-6).ceil(), 0), if jn(x, "gancho") > 0.0 { fm(jn(x, "gancho"), 0) } else { "—".into() }, fm(jn(x, "kg"), 1)] }
        }).collect();
        blocos.push(Bloco::Titulo("Quantitativo de aço".into()));
        blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Faixa", None, false), col("Barras", None, true), col("Ø (mm)", None, true), col("c/ (cm)", None, true), col("Compr. (cm)", None, true), col("Gancho (cm)", None, true), col("Peso (kg)", None, true)], linhas: lq }));
        blocos.push(Bloco::Nota(format!("Total sem perdas: {} kg{}. Com 10 % de perdas: {} kg. {}. Emendas não incluídas.", fm(jn(qt, "totalKg"), 1), if jb(qt, "incompleto") { " (incompleto)" } else { "" }, fm(jn(qt, "totalComPerdas"), 1),
            qt["porBitola"].as_array().cloned().unwrap_or_default().iter().map(|l| format!("Ø{}: {} kg", fp(jn(l, "phi")), fm(jn(l, "massa"), 1))).collect::<Vec<_>>().join("; "))));

        // tabela de momentos resistentes
        if let Ok(t) = fce_core::api::chamar("VigaLajes.tabelaArmadura", &[json!({ "fck": fck, "fyk": fyk, "gc": jn(&inp, "gc"), "gs": jn(&inp, "gs"), "gf": gf, "h": hh, "c": c })]) {
            let phis: Vec<f64> = t["phis"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
            let mut cab = vec![col("c/ (cm)", None, false)];
            for p in &phis { cab.push(col(&format!("Ø{}", fp(*p)), Some("kN·m/m"), true)); }
            let ln: Vec<Vec<String>> = t["linhas"].as_array().cloned().unwrap_or_default().iter().map(|l| {
                let mut row = vec![format!("{}", jn(l, "s") as i64)];
                for cel in l["cel"].as_array().cloned().unwrap_or_default() { row.push(if jb(&cel, "ok") { fm(jn(&cel, "Mk"), 1) } else { String::new() }); }
                row
            }).collect();
            blocos.push(Bloco::Titulo("Tabela de momentos resistentes".into()));
            blocos.push(Bloco::Nota(format!("Momento característico máximo Mk (kN·m/m) que cada bitola e espaçamento resiste, para h = {} cm, d = h − c − Ø/2 e γ médio = {} (MRd ÷ γ). Em branco: x/d acima do limite ({}).",
                fm(hh, 1), fm(gf, 2), fm(jn(&t, "xiLim"), 2))));
            blocos.push(Bloco::Tabela(Tabela { cab, linhas: ln }));
        }

        let passos = memoria_passos(&r, &inp, &metodo, v.marcado("p45"), pp);
        let nota_base = [
            "Faixa de 1 m, seção retangular com armadura simples (sem armadura de compressão): se x/d passa do limite o programa pede mais h.",
            "As camadas: a armadura do vão menor fica na camada externa (mais perto da face), com d' = c + Ø/2; a do outro vão fica por dentro, com d' = c + Ø da externa + Ø/2. Barras negativas em x na face superior, com d' = c + Ø/2; as negativas em y passam por baixo delas.",
            "A reação de cada borda é a média (carga da área de influência ÷ comprimento), que é a que vai para a viga; o cortante usa o pico da distribuição.",
            "O espaçamento mínimo de 7 cm é um limite prático do programa, não da norma.",
            "Na ruptura, o padrão é de crista simétrica entre os dois lados menores (família de padrões com a crista paralela ao lado maior ou ao menor, vale a mais exigente); não inclui alavancas de canto nem leques. É uma estimativa de limite superior para o momento resistente necessário, não uma análise completa de linhas de ruptura.",
            "Flecha e fissura são estimativas pela placa elástica com a correção de Branson e da fluência; Lajes › Flecha tem o cálculo por faixa. Não dimensiona a armadura de contorno da borda livre. Se a punção sob a carga concentrada não passar, aumente h ou a área da carga; laje sobre pilar é na aba Punção.",
        ];
        let usos = super::usos(&verif, |id| Some(match id {
            "h" => "Espessura", "c" => "Cobrimento", "flecha" => "Flecha", "fissura" => "Fissura",
            x if x.starts_with("pos_") || x.starts_with("neg") => "Flexão",
            x if x.starts_with("v_") => "Cortante",
            x if x.ends_with("_v") => "Cortante na abertura",
            x if x.ends_with("_sec") => "Reforço da abertura",
            _ => return None,
        }));
        Resultado { blocos, usos, memoria: memoria("laj", &passos), base: base_normativa("lajes", &nota_base, inc.as_ref().map(|_| "laj")), json: r, entrada: inp, ..Default::default() }
    }
}

fn memoria_passos(r: &Value, inp: &Value, metodo: &str, p45: bool, pp: f64) -> Vec<String> {
    let f = fm;
    let u = if r["uniforme"].is_object() { &r["uniforme"] } else { r };   // momentos da carga uniforme; os das paredes e cargas vêm depois
    let neg = |n: &str| jn(&u["neg"], n);
    let eng = |n: &str| inp["bordas"][n].as_str() == Some("E");
    let livre = NOMES.iter().any(|n| inp["bordas"][n] == "L");
    let mef = &r["mef"];
    let mut l: Vec<String> = Vec::new();
    let (fck, fyk) = (jn(inp, "fck"), jn(inp, "fyk"));
    l.push(format!("Laje Lx × Ly = {} × {} m (λ = {}{}), h = {} cm, c = {} cm", f(jn(inp, "lx"), 2), f(jn(inp, "ly"), 2), f(jn(r, "lambda"), 3),
        if jb(r, "umaDir") && livre { ": armada em uma direção" } else if jb(r, "umaDir") { ", λ > 2: armada em uma direção" } else { ", armada em duas direções" }, f(jn(inp, "h"), 1), f(jn(inp, "c"), 1)));
    l.push(format!("Bordas: {}", NOMES.iter().map(|n| format!("{} {}", rot(n), match inp["bordas"][n].as_str() { Some("E") => "engastada", Some("L") => "livre", _ => "apoiada" })).collect::<Vec<_>>().join(", ")));
    l.push(format!("Cargas: g = {} kN/m²{} = {} kN/m², q = {} kN/m² → pk = {} kN/m²", f(jn(inp, "g") - pp, 2),
        if pp > 0.0 { format!(" + {} kN/m² (peso próprio)", f(pp, 2)) } else { String::new() }, f(jn(inp, "g"), 2), f(jn(inp, "q"), 2), f(jn(r, "pk"), 2)));
    l.push(format!("Carga de cálculo: pd = {} = {} kN/m²", conta_pd(inp), f(jn(r, "pd"), 2)));
    l.push(format!("Materiais: fck = {} MPa, fcd = {} MPa · fyk = {} MPa, fyd = {} MPa (Ø5: CA-60)", f(fck, 0), f(fck / jn(inp, "gc"), 2), f(fyk, 0), f(fyk / jn(inp, "gs"), 1)));
    l.push(String::new());
    match metodo {
        "marcus" => {
            let c = &r["marcus"]["c"];
            l.push(format!("Marcus: faixa em x {} ({}, divisor {}), faixa em y {} ({}, divisor {})", js(c, "tx"), tipo_rot(&js(c, "tx")), f(jn(c, "dx"), 2), js(c, "ty"), tipo_rot(&js(c, "ty")), f(jn(c, "dy"), 2)));
            l.push(format!("kx = λ⁴·F(y) / (λ⁴·F(y) + F(x)) = {} · vx = {} · vy = {}", f(jn(c, "kx"), 4), f(jn(c, "vx"), 4), f(jn(c, "vy"), 4)));
            l.push(format!("Mx = kx·vx/dx·pd·Lx² = {} kN·m/m · My = (1 − kx)·vy/dy·pd·Ly² = {} kN·m/m", f(jn(u, "Mx"), 2), f(jn(u, "My"), 2)));
            for n in NOMES { if eng(n) { l.push(format!("Negativo {} = {} kN·m/m", rot(n), f(neg(n), 2))); } }
        }
        "czerny" => {
            let cz = &r["czerny"];
            let k = &cz["k"];
            l.push(format!("Czerny (Beton-Kalender, 1976): tipo {} (λ = {}): αx = {}, αy = {}{}{}", js(cz, "caso"), f(jn(cz, "lambda"), 3), f(jn(k, "ax"), 1), f(jn(k, "ay"), 1),
                if jtem(k, "bx") && jn(k, "bx") != 0.0 { format!(", βx = {}", f(jn(k, "bx"), 1)) } else { String::new() },
                if jtem(k, "by") && jn(k, "by") != 0.0 { format!(", βy = {}", f(jn(k, "by"), 1)) } else { String::new() }));
            l.push(format!("Mx = {} kN·m/m · My = {} kN·m/m", f(jn(u, "Mx"), 2), f(jn(u, "My"), 2)));
            for n in NOMES { if eng(n) { l.push(format!("Negativo {} = {} kN·m/m", rot(n), f(neg(n), 2))); } }
        }
        "mef" => {
            l.push(format!("Elementos finitos: placa elástica delgada, ν = 0,2. Cada momento é o maior |m| + |mxy| da faixa; |mxy| máximo = {} kN·m/m", f(jn(&mef["d"], "torcao"), 2)));
            if jn(mef, "gn") > 1.0 { l.push(format!("Balanço com h < 19 cm: esforços de cálculo × γn = 1,95 − 0,05h = {}", f(jn(mef, "gn"), 2))); }
            l.push(format!("Mx = {} kN·m/m · My = {} kN·m/m", f(jn(u, "Mx"), 2), f(jn(u, "My"), 2)));
            for n in NOMES { if eng(n) { l.push(format!("Negativo {} = {} kN·m/m, até {} m da borda", rot(n), f(neg(n), 2), f(jn(&mef["d"]["ext"], n), 2))); } }
        }
        _ => {
            let o = &r["ruptura"];
            l.push(format!("Ruptura: padrão de crista {} · s = {} m, l = {} m, K = {}",
                if p45 { "fixo a 45°".to_string() } else { format!("otimizado (família {}: crista paralela ao lado {})", js(o, "fam"), if js(o, "fam") == "A" { "maior" } else { "menor" }) },
                f(jn(&o["orient"], "s"), 2), f(jn(&o["orient"], "l"), 2), f(jn(o, "Klong"), 3)));
            l.push(format!("Crista a c = {} m do apoio maior de referência; extremidades a a1 = {} m e a2 = {} m das bordas menores", f(jn(o, "c"), 3), f(jn(o, "a1"), 3), f(jn(o, "a2"), 3)));
            l.push(format!("Momento no vão menor = {} kN·m/m · no vão maior = {} kN·m/m", f(jn(o, "Mcurto"), 2), f(jn(o, "Mlongo"), 2)));
            l.push(format!("Mx = {} kN·m/m · My = {} kN·m/m", f(jn(u, "Mx"), 2), f(jn(u, "My"), 2)));
            for n in NOMES {
                if eng(n) {
                    let rz = o["razaoBorda"].get(n).and_then(|x| x.as_f64()).filter(|x| x.is_finite());
                    l.push(format!("Negativo {} = {} kN·m/m{}", rot(n), f(neg(n), 2), rz.map(|x| format!(" (razão borda/vão = {})", f(x, 2))).unwrap_or_default()));
                }
            }
        }
    }
    memoria_cargas(r, &mut l);
    for n in NOMES {
        if eng(n) && (jn(&r["negAdot"], n) - jn(&r["neg"], n)).abs() > 1e-9 { l.push(format!("Negativo adotado {} = {} kN·m/m (compatibilização)", rot(n), f(jn(&r["negAdot"], n), 2))); }
    }
    l.push(String::new());
    l.push(format!("Armadura (faixa de 1 m, retangular, sem armadura de compressão; As,mín da Tabela 19.1 com ρmín = {} %):", f(jn(r, "rhoMin"), 3)));
    for fx in r["listaFaixas"].as_array().cloned().unwrap_or_default() {
        let e = &fx["escolha"];
        l.push(format!("  {}: Md = {} kN·m/m{}", nome_faixa(&js(&fx, "nome")), f(jn(&fx, "Md"), 2), if e.is_null() { " → sem solução".to_string() } else {
            format!(" → {} (d = {} cm; As,calc = {}, As,mín = {}, As,ef = {} cm²/m; x/d = {})", rot_op(jn(e, "phi"), jn(e, "s")), f(jn(e, "d"), 2), f(jn(e, "As"), 2), f(jn(e, "AsMin"), 2), f(jn(e, "Asef"), 2), f(jn(e, "xi"), 3)) }));
    }
    l.push(String::new());
    l.push(format!("Reações características (média ao longo da borda): {}", NOMES.iter().map(|n| format!("{} {} kN/m", rot(n), f(jn(&r["reacoes"]["R"], n), 2))).collect::<Vec<_>>().join(" · ")));
    let partes = |k: &str| NOMES.iter().map(|n| format!("{} {} kN/m", rot(n), f(jn(&r["reacoes"][k], n), 2))).collect::<Vec<_>>().join(" · ");
    l.push(format!("  Permanente (G): {}; variável (Q): {}", partes("G"), partes("Q")));
    for n in NOMES {
        let cz = &r["cortante"][n];
        if cz.is_null() { continue; }
        l.push(format!("  Cortante {}: VSd = {} = {} kN/m; VRd1 = {} kN/m (τRd = {} MPa, k = {}, ρ1 = {} %){}", rot(n), if mef.is_object() { format!("pico em {} m de borda", f(jn(mef, "larg"), 2)) } else { format!("γ·R,pico = {} × {} kN/m", f(jn(r, "gfEquiv"), 2),
            if r["cargas"].is_object() { format!("{} kN/m + {}", f(jn(cz, "Rpico") - jn(&r["cargas"]["pico"], n), 2), f(jn(&r["cargas"]["Vd"], n), 2)) } else { f(jn(cz, "Rpico"), 2) }) }, f(jn(cz, "VSd"), 2), f(jn(cz, "VRd1"), 2), f(jn(cz, "tauRd"), 3), f(jn(cz, "k"), 2), f(jn(cz, "rho1") * 100.0, 3),
            if jb(cz, "ok") { "" } else { " → NÃO atende sem armadura transversal" }));
    }
    memoria_aberturas(r, &mut l);
    let e = &r["els"];
    l.push(String::new());
    l.push(format!("Flecha (combinação quase permanente, ψ2 = {}): p = {} kN/m²; Ecs = {} MPa (αE = {})", f(jn(e, "psi2"), 2), f(jn(e, "pQP"), 2), f(jn(e, "EcsMPa"), 0), f(jn(e, "alphaE"), 1)));
    let wc = if r["cargas"].is_object() { jn(&r["cargas"]["qp"], "w") * 12.0 * 0.96 / (jn(e, "EcsMPa") * (jn(&r["entrada"], "h") / 100.0).powi(3)) } else { 0.0 };
    if mef.is_object() { l.push(format!("  Placa em elementos finitos: w = {} mm (seção não fissurada)", f(jn(e, "wElastQP"), 2))); }
    else { l.push(format!("  Placa elástica (Czerny, tipo {}, α = {}): w = p·l⁴/(Ecs·h³·α) = {} mm{}", js(e, "casoCzerny"), f(jn(e, "a2"), 1), f(jn(e, "wElastQP") - wc, 2),
        if r["cargas"].is_object() { format!("; com as paredes e cargas, + {} = {} mm", f(wc, 2), f(jn(e, "wElastQP"), 2)) } else { String::new() })); }
    l.push(format!("  Mr = 1,5·fct,m·Ic/yt = {} kN·m/m; Ma = {} kN·m/m{}", f(jn(e, "Mr"), 2), f(jn(e, "MaQP"), 2),
        if jn(e, "MaQP") > jn(e, "Mr") { format!(" > Mr: fissurada, Ie/Ic = {} (Branson)", f(jn(e, "Ief") / jn(e, "Ic"), 3)) } else { " ≤ Mr: não fissurada".into() }));
    l.push(format!("  Imediata {} mm; αf = {} (t0 = {} meses); total {} mm; limite {}/250 = {} mm", f(jn(e, "wImed"), 2), f(jn(e, "alphaF"), 2), f(jn(e, "t0"), 1), f(jn(e, "wTotal"), 2), if mef.is_object() { format!("{} m", f(jn(mef, "lef"), 2)) } else { "vão menor".into() }, f(jn(e, "wLim"), 1)));
    l.push(format!("Fissura (combinação frequente, ψ1 = {}): p = {} kN/m²; limite {} mm (classe {})", f(jn(e, "psi1"), 2), f(jn(e, "pFreq"), 2), f(jn(e, "wkLim"), 1), ["I", "II", "III", "IV"][(jn(e, "caa") as usize).clamp(1, 4) - 1]));
    for (t, k) in [(if mef.is_object() { "Positiva" } else { "Positiva do vão menor" }, "wkPos"), ("Maior negativa", "wkNeg")] {
        if jtem(e, k) { l.push(format!("  {t}: M = {} kN·m/m, σs = {} MPa, wk = {} mm", f(jn(&e[k], "Mfreq"), 2), f(jn(&e[k], "sigmaS"), 0), f(jn(&e[k], "wk"), 3))); }
    }
    let q = &r["quantitativo"];
    l.push(String::new());
    l.push(format!("Aço: {} kg; com perdas de 10 %, {} kg{}", f(jn(q, "totalKg"), 1), f(jn(q, "totalComPerdas"), 1), if jb(q, "incompleto") { " (incompleto: há faixa sem solução)" } else { "" }));
    l
}

fn jlista_v(v: &Value, k: &str) -> Vec<Value> { v[k].as_array().cloned().unwrap_or_default() }
fn cm(v: f64) -> String { fm(v, if v % 1.0 != 0.0 { 1 } else { 0 }) }
fn rot_ab(a: &Value) -> String { if js(a, "tipo") == "C" { format!("ø {} cm", cm(jn(a, "ax"))) } else { format!("{} × {} cm", cm(jn(a, "ax")), cm(jn(a, "ay"))) } }
fn rot_ref(x: &Value) -> String {
    if !jb(x, "ok") { return js(x, "motivo"); }
    let (a, b, phi) = (jn(x, "n0"), jn(x, "n1"), fp(jn(x, "phi")));
    if a == b { format!("{a} Ø{phi} de cada lado") } else { format!("{} Ø{phi} de um lado só", a + b) }
}
fn memoria_cargas(r: &Value, l: &mut Vec<String>) {
    let (c, u, e) = (&r["cargas"], &r["uniforme"], &r["entrada"]);
    if !r["areas"].is_array() { return; }
    let f = fm;
    l.push(String::new());
    l.push("Paredes e cargas concentradas (placa elástica em elementos finitos, ν = 0,2; área aberta a 45° até o plano médio):".into());
    for (i, (a, z)) in jlista_v(e, "cargas").iter().zip(jlista_v(r, "areas").iter()).enumerate() {
        let d = if js(a, "tipo") == "P" { format!("parede em {}, {} m × {} cm", js(a, "dir"), f(jn(a, "comp"), 2), f(jn(a, "esp"), 1)) } else { format!("concentrada, {} × {} cm", f(jn(a, "ax"), 1), f(jn(a, "ay"), 1)) };
        l.push(format!("  Carga {}, {d}, centro em x = {} m e y = {} m: G = {} kN, Q = {} kN, em {} m²", i + 1, f(jn(a, "x"), 2), f(jn(a, "y"), 2), f(jn(z, "G"), 2), f(jn(z, "Q"), 2), f(jn(z, "A"), 2)));
    }
    if !c.is_object() { return; }
    let s = |k: &str| format!("{} kN·m/m + {} kN·m/m = {} kN·m/m", f(jn(u, k), 2), f(jn(&c["d"], k), 2), f(jn(r, k), 2));
    l.push(format!("  Mx = {}; My = {} (máximos somados, mesmo em pontos diferentes)", s("Mx"), s("My")));
    for n in NOMES { if js(&e["bordas"], n) == "E" { l.push(format!("  Negativo {} = {} kN·m/m + {} kN·m/m = {} kN·m/m", rot(n), f(jn(&u["neg"], n), 2), f(jn(&c["d"]["neg"], n), 2), f(jn(&r["neg"], n), 2))); } }
    l.push(format!("  Pico de reação medido em {} m de borda", f(jn(c, "larg"), 2)));
}

fn memoria_aberturas(r: &Value, l: &mut Vec<String>) {
    let f = fm;
    for (k, p) in jlista_v(r, "puncao").iter().enumerate() {
        if k == 0 { l.push(String::new()); l.push("Punção sob carga concentrada, sem armadura de punção (19.5):".into()); }
        if !jtem(p, "d") { l.push(format!("  Carga {}: falta a armadura da laje", jn(p, "n"))); continue; }
        l.push(format!("  Carga {}: FSd = {} kN; d = {} cm; na face, τSd = {} MPa; τRd2 = {} MPa", jn(p, "n"), f(jn(p, "Fd"), 1), f(jn(p, "d"), 2), f(jn(p, "tC"), 3), f(jn(p, "tRd2"), 3)));
        l.push(format!("    a 2d, u = {} cm{}{}: τSd = {} MPa; τRd1 = 0,13·ke·(100·ρ·fck)^(1/3) = {} MPa (ke = {}, ρ = {} %)", f(jn(p, "u"), 1), if jb(p, "aberto") { " (aberto até a borda)" } else { "" },
            if jn(p, "cortado") > 0.0 { format!(", sem {} cm atrás de aberturas", f(jn(p, "cortado"), 1)) } else { String::new() }, f(jn(p, "tC1"), 3), f(jn(p, "tRd1"), 3), f(jn(p, "ke"), 3), f(jn(p, "rho") * 100.0, 3)));
    }
    for a in jlista_v(r, "aberturas") {
        l.push(String::new());
        l.push(format!("Abertura {}: {}, centro em x = {} m e y = {} m. {}", jn(&a, "n"), rot_ab(&a), f(jn(&a, "x"), 2), f(jn(&a, "y"), 2),
            if jb(&a, "dispensa") { "Tem a dispensa do item 13.2.5.2.".into() } else { format!("Sem a dispensa do item 13.2.5.2: {}.", jlista(&a, "motivos").join("; ")) }));
        for x in jlista_v(&a, "reforcos") {
            l.push(format!("  {}: As cortada = {} cm²; largura interrompida {} cm, faixas ao lado {} e {} cm", fce_core::lajes::nome_faixa(&js(&x, "faixa")), f(jn(&x, "AsInt"), 2), f(jn(&x, "w"), 0), f(jn(&x, "b0"), 0), f(jn(&x, "b1"), 0)));
            if jtem(&x, "Mloc") {
                l.push(format!("    M ao lado = {} kN·m/m × {} = {} kN·m/m{}", f(jn(&x, "Md"), 2), f(jn(&x, "conc"), 3), f(jn(&x, "Mloc"), 2), if jb(&x, "ok") {
                    format!("; x/d = {} (limite {}); reforço necessário {} cm²: {} = {} cm², ancoragem {} cm{}", f(jn(&x, "xi"), 3), f(jn(&x, "xiLim"), 2), f(jn(&x, "AsNec"), 2), rot_ref(&x), f(jn(&x, "As"), 2), f(jn(&x, "lb"), 0),
                        if jn(&x, "g0") > 0.0 || jn(&x, "g1") > 0.0 { ", com gancho no apoio" } else { "" })
                } else { String::new() }));
            }
            if !jb(&x, "ok") { l.push(format!("    Não passa: {}", js(&x, "motivo"))); }
        }
        for c in jlista_v(&a, "cortes") {
            l.push(format!("  Cortante ao lado, borda {}: {}", rot(&js(&c, "borda")), if jtem(&c, "VSd") { format!("VSd = {} kN/m; VRd1 = {} kN/m", f(jn(&c, "VSd"), 2), f(jn(&c, "VRd1"), 2)) } else { "não sobra laje ao lado".into() }));
        }
    }
}

/// Planta da laje com as bordas, as charneiras e as reações (porte de `figPlanta`).
fn planta(r: &Value, lx: f64, ly: f64, tipo: &dyn Fn(&str) -> String, kgf: bool) -> String {
    let fk = if kgf { crate::unid::KGF_KN } else { 1.0 };
    let s = (210.0 / lx).min(180.0 / ly);
    let (w, hh) = (lx * s, ly * s);
    let (ml, mr, mt, mb) = (62.0, 30.0, 24.0, 54.0);
    let (vw, vh) = (ml + w + mr, mt + hh + mb);
    let fx = |x: f64| ml + x * s;
    let fy = |y: f64| mt + (ly - y) * s;
    let mut t = format!("<svg viewBox=\"0 0 {vw:.1} {vh:.1}\" width=\"{vw:.0}\">");
    let polys = &r["reacoes"]["polys"];
    let pts = |n: &str| -> Vec<(f64, f64)> {
        polys[n].as_array().map(|a| a.iter().filter_map(|q| Some((q.get(0)?.as_f64()?, q.get(1)?.as_f64()?))).collect()).unwrap_or_default()
    };
    let mut k = 0;
    for n in NOMES {
        let p = pts(n);
        if p.len() < 3 { continue; }
        let d: Vec<String> = p.iter().map(|q| format!("{:.1} {:.1}", fx(q.0), fy(q.1))).collect();
        t += &format!("<path d=\"M{}Z\" style=\"fill:var(--accent);opacity:{};stroke:none\"/>", d.join("L"), if k % 2 == 1 { 0.2 } else { 0.1 });
        k += 1;
    }
    for n in NOMES {
        let p = pts(n);
        if p.len() < 3 { continue; }
        let d: Vec<String> = p.iter().map(|q| format!("{:.1} {:.1}", fx(q.0), fy(q.1))).collect();
        t += &format!("<path d=\"M{}Z\" style=\"fill:none;stroke:var(--accent);stroke-width:1.1;stroke-dasharray:4 3\"/>", d.join("L"));
    }
    let (x0, x1, y0, y1) = (fx(0.0), fx(lx), fy(ly), fy(0.0));
    let mut hs = String::new();
    let hach = |xa: f64, ya: f64, xb: f64, yb: f64, nx: f64, ny: f64| -> String {
        let len = (xb - xa).hypot(yb - ya);
        let m = ((len / 9.0).floor() as i32).max(2);
        let mut out = String::new();
        for i in 0..=m {
            let u = i as f64 / m as f64;
            let (px, py) = (xa + (xb - xa) * u, ya + (yb - ya) * u);
            out += &format!("M{px:.1} {py:.1}l{:.1} {:.1}", nx * 6.0 + ny * 4.0, ny * 6.0 - nx * 4.0);
        }
        out
    };
    let mut borda = |n: &str, xa: f64, ya: f64, xb: f64, yb: f64, nx: f64, ny: f64, t: &mut String| {
        if tipo(n) == "E" {
            *t += &format!("<line x1=\"{xa:.1}\" y1=\"{ya:.1}\" x2=\"{xb:.1}\" y2=\"{yb:.1}\" style=\"stroke:var(--ink);stroke-width:4.5;stroke-linecap:square\"/>");
            hs += &hach(xa, ya, xb, yb, nx, ny);
        } else {
            *t += &format!("<line x1=\"{xa:.1}\" y1=\"{ya:.1}\" x2=\"{xb:.1}\" y2=\"{yb:.1}\" style=\"stroke:var(--ink);stroke-width:1.6{}\"/>", if tipo(n) == "L" { ";stroke-dasharray:7 4" } else { "" });
        }
    };
    borda("esq", x0, y0, x0, y1, -1.0, 0.0, &mut t);
    borda("dir", x1, y0, x1, y1, 1.0, 0.0, &mut t);
    borda("inf", x0, y1, x1, y1, 0.0, 1.0, &mut t);
    borda("sup", x0, y0, x1, y0, 0.0, -1.0, &mut t);
    if !hs.is_empty() { t += &format!("<path d=\"{hs}\" style=\"stroke:var(--muted);stroke-width:1;fill:none\"/>"); }
    for a in jlista_v(r, "aberturas") {
        let q = |j: usize| a["caixa"][j].as_f64().unwrap_or(0.0) / 100.0;
        let (ax, ay, aw, ah) = (fx(q(0)), fy(q(3)), (q(2) - q(0)) * s, (q(3) - q(1)) * s);
        let est = if jb(&a, "ok") { "fill:var(--surface);stroke:var(--ink);stroke-width:1.2" } else { "fill:var(--surface);stroke:var(--bad);stroke-width:2" };
        t += &if js(&a, "tipo") == "C" { format!("<ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" style=\"{est}\"/>", ax + aw / 2.0, ay + ah / 2.0, aw / 2.0, ah / 2.0) }
            else { format!("<rect x=\"{ax:.1}\" y=\"{ay:.1}\" width=\"{aw:.1}\" height=\"{ah:.1}\" style=\"{est}\"/>") };
        t += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\">{}</text>", ax + aw + 3.0, ay - 2.0, jn(&a, "n"));
    }
    for (i, a) in jlista_v(r, "areas").iter().enumerate() {
        let q: Vec<f64> = (0..4).map(|j| a["caixa"][j].as_f64().unwrap_or(0.0)).collect();
        let (x, y, w, hc) = (fx(q[0]), fy(q[3]), (q[1] - q[0]) * s, (q[3] - q[2]) * s);
        t += &format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{hc:.1}\" style=\"fill:var(--ink);opacity:.55\"/><text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\">C{}</text>", x + w + 3.0, y - 2.0, i + 1);
    }
    // reações características, fora de cada borda
    let rr = &r["reacoes"]["R"];
    let un = if kgf { "kgf/m" } else { "kN/m" };
    let lbl = |n: &str| if tipo(n) == "L" { "livre".into() } else { format!("R = {} {un}", fm(jn(rr, n) * fk, if kgf { 0 } else { 1 })) };
    t += &format!("<text class=\"dt\" transform=\"translate({} {:.1}) rotate(-90)\" text-anchor=\"middle\">{}</text>", x0 - 14.0, (y0 + y1) / 2.0, lbl("esq"));
    t += &format!("<text class=\"dt\" transform=\"translate({} {:.1}) rotate(90)\" text-anchor=\"middle\">{}</text>", x1 + 16.0, (y0 + y1) / 2.0, lbl("dir"));
    t += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>", (x0 + x1) / 2.0, y1 + 17.0, lbl("inf"));
    t += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>", (x0 + x1) / 2.0, y0 - 11.0, lbl("sup"));
    // cotas
    let yb = y1 + 32.0;
    t += &format!("<path class=\"dm\" d=\"M{x0:.1} {yb}H{x1:.1}M{x0:.1} {}V{}M{x1:.1} {}V{}\"/>", yb - 4.0, yb + 4.0, yb - 4.0, yb + 4.0);
    t += &format!("<text class=\"lb\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">Lx = {} m</text>", (x0 + x1) / 2.0, yb + 14.0, fm(lx, 2));
    let xa = x0 - 36.0;
    t += &format!("<path class=\"dm\" d=\"M{xa} {y0:.1}V{y1:.1}M{} {y0:.1}H{}M{} {y1:.1}H{}\"/>", xa - 4.0, xa + 4.0, xa - 4.0, xa + 4.0);
    t += &format!("<text class=\"lb\" transform=\"translate({} {:.1}) rotate(-90)\" text-anchor=\"middle\">Ly = {} m</text>", xa - 6.0, (y0 + y1) / 2.0, fm(ly, 2));
    t + "</svg>"
}
