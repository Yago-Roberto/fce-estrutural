//! Pilares (id `pil`, grupo Pilares). Pilar de vários lances em flexão composta oblíqua, com
//! 2ª ordem local (pilar-padrão), estribos, grampos, emendas, quantitativo, triagens de cortante e consolo e incêndio.
use super::composta::passo_nice;
use super::{base_normativa, erros, fm, js, opcao_aco, opcoes_fck, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use crate::unid::KGF_KN;
use fce_core::pilares as pl;
use serde_json::{json, Value};

pub struct Pilares;

fn fp(p: f64) -> String { format!("{}", (p * 10.0).round() / 10.0).replace('.', ",") }
fn rot_b(o: &pl::Arranjo) -> String { format!("{} Ø{}", o.n, fp(o.phi)) }
fn rot_e(l: &pl::ResLance) -> String { format!("Ø{} c/{}", fp(l.phiEst), fp(l.sEst)) }
fn eta_txt(e: f64) -> String { if e > 9.0 { "> 9".into() } else { fm(e, 2) } }
fn vinc() -> Vec<Opcao> { vec![op("biapoiado", "Biapoiado"), op("transversal", "Carga transv."), op("balanco", "Balanço")] }

/// Tabelas com uma linha por lance.
const POR_LANCE: [&str; 3] = ["lances", "mom", "fla"];

impl Modulo for Pilares {
    fn id(&self) -> &'static str { "pil" }
    fn titulo(&self) -> &'static str { "Pilares" }
    fn grupo(&self) -> &'static str { "Pilares" }

    fn formulario(&self, kgf: bool) -> Formulario {
        let mut bit = vec![op("0", "Auto")];
        for p in pl::PHI { bit.push(op(&format!("{p}"), &format!("Ø{}", fp(p)))); }
        Formulario { secoes: vec![
            secao("Pilar", vec![num("nome", "Identificação", None, "P1"), num("lance", "Lance mostrado", None, "1").se("lance", "")], ""),
            secao("Lances", vec![
                grade("lances", "De baixo para cima", vec![
                    coluna("nome", "nome", None), coluna_lista("secao", "seção", vec![op("R", "Retangular"), op("C", "Circular"), op("L", "L"), op("T", "T")]).detalhe("Seção"),
                    coluna("hx", "hx ou D", Some("cm")), coluna("hy", "hy", Some("cm")), coluna("t", "t", Some("cm")).detalhe("Espessura t").nao_se(1, "R"), coluna("L", "altura", Some("cm")), coluna("g", "N perm.", Some("kN")), coluna("q", "N var.", Some("kN")),
                ], vec![vec!["Térreo", "R", "20", "40", "20", "300", "420", "180"]], 1, 20).linha("Lance"),
            ], "De baixo para cima; o escolhido na tabela é o do resultado. N é a carga acumulada até o lance, característica; compressão é positiva. Na seção circular só D vale; t é a espessura das seções L e T."),
            secao("Momentos", vec![
                grade("mom", "Uma linha por lance", vec![
                    coluna("xt", "Mx topo", Some("kN·m")), coluna("xb", "Mx base", Some("kN·m")), coluna("yt", "My topo", Some("kN·m")), coluna("yb", "My base", Some("kN·m")),
                    coluna("xqt", "Mx var. topo", Some("kN·m")).detalhe("Mx variável, topo"), coluna("xqb", "Mx var. base", Some("kN·m")).detalhe("Mx variável, base"), coluna("yqt", "My var. topo", Some("kN·m")).detalhe("My variável, topo"), coluna("yqb", "My var. base", Some("kN·m")).detalhe("My variável, base"),
                ], vec![vec!["12", "-6", "4", "-2", "0", "0", "0", "0"]], 1, 20).linha("Lance").presa(),
            ], "Momentos de 1ª ordem, característicos, uma linha por lance; na tabela, os permanentes. Mx atua no plano de hy e My no plano de hx. Topo e base com o mesmo sinal dão curvatura simples; com sinais opostos, dupla. Com 0 vale o momento mínimo."),
            secao_fechada("Peso próprio", vec![marca("pp", "Somar o peso próprio de cada lance", true)],
                "O peso próprio dos lances de cima não desce sozinho: inclua em N.").com_resumo(|v| if v.marcado("pp") { "somado" } else { "não somado" }.into()),
            secao_fechada("Flambagem e bitola", vec![
                grade("fla", "Uma linha por lance", vec![
                    coluna("kx", "kx = ℓe/L", None), coluna_lista("vx", "vínculo x", vinc()), coluna("ky", "ky = ℓe/L", None), coluna_lista("vy", "vínculo y", vinc()), coluna_lista("phi", "bitola", bit),
                ], vec![vec!["1", "biapoiado", "1", "biapoiado", "0"]], 1, 20).linha("Lance").presa(),
            ], "Em balanço, use k = 2 (15.8.2). \"Biapoiado\" é sem carga transversal, com αb pela relação dos momentos; os outros usam αb = 1. Bitola em Auto: a de menor armadura.")
                .com_resumo(|v| if v.linhas("fla") == 1 { format!("kx {}, ky {}", v.cel("fla", 0, 0), v.cel("fla", 0, 2)) } else { "por lance".into() }),
            secao_fechada("Materiais e ações", vec![
                lista("fck", "Concreto", opcoes_fck(kgf), "30"),
                lista("fyk", "Aço", vec![opcao_aco("CA-50", 500, kgf), opcao_aco("CA-60", 600, kgf), opcao_aco("CA-25", 250, kgf)], "500"),
                num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"),
                lista("caa", "Agressividade", vec![op("1", "I"), op("2", "II"), op("3", "III"), op("4", "IV")], "2"), num("cob", "Cobrimento", Some("cm"), "3"),
                num_opc("dl", "d' até o eixo", Some("cm"), "automático"), num("dagg", "Agregado dmáx", Some("mm"), "19"),
                lista("comb", "Combinação última", vec![op("agrupada", "NBR 6118: 1,40 e 1,40"), op("agrupada8681", "NBR 8681 agrupada: 1,35 e 1,50"), op("separada", "Separada: 1,35 pp, 1,50 g e 1,50 q"),
                    op("especial", "Especial ou construção: 1,25 e 1,30"), op("excepcional", "Excepcional: 1,15 e 1,00"), op("custom", "Personalizada")], "agrupada"),
                num("gpp", "γ peso próprio", None, "1,4").se("comb", "custom"), num("gg", "γg", None, "1,4").se("comb", "custom"), num("gq", "γq", None, "1,4").se("comb", "custom"), num("gfav", "γg favorável", None, "1").se("comb", "custom"),
            ], "d' vai da face até o eixo da barra; em branco, sai do cobrimento.").com_resumo(super::materiais),
            secao_fechada("Efeitos locais de 2ª ordem", vec![
                alterna("metodo", vec![op("curvatura", "Curvatura"), op("rigidez", "Rigidez κ")], "curvatura"),
                num("phiFl", "φ de fluência", None, "1,5"),
            ], "Pilar-padrão com curvatura ou com rigidez κ aproximadas, para λ até 90 (15.8.3.3). A rigidez κ vale para seção retangular; nas outras o programa usa a curvatura. O φ só entra na estimativa com λ acima de 90.")
                .com_resumo(|v| if v.txt("metodo") == "rigidez" { "rigidez κ" } else { "curvatura" }.into()),
            secao_fechada("Detalhamento", vec![marca("arranque", "Arranque com emenda por traspasse", true), marca("grampos", "Grampos nas barras que o canto do estribo não segura", true)], "")
                .com_resumo(|v| match (v.marcado("arranque"), v.marcado("grampos")) { (true, true) => "arranque e grampos", (true, false) => "arranque", (false, true) => "grampos", _ => "sem arranque" }.into()),
            secao_fechada("Cortante", vec![
                marca("cortante", "Verificar o cortante", false), num("ct_Vx", "Vx", Some("kN"), "35").se("cortante", "1"), num("ct_Vy", "Vy", Some("kN"), "20").se("cortante", "1"),
            ], "Triagem. Valores característicos, os mesmos em todos os lances.").com_resumo(|v| if v.marcado("cortante") { "triagem" } else { "não verificar" }.into()),
            secao_fechada("Consolo curto", vec![
                marca("consolo", "Consolo no lance mostrado", false),
                num("co_Vk", "V", Some("kN"), "180").se("consolo", "1"), num("co_Hk", "H", Some("kN"), "36").se("consolo", "1"), num("co_a", "a, carga à face", Some("cm"), "25").se("consolo", "1"),
                num("co_h", "Altura h", Some("cm"), "45").se("consolo", "1"), num("co_b", "Largura b", Some("cm"), "20").se("consolo", "1"),
            ], "Triagem. V e H são característicos.").com_resumo(|v| if v.marcado("consolo") { "triagem" } else { "não há" }.into()),
            secao_fechada("Situação de incêndio", vec![
                lista("trrf", "TRRF", vec![op("0", "Não verificar"), op("30", "30 min"), op("60", "60 min"), op("90", "90 min"), op("120", "120 min"), op("180", "180 min")], "0"),
                lista("faces", "Exposição ao fogo", vec![op("1", "Uma face (Tabela 12)"), op("multi", "Mais de uma face")], "1"),
                num("mfi", "μfi = NSd,fi / NRd", None, "0,70").se("faces", "multi"),
            ], "NBR 15200:2024.").com_resumo(super::incendio),
            secao_fechada("Levar à fundação", vec![
                lista("lev_fund", "Fundação", vec![op("sap", "Sapata"), op("blo", "Bloco sobre estacas")], "sap"),
            ], "O botão \"Levar à fundação\", embaixo, passa as ações características da base do lance de baixo, a seção do pilar e a combinação.").com_resumo(|v| if v.txt("lev_fund") == "blo" { "bloco" } else { "sapata" }.into()),
        ] }
    }

    /// O lance escolhido na tabela é o que o resultado mostra.
    fn linha_escolhida(&self, v: &mut Valores, id: &str, r: usize) -> bool {
        let sim = POR_LANCE.contains(&id);
        if sim { v.definir("lance", &(r + 1).to_string()); }
        sim
    }
    fn linha_guardada(&self, v: &Valores, id: &str) -> usize { if POR_LANCE.contains(&id) { (v.num("lance") as usize).saturating_sub(1) } else { 0 } }
    /// Momentos e flambagem têm uma linha por lance.
    fn linha_mudou(&self, v: &mut Valores, id: &str, r: usize, entrou: bool) {
        if id != "lances" { return; }
        for g in ["mom", "fla"] {
            let mut l = v.grade(g);
            if entrou && r > 0 && r <= l.len() { l.insert(r, l[r - 1].clone()); }
            if !entrou && r < l.len() { l.remove(r); }
            v.def_grade(g, l);
        }
    }
    fn tabela_trocada(&self, v: &mut Valores, id: &str) {
        if id != "lances" { return; }
        let n = v.linhas("lances");
        for g in ["mom", "fla"] {
            let mut l = v.grade(g);
            if let Some(u) = l.last().cloned() { l.resize(n, u); }
            v.def_grade(g, l);
        }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular(v) }
}

pub fn entrada(v: &Valores) -> Result<pl::Entrada, Vec<String>> {
    let n = v.linhas("lances");
    let e: Vec<String> = [("mom", "de momentos"), ("fla", "de flambagem")].iter().filter(|(g, _)| v.linhas(g) != n)
        .map(|(g, r)| format!("São {n} {} e {} {} na tabela {r}: deixe uma linha por lance.", if n == 1 { "lance" } else { "lances" }, v.linhas(g), if v.linhas(g) == 1 { "linha" } else { "linhas" })).collect();
    if !e.is_empty() { return Err(e); }
    let k = v.num("lance");
    if !(k >= 1.0 && k <= n as f64 && k.fract() == 0.0) { return Err(vec![format!("Lance mostrado: escolha de 1 a {n}.")]); }
    let z = |id: &str| if vazio(v, id) { 0.0 } else { v.num(id) };
    let cz = |g: &str, r: usize, c: usize| if v.cel(g, r, c).trim().is_empty() { 0.0 } else { v.cel_num(g, r, c) };
    let lances = (0..n).map(|r| {
        let c = |i: usize| v.cel_num("lances", r, i);
        let m = |i: usize| cz("mom", r, i);
        let nome = v.cel("lances", r, 0).trim();
        pl::Lance { nome: if nome.is_empty() { format!("Lance {}", r + 1) } else { nome.to_string() }, secao: v.cel("lances", r, 1).to_string(), hx: c(2), D: c(2), hy: c(3), t: c(4), L: c(5), Nk_g: cz("lances", r, 6), Nk_q: cz("lances", r, 7),
            kx: v.cel_num("fla", r, 0), vincx: v.cel("fla", r, 1).to_string(), ky: v.cel_num("fla", r, 2), vincy: v.cel("fla", r, 3).to_string(), phi_adot: v.cel("fla", r, 4).trim().parse().unwrap_or(0.0),
            Mx_t: m(0), Mx_b: m(1), My_t: m(2), My_b: m(3), Mxq_t: m(4), Mxq_b: m(5), Myq_t: m(6), Myq_b: m(7) }
    }).collect();
    let (gpp, gg, gq, gfav) = match pl::gamas(v.txt("comb")) { Some((a, b, c)) => (a, b, c, 1.0), None => (v.num("gpp"), v.num("gg"), v.num("gq"), v.num("gfav")) };
    Ok(pl::Entrada {
        fck: v.num("fck"), fyk: v.num("fyk"), gc: v.num("gc"), gs: v.num("gs"), gpp, gg, gq, gfav, caa: json!(v.num("caa") as i64), cob: v.num("cob"), dl: z("dl"),
        dagg: if vazio(v, "dagg") { 19.0 } else { v.num("dagg") }, phiFl: v.num("phiFl"), pp: v.marcado("pp"), metodo: v.txt("metodo").into(), arranque: v.marcado("arranque"), grampos: v.marcado("grampos"),
        consolo: v.marcado("consolo").then(|| pl::EntConsolo { Vk: v.num("co_Vk"), Hk: z("co_Hk"), a: v.num("co_a"), h: v.num("co_h"), b: v.num("co_b") }),
        cortante: v.marcado("cortante").then(|| pl::EntCortante { Vx: z("ct_Vx"), Vy: z("ct_Vy") }),
        trrf: json!(v.num("trrf") as i64), faces: v.txt("faces").into(), mfi: v.num("mfi"), lanceConsolo: k as usize - 1, lances,
    })
}

/// Leva as ações da base do lance de baixo para a sapata (`sap`) ou o bloco (`blo`).
pub fn levar_para_fundacao(v: &Valores, json: &Value, alvo: &str, destino: &mut Valores) -> Result<String, String> {
    let e = entrada(v).map_err(|e| e.join(" "))?;
    super::fundacao::do_pilar(&json!(e), json, alvo, destino)
}

/// Casos antigos (um lance só, com b, h e um γf único): passa para as tabelas de lances.
pub fn ajustar_caso(valores: &mut Value) {
    if valores.get("tipo").is_none() || valores.get("#grades").is_some() { return; }
    let g = |k: &str, pad: &str| { let t = js(valores, k); if t.trim().is_empty() { pad.to_string() } else { t } };
    let circ = g("tipo", "R") == "C";
    let (lex, vx) = (g("lex", "300"), g("vincx", "biapoiado"));
    let (ley, vy) = if circ { (lex.clone(), vx.clone()) } else { (g("ley", "300"), g("vincy", "biapoiado")) };
    let nb = crate::unid::parse_br;
    let ky = format!("{}", nb(&ley) / nb(&lex)).replace('.', ",");
    let m = |k: &str| if circ && k.ends_with('y') { "0".to_string() } else { g(k, "0") };
    let phi = g("phi", "auto");
    let grades = json!({
        "lances": [["Térreo", if circ { "C" } else { "R" }, if circ { g("D", "40") } else { g("b", "20") }, g("h", "40"), "20", lex, g("N", "0"), "0"]],
        "mom": [[m("MAx"), m("MBx"), m("MAy"), m("MBy"), "0", "0", "0", "0"]],
        "fla": [["1", vx, ky, vy, if phi == "auto" { "0".to_string() } else { phi }]],
    });
    let gf = g("gf", "1,4");
    for k in ["gpp", "gg", "gq"] { valores[k] = json!(gf); }
    valores["comb"] = json!("custom");
    valores["pp"] = json!("0");
    valores["#grades"] = grades;
}

/// Soma a reação do apoio escolhido na Viga completa à normal do lance escolhido do pilar. `json` é o resultado de `calcular` da viga.
pub fn receber_da_viga(viga: &Valores, json: &Value, pil: &mut Valores) -> Result<String, String> {
    let rs = json["reacoes"].as_array().ok_or("Corrija os dados da viga antes de levar a reação.")?;
    let livre = |k: usize| viga.cel("ap", k, 0) == "livre";
    let a = viga.txt("lev_apoio").trim().parse::<usize>().unwrap_or(0);
    if a < 1 || a > rs.len() || livre(a - 1) { return Err(format!("Escolha um apoio de 1 a {} que não seja livre.", rs.len())); }
    let n = pil.linhas("lances");
    let k = viga.txt("lev_lance").trim().parse::<usize>().unwrap_or(0);
    if k < 1 || k > n { return Err(format!("O pilar tem {n} {}: escolha um lance de 1 a {n}.", if n == 1 { "lance" } else { "lances" })); }
    let (g, q) = (super::jn(&rs[a - 1], "Gk"), super::jn(&rs[a - 1], "Qkmax"));
    let cel = |r: usize, c: usize| if pil.cel("lances", r, c).trim().is_empty() { 0.0 } else { pil.cel_num("lances", r, c) };
    let atual: Vec<(f64, f64)> = (0..n).map(|r| (cel(r, 6), cel(r, 7))).collect();
    if atual.iter().any(|x| !x.0.is_finite() || !x.1.is_finite()) { return Err("A força normal de um lance do pilar não é um número.".into()); }
    let novo = pl::somarReacao(&atual, k - 1, g, q, viga.marcado("lev_abaixo")).ok_or("A reação da viga não é um número.")?;
    let kgf = pil.kgf;
    for (r, x) in novo.iter().enumerate() {
        if *x == atual[r] { continue; }
        for (c, y) in [(6, x.0), (7, x.1)] { let t = crate::unid::int_para_texto(&format!("{y}").replace('.', ","), "kN", kgf); pil.def_cel("lances", r, c, &t); }
    }
    pil.definir("lance", &k.to_string());
    let nome = pil.cel("lances", k - 1, 0).to_string();
    Ok(crate::unid::converter_texto(&format!("Lance {nome}: somados G {} kN e Q {} kN do apoio P{a}. Agora N permanente é {} kN e variável, {} kN.", fm(g, 1), fm(q, 1), fm(novo[k - 1].0, 1), fm(novo[k - 1].1, 1)), kgf))
}

fn dir_texto(e: &str, d: &pl::Direcao) -> String {
    let c = if d.abaixo { " O momento informado é menor que o mínimo, que passa a valer." } else { "" };
    let t = format!("M{e}: λ = {}", fm(d.lam, 1));
    if !d.segunda { return format!("{t}, até λ1 = {}: sem 2ª ordem local. Md = {} kN·m.{c}", fm(d.lam1, 1), fm(d.Md, 1)); }
    format!("{t}, acima de λ1 = {}: 2ª ordem pelo pilar-padrão ({}). Md = {} kN·m.{c}", fm(d.lam1, 1), if d.kappa.is_none() { "curvatura" } else { "rigidez κ" }, fm(d.Md, 1))
}

fn calcular(v: &Valores) -> Resultado {
    let inp = match entrada(v) { Ok(i) => i, Err(e) => return erros(&e) };
    let r = match pl::calcular(&inp) { Ok(r) => r, Err(e) => return erros(&e.erros) };
    let (at, varios, kgf) = (inp.lanceConsolo, r.lances.len() > 1, v.kgf);
    let lr = &r.lances[at];
    let cb = &lr.combos[0];
    let ruins: Vec<String> = r.verificacoes.iter().filter(|x| x.v.status == "Revisar").map(|x| {
        let mut c = x.v.nome.chars();
        let nome = c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default();
        if varios && !x.lance.is_empty() { format!("{}, {nome}", x.lance) } else { nome }
    }).collect();
    let texto = if !ruins.is_empty() { format!("Não passa: {}.", ruins.join("; ")) } else {
        format!("As {} verificações passam.{}", r.verificacoes.len(), match r.pendencias.len() { 0 if r.status == "Pendente" => " Há triagens para completar.".to_string(), 0 => String::new(), 1 => " Há 1 aviso para conferir.".into(), n => format!(" Há {n} avisos para conferir.") })
    };
    let tom = |s: &str| match s { "Atende" => Tom::Ok, "Pendente" => Tom::Aviso, _ => Tom::Ruim };
    let pil = |s: &str| format!("@{} {s}", match s { "Atende" => "ok", "Pendente" => "warn", _ => "bad" });
    let mut blocos = vec![Bloco::Status { chips: vec![chip(tom(&r.status), &r.status)], texto }];
    blocos.push(Bloco::Kpis(vec![
        kpi("Armadura", rot_b(&lr.sol), None, ""),
        kpi("Taxa de aço ρ", fm(lr.rho, 2), Some("%"), ""),
        kpi("Força normal Nd", fm(lr.Nd, 0), Some("kN"), ""),
        kpi("Esbeltez, Mx e My", format!("{} e {}", fm(cb.dx.lam, 0), fm(cb.dy.lam, 0)), None, ""),
        kpi("Md/MRd", eta_txt(lr.sol.eta), None, "limite 1,00"),
    ]));
    // o que pede atenção vai para a coluna; como a conta foi feita, para o miolo
    let mut ck: Vec<Check> = r.pendencias.iter().map(|p| check(Tom::Aviso, p.clone())).collect();
    if lr.gn > 1.0 { ck.push(check(Tom::Aviso, format!("Menor dimensão de {} cm, menos de 19 cm: esforços multiplicados por γn = {} (Tabela 13.1).", fm(lr.sp.bMin, 0), fm(lr.gn, 2)))); }
    if !ck.is_empty() { blocos.push(Bloco::Checks(ck)); }
    blocos.push(Bloco::Figura(Figura { svg: fig_secao(&inp, lr), legenda: format!("Seção do lance {}, em escala. Linha interna: estribo. Tracejado: grampos.", lr.lc.nome) }));
    blocos.push(Bloco::Titulo("Menor arranjo por bitola".into()));
    blocos.push(Bloco::Tabela(Tabela {
        cab: vec![col("Barras", None, false), col("As (cm²)", None, true), col("Md/MRd", None, true), col("Situação", None, false)],
        linhas: pl::opcoes(&inp, at).iter().map(|x| {
            let on = x.phi == lr.sol.phi && x.n == Some(lr.sol.n);
            let nome = if x.ok { format!("{} Ø{}", x.n.unwrap_or(0), fp(x.phi)) } else { format!("Ø{}", fp(x.phi)) };
            vec![if on { format!("**{nome}") } else { nome }, x.As.map_or("—".into(), |a| fm(a, 2)), x.eta.map_or("—".into(), eta_txt), if x.ok { if on { "@ok mostrado".into() } else { "@ok atende".into() } } else { format!("@warn {}", x.motivo) }]
        }).collect(),
    }));
    blocos.push(Bloco::Nota("Para fixar uma bitola, escolha-a em \"Flambagem e bitola\".".into()));
    if varios {
        blocos.push(Bloco::Titulo("Lances".into()));
        blocos.push(Bloco::Tabela(Tabela {
            cab: vec![col("Lance", None, false), col("Nd (kN)", Some("kN"), true), col("Mdx (kN·m)", Some("kN·m"), true), col("Mdy (kN·m)", Some("kN·m"), true), col("λ", None, true), col("Armadura", None, false), col("Estribo", None, false), col("Md/MRd", None, true)],
            linhas: r.lances.iter().enumerate().rev().map(|(k, l)| vec![if k == at { format!("**{}", l.lc.nome) } else { l.lc.nome.clone() }, fm(l.Nd, 0), fm(l.combos[0].dx.Md, 1), fm(l.combos[0].dy.Md, 1), fm(l.lam, 0), rot_b(&l.sol), rot_e(l), eta_txt(l.sol.eta)]).collect(),
        }));
    }
    blocos.push(Bloco::Titulo(format!("Verificações do lance {}", lr.lc.nome)));
    blocos.push(Bloco::Tabela(Tabela {
        cab: vec![col("Verificação", None, false), col("Valor", None, true), col("Limite", None, true), col("Uso", None, true), col("Situação", None, false)],
        linhas: r.verificacoes.iter().filter(|x| x.idx == at as i64 || x.idx == -1).map(|x| {
            let w = &x.v;
            let casas = if w.unidade == "mm" || w.unidade == "cm" || w.id == "lambda" { 1 } else { 2 };
            let val = |y: Option<f64>| match y { None => "—".into(), Some(y) if w.id == "flexao" => eta_txt(y), Some(y) => format!("{} {}", fm(y, casas), w.unidade).trim_end().to_string() };
            vec![format!("{} ({})", w.nome, w.item), val(w.valor), format!("{} {}", if w.sentido == ">=" { "≥" } else { "≤" }, val(w.limite)),
                 match w.razao { Some(z) if z <= 9.0 => format!("{}%", fm(z * 100.0, 0)), _ => "—".into() }, pil(w.status)]
        }).collect(),
    }));
    let mut como = vec![check(Tom::Info, dir_texto("x", &cb.dx)), check(Tom::Info, dir_texto("y", &cb.dy)),
        check(Tom::Info, format!("A outra combinação, sem a variável e com γ favorável, tem Nd = {} kN e Md/MRd = {}.", fm(lr.NdMin, 0), eta_txt(lr.sol.det[1].eta)))];
    if inp.arranque { como.push(check(Tom::Info, format!("Emenda por traspasse: l0t = {} cm.", fm(lr.l0t, 0)))); }
    blocos.push(Bloco::Titulo("Esforços de cálculo".into()));
    blocos.push(Bloco::Checks(como));
    if varios {
        blocos.push(Bloco::Titulo("Elevação".into()));
        blocos.push(Bloco::Figura(Figura { svg: fig_elevacao(&r, at, kgf), legenda: String::new() }));
    }
    blocos.push(Bloco::Titulo("Diagrama de interação M × N".into()));
    let dg = pl::diagramas(lr, &r.m, None);
    let par = |a: &[pl::PontoMN]| a.iter().map(|p| (p.M, p.N)).collect::<Vec<_>>();
    blocos.push(Bloco::Colunas(
        vec![Bloco::Figura(Figura { svg: fig_mn(lr, &par(&dg.x), "x", kgf), legenda: String::new() })],
        vec![Bloco::Figura(Figura { svg: fig_mn(lr, &par(&dg.y), "y", kgf), legenda: String::new() })],
    ));
    blocos.push(Bloco::Nota("Região azul: esforços de cálculo que a seção resiste com o momento num só plano. Losango: MRd com N = Nd. Ponto: momento de cálculo. A verificação usa os dois momentos juntos.".into()));
    let q = &r.quantitativo;
    let massa = |phi: f64| fce_core::nucleo::massa_linear(phi);
    blocos.push(Bloco::Titulo("Quantitativo de aço".into()));
    let mut linhas: Vec<Vec<String>> = q.posicoes.iter().map(|p| vec![p.pos.clone(), p.desc.into(), p.lances.join(", "), fp(p.phi), fm(p.q, 0), fm(p.comp, 0), fm(p.q * p.comp / 100.0 * massa(p.phi), 1)]).collect();
    linhas.push(vec!["**Total".into(), "sem perdas".into(), String::new(), String::new(), String::new(), String::new(), fm(q.kg, 1)]);
    blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Pos.", None, false), col("Barra", None, false), col("Lances", None, false), col("Ø (mm)", None, true), col("Quant.", None, true), col("Compr. (cm)", None, true), col("Peso (kg)", None, true)], linhas }));
    blocos.push(Bloco::Nota(format!("Com 10 % de perdas: {} kg. Concreto: {} m³, taxa de {} kg/m³.", fm(q.kgPerdas, 1), fm(q.volume, 2), fm(q.taxa, 0))));

    let nota_base = [
        "Os esforços de 1ª ordem são os informados. Efeitos globais de 2ª ordem (nós móveis) e a análise do pórtico ficam por sua conta.",
        "A armadura é a mesma em toda a altura do lance, em anel, com uma barra em cada vértice. O concreto deslocado pelas barras comprimidas não é descontado.",
        "Cortante e consolo são triagem e deixam o resultado pendente. Punção, ligação com a fundação e ancoragem do tirante não são verificadas.",
    ];
    let mem = memoria_texto(v.txt("nome").trim(), &r, &inp);
    let v: Vec<Value> = r.verificacoes.iter().filter(|x| x.idx == at as i64 || x.idx == -1).filter_map(|x| serde_json::to_value(&x.v).ok()).collect();
    let usos = super::usos(&v, |id| Some(match id {
        "cobrimento" => "Cobrimento", "flexao" => "Flexão oblíqua", "estribo" => "Estribos", "bmin" => "Menor dimensão", "asmin" => "Armadura mínima", "lambda" => "Esbeltez", "emenda" => "Emenda no lance",
        "biela" => "Biela, cortante", "asw" => "Estribo, cortante", "consoloTau" => "Biela do consolo", "consoloAd" => "a/d do consolo",
        x if x.starts_with("fogo") => "Incêndio",
        _ => return None,
    }));
    Resultado { blocos, usos, memoria: super::memoria("pil", &mem), base: base_normativa("pilares", &nota_base, lr.incendio.as_ref().map(|_| "pil")), json: serde_json::to_value(&r).unwrap_or_default(), entrada: json!(inp), ..Default::default() }
}

fn memoria_texto(nome: &str, r: &pl::Projeto, inp: &pl::Entrada) -> Vec<String> {
    let f = fm;
    let m = &r.m;
    let lt = |s: &pl::SecaoPilar| if s.tipo == "C" { format!("circular D = {} cm", f(s.D, 1)) } else {
        format!("{} {} × {} cm{}", if s.tipo == "R" { "retangular" } else { &s.tipo }, f(s.hx, 1), f(s.hy, 1), if s.tipo == "R" { String::new() } else { format!(", t = {} cm", f(s.t, 1)) }) };
    let mm = |x: &str| if x == "max" { "máx" } else { "mín" };
    let mut l: Vec<String> = vec![
        format!("Pilar {nome}, {} {}", r.lances.len(), if r.lances.len() > 1 { "lances" } else { "lance" }),
        format!("Concreto: fck = {} MPa, fcd = {} MPa, ηc = {}, pico 0,85·ηc·fcd = {} MPa, εc2 = {} ‰, εcu = {} ‰", f(m.fck, 0), f(m.fcd, 2), f(m.etac, 3), f(m.sig0 * 10.0, 2), f(m.ec2 * 1000.0, 2), f(m.ecu * 1000.0, 2)),
        format!("Aço: fyk = {} MPa, fyd = {} MPa, Es = 210 GPa", f(m.fyk, 0), f(m.fyd * 10.0, 1)),
        format!("Ações: γ = {} (peso próprio), {} (permanente), {} (variável); γ favorável = {}", f(inp.gpp, 2), f(inp.gg, 2), f(inp.gq, 2), f(inp.gfav, 2)),
    ];
    for z in &r.lances {
        let (o, lc) = (&z.sol, &z.lc);
        l.push(String::new());
        l.push(format!("LANCE {}: {}, L = {} cm, Ac = {} cm²", lc.nome, lt(&z.sp), f(lc.L, 0), f(z.sp.Ac, 1)));
        l.push(format!("γn = {}{}", f(z.gn, 3), if z.gn > 1.0 { format!(" (1,95 − 0,05·{}, Tabela 13.1)", f(z.sp.bMin, 0)) } else { String::new() }));
        l.push(format!("Nd,máx = {} × ({} × {} kN + {} × {} kN + {} × {} kN) = {} kN, ν = {}", f(z.gn, 3), f(inp.gpp, 2), f(z.pp, 2), f(inp.gg, 2), f(lc.Nk_g, 1), f(inp.gq, 2), f(lc.Nk_q, 1), f(z.Nd, 1), f(z.nu, 3)));
        l.push(format!("Nd,mín = {} × {} × ({} kN + {} kN) = {} kN, sem a variável", f(z.gn, 3), f(inp.gfav, 2), f(z.pp, 2), f(lc.Nk_g, 1), f(z.NdMin, 1)));
        for cb in &z.combos {
            l.push(format!("  Com Nd,{}:", mm(cb.modo)));
            for (e, d) in [("x", &cb.dx), ("y", &cb.dy)] {
                l.push(format!("  M{e} (h = {} cm): ℓe = {} cm, λ = {}; MA = {} kN·m, MB = {} kN·m, M1d,mín = {} kN·m; αb = {}; e1 = {} cm; λ1 = {}", f(d.h, 1), f(d.le, 0), f(d.lam, 1), f(d.MA, 2), f(d.MB, 2), f(d.M1min, 2), f(d.ab, 3), f(d.e1, 2), f(d.lam1, 1)));
                let flu = d.Mflu != 0.0;
                if !d.segunda { l.push(format!("    {}Md = {} kN·m", if flu { "" } else { "λ ≤ λ1, sem 2ª ordem local: " }, f(d.Md, 2))); }
                else if let Some(k) = d.kappa { l.push(format!("    κ = 32·(1 + 5·Md/(h·Nd))·ν = {} → Md = {} kN·m", f(k, 1), f(d.Md, 2))); }
                else { l.push(format!("    1/r = {}·10⁻⁴ cm⁻¹, e2 = {} cm, M2 = {} kN·m{} → Md = máx(máx(αb·M1d,A; M1d,mín) + M2; M1d,A) = {} kN·m", f(d.invr * 1e4, 3), f(d.e2, 2), f(d.M2, 2), if flu { format!(", fluência {} kN·m (estimativa)", f(d.Mflu, 2)) } else { String::new() }, f(d.Md, 2))); }
            }
        }
        l.push(format!("As,mín = máx(0,15·Nd/fyd; 0,004·Ac) = {} cm², As,máx = 0,04·Ac = {} cm² (0,08·Ac na emenda)", f(z.AsMin, 2), f(z.AsMax, 2)));
        l.push(format!("Arranjo: {}, As = {} cm² (ρ = {} %), d' = {} cm", rot_b(o), f(o.As, 2), f(z.rho, 2), f(o.dl, 2)));
        for (k, q) in o.det.iter().enumerate() {
            let cb = &z.combos[k];
            l.push(format!("  Nd,{}: Md = √(Mx² + My²) = {} kN·m; MRd na mesma direção = {} kN·m; Md/MRd = {}", mm(q.modo), f(cb.dx.Md.hypot(cb.dy.Md), 2), f(q.MRd, 2), eta_txt(q.eta)));
        }
        l.push(format!("  MRd,x = {} kN·m e MRd,y = {} kN·m para Nd,máx", f(z.MRdx, 2), f(z.MRdy, 2)));
        l.push(format!("Estribo: {} cm (limite {} cm){}", rot_e(z), f(z.sMax, 1), if z.grampos.is_empty() { String::new() } else { format!("; {} barra(s) com grampo suplementar, fora da proteção dos cantos", z.grampos.len()) }));
        l.push(format!("Emenda: η1 = {}, fbd = {} MPa, lb = {} cm, lb,nec = {} cm, l0t = {} cm", f(z.eta1, 2), f(z.fbd, 2), f(z.lb, 1), f(z.lbnec, 1), f(z.l0t, 1)));
        if let Some(c) = &z.cort {
            for (e, q) in [("Vx", c.x), ("Vy", c.y)] { l.push(format!("Cortante {e} (triagem): Vd = {} kN, VRd2 = {} kN, Vc = {} kN, Asw/s = {} cm²/m", f(q.Vd, 1), f(q.VRd2, 1), f(q.Vc, 1), f(q.req * 100.0, 2))); }
        }
    }
    if let Some(c) = &r.consolo {
        l.push(String::new());
        l.push(format!("Consolo (triagem): Vd = {} kN, Hd = {} kN, d = {} cm, a/d = {}, τ = {} MPa (limite {} MPa)", f(c.Vd, 1), f(c.Hd, 1), f(c.d, 1), f(c.ad, 2), f(c.tau * 10.0, 2), f(c.tauLim * 10.0, 2)));
        l.push(format!("Tirante: As = maior entre (Vd·a/d + Hd)/fyd{} e o mínimo da viga b × h = {} cm² → {} Ø{}; estribos horizontais {} cm²", if c.ad < 0.5 { ", (0,8·Vd/1,4 + Hd)/fyd" } else { "" }, f(c.AsTir, 2), c.n as i64, fp(c.phi), f(c.AsHor, 2)));
    }
    let q = &r.quantitativo;
    l.push(String::new());
    l.push(format!("Aço: {} kg; com 10 % de perdas, {} kg. Concreto: {} m³.", f(q.kg, 1), f(q.kgPerdas, 1), f(q.volume, 3)));
    l
}

// ---------------------------------------------------------------------------------------------- desenho

fn fig_secao(inp: &pl::Entrada, lr: &pl::ResLance) -> String {
    let (sp, o) = (&lr.sp, &lr.sol);
    let s = (170.0 / sp.hx).min(190.0 / sp.hy);
    let (ml, mt, w, h) = (40.0, 12.0, sp.hx * s, sp.hy * s);
    let (vw, vh) = (ml + w + 58.0, mt + h + 70.0);
    let (x, y) = (|a: f64| ml + (a + sp.cx) * s, |b: f64| mt + h - (b + sp.cy) * s);
    let fi = lr.phiEst / 10.0;
    let (sw, ins) = ((fi * s).max(1.2), inp.cob + fi / 2.0);
    let mut t = format!("<svg viewBox=\"0 0 {vw:.1} {vh:.1}\" width=\"{vw:.0}\">");
    let cam = |p: &[[f64; 2]]| format!("M{}Z", p.iter().map(|q| format!("{:.1} {:.1}", x(q[0]), y(q[1]))).collect::<Vec<_>>().join("L"));
    if let (Some(p), Some(e)) = (&sp.poly, pl::contornoInterno(sp, ins)) {
        t += &format!("<path d=\"{}\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.6\"/><path d=\"{}\" style=\"fill:none;stroke:var(--accent);stroke-linejoin:round;stroke-width:{sw:.1}\"/>", cam(p), cam(&e));
    } else {
        t += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.6\"/>", x(0.0), y(0.0), w / 2.0);
        t += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" style=\"fill:none;stroke:var(--accent);stroke-width:{sw:.1}\"/>", x(0.0), y(0.0), w / 2.0 - ins * s);
    }
    if inp.grampos {
        for k in &lr.grampos { let b = o.bars[*k]; t += &format!("<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" style=\"stroke:var(--accent);stroke-width:1;stroke-dasharray:4 3\"/>", x(b.x), y(b.y), x(0.0), y(0.0)); }
    }
    for b in &o.bars { t += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" style=\"fill:var(--ink)\"/>", x(b.x), y(b.y), (o.phi / 20.0 * s).max(2.2)); }
    let (yb, xr, x1, xm) = (mt + h + 14.0, ml + w + 18.0, ml + w, ml + w / 2.0);
    t += &format!("<path class=\"dm\" d=\"M{ml} {yb:.1}H{x1:.1}M{ml} {:.1}V{:.1}M{x1:.1} {:.1}V{:.1}\"/>", yb - 4.0, yb + 4.0, yb - 4.0, yb + 4.0);
    t += &format!("<text class=\"dt\" x=\"{xm:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{} = {} cm</text>", yb + 15.0, if sp.poly.is_none() { "D" } else { "hx" }, fm(sp.hx, 0));
    if sp.poly.is_some() {
        t += &format!("<path class=\"dm\" d=\"M{xr:.1} {mt}V{:.1}M{:.1} {mt}H{:.1}M{:.1} {:.1}H{:.1}\"/>", mt + h, xr - 4.0, xr + 4.0, xr - 4.0, mt + h, xr + 4.0);
        t += &format!("<text class=\"dt\" transform=\"translate({:.1} {:.1}) rotate(-90)\" text-anchor=\"middle\">hy = {} cm</text>", xr + 15.0, mt + h / 2.0, fm(sp.hy, 0));
    }
    t += &format!("<text class=\"lb\" x=\"{xm:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"font-weight:600\">{}</text>", yb + 34.0, rot_b(o));
    t += &format!("<text class=\"dt\" x=\"{xm:.1}\" y=\"{:.1}\" text-anchor=\"middle\">estribo {}</text>", yb + 49.0, rot_e(lr));
    t + "</svg>"
}

/// Lances empilhados, com a normal de cálculo e o maior Md/MRd de cada um.
fn fig_elevacao(r: &pl::Projeto, at: usize, kgf: bool) -> String {
    let (fk, un) = if kgf { (KGF_KN, "kgf") } else { (1.0, "kN") };
    let alt: f64 = r.lances.iter().map(|l| l.lc.L).sum();
    let hh = (90.0 * r.lances.len() as f64).clamp(210.0, 420.0);
    let e = hh / alt;
    let ew = e.min(64.0 / r.lances.iter().map(|l| l.sp.hx).fold(1.0, f64::max));
    let nm = r.lances.iter().map(|l| l.Nd.abs()).fold(1e-9, f64::max);
    let (ax, nx, nw) = (92.0, 236.0, 110.0);
    let mut y = 22.0 + hh;
    let mut t = format!("<svg viewBox=\"0 0 470 {:.0}\" width=\"470\">", hh + 44.0);
    t += &format!("<text class=\"lb\" x=\"{nx}\" y=\"12\">Nd ({un})</text><text class=\"lb\" x=\"{}\" y=\"12\">Md/MRd</text>", nx + nw + 22.0);
    for (k, l) in r.lances.iter().enumerate() {
        let (h, w) = (l.lc.L * e, (l.sp.hx * ew).max(10.0));
        let (y0, x0, ym, n) = (y - h, ax - w / 2.0, y - h / 2.0, l.Nd.abs() / nm * nw);
        t += &format!("<rect x=\"{x0:.1}\" y=\"{y0:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" style=\"fill:{};stroke:var(--ink);stroke-width:{}\"/>", if k == at { "var(--accent-soft)" } else { "var(--surface)" }, if k == at { 2.0 } else { 1.2 });
        let passo = (l.sEst * e).max(4.0);
        let mut i = y - 3.0;
        let mut d = String::new();
        while i > y0 + 2.0 { d += &format!("M{:.1} {i:.1}H{:.1}", x0 + 2.0, x0 + w - 2.0); i -= passo; }
        if !d.is_empty() { t += &format!("<path d=\"{d}\" style=\"stroke:var(--accent);stroke-width:.8;fill:none\"/>"); }
        t += &format!("<path d=\"M{:.1} {y:.1}V{y0:.1}M{:.1} {y:.1}V{y0:.1}\" style=\"stroke:var(--ink);stroke-width:1.4;fill:none\"/>", x0 + 3.5, x0 + w - 3.5);
        t += &format!("<text class=\"dt\" x=\"46\" y=\"{:.1}\" text-anchor=\"end\">{} cm</text><text class=\"lb\" x=\"134\" y=\"{:.1}\" style=\"font-weight:600\">{}</text><text class=\"dt\" x=\"134\" y=\"{:.1}\">{}</text>", ym + 4.0, fm(l.lc.L, 0), ym - 5.0,
            l.lc.nome.replace('&', "&amp;").replace('<', "&lt;"), ym + 10.0, rot_b(&l.sol));
        t += &format!("<rect x=\"{nx}\" y=\"{y0:.1}\" width=\"{n:.1}\" height=\"{h:.1}\" style=\"fill:var(--accent-soft);stroke:var(--accent)\"/><text class=\"dt\" x=\"{}\" y=\"{:.1}\">{}</text>", nx + 5.0, ym + 4.0, fm(l.Nd * fk, 0));
        t += &format!("<text class=\"lb\" x=\"{}\" y=\"{:.1}\" style=\"font-weight:600;fill:{}\">{}</text>", nx + nw + 22.0, ym + 4.0, if l.sol.eta <= 1.0 { "var(--ok)" } else { "var(--bad)" }, eta_txt(l.sol.eta).replace('>', "&gt;"));
        y = y0;
    }
    t += &format!("<path d=\"M50 {:.1}H134\" style=\"stroke:var(--ink);stroke-width:2.4\"/><text class=\"dt\" x=\"92\" y=\"{:.1}\" text-anchor=\"middle\">fundação</text>", 22.0 + hh, hh + 38.0);
    t + "</svg>"
}

/// Envoltória M × N de um plano (pontos em kN·m e kN).
fn fig_mn(lr: &pl::ResLance, arr: &[(f64, f64)], plano: &str, kgf: bool) -> String {
    let fk = if kgf { KGF_KN } else { 1.0 };
    let (u_m, u_n) = if kgf { ("kgf·m", "kgf") } else { ("kN·m", "kN") };
    let (wv, hv, ml, mr, mt, mb) = (300.0, 250.0, if kgf { 72.0 } else { 58.0 }, if kgf { 22.0 } else { 12.0 }, 24.0, 38.0);
    let (pw, ph) = (wv - ml - mr, hv - mt - mb);
    let pts: Vec<(f64, f64)> = arr.iter().map(|p| (p.0.max(0.0) * fk, p.1 * fk)).collect();
    let d1 = &lr.combos[0];
    let md = if plano == "x" { d1.dx.Md } else { d1.dy.Md } * fk;
    let mrd = if plano == "x" { lr.MRdx } else { lr.MRdy } * fk;
    let nd = lr.Nd * fk;
    let mmax = pts.iter().map(|p| p.0).chain([md, mrd]).fold(0.0, f64::max) * 1.06;
    let mmax = if mmax > 0.0 { mmax } else { 1.0 };
    let nmax = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).max(nd);
    let nmin = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min).min(nd);
    let sm = passo_nice(mmax, 4.0);
    let sn = passo_nice((nmax - nmin).max(1.0), 5.0);
    let mt_ = (mmax / sm - 1e-9).ceil() * sm;
    let mut nt = (nmax / sn - 1e-9).ceil() * sn;
    let nb = (nmin / sn + 1e-9).floor() * sn;
    if nt == nb { nt = nb + sn; }
    let x = |m: f64| ml + m / mt_ * pw;
    let y = |n: f64| mt + (nt - n) / (nt - nb) * ph;
    let mut t = format!("<svg viewBox=\"0 0 {wv} {hv}\" width=\"{wv}\">");
    let mut k = 0.0;
    while k * sm <= mt_ + 1e-9 {
        t += &format!("<line class=\"gd\" x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{mt}\" y2=\"{}\"/><text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
            x(k * sm), x(k * sm), mt + ph, x(k * sm), mt + ph + 14.0, fm(k * sm, if sm < 1.0 { 1 } else { 0 }));
        k += 1.0;
    }
    let mut k = (nb / sn - 1e-9).ceil();
    while k * sn <= nt + 1e-9 {
        t += &format!("<line class=\"gd\" x1=\"{ml}\" x2=\"{}\" y1=\"{:.1}\" y2=\"{:.1}\"/><text class=\"dt\" x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
            ml + pw, y(k * sn), y(k * sn), ml - 5.0, y(k * sn) + 4.0, fm(k * sn, 0));
        k += 1.0;
    }
    t += &format!("<line class=\"bz\" x1=\"{ml}\" x2=\"{ml}\" y1=\"{mt}\" y2=\"{}\"/>", mt + ph);
    if nb < 0.0 { t += &format!("<line class=\"bz\" x1=\"{ml}\" x2=\"{}\" y1=\"{:.1}\" y2=\"{:.1}\"/>", ml + pw, y(0.0), y(0.0)); }
    let d: Vec<String> = pts.iter().map(|p| format!("{:.1} {:.1}", x(p.0), y(p.1))).collect();
    t += &format!("<path class=\"dgf\" d=\"M{}Z\"/><path class=\"dgl\" d=\"M{}\"/>", d.join("L"), d.join("L"));
    t += &format!("<line x1=\"{ml}\" x2=\"{}\" y1=\"{:.1}\" y2=\"{:.1}\" style=\"stroke:var(--muted);stroke-width:1;stroke-dasharray:4 3\"/>", ml + pw, y(nd), y(nd));
    t += &format!("<text class=\"halo dt\" x=\"{}\" y=\"{:.1}\" text-anchor=\"start\">N = Nd = {}</text>", ml + 4.0, y(nd) - 9.0, fm(nd, 0));
    t += &format!("<path d=\"M{:.1} {:.1}l5 5l-5 5l-5 -5Z\" style=\"fill:var(--surface);stroke:var(--accent);stroke-width:1.6\"/>", x(mrd), y(nd) - 5.0);
    t += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" style=\"fill:{};stroke:var(--surface);stroke-width:1.2\"/>", x(md), y(nd), if md <= mrd + 1e-9 * fk { "var(--ok)" } else { "var(--bad)" });
    t += &format!("<text class=\"lb\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">M ({u_m})</text>", ml + pw / 2.0, hv - 5.0);
    t += &format!("<text class=\"lb\" transform=\"translate(9 {}) rotate(-90)\" text-anchor=\"middle\">N ({u_n})</text>", mt + ph / 2.0);
    let titulo = if lr.sp.poly.is_none() { format!("M{plano}") } else { format!("M{plano}, plano de h{}", if plano == "x" { "y" } else { "x" }) };
    t += &format!("<text class=\"lb\" x=\"{ml}\" y=\"14\" style=\"font-weight:600\">{titulo}</text>");
    t + "</svg>"
}
