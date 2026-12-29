//! Blocos sobre estacas (id `blo`, grupo Fundações). Modelo de bielas e tirantes (NBR 6118, 22.7),
//! 1 a 8 estacas em arranjos prontos ou coordenadas livres (até 16).
use super::fundacao::{self, tom};
use super::{base_normativa, erros, fm, jb, jlista, jn, js, memoria, opcao_aco, opcoes_fck, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use serde_json::{json, Map, Value};

pub struct Blocos;

const BITOLAS: [f64; 6] = [10.0, 12.5, 16.0, 20.0, 25.0, 32.0];

fn fp(p: f64) -> String { format!("{}", (p * 10.0).round() / 10.0).replace('.', ",") }

impl Modulo for Blocos {
    fn id(&self) -> &'static str { "blo" }
    fn titulo(&self) -> &'static str { "Blocos sobre estacas" }
    fn grupo(&self) -> &'static str { "Fundações" }

    fn formulario(&self, kgf: bool) -> Formulario {
        let ut = |t: &str| crate::unid::converter_texto(t, kgf);
        let arranjo = |c: Campo| c.se_nao("modo", "1").se_nao("modo", "livre");
        let mut modos: Vec<Opcao> = (1..=8).map(|n| op(&n.to_string(), &format!("{n} {}", if n == 1 { "estaca" } else { "estacas" }))).collect();
        modos.push(op("livre", "Livre (coordenadas)"));
        let mut tir = vec![op("auto", "Auto")];
        for b in BITOLAS { tir.push(op(&format!("{b}"), &format!("Ø{}", fp(b)))); }
        let mut mat = vec![
            lista("fck", "Concreto", opcoes_fck(kgf), "30"),
            lista("fyk", "Aço", vec![opcao_aco("CA-50", 500, kgf), opcao_aco("CA-60", 600, kgf), opcao_aco("CA-25", 250, kgf)], "500"),
            num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"), fundacao::caa(), lista("phiTir", "Ø dos tirantes", tir, "auto"),
        ];
        mat.extend(fundacao::combinacao());
        mat.push(num("gfav", "γg favorável", None, "1").se("comb", "custom"));
        mat.push(num("maj", "Majoração do tirante", None, "1"));
        Formulario { secoes: vec![
            secao("Estacas", vec![
                lista("modo", "Disposição das estacas", modos, "2"),
                arranjo(num("e", "Espaçamento", Some("cm"), "100")),
                num("phi", "Diâmetro", Some("cm"), "40"),
                lista("forma3", "Formato (3 estacas)", vec![op("tri", "Triangular"), op("linha", "Em linha (retangular)")], "tri").se("modo", "3"),
                lista("forma6", "Formato (6 estacas)", vec![op("ret", "Retangular (2×3)"), op("hex", "Hexagonal")], "ret").se("modo", "6"),
                num_opc("Padm", "Carga admissível", Some("kN"), "opcional"),
                arranjo(lista("giro", "Giro do arranjo", vec![op("0", "0°"), op("90", "90°")], "0")),
                grade("coords", "Coordenadas das estacas", vec![coluna("x", "x", Some("cm")), coluna("y", "y", Some("cm"))], vec![vec!["-60", "0"], vec!["60", "0"]], 1, 16).linha("Estaca").se("modo", "livre"),
            ], "Coordenadas livres: origem no centro do pilar, x para a direita, y para cima; até 16 estacas; vale para blocos rígidos. A carga admissível é a da estaca, para comparar com a reação."),
            secao("Pilar e bloco", vec![
                num("ap", "Pilar em x", Some("cm"), "40"), num("bp", "Pilar em y", Some("cm"), "30"),
                num("h", "Altura do bloco", Some("cm"), "70"), num("c", "Cobrimento", Some("cm"), "4"),
            ], ""),
            secao_fechada("Cargas", vec![
                num("Ngk", "Permanente G", Some("kN"), "350"), num("Nqk", "Variável Q", Some("kN"), "150"),
                num("Mxg", "Mx permanente", Some("kN·m"), "0").se_nao("modo", "1"), num("Mxq", "Mx variável", Some("kN·m"), "0").se_nao("modo", "1"),
                num("Myg", "My permanente", Some("kN·m"), "0").se_nao("modo", "1"), num("Myq", "My variável", Some("kN·m"), "0").se_nao("modo", "1"),
                num("Hx", "Horizontal Hx", Some("kN"), "0").se_nao("modo", "1"), num("Hy", "Horizontal Hy", Some("kN"), "0").se_nao("modo", "1"),
                num("eexec", "Erro de execução", Some("cm"), "5"),
                marca("travado", "Bloco travado por vigas na direção sem estacas", true),
                marca("pp", &ut("Somar o peso do bloco (25 kN/m³); desmarcado, 5 % da permanente (NBR 6122:2022, 5.6)"), true),
            ], "Valores característicos. Mx > 0 carrega as estacas de y > 0 e My > 0, as de x > 0. O erro de execução é a excentricidade da estaca. O travamento só importa com uma estaca ou estacas em linha (NBR 6122:2022, 8.5.6.1).")
                .com_resumo(|v| super::par_gq(v, "Ngk", "Nqk", ["G", "Q"], "kN")),
            secao_fechada("Dimensões do bloco", vec![
                num_opc("Lx", "Lx do bloco", Some("cm"), "automático"), num_opc("Ly", "Ly do bloco", Some("cm"), "automático"),
                num("ev", "Folga além da estaca", Some("cm"), "15"), num("dl", "d' dos tirantes", Some("cm"), "8"),
            ], "Lx e Ly em branco: a estaca mais afastada mais a folga de cada lado. d' vai da face de baixo ao centro dos tirantes.")
                .com_resumo(|v| match (vazio(v, "Lx"), vazio(v, "Ly")) { (true, true) => "automáticas".into(), (a, b) => format!("{} × {}", if a { "auto" } else { v.txt("Lx") }, if b { "auto" } else { v.txt("Ly") }) }),
            secao_fechada("Materiais e ações", mat, &format!("Majoração 1,00 é a da norma. O 1,15 de planilhas de Blévot não está na NBR 6118. {}", fundacao::DICA_COMB)).com_resumo(super::materiais),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular(v) }
}

fn entrada(v: &Valores) -> Result<Value, String> {
    let o = |id: &str| if vazio(v, id) { 0.0 } else { v.num(id) };
    let modo = v.txt("modo");
    let mut m = Map::new();
    let (gg, gq, gfav) = fundacao::coef(v);
    for id in ["fck", "fyk", "gc", "gs", "ap", "bp", "phi", "h", "dl", "c", "caa", "maj"] { m.insert(id.into(), json!(v.num(id))); }
    for (k, x) in [("gg", gg), ("gq", gq), ("ggfav", gfav), ("Ng", v.num("Ngk")), ("Nq", o("Nqk")), ("eexec", o("eexec"))] { m.insert(k.into(), json!(x)); }
    for id in ["Mxg", "Mxq", "Myg", "Myq", "Hx", "Hy"] {
        let x = if modo == "1" { 0.0 } else { o(id) };
        if !x.is_finite() { return Err(format!("{id}: escreva um número.")); }
        m.insert(id.into(), json!(x));
    }
    m.insert("pp".into(), json!(v.marcado("pp")));
    m.insert("travado".into(), json!(v.marcado("travado")));
    for id in ["ev", "Lx", "Ly", "Padm"] { if !vazio(v, id) { let x = v.num(id); m.insert(id.into(), if x.is_finite() { json!(x) } else { json!(v.txt(id)) }); } }
    if !vazio(v, "eexec") && !v.num("eexec").is_finite() { return Err("Excentricidade de execução: escreva um número.".into()); }
    let pt = v.txt("phiTir");
    if pt != "auto" { if let Ok(x) = pt.parse::<f64>() { m.insert("phiTir".into(), json!(x)); } }
    if modo == "livre" {
        let mut est = Vec::new();
        for i in 0..v.linhas("coords") {
            if v.cel("coords", i, 0).trim().is_empty() && v.cel("coords", i, 1).trim().is_empty() { continue; }
            let (x, y) = (v.cel_num("coords", i, 0), v.cel_num("coords", i, 1));
            if !x.is_finite() || !y.is_finite() { return Err("Coordenadas inválidas: preencha x e y de cada estaca, em cm (ex.: -60 e 0).".into()); }
            est.push(json!({ "x": x, "y": y }));
        }
        m.insert("estacas".into(), Value::Array(est));
    } else {
        let n: u32 = modo.parse().unwrap_or(1);
        m.insert("n".into(), json!(n));
        if n == 3 { m.insert("forma".into(), json!(v.txt("forma3"))); }
        if n == 6 { m.insert("forma".into(), json!(v.txt("forma6"))); }
        if n > 1 { m.insert("e".into(), json!(v.num("e"))); }
        m.insert("giro".into(), json!(if n > 1 { v.txt("giro").parse::<f64>().unwrap_or(0.0) } else { 0.0 }));
    }
    Ok(Value::Object(m))
}

fn arr<'a>(r: &'a Value, k: &str) -> Vec<&'a Value> { r.get(k).and_then(|x| x.as_array()).map(|a| a.iter().collect()).unwrap_or_default() }
fn nums(r: &Value, k: &str) -> Vec<f64> { r.get(k).and_then(|x| x.as_array()).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default() }
fn opt_txt(o: &Value) -> String { format!("{} Ø{}", fm(jn(o, "n"), 0), fp(jn(o, "phi"))) }

fn calcular(v: &Valores) -> Resultado {
    let inp = match entrada(v) { Ok(i) => i, Err(e) => return erros(&[e]) };
    let r = match fce_core::api::chamar("VigaBlocos.dimensionar", std::slice::from_ref(&inp)) { Ok(r) => r, Err(e) => return erros(&[e]) };
    if !jb(&r, "ok") {
        let l = jlista(&r, "erros");
        return erros(&if l.is_empty() { vec![js(&r, "erro")] } else { l });
    }
    let (n, kgf) = (jn(&r, "n") as usize, v.kgf);
    let avisos = arr(&r, "avisos");
    let verif_lista = r["verificacoes"].as_array().cloned().unwrap_or_default();
    let verif = arr(&r, "verificacoes");
    let tirantes = arr(&r, "tirantes");
    let n_falha = verif.iter().filter(|x| !jb(x, "ok")).count();
    let asmax = tirantes.iter().map(|q| jn(q, "As")).fold(0.0_f64, f64::max);
    let mut blocos: Vec<Bloco> = Vec::new();

    let status = js(&r, "status");
    if status == "Pendente" {
        blocos.push(Bloco::Status { chips: vec![chip(tom(&status), "Pendente")], texto: "As contas atendem; falta conferir o que está marcado abaixo.".into() });
    } else if jb(&r, "aprovado") {
        let txt = if n == 1 { format!("As {} verificações passam.", verif.len()) } else { format!("A estaca mais carregada recebe {} kN. As {} verificações passam.", fm(jn(&r, "Rmax"), 0), verif.len()) };
        blocos.push(Bloco::Status { chips: vec![chip(Tom::Ok, "Atende")], texto: txt });
    } else {
        let t = if n_falha > 0 { if n_falha == 1 { "Uma verificação não passa.".to_string() } else { format!("{n_falha} verificações não passam.") } } else { "Há problema apontado abaixo.".to_string() };
        blocos.push(Bloco::Status { chips: vec![chip(Tom::Ruim, "Não atende")], texto: t });
    }

    let um = r.get("umaEstaca").cloned().unwrap_or(Value::Null);
    let theta = {
        let (a, b) = (jn(&r, "tgMin").atan().to_degrees(), jn(&r, "tgMax").atan().to_degrees());
        if fm(a, 0) == fm(b, 0) { format!("{}°", fm(a, 0)) } else { format!("{} a {}°", fm(a, 0), fm(b, 0)) }
    };
    blocos.push(Bloco::Kpis(vec![
        kpi("Carga de cálculo Nd", fm(jn(&r, "Nd"), 0), Some("kN"), ""),
        kpi("Reação máxima", fm(jn(&r, "Rmax"), 0), Some("kN"), ""),
        kpi("Reação mínima", fm(jn(&r, "Rmin"), 0), Some("kN"), ""),
        if n == 1 { kpi("Aço de fendilhamento", fm(jn(&um, "Asx").max(jn(&um, "Asy")), 2), Some("cm²"), "") }
        else { kpi("Aço do tirante", fm(asmax, 2), Some("cm²"), "") },
        if n == 1 { kpi("Bloco", format!("{} × {}", fm(jn(&r, "Lx"), 0), fm(jn(&r, "Ly"), 0)), Some("cm"), "") }
        else { kpi("Ângulo das bielas", theta, None, "") },
    ]));

    let ck: Vec<Check> = avisos.iter().map(|a| check(if js(a, "nivel") == "erro" { Tom::Ruim } else { Tom::Aviso }, js(a, "texto"))).collect();
    if !ck.is_empty() { blocos.push(Bloco::Checks(ck)); }
    blocos.push(Bloco::Figura(Figura { svg: fig_planta(&r, &inp, kgf), legenda: "Círculos: estacas, com número e Rk em kN. Faixas: tirantes, com As em cm². Tracejado: da estaca ao ponto da biela no pilar.".into() }));

    if n == 1 {
        blocos.push(Bloco::Titulo("Bloco de uma estaca".into()));
        blocos.push(Bloco::Tabela(Tabela {
            cab: vec![col("Direção", None, false), col("T (kN)", Some("kN"), true), col("As,calc (cm²)", None, true)],
            linhas: vec![vec!["x".into(), fm(jn(&um, "Tx"), 1), fm(jn(&um, "Asx"), 2)], vec!["y".into(), fm(jn(&um, "Ty"), 1), fm(jn(&um, "Asy"), 2)]],
        }));
        blocos.push(Bloco::Nota(format!("Fendilhamento: T = 0,25·(1 − a/b)·Nd por direção, com b = {} cm (lado do quadrado de mesma área da estaca). A norma pede considerar o efeito mas não dá a fórmula (a confirmar). Estribos e cintamento do arranque são do projetista.", fm(jn(&um, "bEq"), 1))));
    } else {
        // tirantes
        let mut lt: Vec<Vec<String>> = Vec::new();
        for q in &tirantes {
            let ops = arr(q, "opcoes");
            let o = ops.get(jn(q, "sug") as usize).copied().unwrap_or(&Value::Null);
            let anc = q.get("anc").cloned().unwrap_or(Value::Null);
            let cam = jn(o, "camadas");
            let lb = format!("{} / {}{}", fm(jn(&anc, "lbnec"), 0), fm(jn(&anc, "disp"), 0), if jn(&anc, "gancho") > 0.0 { " gancho" } else { "" });
            lt.push(vec![
                format!("{}–{}", jn(q, "i") as usize + 1, jn(q, "j") as usize + 1), fm(jn(q, "L"), 0), fm(jn(q, "T"), 1), fm(jn(q, "As"), 2),
                format!("{}{}", opt_txt(o), if cam > 1.0 { format!(" ({} camadas)", fm(cam, 0)) } else { String::new() }),
                fm(jn(o, "Asef"), 2), if jb(&anc, "ok") { lb } else { format!("@bad {lb}") },
            ]);
        }
        blocos.push(Bloco::Titulo("Tirantes entre estacas".into()));
        blocos.push(Bloco::Tabela(Tabela {
            cab: vec![col("Entre", None, false), col("L (cm)", None, true), col("T (kN)", Some("kN"), true), col("As (cm²)", None, true), col("Barras", None, false), col("As,ef (cm²)", None, true), col("lb,nec / disp. (cm)", None, true)],
            linhas: lt,
        }));
        let maj = jn(&inp, "maj");
        blocos.push(Bloco::Nota(format!("Barras (dentro da faixa de {} cm, 1,2φ da estaca) de face a face do bloco, com gancho onde a ponta reta não basta e ancoragem medida a partir da face interna da estaca (22.7.4.1.1). L = distância entre eixos das estacas. As,calc = {}T ÷ fyd, com fyd = {} MPa. Cada tirante adota a maior das forças que chegam das duas estacas. A bitola vem da opção \"Ø dos tirantes\" (automática = menos camadas, a partir de 12,5 mm e com até 10 barras se possível); o mínimo é de 2 barras.",
            fm(jn(&r, "faixaLargura"), 0), if (maj - 1.0).abs() < 1e-12 { String::new() } else { format!("{} × ", fm(maj, 2)) }, fm(jn(&r, "fyd"), 1))));
        // malha
        let ml = r.get("malha").cloned().unwrap_or(Value::Null);
        let mut lm: Vec<Vec<String>> = Vec::new();
        for (d, as_, por, ops) in [("x", jn(&ml, "Asx"), jn(&ml, "porMx"), arr(&ml, "opcoesX")), ("y", jn(&ml, "Asy"), jn(&ml, "porMy"), arr(&ml, "opcoesY"))] {
            let t: Vec<String> = ops.iter().filter(|o| jb(o, "ok")).take(3).map(|o| format!("Ø{} c/{}", fp(jn(o, "phi")), fm(jn(o, "s"), 0))).collect();
            lm.push(vec![format!("Barras em {d}"), fm(as_, 2), fm(por, 2), if as_ > 1e-9 { if t.is_empty() { "nenhuma atende".into() } else { t.join(" · ") } } else { "—".into() }]);
        }
        blocos.push(Bloco::Titulo("Malha de distribuição e armaduras construtivas".into()));
        blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Direção", None, false), col("As (cm²)", None, true), col("cm²/m", None, true), col("Opções", None, false)], linhas: lm }));
        let cons = r.get("construtivas").cloned().unwrap_or(Value::Null);
        blocos.push(Bloco::Nota(format!("Malha positiva em duas direções com 20 % da tração total de cada direção (22.7.4.1.2), uniformemente distribuída na largura do bloco. {}",
            if jb(&cons, "obrigatoria") { let o1 = |k: &str| format!("{} c/{}", opt_txt(&cons[k]), fm(jn(&cons[k], "s"), 0)); format!("Armaduras lateral e superior obrigatórias (22.7.4.1.5): em cima {} em x e {} em y (maior As ÷ 5); em cada face lateral {} (0,10 % de B·h). A norma não dá a quantidade: é a do programa.", o1("supX"), o1("supY"), o1("latF")) } else { String::new() })));
        let su = &r["suspensao"];
        if jb(su, "necessaria") { blocos.push(Bloco::Nota(format!("Armadura de suspensão (22.7.4.1.3): {} cm², necessária porque o espaçamento passa de {} cm (3h).", fm(jn(su, "As"), 2), fm(jn(su, "limite"), 0)))); }
    }

    blocos.push(Bloco::Titulo("Verificações".into()));
    blocos.push(super::tabela_verificacoes(&verif_lista, kgf, |_, un| if un == "MPa" || un.is_empty() { 2 } else { 1 }));

    // estacas e bielas
    let est = arr(&r, "estacas");
    let (rk, rd) = (nums(&r, "Rk"), nums(&r, "R"));
    let bielas = arr(&r, "bielas");
    let mut le: Vec<Vec<String>> = Vec::new();
    for (i, p) in est.iter().enumerate() {
        let mut l = vec![format!("{}", i + 1), format!("{}; {}", fm(jn(p, "x"), 1), fm(jn(p, "y"), 1)), fm(rk[i], 1), fm(rd[i], 1)];
        match bielas.get(i).filter(|b| jb(b, "ativa")) {
            Some(b) => {
                let m = |ok: bool, s: String| if ok { s } else { format!("@bad {s}") };
                l.push(format!("{}; {}", fm(jn(b, "qx"), 1), fm(jn(b, "qy"), 1)));
                l.push(m(jb(b, "okAng"), fm(jn(b, "theta"), 1)));
                l.push(m(jb(b, "okE"), fm(jn(b, "sigE"), 2)));
                l.push(m(jb(b, "okP"), fm(jn(b, "sigP"), 2)));
            }
            None => { for _ in 0..4 { l.push("—".into()); } }
        }
        le.push(l);
    }
    blocos.push(Bloco::Titulo("Estacas e bielas".into()));
    blocos.push(Bloco::Tabela(Tabela {
        cab: vec![col("Estaca", None, false), col("x; y (cm)", None, true), col("Rk (kN)", Some("kN"), true), col("Rd (kN)", Some("kN"), true), col("q (cm)", None, true), col("θ (°)", None, true), col("σe (MPa)", Some("MPa"), true), col("σp (MPa)", Some("MPa"), true)],
        linhas: le,
    }));
    let lim_est = if jb(&r, "temCTT") { format!("fcd2 = {} MPa (nó CTT, 2+ tirantes)", fm(jn(&r, "fcd2"), 2)) } else { format!("fcd3 = {} MPa (nó CCT)", fm(jn(&r, "fcd3"), 2)) };
    blocos.push(Bloco::Nota(format!("Rk (característica) e Rd (de cálculo) incluem a permanente, a variável e o peso do bloco. q = ponto da biela no pilar (origem no centro do pilar); θ = ângulo da biela com a horizontal; σe e σp = tensões da biela junto à estaca e ao pilar. Limites: fcd1 = {} MPa no pilar e {lim_est} na estaca (22.3.2).", fm(jn(&r, "fcd1"), 2))));

    // quantitativo
    let q = &r["quantitativo"];
    let mut lq: Vec<Vec<String>> = arr(q, "barras").iter().map(|b| vec![js(b, "descricao"), opt_txt(b), fm(jn(b, "comp"), 0), fm(jn(b, "massa"), 1)]).collect();
    lq.push(vec!["Aço".into(), String::new(), String::new(), format!("**{}", fm(jn(q, "massa"), 1))]);
    blocos.push(Bloco::Titulo("Quantitativo".into()));
    blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Barras", None, false), col("Quantidade", None, false), col("Comprimento (cm)", None, true), col("Massa (kg)", None, true)], linhas: lq }));
    blocos.push(Bloco::Nota(format!("Com 10 % de perdas, {} kg. Concreto {} m³ e forma {} m². O arranque do pilar e o das estacas não entram.", fm(jn(q, "massaPerdas"), 1), fm(jn(q, "volume"), 2), fm(jn(q, "forma"), 2))));

    // flexão na seção S1
    if let Some(s1) = r.get("flexaoS1").filter(|x| !x.is_null()) {
        let flexivel = !jb(&r["rigidez"], "ok");
        blocos.push(Bloco::Titulo(format!("Flexão na seção S1 (método simplificado{})", if flexivel { " · bloco flexível" } else { "" })));
        // My traciona as barras paralelas a x e Mx, as paralelas a y; x/d = 0 é falta de solução
        let ln = |rot: String, m: &str, d: &str| {
            let (ok, xd) = (jb(s1, &format!("ok{}", d.to_uppercase())), jn(s1, &format!("xd{d}")));
            let sem = !ok && !(xd > 0.0);
            let pedida = if sem { "—".to_string() } else { fm(jn(s1, &format!("As{d}")), 2) };
            vec![rot, fm(jn(s1, m), 1), if ok { pedida } else { format!("@bad {pedida}") }, fm(jn(s1, &format!("prov{}", d.to_uppercase())), 2), if sem { "—".into() } else { fm(xd, 3) }]
        };
        blocos.push(Bloco::Tabela(Tabela {
            cab: vec![col("Direção", None, false), col("M_Sd (kN·m)", Some("kN·m"), true), col("As pedida (cm²)", None, true), col("As detalhada (cm²)", None, true), col("x/d", None, true)],
            linhas: vec![
                ln(format!("Paralela a x (bw = Ly = {} cm)", fm(jn(&r, "Ly"), 0)), "My", "x"),
                ln(format!("Paralela a y (bw = Lx = {} cm)", fm(jn(&r, "Lx"), 0)), "Mx", "y"),
            ],
        }));
        blocos.push(Bloco::Nota(format!("Momento fletor na face do pilar (S1) considerando as estacas à frente da seção, como viga em balanço. {}",
            if flexivel { "Como o bloco é flexível, verifique também a punção (22.7.2.2)." } else { "Conferência complementar ao modelo de bielas e tirantes." })));
    }

    let mem = memoria_linhas(&r, &inp, &um);
    let nota_base = [
        "Modelo de bielas e tirantes tridimensional com bloco rígido, estacas de mesma rigidez e reações por bloco rígido (N e momentos nas duas direções). Forças horizontais entram só pelo momento na base; estacas tracionadas e interação solo-estrutura não são tratadas (22.7.3).",
        "O empuxo de cada estaca é decomposto nas duas linhas que a ligam às estacas vizinhas (ou numa só, se estiver alinhado); com 5 ou mais estacas essa distribuição é uma escolha de modelo.",
        "Não dimensiona o arranque do pilar, estacas tracionadas nem blocos flexíveis (punção): apenas avisa.",
        "Capacidade da estaca (geotécnica e estrutural) e espaçamento mínimo dependem da NBR 6122 e do tipo de estaca: informe a carga admissível para conferir a reação máxima.",
    ];
    let usos = super::usos(&verif_lista, |id| Some(match id {
        "anc" => "Ancoragem do tirante", "angmin" | "angmax" => "Inclinação da biela", "nopilar" => "Nó no pilar", "rigidez" => "Altura para ser rígido", "contato" => "Contato com o pilar", "padm" => "Carga admissível",
        "s1x" | "s1y" => "Flexão na face", "fend" => "Fendilhamento",
        x if x.starts_with("noestaca") => "Nó na estaca",
        _ => return None,
    }));
    Resultado { blocos, usos, memoria: memoria("blo", &mem), base: base_normativa("blocos", &nota_base, None), json: r, entrada: inp, ..Default::default() }
}

fn memoria_linhas(r: &Value, inp: &Value, um: &Value) -> Vec<String> {
    let f = fm;
    let n = jn(r, "n") as usize;
    let livre = inp.get("estacas").is_some();
    let fcd = jn(inp, "fck") / jn(inp, "gc");
    let mut l: Vec<String> = Vec::new();
    l.push("=== CÁLCULO ===".into());
    l.push(format!("Bloco sobre {} {} de Ø{} cm{}", n, if n == 1 { "estaca" } else { "estacas" }, f(jn(inp, "phi"), 0),
        if livre { " (coordenadas livres)".to_string() } else if n > 1 { format!(", e = {} cm, giro {}°", f(jn(inp, "e"), 1), f(jn(inp, "giro"), 0)) } else { String::new() }));
    l.push(format!("Bloco Lx × Ly × h = {} × {} × {} cm · d = h − d' = {} cm · pilar {} × {} cm", f(jn(r, "Lx"), 0), f(jn(r, "Ly"), 0), f(jn(r, "h"), 0), f(jn(r, "d"), 1), f(jn(inp, "ap"), 0), f(jn(inp, "bp"), 0)));
    l.push(format!("Materiais: fck = {} MPa, fcd = {} MPa; αv2 = {} → fcd1 = {} MPa (nó CCC), fcd3 = {} MPa (nó CCT) · fyk = {} MPa, fyd = {} MPa",
        f(jn(inp, "fck"), 0), f(fcd, 2), f(jn(r, "av2"), 3), f(jn(r, "fcd1"), 2), f(jn(r, "fcd3"), 2), f(jn(inp, "fyk"), 0), f(jn(r, "fyd"), 1)));
    l.push(format!("Cargas: Nk = {} kN (permanente) + {} kN (variável) = {} kN · γg = {}, γq = {} → Nd = {} kN · peso do bloco {} kN", f(jn(inp, "Ng"), 1), f(jn(inp, "Nq"), 1), f(jn(r, "Nk"), 1), f(jn(inp, "gg"), 2), f(jn(inp, "gq"), 2), f(jn(r, "Nd"), 1), f(jn(r, "Pp"), 1)));
    if n > 1 { l.push(format!("Momentos de cálculo na base (com H·h e a excentricidade de execução de {} cm): Mxd = {} kN·m, Myd = {} kN·m{}", f(jn(inp, "eexec"), 1), f(jn(r, "Mxd"), 2), f(jn(r, "Myd"), 2),
        if jn(r, "casos") > 1.0 { format!(" · envoltória de {} sentidos da excentricidade", f(jn(r, "casos"), 0)) } else { String::new() })); }
    let j = |k: &str| nums(r, k).iter().enumerate().map(|(i, x)| format!("{}: {} kN", i + 1, f(*x, 1))).collect::<Vec<_>>().join(" · ");
    l.push(format!("Reações Rk: {}", j("Rk")));
    l.push(format!("Reações Rd: {}", j("R")));
    if n == 1 {
        l.push(format!("Fendilhamento: Tx = {} kN → As = {} cm² · Ty = {} kN → As = {} cm²", f(jn(um, "Tx"), 1), f(jn(um, "Asx"), 2), f(jn(um, "Ty"), 1), f(jn(um, "Asy"), 2)));
    } else {
        l.push(String::new());
        l.push("Bielas (ponto no pilar, ρ = distância em planta da estaca ao ponto, tg θ = d/ρ, empuxo H = R·ρ/d):".into());
        for (i, b) in arr(r, "bielas").iter().enumerate() {
            if jb(b, "ativa") {
                l.push(format!("  estaca {}: q = ({}; {}) cm · ρ = {} cm · tg θ = {} (θ = {}°) · H = {} kN · σ estaca = {} MPa · σ pilar = {} MPa", i + 1,
                    f(jn(b, "qx"), 1), f(jn(b, "qy"), 1), f(jn(b, "rho"), 1), f(jn(b, "tg"), 3), f(jn(b, "theta"), 1), f(jn(b, "H"), 1), f(jn(b, "sigE"), 2), f(jn(b, "sigP"), 2)));
            }
        }
        l.push(String::new());
        l.push("Tirantes (maior das forças das duas pontas; As = majoração × T ÷ fyd):".into());
        for q in arr(r, "tirantes") {
            let ops = arr(q, "opcoes");
            let o = ops.get(jn(q, "sug") as usize).copied().unwrap_or(&Value::Null);
            let a = q.get("anc").cloned().unwrap_or(Value::Null);
            l.push(format!("  {}–{}: L = {} cm · T = {} kN · As = {} cm² → {} (As,ef = {} cm²) · fbd = {} MPa · lb = {} cm · lb,nec = {} cm · disponível = {} cm",
                jn(q, "i") as usize + 1, jn(q, "j") as usize + 1, f(jn(q, "L"), 0), f(jn(q, "T"), 1), f(jn(q, "As"), 2), opt_txt(o), f(jn(o, "Asef"), 2),
                f(jn(&a, "fbd"), 2), f(jn(&a, "lb"), 0), f(jn(&a, "lbnec"), 0), f(jn(&a, "disp"), 0)));
        }
        let m = r.get("malha").cloned().unwrap_or(Value::Null);
        l.push(format!("Malha: As,x = {} cm² ({} cm²/m) · As,y = {} cm² ({} cm²/m)", f(jn(&m, "Asx"), 2), f(jn(&m, "porMx"), 2), f(jn(&m, "Asy"), 2), f(jn(&m, "porMy"), 2)));
    }
    l.push(String::new());
    l.push("Verificações:".into());
    for x in arr(r, "verificacoes") {
        let u = js(x, "unid");
        let (dv, dl) = (if u == "MPa" { 2 } else if u.is_empty() { 3 } else { 1 }, if u == "MPa" || u.is_empty() { 2 } else { 1 });
        let un = if u.is_empty() { String::new() } else { format!(" {u}") };
        l.push(format!("  {} {}: {}{un} (limite {}{un}) · {}", if jb(x, "ok") { "✓" } else { "✕" }, js(x, "nome"), f(jn(x, "valor"), dv), f(jn(x, "limite"), dl), js(x, "item")));
    }
    l
}

/// Planta do bloco: estacas (número e Rk), pilar, tirantes (espessura ∝ força, As), bielas em planta e cotas.
fn fig_planta(r: &Value, inp: &Value, kgf: bool) -> String {
    let (lx, ly) = (jn(r, "Lx"), jn(r, "Ly"));
    let est = arr(r, "estacas");
    let (rk, rd) = (nums(r, "Rk"), nums(r, "R"));
    let (ap, bp, phi) = (jn(inp, "ap"), jn(inp, "bp"), jn(inp, "phi"));
    let fk = if kgf { crate::unid::fat("kN").unwrap_or(1.0) } else { 1.0 };
    let s = (300.0 / lx).min(230.0 / ly);
    let (w, hh, ml, mr, mt, mb) = (lx * s, ly * s, 52.0, 22.0, 16.0, 48.0);
    let (vw, vh) = (ml + w + mr, mt + hh + mb);
    let xx = |x: f64| ml + (x + lx / 2.0) * s;
    let yy = |y: f64| mt + (ly / 2.0 - y) * s;
    let pt = |i: usize| (jn(est[i], "x"), jn(est[i], "y"));
    let mut t = format!("<svg viewBox=\"0 0 {vw:.1} {vh:.1}\" width=\"{vw:.0}\">");
    let poly: Vec<String> = arr(r, "poly").iter().map(|p| format!("{:.1},{:.1}", xx(p[0].as_f64().unwrap_or(0.0)), yy(p[1].as_f64().unwrap_or(0.0)))).collect();
    t += &format!("<polygon points=\"{}\" style=\"fill:none;stroke:var(--ink);stroke-width:1.6\"/>", poly.join(" "));
    let tirs = arr(r, "tirantes");
    let tmax = tirs.iter().map(|q| jn(q, "T")).fold(0.0_f64, f64::max);
    for q in &tirs {
        let (a, b) = (pt(jn(q, "i") as usize), pt(jn(q, "j") as usize));
        let wd = 1.5 + 4.5 * if tmax > 0.0 { jn(q, "T") / tmax } else { 0.0 };
        t += &format!("<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" style=\"stroke:var(--accent);stroke-width:{wd:.1};stroke-linecap:round;opacity:.55\"/>", xx(a.0), yy(a.1), xx(b.0), yy(b.1));
    }
    t += &format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" style=\"fill:var(--accent-soft);stroke:var(--ink);stroke-width:1.2;opacity:.9\"/>", xx(-ap / 2.0), yy(bp / 2.0), ap * s, bp * s);
    for (i, b) in arr(r, "bielas").iter().enumerate() {
        if !jb(b, "ativa") { continue; }
        let a = pt(i);
        let (qx, qy) = (jn(b, "qx"), jn(b, "qy"));
        t += &format!("<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" style=\"stroke:var(--ink);stroke-width:1;stroke-dasharray:3 2\"/><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"2.2\" style=\"fill:var(--ink)\"/>", xx(a.0), yy(a.1), xx(qx), yy(qy), xx(qx), yy(qy));
    }
    let rad = (phi * s / 2.0).max(4.0);
    for i in 0..est.len() {
        let (px, py) = pt(i);
        let tr = rd.get(i).copied().unwrap_or(0.0) < -1e-9;
        t += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{rad:.1}\" style=\"fill:{};stroke:var(--ink);stroke-width:1.4;fill-opacity:.55\"/>", xx(px), yy(py), if tr { "var(--bad-soft)" } else { "var(--surface)" });
        t += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"font-weight:600\">{}</text>", xx(px), yy(py) + 4.0, i + 1);
        t += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"paint-order:stroke;stroke:var(--surface);stroke-width:3px\">{}</text>", xx(px), yy(py) + rad + 11.0, fm(rk.get(i).copied().unwrap_or(f64::NAN) * fk, 0));
    }
    for q in &tirs {
        let (a, b) = (pt(jn(q, "i") as usize), pt(jn(q, "j") as usize));
        let (mx, my) = ((xx(a.0) + xx(b.0)) / 2.0, (yy(a.1) + yy(b.1)) / 2.0);
        let (mut nx, mut ny) = (-(yy(b.1) - yy(a.1)), xx(b.0) - xx(a.0));
        let l = nx.hypot(ny).max(1e-9);
        nx /= l; ny /= l;
        let mut off = 13.0;
        if (mx - xx(0.0)).abs() < ap / 2.0 * s + 24.0 && (my - yy(0.0)).abs() < bp / 2.0 * s + 12.0 { off = 12.0 + (nx.abs() * ap / 2.0 + ny.abs() * bp / 2.0) * s; }
        t += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"paint-order:stroke;stroke:var(--surface);stroke-width:3px;fill:var(--accent)\">{} cm²</text>", mx + nx * off, my + ny * off + 3.0, fm(jn(q, "As"), 1));
    }
    let (x0, x1, y0, y1) = (xx(-lx / 2.0), xx(lx / 2.0), yy(ly / 2.0), yy(-ly / 2.0));
    let yb = y1 + 30.0;
    t += &format!("<path class=\"dm\" d=\"M{x0:.1} {yb:.1}H{x1:.1}M{x0:.1} {:.1}V{:.1}M{x1:.1} {:.1}V{:.1}\"/>", yb - 4.0, yb + 4.0, yb - 4.0, yb + 4.0);
    t += &format!("<text class=\"lb\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">Lx = {} cm</text>", (x0 + x1) / 2.0, yb + 14.0, fm(lx, 0));
    let xa = x0 - 34.0;
    t += &format!("<path class=\"dm\" d=\"M{xa} {y0:.1}V{y1:.1}M{} {y0:.1}H{} M{} {y1:.1}H{}\"/>", xa - 4.0, xa + 4.0, xa - 4.0, xa + 4.0);
    t += &format!("<text class=\"lb\" transform=\"translate({} {:.1}) rotate(-90)\" text-anchor=\"middle\">Ly = {} cm</text>", xa - 6.0, (y0 + y1) / 2.0, fm(ly, 0));
    t + "</svg>"
}

