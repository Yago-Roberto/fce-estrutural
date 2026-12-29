//! Viga · Flexão (NBR 6118).
use super::{base_normativa, erros, memoria, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use crate::unid::fmt_br;
use serde_json::{json, Value};

pub struct Flexao;

const FCK: [u32; 15] = [20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90];

fn f(v: &Value, k: &str) -> f64 { v.get(k).and_then(|x| x.as_f64()).unwrap_or(f64::NAN) }
fn b(v: &Value, k: &str) -> bool { v.get(k).and_then(|x| x.as_bool()).unwrap_or(false) }
fn fmt(x: f64, d: usize) -> String { fmt_br(x, d) }
fn fmt2(x: f64) -> String { fmt_br(x, 2) }

impl Modulo for Flexao {
    fn id(&self) -> &'static str { "flex" }
    fn titulo(&self) -> &'static str { "Flexão" }
    fn grupo(&self) -> &'static str { "Vigas" }
    fn avulsa(&self) -> bool { true }

    fn formulario(&self, kgf: bool) -> Formulario {
        let fck_ops = FCK.iter().map(|&x| {
            let r = if kgf { format!("C{x} · {} kgf/cm²", fmt_br(x as f64 * crate::unid::KGFCM2_MPA, 0)) } else { format!("C{x} · {x} MPa") };
            op(&x.to_string(), &r)
        }).collect();
        Formulario { secoes: vec![
            secao("Materiais", vec![
                lista("fck", "Concreto", fck_ops, "30"),
                lista("aco", "Aço", vec![op("CA-25", "CA-25"), op("CA-50", "CA-50"), op("CA-60", "CA-60")], "CA-50"),
            ], ""),
            secao("Seção", vec![
                alterna("secao", vec![op("R", "Retangular"), op("T", "Seção T")], "R"),
                num("bw", "bw", Some("cm"), "20"), num("h", "h", Some("cm"), "50"), num("dl", "d'", Some("cm"), "4"),
                num("bf", "bf", Some("cm"), "100").se("secao", "T"), num("hf", "hf", Some("cm"), "10").se("secao", "T"),
            ], "d' é a distância do centro da armadura à face mais próxima, igual nas duas faces."),
            secao("Modo", vec![
                alterna("modo", vec![op("dim", "Dimensionar"), op("ver", "Verificar armadura")], "dim"),
                num("asVer", "As (tração)", Some("cm²"), "12,5").se("modo", "ver"),
                num("aslVer", "A's (compressão)", Some("cm²"), "0").se("modo", "ver"),
            ], ""),
            secao("Momento fletor positivo", vec![
                num("M", "Momento", Some("kN·m"), "150"),
                alterna("tipoM", vec![op("k", "Mk (característico)"), op("d", "Md (de cálculo)")], "k"),
                num_opc("delta", "δ de redistribuição, opcional", None, "em branco = sem redistribuição"),
            ], "Se o momento veio de uma redistribuição (δ < 1), o x/d máximo fica (δ − 0,44)/1,25."),
            secao_fechada("Coeficientes de ponderação", vec![num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"), num("gf", "γf", None, "1,4")],
                "Valores usuais para combinações normais. γf só é aplicado quando o momento informado é Mk.")
                .com_resumo(|v| format!("{}; {}; {}", v.txt("gc"), v.txt("gs"), v.txt("gf"))),
            secao_fechada("Situação de incêndio", vec![
                lista("vigTrrf", "TRRF (min)", vec![op("0", "Não verificar"), op("30", "30 min"), op("60", "60 min"), op("90", "90 min"), op("120", "120 min"), op("180", "180 min")], "0"),
                marca("vigContInc", "Viga contínua (Tab. 5)", false),
            ], "NBR 15200:2024, método tabular (Tabelas 4 e 5): confere bw,mín e c1 = d' (distância do eixo da armadura à face aquecida).")
                .com_resumo(|v| match v.txt("vigTrrf") { "" | "0" => "não verificar".into(), t => format!("{t} min") }),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado {
        let acos = |k: &str| match k { "CA-25" => 250.0, "CA-60" => 600.0, _ => 500.0 };
        let delta = v.num("delta");
        let inp = json!({
            "fck": v.num("fck").max(0.0).min(1e9), "fyk": acos(v.txt("aco")), "gc": v.num("gc"), "gs": v.num("gs"), "gf": v.num("gf"),
            "secao": v.txt("secao"), "tipoM": v.txt("tipoM"), "modo": v.txt("modo"),
            "As": v.num("asVer"), "Asl": v.num("aslVer"),
            "bw": v.num("bw"), "h": v.num("h"), "dl": v.num("dl"), "bf": v.num("bf"), "hf": v.num("hf"),
            "M": v.num("M"), "delta": if delta.is_nan() { Value::Null } else { json!(delta) },
        });
        let ver = v.txt("modo") == "ver";
        let api = if ver { "VigaFlexao.verificar" } else { "VigaFlexao.dimensionar" };
        let r = match fce_core::api::chamar(api, std::slice::from_ref(&inp)) { Ok(r) => r, Err(e) => return erros(&[e]) };
        if r.get("ok") != Some(&Value::Bool(true)) {
            let lista: Vec<String> = r.get("erros").and_then(|e| e.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_else(|| vec!["Dados inválidos.".into()]);
            return erros(&lista);
        }
        // incêndio (opcional)
        let trrf = v.num("vigTrrf");
        let inc = if trrf > 0.0 {
            fce_core::api::chamar("VigaNormasExtra.verificarViga", &[json!({ "trrf": v.txt("vigTrrf"), "bw_mm": v.num("bw") * 10.0, "c1_mm": v.num("dl") * 10.0, "continua": v.marcado("vigContInc") })]).ok().filter(|x| !x.is_null())
        } else { None };
        let fck_txt = format!("C{}", v.txt("fck"));
        let chip_mat = chip(Tom::Mudo, &format!("{fck_txt} · {}", v.txt("aco")));
        let mut blocos = Vec::new();
        let mat = &r["mat"];
        let mut checks: Vec<Check> = Vec::new();
        let avisos: Vec<String> = r["avisos"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let xi_lim = f(mat, "xiLim");

        if b(&r, "verif") || ver {
            let ok_tot = b(&r, "passaM") && b(&r, "passaDut") && b(&r, "checaMax");
            let status = if ok_tot {
                Bloco::Status { chips: vec![chip(Tom::Ok, "Atende"), chip_mat], texto: format!("MRd = {} kN·m ≥ Md = {} kN·m · x/d = {}.", fmt(f(&r, "MRd") / 100.0, 1), fmt(f(&r, "Md") / 100.0, 1), fmt(f(&r, "xi"), 3)) }
            } else {
                let motivo = if !b(&r, "passaM") { "Momento resistente insuficiente." } else if !b(&r, "passaDut") { "x/d acima do limite de ductilidade." } else { "Taxa máxima excedida." };
                Bloco::Status { chips: vec![chip(Tom::Ruim, "Não atende"), chip_mat], texto: motivo.into() }
            };
            blocos.push(status);
            let asl = f(&r, "Asl");
            blocos.push(Bloco::Kpis(vec![
                kpi("MRd", fmt(f(&r, "MRd") / 100.0, 1), Some("kN·m"), "resistente da seção"),
                kpi("Md / MRd", fmt(f(&r, "razao"), 2), None, format!("Md = {} kN·m", fmt(f(&r, "Md") / 100.0, 1))),
                kpi("x/d", fmt(f(&r, "xi"), 3), None, format!("limite {} · dom. {}", fmt(xi_lim, 3), fmt(f(&r, "dominio"), 0))),
                kpi("As informada", fmt2(f(&r, "As")), Some("cm²"), if asl > 0.0 { format!("A's = {} cm²", fmt2(asl)) } else { "armadura simples".to_string() }),
            ]));
            let (md, mrd, razao) = (f(&r, "Md") / 100.0, f(&r, "MRd") / 100.0, f(&r, "razao"));
            checks.push(if b(&r, "passaM") { check(Tom::Ok, format!("Momento resistente MRd = {} kN·m ≥ Md = {} kN·m ({}% utilizado).", fmt(mrd, 1), fmt(md, 1), fmt(razao * 100.0, 0))) }
                else { check(Tom::Ruim, format!("Momento resistente MRd = {} kN·m < Md = {} kN·m.", fmt(mrd, 1), fmt(md, 1))) });
            checks.push(if b(&r, "passaDut") { check(Tom::Ok, format!("Ductilidade: x/d = {} ≤ {} (domínio {}).", fmt(f(&r, "xi"), 3), fmt(xi_lim, 3), fmt(f(&r, "dominio"), 0))) }
                else { check(Tom::Ruim, format!("x/d = {} excede o limite de ductilidade ({}).", fmt(f(&r, "xi"), 3), fmt(xi_lim, 3))) });
            checks.push(if b(&r, "checaMin") { check(Tom::Ok, format!("As ≥ As,min = {} cm².", fmt2(f(&r, "AsMin")))) }
                else { check(Tom::Aviso, format!("As = {} cm² é menor que As,min = {} cm².", fmt2(f(&r, "As")), fmt2(f(&r, "AsMin")))) });
            checks.push(if b(&r, "checaMax") { check(Tom::Ok, format!("As + A's = {} cm² ≤ 4% de Ac = {} cm².", fmt2(f(&r, "As") + asl), fmt2(f(&r, "AsMax")))) }
                else { check(Tom::Ruim, format!("As + A's excede 4% de Ac ({} cm²).", fmt2(f(&r, "AsMax")))) });
        } else {
            let dupla = b(&r, "dupla");
            let fr = &r["f"];
            let status = if dupla {
                Bloco::Status { chips: vec![chip(Tom::Aviso, "Armadura dupla"), chip_mat], texto: format!("O momento passa do limite de ductilidade (x/d = {}).", fmt(xi_lim, 3)) }
            } else {
                Bloco::Status { chips: vec![chip(Tom::Ok, "Armadura simples"), chip_mat], texto: format!("Domínio {}, x/d = {}.", fmt(f(&r, "dominio"), 0), fmt(f(&r, "xi"), 3)) }
            };
            blocos.push(status);
            let as_adot = f(&r, "AsAdot");
            blocos.push(Bloco::Kpis(vec![
                kpi("As", fmt2(as_adot), Some("cm²"), if as_adot > f(&r, "As") + 1e-9 { format!("mínima adotada (calculada {})", fmt2(f(&r, "As"))) } else { "tração, calculada".to_string() }),
                kpi("A's", fmt2(f(&r, "Asl")), Some("cm²"), if dupla { format!("compressão, σ's = {} MPa", fmt(f(fr, "siglMPa"), 0)) } else { "não necessária".to_string() }),
                kpi("x/d", fmt(f(&r, "xi"), 3), None, format!("limite {} · x = {} cm", fmt(xi_lim, 3), fmt(f(&r, "x"), 1))),
                kpi("Md / Md,lim", fmt2(f(&r, "razao")), None, format!("Md = {} kN·m", fmt(f(&r, "Md") / 100.0, 1))),
            ]));
            if mat.get("xiLimRed").is_some() { checks.push(check(Tom::Info, format!("Redistribuição de momentos: δ = {} limita x/d a {}.", fmt2(f(mat, "delta")), fmt(f(mat, "xiLimRed"), 3)))); }
            if dupla { checks.push(check(Tom::Aviso, format!("Armadura dupla: x/d fica no limite de {} e o excesso de momento ({} kN·m) vai para A's.", fmt(xi_lim, 3), fmt(f(fr, "dM") / 100.0, 1)))); }
            else { checks.push(check(Tom::Ok, format!("x/d = {} ≤ {} (limite de ductilidade).", fmt(f(&r, "xi"), 3), fmt(xi_lim, 3)))); }
            let geo = &r["geo"];
            if b(geo, "T") {
                checks.push(check(Tom::Info, if f(&r, "y") <= f(geo, "hfe") + 1e-9 { format!("Bloco comprimido dentro da mesa (λx = {} cm ≤ hf): calculada como retangular de largura bf.", fmt(f(&r, "y"), 1)) }
                    else { format!("Bloco comprimido entra na alma (λx = {} cm > hf = {} cm): seção T.", fmt(f(&r, "y"), 1), fmt(f(geo, "hfe"), 1)) }));
            }
            checks.push(if b(&r, "checaMin") { check(Tom::Ok, format!("As ≥ As,min = {} cm².", fmt2(f(&r, "AsMin")))) }
                else { check(Tom::Aviso, format!("As calculada ({} cm²) é menor que As,min = {} cm²: adotada a mínima.", fmt2(f(&r, "As")), fmt2(f(&r, "AsMin")))) });
            checks.push(if b(&r, "checaMax") { check(Tom::Ok, format!("As + A's = {} cm² ≤ 4% de Ac = {} cm².", fmt2(as_adot + f(&r, "Asl")), fmt2(f(&r, "AsMax")))) }
                else { check(Tom::Ruim, format!("As + A's = {} cm² excede 4% de Ac = {} cm². Aumente a seção.", fmt2(as_adot + f(&r, "Asl")), fmt2(f(&r, "AsMax")))) });
        }
        for a in &avisos { checks.push(check(Tom::Aviso, a.clone())); }
        if let Some(i) = &inc {
            let ok = b(i, "ok");
            let c1req = i.get("c1Req").and_then(|x| x.as_f64());
            checks.push(check(if ok { Tom::Ok } else { Tom::Ruim }, format!(
                "Incêndio TRRF {} min (NBR 15200:2024, {}): bw = {} mm (mín {} / {} mm){}.{}{}",
                fmt(f(i, "trrf"), 0), i["tabela"].as_str().unwrap_or(""), fmt(f(i, "bw"), 0), fmt(f(i, "bwmin"), 0), fmt(f(i, "bmin"), 0),
                match c1req { Some(c) => format!(", c1 = {} mm (mín {} mm)", fmt(f(i, "c1"), 0), fmt(c, 1)), None => " — bw abaixo do mínimo da tabela".to_string() },
                match i.get("c1lReq").and_then(|x| x.as_f64()) { Some(c) => format!(" Com uma camada, a barra de canto pede {} mm do eixo até a face lateral, ou uma bitola acima (8.2.2).", fmt(c, 1)), None => String::new() },
                if v.marcado("vigContInc") && f(i, "trrf") >= 90.0 { " Com TRRF de 90 min ou mais, confira também a armadura negativa até 0,3 do vão (8.2)." } else { "" })));
        }
        blocos.push(Bloco::Checks(checks));

        let legenda = "Seção em escala · hachura = bloco comprimido (λx)";
        let fig = Bloco::Figura(Figura { svg: desenho(&r), legenda: legenda.into() });
        if !ver {
            let dupla = b(&r, "dupla");
            let mut cab = vec![col("Ø (mm)", None, true), col("Área 1 barra", None, true), col("n (As)", None, true)];
            if dupla { cab.push(col("n (A's)", None, true)); }
            let barras_as = r["barrasAs"].as_array().cloned().unwrap_or_default();
            let barras_asl = r["barrasAsl"].as_array().cloned().unwrap_or_default();
            let linhas: Vec<Vec<String>> = barras_as.iter().enumerate().map(|(i, bb)| {
                let phi = f(bb, "phi");
                let mut l = vec![fmt(phi, if phi % 1.0 != 0.0 { 1 } else { 0 }), format!("{} cm²", fmt2(f(bb, "A1"))), format!("{}", f(bb, "n") as i64)];
                if dupla { l.push(format!("{}", barras_asl.get(i).map(|x| f(x, "n") as i64).unwrap_or(0))); }
                l
            }).collect();
            blocos.push(Bloco::Colunas(vec![fig], vec![
                Bloco::Titulo("Sugestão de barras".into()),
                Bloco::Tabela(Tabela { cab, linhas }),
                Bloco::Nota("Número mínimo de barras para atender a área, com no mínimo 2. Verifique espaçamento, cobrimento e ancoragem no detalhamento.".into()),
            ]));
        } else {
            blocos.push(fig);
        }

        let passos: Vec<String> = r["passos"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
        Resultado {
            blocos,
            memoria: memoria("flex", &passos),
            base: base_normativa("flexao", &[&format!("Conferido: lido no texto completo da {}. Recalculado: a tabela não saiu no texto; os valores foram refeitos pela regra que a gera. A norma de 2026 só vale para projetos protocolados depois de sua publicação (com 180 dias de transição, em que ainda se pode usar a de 2023).", fce_core::nucleo::rotulo_completo("nbr6118"))], inc.as_ref().map(|_| "vig")),
            json: r,
            ..Default::default()
        }
    }
}

/// Desenho da seção em escala, com linha neutra, armaduras e cotas.
fn desenho(r: &Value) -> String {
    let g = &r["geo"];
    let t = b(g, "T");
    let (bw, hh, dl) = (f(g, "bw"), f(g, "h"), f(g, "dl"));
    let (bfe, hfe) = (f(g, "bfe"), f(g, "hfe"));
    let ww = if t { bfe } else { bw };
    let s = (180.0 / ww).min(220.0 / hh);
    let (ml, mr, mt, mb) = (58.0, 58.0, 34.0, 42.0);
    let (w, h) = (ww * s, hh * s);
    let (vw, vh) = (ml + w + mr, mt + h + mb);
    let xw0 = ml + (w - bw * s) / 2.0;
    let xw1 = xw0 + bw * s;
    let outline = if t {
        let hf = hfe * s;
        format!("M{ml} {mt}H{}V{}H{xw1}V{}H{xw0}V{}H{ml}Z", ml + w, mt + hf, mt + h, mt + hf)
    } else { format!("M{ml} {mt}H{}V{}H{ml}Z", ml + w, mt + h) };
    let yc = f(r, "y") * s;
    let y_ln = mt + f(r, "x") * s;
    let y_as = mt + (hh - dl) * s;
    let y_asl = mt + dl * s;
    let mut o = String::new();
    o += &format!("<svg viewBox=\"0 0 {vw:.1} {vh:.1}\" width=\"{vw:.0}\">");
    o += "<defs><pattern id=\"ht\" width=\"6\" height=\"6\" patternUnits=\"userSpaceOnUse\" patternTransform=\"rotate(45)\"><line x1=\"0\" y1=\"0\" x2=\"0\" y2=\"6\" style=\"stroke:var(--accent);stroke-width:1.6;opacity:.55\"/></pattern>";
    o += &format!("<clipPath id=\"cp\"><path d=\"{outline}\"/></clipPath></defs>");
    o += &format!("<path d=\"{outline}\" style=\"fill:var(--surface);stroke:none\"/>");
    o += &format!("<rect x=\"{ml}\" y=\"{mt}\" width=\"{w:.1}\" height=\"{yc:.1}\" fill=\"url(#ht)\" clip-path=\"url(#cp)\"/>");
    o += &format!("<path d=\"{outline}\" style=\"fill:none;stroke:var(--ink);stroke-width:1.6\"/>");
    o += &format!("<line class=\"ln\" x1=\"{}\" x2=\"{}\" y1=\"{y_ln:.1}\" y2=\"{y_ln:.1}\" stroke-width=\"1.4\" stroke-dasharray=\"6 3\"/>", ml - 8.0, ml + w + 8.0);
    o += &format!("<text x=\"{}\" y=\"{:.1}\" style=\"fill:var(--accent)\">LN</text>", ml + w + 11.0, y_ln + 4.0);
    let (bx0, bx1) = (xw0 + 5.0, xw1 - 5.0);
    o += &format!("<rect x=\"{bx0:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"5\" rx=\"2.5\" style=\"fill:var(--ink)\"/>", y_as - 2.5, bx1 - bx0);
    o += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">As</text>", (xw0 + xw1) / 2.0, y_as - 8.0);
    if b(r, "dupla") {
        o += &format!("<rect x=\"{bx0:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"5\" rx=\"2.5\" style=\"fill:var(--ink)\"/>", y_asl - 2.5, bx1 - bx0);
        o += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">A's</text>", (xw0 + xw1) / 2.0, y_asl + 15.0);
    }
    let yb = mt + h + 16.0;
    o += &format!("<path class=\"dm\" d=\"M{xw0:.1} {yb}H{xw1:.1}M{xw0:.1} {}V{}M{xw1:.1} {}V{}\"/>", yb - 4.0, yb + 4.0, yb - 4.0, yb + 4.0);
    o += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">bw = {}</text>", (xw0 + xw1) / 2.0, yb + 16.0, fmt(bw, 1));
    if t {
        let yt = mt - 12.0;
        o += &format!("<path class=\"dm\" d=\"M{ml} {yt}H{}M{ml} {}V{}M{} {}V{}\"/>", ml + w, yt - 4.0, yt + 4.0, ml + w, yt - 4.0, yt + 4.0);
        o += &format!("<text class=\"dt\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">bf = {}</text>", ml + w / 2.0, yt - 7.0, fmt(bfe, 1));
        let xh = ml - 12.0;
        let hfy = mt + hfe * s;
        o += &format!("<path class=\"dm\" d=\"M{xh} {mt}V{hfy:.1}M{} {mt}H{}M{} {hfy:.1}H{}\"/>", xh - 4.0, xh + 4.0, xh - 4.0, xh + 4.0);
        o += &format!("<text class=\"dt\" x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">hf</text>", xh - 6.0, (mt + hfy) / 2.0 + 4.0);
    }
    let xr = ml + w + 30.0;
    o += &format!("<path class=\"dm\" d=\"M{xr} {mt}V{}M{} {mt}H{}M{} {}H{}\"/>", mt + h, xr - 4.0, xr + 4.0, xr - 4.0, mt + h, xr + 4.0);
    o += &format!("<text class=\"dt\" transform=\"translate({} {:.1}) rotate(-90)\" text-anchor=\"middle\">h = {}</text>", xr + 16.0, mt + h / 2.0, fmt(hh, 1));
    let xd = xw0 - 12.0;
    let ya = mt + h - dl * s;
    o += &format!("<path class=\"dm\" d=\"M{xd:.1} {ya:.1}V{}M{:.1} {ya:.1}H{:.1}M{:.1} {}H{:.1}\"/>", mt + h, xd - 4.0, xd + 4.0, xd - 4.0, mt + h, xd + 4.0);
    o += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">d'</text>", xd - 6.0, mt + h - dl * s / 2.0 + 4.0);
    o += "</svg>";
    o
}
