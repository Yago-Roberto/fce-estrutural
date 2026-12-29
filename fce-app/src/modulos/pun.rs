//! Punção em laje lisa (NBR 6118, 19.5). As contas estão em `fce_core::pun`.
use super::{base_normativa, erros, erros_do_motor, fm, jb, jlista, jn, js, memoria, opcoes_fck, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use fce_core::pun as P;
use serde_json::{json, Value};

pub struct Puncao;

fn bit(p: f64) -> String { p.to_string().replace('.', ",") }
fn bitolas(l: &[f64]) -> Vec<Opcao> { l.iter().map(|p| op(&p.to_string(), &format!("{} mm", bit(*p)))).collect() }
fn auto(l: &[f64]) -> Vec<Opcao> { let mut o = vec![op("", "Automático")]; o.extend(bitolas(l)); o }

impl Modulo for Puncao {
    fn id(&self) -> &'static str { "pun" }
    fn titulo(&self) -> &'static str { "Punção" }
    fn grupo(&self) -> &'static str { "Lajes" }
    fn avulsa(&self) -> bool { true }

    fn formulario(&self, kgf: bool) -> Formulario {
        Formulario { secoes: vec![
            secao("Pilar", vec![
                alterna("pos", vec![op("interno", "Interno"), op("borda", "De borda"), op("canto", "De canto")], "interno"),
                alterna("forma", vec![op("R", "Retangular"), op("C", "Circular")], "R").se("pos", "interno"),
                num("c1", "C1 ou diâmetro", Some("cm"), "40"), num("c2", "C2", Some("cm"), "40"),
            ], "Em pilar de borda ou de canto, C1 é perpendicular à borda livre (a da esquerda). No circular, C2 não conta."),
            secao("Cargas", vec![
                num("Fk", "Reação do piso", Some("kN"), "400"), num("gf", "γf", None, "1,4"),
                num("M1k", "Momento em C1", Some("kN·m"), "20"), num("M2k", "Momento em C2", Some("kN·m"), "0"), num("pk", "Descontar", Some("kN/m²"), "0"),
            ], "Valores característicos. Momento que a laje passa ao pilar, em módulo; em borda e canto, no sentido usual: a laje gira para baixo, para dentro do vão. A carga a descontar é a que cai dentro do contorno; com zero, fica a favor da segurança."),
            secao("Laje junto ao pilar", vec![
                num("h", "Altura h", Some("cm"), "20"), num("c", "Cobrimento", Some("cm"), "2,5"),
                lista("phi", "Ø de cima", bitolas(&[6.3, 8.0, 10.0, 12.5, 16.0, 20.0, 25.0]), "12.5"), num("sx", "Em x a cada", Some("cm"), "12"), num("sy", "Em y a cada", Some("cm"), "12"),
                marca("vaos", "Vãos vizinhos diferem até 50 %", false).se("pos", "interno"), marca("estab", "A estabilidade do prédio depende da laje", false),
            ], "x é a direção de C1; essas barras ficam por fora. Vale a armadura na faixa do pilar mais 3d de cada lado."),
            secao_fechada("Materiais", vec![lista("fck", "Concreto", opcoes_fck(kgf), "30"), lista("fyk", "Aço", vec![op("500", "CA-50"), op("600", "CA-60"), op("250", "CA-25")], "500"), num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15")], "").com_resumo(super::materiais),
            secao_fechada("Aberturas perto do pilar", vec![
                grade("Ab", "Aberturas", vec![coluna_lista("tipo", "forma", vec![op("R", "Retang."), op("C", "Circular")]), coluna("ax", "lado x ou ø", Some("cm")), coluna("ay", "lado y", Some("cm")), coluna("x", "x", Some("cm")), coluna("y", "y", Some("cm"))], vec![], 0, P::MAX_ABERTURAS).linha_nova_vazia(),
            ], "x e y do centro da abertura, a partir do centro do pilar.").com_resumo(|v| super::contagem(v, "Ab", "nenhuma")),
            secao_fechada("Armadura de punção", vec![
                alterna("tipoArm", vec![op("stud", "Conectores (studs)"), op("estribo", "Estribos")], "stud"),
                lista("phiStud", "Ø", auto(&P::PHI_STUD), "").se("tipoArm", "stud"), lista("phiEst", "Ø", auto(&P::PHI_ESTRIBO), "").se("tipoArm", "estribo"),
                num_opc("s0", "Face à 1ª linha", Some("cm"), "0,5d"), num_opc("sr", "Entre linhas", Some("cm"), "0,75d"),
                lista("phiC", "Contra colapso", bitolas(&[10.0, 12.5, 16.0, 20.0, 25.0]), "12.5"),
            ], "").com_resumo(|v| if v.txt("tipoArm") == "stud" { "conectores" } else { "estribos" }.into()),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado {
        let o = |k: &str| if vazio(v, k) { 0.0 } else { v.num(k) };
        let sel = |k: &str| v.txt(k).parse::<f64>().unwrap_or(0.0);
        let ab: Vec<Value> = (0..v.linhas("Ab")).filter(|r| (1..5).any(|c| !v.cel("Ab", *r, c).trim().is_empty())).map(|r| {
            let circ = v.cel("Ab", r, 0) == "C";
            json!({ "tipo": if circ { "C" } else { "R" }, "ax": v.cel_num("Ab", r, 1), "ay": v.cel_num("Ab", r, if circ { 1 } else { 2 }), "x": v.cel_num("Ab", r, 3), "y": v.cel_num("Ab", r, 4) })
        }).collect();
        let inter = v.txt("pos") == "interno";
        let inp = json!({
            "pos": v.txt("pos"), "forma": if inter { v.txt("forma") } else { "R" }, "c1": v.num("c1"), "c2": v.num("c2"), "h": v.num("h"), "c": v.num("c"), "fck": sel("fck"), "fyk": sel("fyk"),
            "gc": v.num("gc"), "gs": v.num("gs"), "Fk": v.num("Fk"), "M1k": o("M1k"), "M2k": o("M2k"), "gf": v.num("gf"), "pk": o("pk"), "phi": sel("phi"), "sx": v.num("sx"), "sy": v.num("sy"),
            "vaos": v.marcado("vaos"), "estab": v.marcado("estab"), "tipoArm": v.txt("tipoArm"), "phiw": sel(if v.txt("tipoArm") == "stud" { "phiStud" } else { "phiEst" }), "s0": o("s0"), "sr": o("sr"), "phiC": sel("phiC"), "aberturas": ab,
        });
        let r = P::dimensionar(&inp);
        if !jb(&r, "ok") { return erros(&erros_do_motor(&r)); }
        let atende = js(&r, "status") == "Atende";
        let verif = r["verificacoes"].as_array().cloned().unwrap_or_default();
        let (arm, c) = (&r["arm"], &r["colapso"]);
        let (tem, resolve) = (!arm.is_null(), jb(arm, "ok"));
        let texto = if !atende {
            let l: Vec<String> = verif.iter().filter(|x| js(x, "status") != "Atende").map(|x| { let n = js(x, "nome"); let mut k = n.chars(); k.next().map(|a| a.to_lowercase().collect::<String>() + k.as_str()).unwrap_or_default() }).collect();
            format!("Não passa: {}.", l.join("; "))
        } else if !tem { "Passa sem armadura de punção.".into() } else if jb(&r, "precisa") { "Passa com armadura de punção.".into() } else { "Passa. A armadura de punção é obrigatória pela estabilidade global.".to_string() };
        let mut b = vec![
            Bloco::Status { chips: vec![chip(if atende { Tom::Ok } else { Tom::Ruim }, &js(&r, "status"))], texto },
            Bloco::Kpis(vec![
                kpi("Tensão a 2d, τSd", fm(jn(&r["C1"], "tau"), 2), Some("MPa"), format!("sem armadura resiste {} MPa", fm(jn(&r["res"], "tRd1"), 2))),
                kpi("Tensão na face, τSd", fm(jn(&r["C"], "tau"), 2), Some("MPa"), format!("limite {} MPa", fm(jn(&r, "tRd2"), 2))),
                kpi("Armadura de punção", if !tem { "dispensa".into() } else if resolve { format!("{} Ø{}", jn(arm, "n"), bit(jn(arm, "phi"))) } else { "não resolve".into() }, None,
                    if resolve { format!("por contorno, {} contornos", jn(arm, "contornos")) } else { format!("d = {} cm", fm(jn(&r, "d"), 1)) }),
                kpi("Contra colapso", format!("{} Ø{}", jn(c, "n"), bit(jn(c, "phi"))), None, "de baixo, em cada face do pilar"),
            ]),
        ];
        let av = jlista(&r, "avisos");
        if !av.is_empty() { b.push(Bloco::Checks(av.into_iter().map(|t| check(Tom::Aviso, t)).collect())); }
        b.push(Bloco::Figura(Figura { svg: planta(&r), legenda: format!("Traço cheio: contorno C′, a 2d da face.{}{}", if tem { " Tracejado: contorno C″, a 2d da última linha de armadura." } else { "" },
            if !resolve { "" } else if js(arm, "tipo") == "stud" { " Pontos: conectores." } else { " Pontos: pernas de estribo." }) }));
        b.push(Bloco::Titulo("Verificações".into()));
        b.push(super::tabela_verificacoes(&verif, v.kgf, |_, un| if un == "cm" { 1 } else { 2 }));
        let mut l: Vec<Vec<String>> = Vec::new();
        if resolve {
            l.push(vec![if js(arm, "tipo") == "stud" { "Conectores" } else { "Pernas de estribo" }.into(), format!("{} Ø{} em cada um dos {} contornos ({} no total)", jn(arm, "n"), bit(jn(arm, "phi")), jn(arm, "contornos"), jn(arm, "total"))]);
            l.push(vec!["Distâncias".into(), format!("primeiro contorno a {} cm da face, os outros a cada {} cm; último a {} cm", fm(jn(arm, "s0"), 1), fm(jn(arm, "sr"), 1), fm(jn(arm, "fim"), 1))]);
        }
        l.push(vec!["Barras de cima".into(), format!("Ø{} a cada {} cm em x, numa faixa de {} cm; a cada {} cm em y, em {} cm", bit(jn(&inp, "phi")), fm(jn(&inp, "sx"), 1), fm(jn(&r["larg"], "x"), 0), fm(jn(&inp, "sy"), 1), fm(jn(&r["larg"], "y"), 0))]);
        l.push(vec!["Barras de baixo contra colapso".into(), format!("{} Ø{} cruzando cada uma das {} faces, até {} cm além dela", jn(c, "n"), bit(jn(c, "phi")), jn(c, "faces"), jn(c, "alem"))]);
        b.push(Bloco::Titulo("Armaduras".into()));
        b.push(Bloco::Tabela(Tabela { cab: vec![col("Armadura", None, false), col("Detalhe", None, false)], linhas: l }));
        let base = base_normativa("puncao", &["A reação e os momentos vêm do seu modelo da laje lisa. O programa não calcula os momentos fletores dela.", "Conectores precisam de resistência, dimensões e ancoragem comprovadas por ensaio (20.4)."], None);
        let usos = super::usos(&verif, |id| Some(match id { "h" => "Espessura", "C" => "Compressão na face", "C1" => "Punção a 2d", "C2" => "Além da armadura", "estab" => "Armadura mínima", _ => return None }));
        Resultado { blocos: b, usos, memoria: memoria("pun", &jlista(&r, "passos")), base, json: r, entrada: Default::default(), ..Default::default() }
    }
}

/// Planta com o pilar, os contornos críticos, a armadura de punção e as aberturas.
fn planta(r: &Value) -> String {
    let q = P::desenho(r);
    let g = &q.geom;
    let arm = &r["arm"];
    let (dc1, dc2) = (jn(&r["C1"], "D"), if arm.is_null() { None } else { Some(jn(&arm["C2"], "D")) });
    let d = dc2.unwrap_or(dc1);
    let (a, b) = (g.c1 / 2.0, g.c2 / 2.0);
    let (inter, canto) = (g.pos == P::Pos::Interno, g.pos == P::Pos::Canto);
    let (x0, x1) = (if inter { -a - d } else { -a }, a + d);
    let (y0, y1) = (if canto { -b } else { -b - d }, b + d);
    let m = 0.08 * d;
    let (xe, ye) = (x0 - if inter { m } else { 0.2 * d }, y0 - m);
    let s = (420.0 / (x1 + m - xe)).min(330.0 / (y1 + m - ye));
    let (w, h) = ((x1 + m - xe) * s, (y1 + m - ye) * s);
    let (px, py) = (|x: f64| (x - xe) * s, |y: f64| (y1 + m - y) * s);
    let reduzido = |on: bool| if on { 1.5 * q.d } else { f64::INFINITY };
    // traço do contorno, interrompido atrás das aberturas
    let traco = |dd: f64| {
        let mut o = String::new();
        for t in P::trechos(g, dd, reduzido(!inter)) {
            let (n, mut solto) = (if t.curvo() { 48 } else { 60 }, true);
            for j in 0..=n {
                let p = t.ponto(j as f64 / n as f64);
                if P::atras(&q.setores, p.0, p.1) { solto = true; continue; }
                o += &format!("{}{:.1} {:.1}", if solto { 'M' } else { 'L' }, px(p.0), py(p.1));
                solto = false;
            }
        }
        o
    };
    let (xl, yb) = (px(if inter { xe } else { -a }), py(if canto { -b } else { ye }));
    let mut o = format!("<svg viewBox=\"0 0 {w:.0} {h:.0}\" width=\"{w:.0}\"><rect x=\"{xl:.1}\" y=\"0\" width=\"{:.1}\" height=\"{yb:.1}\" style=\"fill:var(--accent);opacity:.08\"/>", w - xl);
    if !inter {
        o += &format!("<path d=\"M{xl:.1} 0V{yb:.1}{}\" style=\"fill:none;stroke:var(--ink);stroke-width:2\"/>", if canto { format!("H{w:.1}") } else { String::new() });
        o += &format!("<text class=\"dt\" transform=\"translate({:.1} {:.1}) rotate(-90)\" text-anchor=\"middle\">borda livre</text>", xl - 8.0, py(b + d / 2.0));
    }
    for (k, ab) in q.aberturas.iter().enumerate() {
        let e = format!("fill:var(--surface);stroke:{};stroke-width:1.3", if r["aberturas"][k]["conta"] == true { "var(--bad)" } else { "var(--muted)" });
        o += &if ab.circular { format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" style=\"{e}\"/>", px(ab.x), py(ab.y), ab.ax / 2.0 * s) }
             else { format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" style=\"{e}\"/>", px(ab.x - ab.ax / 2.0), py(ab.y + ab.ay / 2.0), ab.ax * s, ab.ay * s) };
    }
    o += &if g.circular { format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" style=\"fill:var(--ink);opacity:.7\"/>", px(0.0), py(0.0), a * s) }
         else { format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" style=\"fill:var(--ink);opacity:.7\"/>", px(-a), py(b), g.c1 * s, g.c2 * s) };
    o += &format!("<path d=\"{}\" style=\"fill:none;stroke:var(--accent);stroke-width:2\"/>", traco(dc1));
    if let Some(d2) = dc2 {
        o += &format!("<path d=\"{}\" style=\"fill:none;stroke:var(--accent);stroke-width:1.4;stroke-dasharray:6 4\"/>", traco(d2));
        for p in P::barras(r) { o += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"2\" style=\"fill:var(--bad)\"/>", px(p.0), py(p.1)); }
    }
    let rot = |dd: f64, t: &str| format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{t}</text>", px(a * 0.6), py(b + dd) + 14.0);
    o += &rot(dc1, "C′");
    if let Some(d2) = dc2 { o += &rot(d2, "C″"); }
    o + "</svg>"
}
