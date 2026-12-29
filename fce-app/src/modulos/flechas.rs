//! Flechas (NBR 6118, 17.3.2). Dois módulos com o mesmo motor `VigaFlechas`:
//! viga ou balanço (grupo Vigas, id `fl`) e laje pelos casos de Marcus (grupo Lajes, id `lfl`).
use super::{erros, erros_do_motor, fm, jb, jn, js, jtem, memoria, opcoes_fck, pilula_status, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use serde_json::{json, Value};

pub struct FlechaViga;
pub struct FlechaLaje;

fn agregados() -> Vec<Opcao> {
    vec![op("1", "Granito, gnaisse (αE = 1,0)"), op("1.2", "Basalto, diabásio (αE = 1,2)"), op("0.9", "Calcário (αE = 0,9)"), op("0.7", "Arenito (αE = 0,7)")]
}

fn alfa_e(v: &Valores) -> f64 { v.txt("ae").replace(',', ".").parse::<f64>().unwrap_or(1.0) }
fn ou_zero(v: &Valores, id: &str) -> f64 { if vazio(v, id) { 0.0 } else { v.num(id) } }

/// Base normativa do módulo.
const NORMA: [(&str, &str, &str); 13] = [
    ("Rigidez equivalente (EI)eq pelo modelo de Branson", "NBR 6118:2026, 17.3.2.1.1", "conferido"),
    ("Mr = α·fct·Ic/yt, com α = 1,5 (retangular), 1,2 (T ou duplo T) ou 1,3 (I ou T invertido)", "17.3.1", "conferido"),
    ("fct,m como resistência à tração no cálculo de Mr (estado-limite de deformação excessiva)", "17.3.1 e 8.2.5", "conferido"),
    ("Ponderação da rigidez em vão de viga contínua (Figura 17.3: 0,15ℓ nas pontas)", "17.3.2.1.1", "conferido"),
    ("Flecha total pela combinação quase permanente", "Tabela 13.3, nota 5", "conferido"),
    ("Balanço: vão equivalente = 2 × comprimento", "Tabela 13.3, nota 1", "conferido"),
    ("Idade t0 contada da concretagem; ponderar t0 quando as cargas entram em fases", "17.3.2.1.2", "conferido"),
    ("αf = Δξ/(1 + 50ρ')", "17.3.2.1.2", "conferido"),
    ("ξ(t) = 0,68 · 0,996ᵗ · t^0,32 até 70 meses e 2 depois (Tabela 17.1)", "17.3.2.1.2", "conferido"),
    ("Ecs = αi·Eci; Eci = αE·5600·√fck; αi = 0,8 + 0,2·fck/80 ≤ 1", "8.2.8", "conferido"),
    ("Es = 210 GPa; ν = 0,2", "8.3.5 e 8.2.9", "conferido"),
    ("Limites de flecha: ℓ/250 (visual), ℓ/350, ℓ/500 (elementos não estruturais) e valores em mm", "Tabela 13.3", "conferido"),
    ("Flecha de laje pelos coeficientes de Marcus", "método aproximado", "método do programa"),
];

fn base(laje: bool) -> Vec<Bloco> {
    let linhas = NORMA.iter().map(|(a, b, s)| vec![format!("{a} — {b}"), pilula_status(s)]).collect();
    let mut v = vec![
        Bloco::Titulo("Base normativa e premissas".into()),
        Bloco::Tabela(Tabela { cab: vec![col("Parâmetro e item da norma", None, false), col("Situação", None, false)], linhas }),
        Bloco::Nota(format!("Conferido: lido no texto completo da {}.", fce_core::nucleo::rotulo_completo("nbr6118"))),
        Bloco::Nota("• Barras lisas (CA-25): a norma manda reduzir o momento de fissuração Mr à metade (17.3.2.1.1). O programa não aplica essa redução; as flechas aqui valem para barras nervuradas.".into()),
        Bloco::Nota("• As cargas e momentos digitados devem ser os da combinação quase permanente; a flecha imediata sai dessa combinação e a total é ai·(1 + αf).".into()),
        Bloco::Nota("• A rigidez é única ao longo do vão, calculada com o momento máximo positivo (ou o do engaste, no balanço), como na prática corrente; a flecha vem da integração exata de M/EI.".into()),
        Bloco::Nota("• Estádio II sem o concreto tracionado e com αe = Es/Ecs também para A's. Seção T com a mesa colaborante bf informada, no topo.".into()),
    ];
    v.push(Bloco::Nota(if laje { "• Laje: método aproximado de Marcus para momentos de fissuração e flecha por coeficientes de placa.".into() }
        else { "• Conferido contra fórmulas analíticas (biapoiada, biengastada, engastada-apoiada, balanço) e integração numérica independente (260 casos).".into() }));
    v
}

fn pares(a: &Value) -> Vec<(f64, f64)> {
    a.as_array().map(|l| l.iter().filter_map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?))).collect()).unwrap_or_default()
}

fn tabela_kv(linhas: Vec<(&str, String)>) -> Bloco {
    Bloco::Tabela(Tabela { cab: vec![col("Grandeza", None, false), col("Valor", None, true)], linhas: linhas.into_iter().map(|(a, b)| vec![a.to_string(), b]).collect() })
}

// ======================================================================================= viga

impl Modulo for FlechaViga {
    fn id(&self) -> &'static str { "fl" }
    fn titulo(&self) -> &'static str { "Flecha" }
    fn grupo(&self) -> &'static str { "Vigas" }
    fn avulsa(&self) -> bool { true }

    fn formulario(&self, kgf: bool) -> Formulario {
        Formulario { secoes: vec![
            secao("Viga", vec![
                alterna("tipo", vec![op("vao", "Vão"), op("balanco", "Balanço")], "vao"),
                num("L", "Comprimento ℓ", Some("m"), "5"),
            ], ""),
            secao("Materiais", vec![
                lista("fck", "Concreto", opcoes_fck(kgf), "30"),
                lista("ae", "Agregado graúdo", agregados(), "1"),
            ], ""),
            secao("Seção", vec![
                num("bw", "bw", Some("cm"), "20"), num("h", "h", Some("cm"), "50"), num("d", "d", Some("cm"), "45"),
                num("dl", "d'", Some("cm"), "4"), num("As", "As", Some("cm²"), "5"), num("Asl", "A's", Some("cm²"), "0"),
                marca("T", "Seção T (mesa no topo)", false),
                num("bf", "bf", Some("cm"), "80").se("T", "1"), num("hf", "hf", Some("cm"), "10").se("T", "1"),
            ], "d: da face comprimida ao centro de As (armadura tracionada). d': da face comprimida ao centro de A's. No balanço a face comprimida é a de baixo."),
            secao("Cargas quase permanentes", vec![
                num("psi", "ψ2 (sobrecarga)", None, "0,3"),
                grade("Q", "Cargas distribuídas", vec![
                    coluna("g", "perm.", Some("kN/m")), coluna("q", "acid.", Some("kN/m")), coluna("a", "início", Some("m")), coluna("c", "compr.", Some("m")),
                ], vec![vec!["14", "6", "", ""]], 0, 12).linha_nova_vazia(),
                grade("P", "Cargas concentradas", vec![
                    coluna("g", "perm.", Some("kN")), coluna("q", "acid.", Some("kN")), coluna("a", "posição a", Some("m")),
                ], vec![], 0, 12).linha_nova_vazia(),
            ], "Valor usado = permanente + ψ2 × acidental. Início em branco = 0; comprimento em branco = até o fim. A posição das concentradas é medida do apoio esquerdo (no balanço, do engaste)."),
            secao("Momentos nas extremidades", vec![
                num("MA", "Esquerda", Some("kN·m"), "0"), num("MB", "Direita", Some("kN·m"), "0"),
                marca("pond", "Vão de viga contínua: ponderar a rigidez nas pontas (Figura 17.3)", false),
                num("AsA", "As neg. esq.", Some("cm²"), "").se("pond", "1"), num("AsB", "As neg. dir.", Some("cm²"), "").se("pond", "1"),
            ], "Na mesma combinação das cargas. Positivo = tração embaixo; apoio de viga contínua tem momento negativo. Com ponderação, informe a armadura tracionada (em cima) nos apoios; usa os mesmos d e d' da seção do vão.").se("tipo", "vao"),
            secao("Fluência e limite", vec![
                num("t0", "t0 · carga aplicada aos", Some("meses"), "1"), num("t", "t · flecha aos", Some("meses"), "70"),
                num("n", "Limite ℓ/n, n =", None, "250"), num_opc("mm", "ou no máx.", Some("mm"), "opcional"),
            ], "ℓ/250 aceitabilidade visual; ℓ/350 e ℓ/500 para elementos não estruturais. Do balanço entra 2ℓ. t ≥ 70 meses dá ξ = 2."),
            secao_fechada("Fissuração (ELS-W, opcional)", vec![
                num("psi1", "ψ1 (freq.)", None, "0,4"), num("phi", "Ø barra trac.", Some("mm"), "16"), num("cob", "Cobrimento", Some("cm"), "3"),
                lista("caa", "CAA", vec![op("I", "CAA I (0,4 mm)"), op("II", "CAA II (0,3 mm)"), op("III", "CAA III (0,3 mm)"), op("IV", "CAA IV (0,2 mm)")], "II"),
            ], "Estima a abertura de fissuras wk na combinação frequente (g + ψ1·q) pelo item 17.3.3.2. Deixe Ø em branco para não verificar."),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular_viga(v) }
}

fn entrada_viga(v: &Valores) -> Result<Value, Vec<String>> {
    let tipo = v.txt("tipo").to_string();
    let vao = tipo == "vao";
    let l = v.num("L");
    let psi = v.num("psi");
    let psi1 = if vazio(v, "psi1") { 0.4 } else { v.num("psi1") };
    let phi_f = ou_zero(v, "phi");
    let mut erros: Vec<String> = Vec::new();
    if !(psi >= 0.0 && psi <= 1.0) { erros.push("ψ2 deve estar entre 0 e 1.".into()); }
    if !(psi1 >= 0.0 && psi1 <= 1.0) { erros.push("ψ1 deve estar entre 0 e 1.".into()); }
    let (mut q, mut qf, mut p, mut pf): (Vec<Value>, Vec<Value>, Vec<Value>, Vec<Value>) = (vec![], vec![], vec![], vec![]);
    let em_branco = |id: &str, r: usize, c: usize| v.cel(id, r, c).trim().is_empty();
    let cel = |id: &str, r: usize, c: usize| if em_branco(id, r, c) { 0.0 } else { v.cel_num(id, r, c) };
    for i in 0..v.linhas("Q") {
        if (0..4).all(|c| em_branco("Q", i, c)) { continue; }
        let (g, a, i0) = (cel("Q", i, 0), cel("Q", i, 1), cel("Q", i, 2));
        let c = if em_branco("Q", i, 3) { l - i0 } else { v.cel_num("Q", i, 3) };
        q.push(json!({ "q": g + psi * a, "a": i0, "c": c }));
        qf.push(json!({ "q": g + psi1 * a, "a": i0, "c": c }));
    }
    for i in 0..v.linhas("P") {
        if (0..3).all(|c| em_branco("P", i, c)) { continue; }
        let (g, a) = (cel("P", i, 0), cel("P", i, 1));
        let pos = v.cel_num("P", i, 2);
        p.push(json!({ "P": g + psi * a, "a": pos }));
        pf.push(json!({ "P": g + psi1 * a, "a": pos }));
    }
    let soma: f64 = q.iter().map(|x| (jn(x, "q") * jn(x, "c")).abs()).sum::<f64>() + p.iter().map(|x| jn(x, "P").abs()).sum::<f64>();
    if erros.is_empty() && soma == 0.0 { erros.push("Informe alguma carga.".into()); }
    let bw = v.num("bw");
    let t = v.marcado("T");
    if t && !(v.num("bf") > bw) { erros.push("Seção T: bf deve ser maior que bw.".into()); }
    if v.marcado("pond") && vao && (vazio(v, "AsA") || vazio(v, "AsB")) { erros.push("Informe a armadura negativa dos dois apoios para ponderar a rigidez.".into()); }
    if !erros.is_empty() { return Err(erros); }
    let elsw = if phi_f > 0.0 {
        json!({ "P": pf, "Q": qf, "phi": phi_f, "cob": if vazio(v, "cob") { 3.0 } else { v.num("cob") }, "caa": v.txt("caa"), "fyk": 500 })
    } else { Value::Null };
    Ok(json!({
        "tipo": tipo, "L": l, "fck": v.num("fck"), "alphaE": alfa_e(v),
        "sec": { "bw": bw, "h": v.num("h"), "d": v.num("d"), "dl": v.num("dl"), "As": v.num("As"), "Asl": ou_zero(v, "Asl"),
                 "bf": if t { v.num("bf") } else { bw }, "hf": if t { v.num("hf") } else { 0.0 } },
        "P": p, "Q": q, "MA": if vao { v.num("MA") } else { 0.0 }, "MB": if vao { v.num("MB") } else { 0.0 },
        "ponderar": vao && v.marcado("pond"), "AsNegA": v.num("AsA"), "AsNegB": v.num("AsB"),
        "t0": v.num("t0"), "t": v.num("t"), "limiteN": v.num("n"), "limiteMm": ou_zero(v, "mm"), "elsw": elsw,
    }))
}

fn calcular_viga(v: &Valores) -> Resultado {
    let inp = match entrada_viga(v) { Ok(i) => i, Err(e) => return erros(&e) };
    let r = match fce_core::api::chamar("VigaFlechas.viga", std::slice::from_ref(&inp)) { Ok(r) => r, Err(e) => return erros(&[e]) };
    if !jb(&r, "ok") { return erros(&erros_do_motor(&r)); }
    let bal = js(&inp, "tipo") == "balanco";
    let (passa, at, lim, ai, xai) = (jb(&r, "passa"), jn(&r, "at"), jn(&r, "lim"), jn(&r, "ai"), jn(&r, "xai"));
    let (alfa_f, ell, razao) = (jn(&r, "alphaF"), jn(&r, "ell"), jn(&r, "razao"));
    let (rig, mat) = (&r["rig"], &r["mat"]);
    let regime2 = js(rig, "regime") == "II";
    let (mr, ma) = (jn(rig, "Mr") / 100.0, jn(&r, "Ma") / 100.0);
    let ei = jn(&r, "EI");
    let limite_n = jn(&inp, "limiteN");
    let limite_mm = jn(&inp, "limiteMm");
    let asl = jn(&inp["sec"], "Asl");
    let (t0, t) = (jn(&inp, "t0"), jn(&inp, "t"));
    let l = jn(&inp, "L");

    let mut blocos: Vec<Bloco> = Vec::new();
    blocos.push(Bloco::Status {
        chips: vec![if passa { chip(Tom::Ok, "Atende ao limite") } else { chip(Tom::Ruim, "Flecha excessiva") }],
        texto: format!("Total {} mm {} {} mm · {}", fm(at, 2), if passa { "≤" } else { ">" }, fm(lim, 2), if regime2 { "seção fissurada" } else { "sem fissuração" }),
    });
    blocos.push(Bloco::Kpis(vec![
        kpi("Flecha imediata", fm(ai, 2), Some("mm"), if bal { "na ponta".to_string() } else { format!("x = {} m", fm(xai, 2)) }),
        kpi("Flecha total", fm(at, 2), Some("mm"), format!("× {} pela fluência", fm(1.0 + alfa_f, 2))),
        kpi("Limite", fm(lim, 2), Some("mm"), format!("ℓ{}/{}{}", if bal { "eq = 2ℓ" } else { "" }, fm(limite_n, 0), if limite_mm > 0.0 { format!(" ou {} mm", fm(limite_mm, 0)) } else { String::new() })),
        kpi("ℓ / flecha", if razao.is_finite() { fm(razao, 0) } else { "—".into() }, None, format!("ℓ{} = {} m", if bal { "eq" } else { "" }, fm(ell, 2))),
    ]));

    let mut ck: Vec<Check> = Vec::new();
    ck.push(if passa {
        check(Tom::Ok, format!("Flecha total {} mm ≤ limite {} mm ({}% do limite).", fm(at, 2), fm(lim, 2), fm(at / lim * 100.0, 0)))
    } else {
        check(Tom::Ruim, format!("Flecha total {} mm excede o limite de {} mm. Aumentar h reduz a flecha com o cubo da altura; mais A's reduz a parcela diferida; a contraflecha pode ser usada (Tabela 13.3, nota 4).", fm(at, 2), fm(lim, 2)))
    });
    ck.push(if !regime2 {
        check(Tom::Info, format!("Ma = {} kN·m ≤ Mr = {} kN·m: seção não fissura, rigidez de estádio I (Ecs·Ic).", fm(ma, 1), fm(mr, 1)))
    } else {
        check(Tom::Info, format!("Ma = {} kN·m > Mr = {} kN·m: seção fissurada, (EI)eq = {}% de Ecs·Ic.", fm(ma, 1), fm(mr, 1), fm(ei / jn(rig, "EIc") * 100.0, 0)))
    });
    if jb(&r, "ponder") {
        ck.push(check(Tom::Info, format!("Rigidez ponderada pela Figura 17.3: pontas de 0,15ℓ com a armadura dos apoios, centro com a do vão. (EI)eq = {} kN·m².", fm(ei / 1e4, 0))));
    }
    ck.push(check(Tom::Info, format!("Fluência: ξ({}) = {} e ξ({}) = {} → αf = {}{}.", fm(t0, 1), fm(jn(&r, "xi0"), 3), fm(t, 0), fm(jn(&r, "xiT"), 3), fm(alfa_f, 3), if asl > 0.0 { " (com A's)" } else { "" })));
    if bal { ck.push(check(Tom::Info, format!("Balanço: limite calculado sobre o dobro do comprimento ({} m).", fm(ell, 2)))); }
    let contra = jtem(&r, "contra");
    if contra {
        ck.push(check(Tom::Aviso, format!("Há contraflecha (para cima) de até {} mm na combinação informada; confira se os momentos de extremidade estão com o sinal certo (negativo = tração em cima).", fm(jn(&r["contra"], "w"), 2))));
    }
    if !bal && jn(&inp, "MA") == 0.0 && jn(&inp, "MB") == 0.0 && !jb(&inp, "ponderar") {
        ck.push(check(Tom::Info, "Viga biapoiada (momentos de extremidade nulos)."));
    }
    if jtem(&r, "elsw") {
        let fw = &r["elsw"];
        ck.push(if jb(fw, "fissura") {
            let ok = jb(fw, "ok");
            check(if ok { Tom::Ok } else { Tom::Ruim }, format!("Fissuração (ELS-W, 17.3.3.2): σsi = {} MPa → wk = {} mm {} {} mm (CAA {}).", fm(jn(fw, "sigsi"), 0), fm(jn(fw, "wk"), 2), if ok { "≤" } else { ">" }, fm(jn(fw, "lim"), 1), js(fw, "caa")))
        } else {
            check(Tom::Ok, format!("Fissuração (ELS-F): Ma,freq = {} kN·m ≤ Mr = {} kN·m (sem fissuração).", fm(jn(fw, "MaFreq") / 100.0, 1), fm(jn(fw, "Mr") / 100.0, 1)))
        });
    }
    blocos.push(Bloco::Checks(ck));
    blocos.push(Bloco::Figura(Figura { svg: fig_viga(&r, l, bal, limite_n), legenda: String::new() }));

    blocos.push(Bloco::Titulo("Rigidez e esforços".into()));
    let mut kv = vec![
        ("Ecs", format!("{} MPa", fm(jn(mat, "Ecs"), 0))), ("αe", fm(jn(mat, "ae"), 2)),
        ("Ic", format!("{} cm⁴", fm(jn(rig, "Ic"), 0))), ("III (estádio II)", format!("{} cm⁴", fm(jn(rig, "III"), 0))),
        ("Mr (fissuração)", format!("{} kN·m", fm(mr, 1))), ("Ma (serviço)", format!("{} kN·m", fm(ma, 1))),
        ("(EI)eq", format!("{} kN·m²", fm(ei / 1e4, 0))),
    ];
    if jtem(&r, "elsw") {
        let fw = &r["elsw"];
        kv.push(("Fissuração wk", if jb(fw, "fissura") { format!("{} mm (lim. {})", fm(jn(fw, "wk"), 2), fm(jn(fw, "lim"), 1)) } else { "0,00 mm (sem fissuração)".into() }));
    }
    blocos.push(tabela_kv(kv));

    let passos: Vec<String> = r["passos"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    Resultado { blocos, memoria: memoria("fl", &passos), base: base(false), json: r, entrada: Default::default(), ..Default::default() }
}

/// Deformada da viga: total (com fluência), imediata, limite e flecha máxima.
fn fig_viga(r: &Value, l: f64, bal: bool, limite_n: f64) -> String {
    let (wv, mx) = (640.0, 40.0);
    let sx = (wv - 2.0 * mx) / l;
    let xf = |x: f64| mx + x * sx;
    let curva = pares(&r["curva"]);
    let curva_i = pares(&r["curvaImediata"]);
    let lim = jn(r, "lim");
    let pico = curva.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).max(0.01);
    let fora = lim > 3.0 * pico;
    let dmax = (if fora { pico } else { lim.max(pico) }) * 1.12;
    let dmin = curva.iter().map(|p| p.1).fold(0.0, f64::min);
    let (top, hh) = (40.0, 120.0);
    let k = hh / (dmax - dmin);
    let y0 = top + (-dmin) * k;
    let alt = top + hh + 84.0;
    let yf = |d: f64| y0 + d * k;
    let amostra = |c: &Vec<(f64, f64)>| -> Vec<(f64, f64)> { c.iter().enumerate().filter(|(i, _)| i % 4 == 0 || *i == c.len() - 1).map(|(_, p)| *p).collect() };
    let pts = amostra(&curva);
    let pts_i = amostra(&curva_i);
    let lin: Vec<String> = pts.iter().map(|p| format!("{:.1} {:.1}", xf(p.0), yf(p.1))).collect();
    let mut o = format!("<svg viewBox=\"0 0 {wv} {alt}\" width=\"{wv}\">");
    o += "<defs><pattern id=\"hcf\" width=\"5\" height=\"5\" patternUnits=\"userSpaceOnUse\" patternTransform=\"rotate(45)\"><line x1=\"0\" y1=\"0\" x2=\"0\" y2=\"5\" style=\"stroke:var(--muted);stroke-width:1.2\"/></pattern></defs>";
    o += &format!("<path class=\"dgf\" d=\"M{:.1} {:.1}L{}L{:.1} {:.1}Z\"/>", xf(0.0), y0, lin.join("L"), xf(l), y0);
    o += &format!("<line class=\"bz\" x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{:.1}\" y2=\"{:.1}\"/>", xf(0.0), xf(l), y0, y0);
    let rot_lim = format!("limite = {} mm (L{}/{})", fm(lim, 2), if bal { "eq" } else { "" }, fm(limite_n, 0));
    if !fora {
        let yl = yf(lim);
        o += &format!("<line x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{yl:.1}\" y2=\"{yl:.1}\" style=\"stroke:var(--bad);stroke-width:1.3;stroke-dasharray:7 4\"/>", xf(0.0), xf(l));
        let xr = 250.0 / sx;
        let esq = !curva.iter().any(|p| p.0 <= xr && p.1 > lim * 0.97);
        o += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{}\" style=\"fill:var(--bad)\">{rot_lim}</text>",
            if esq { xf(0.0) + 6.0 } else { xf(l) - 6.0 }, yl + 15.0, if esq { "start" } else { "end" });
    } else {
        o += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{}\" style=\"fill:var(--bad)\">{rot_lim}, fora da escala do desenho</text>", xf(0.0) + 6.0, top + hh + 14.0);
    }
    let li: Vec<String> = pts_i.iter().map(|p| format!("{:.1} {:.1}", xf(p.0), yf(p.1))).collect();
    o += &format!("<polyline points=\"{}\" style=\"fill:none;stroke:var(--muted);stroke-width:1.4;stroke-dasharray:4 3\"/>", li.join(" "));
    o += &format!("<polyline class=\"dgl\" points=\"{}\"/>", lin.join(" "));
    // apoios
    if bal {
        o += &format!("<rect x=\"{:.1}\" y=\"{}\" width=\"9\" height=\"40\" fill=\"url(#hcf)\" style=\"stroke:var(--ink);stroke-width:1.2\"/>", xf(0.0) - 9.0, y0 - 20.0);
    } else {
        for x in [0.0, l] {
            o += &format!("<path d=\"M{:.1} {}L{:.1} {}L{:.1} {}Z\" style=\"fill:var(--surface-2);stroke:var(--ink);stroke-width:1.2\"/>", xf(x), y0 + 1.0, xf(x) - 8.0, y0 + 15.0, xf(x) + 8.0, y0 + 15.0);
        }
    }
    // flecha máxima
    let xm = if bal { l } else { jn(r, "xai") };
    let at = jn(r, "at");
    let ym = yf(at);
    o += &format!("<line x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{:.1}\" y2=\"{ym:.1}\" style=\"stroke:var(--accent);stroke-width:1;stroke-dasharray:2 3\"/>", xf(xm), xf(xm), y0);
    o += &format!("<circle cx=\"{:.1}\" cy=\"{ym:.1}\" r=\"3.6\" style=\"fill:var(--accent)\"/>", xf(xm));
    let anc = if xm > l * 0.8 { "end" } else if xm < l * 0.2 { "start" } else { "middle" };
    let dx = match anc { "end" => -6.0, "start" => 6.0, _ => 0.0 };
    o += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{anc}\" style=\"fill:var(--accent)\">total = {} mm{}</text>",
        xf(xm) + dx, y0 - 9.0, fm(at, 2), if bal { String::new() } else { format!(" · x = {} m", fm(jn(r, "xai"), 2)) });
    if jtem(r, "contra") {
        let (w, xc) = (jn(&r["contra"], "w"), jn(&r["contra"], "x"));
        let af = jn(r, "alphaF");
        o += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"fill:var(--ok)\">contraflecha {} mm</text>", xf(xc), yf(-w * (1.0 + af)) - 7.0, fm(w * (1.0 + af), 2));
    }
    // cota do comprimento e legenda
    let yd = alt - 38.0;
    o += &format!("<path class=\"dm\" d=\"M{:.1} {yd}H{:.1}M{:.1} {}V{}M{:.1} {}V{}\"/>", xf(0.0), xf(l), xf(0.0), yd - 4.0, yd + 4.0, xf(l), yd - 4.0, yd + 4.0);
    o += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">L = {} m</text>", (xf(0.0) + xf(l)) / 2.0, yd + 16.0, fm(l, 2));
    o += &format!("<g transform=\"translate({mx} {})\"><line x1=\"0\" x2=\"26\" y1=\"-4\" y2=\"-4\" class=\"dgl\"/><text class=\"dt\" x=\"32\" y=\"0\">total (com fluência)</text></g>", alt - 10.0);
    o += &format!("<g transform=\"translate({} {})\"><line x1=\"0\" x2=\"26\" y1=\"-4\" y2=\"-4\" style=\"stroke:var(--muted);stroke-width:1.4;stroke-dasharray:4 3\"/><text class=\"dt\" x=\"32\" y=\"0\">imediata</text></g>", mx + 190.0, alt - 10.0);
    o + "</svg>"
}

// ======================================================================================= laje

impl Modulo for FlechaLaje {
    fn id(&self) -> &'static str { "lfl" }
    fn titulo(&self) -> &'static str { "Flecha avulsa" }
    fn grupo(&self) -> &'static str { "Lajes" }
    fn avulsa(&self) -> bool { true }

    fn formulario(&self, kgf: bool) -> Formulario {
        Formulario { secoes: vec![
            secao("Materiais", vec![lista("fck", "Concreto", opcoes_fck(kgf), "30"), lista("ae", "Agregado graúdo", agregados(), "1")], ""),
            secao("Vinculação (casos de Marcus)", vec![
                lista("caso", "Caso", vec![
                    op("1", "Caso 1 · quatro bordas apoiadas"), op("2", "Caso 2 · engastada à direita"), op("3", "Caso 3 · engastada em cima"),
                    op("4", "Caso 4 · engastada à esquerda e à direita"), op("5", "Caso 5 · engastada à esquerda, à direita e em cima"),
                    op("6", "Caso 6 · quatro bordas engastadas"),
                ], "1"),
            ], "Lx é o lado horizontal do desenho, Ly o vertical. A planta do resultado mostra a vinculação: traço grosso = borda engastada, traço fino = apoiada."),
            secao("Geometria", vec![num("Lx", "Lx", Some("m"), "4"), num("Ly", "Ly", Some("m"), "5"), num("h", "h", Some("cm"), "12")], ""),
            secao("Cargas", vec![num("g", "g perm.", Some("kN/m²"), "5"), num("q", "q acid.", Some("kN/m²"), "2"), num("psi", "ψ2", None, "0,3")],
                "Inclua o peso próprio em g. Combinação quase permanente: g + ψ2 × q."),
            secao("Armadura (opcional)", vec![num_opc("As", "As por metro", Some("cm²/m"), "em branco = sem fissuração"), num("dl", "d'", Some("cm"), "2,5")],
                "Sem As a laje é tratada como não fissurada (estádio I), o que subestima a flecha. d' é a distância do centro da armadura à face tracionada."),
            secao("Fluência e limite", vec![num("t0", "t0", Some("meses"), "1"), num("t", "t", Some("meses"), "70"), num("n", "Limite ℓ/n, n =", None, "250")],
                "ℓ é o menor vão (Tabela 13.3, nota 2)."),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular_laje(v) }
}

fn calcular_laje(v: &Valores) -> Resultado {
    let caso: u32 = v.txt("caso").parse().unwrap_or(1);
    let inp = json!({
        "fck": v.num("fck"), "alphaE": alfa_e(v), "Lx": v.num("Lx"), "Ly": v.num("Ly"), "caso": caso, "h": v.num("h"),
        "g": v.num("g"), "q": ou_zero(v, "q"), "psi2": v.num("psi"), "As": ou_zero(v, "As"), "dl": v.num("dl"),
        "t0": v.num("t0"), "t": v.num("t"), "limiteN": v.num("n"),
    });
    let r = match fce_core::api::chamar("VigaFlechas.laje", std::slice::from_ref(&inp)) { Ok(r) => r, Err(e) => return erros(&[e]) };
    if !jb(&r, "ok") { return erros(&erros_do_motor(&r)); }
    let (lx, ly) = (jn(&inp, "Lx"), jn(&inp, "Ly"));
    let (passa, wi, wt, lim, ell) = (jb(&r, "passa"), jn(&r, "wi"), jn(&r, "wt"), jn(&r, "lim"), jn(&r, "ell"));
    let alfa_f = jn(&r, "alphaF");
    let tem_as = jn(&inp, "As") > 0.0;
    let fissurada = jb(&r, "fissurada");
    let hmin = if jtem(&r, "hmin") { Some(jn(&r, "hmin")) } else { None };
    let rig = &r["rig"];
    let limite_n = jn(&inp, "limiteN");

    let mut blocos: Vec<Bloco> = Vec::new();
    blocos.push(Bloco::Status {
        chips: vec![if passa { chip(Tom::Ok, "Atende ao limite") } else { chip(Tom::Ruim, "Flecha excessiva") }],
        texto: format!("Total {} mm {} {} mm · {}", fm(wt, 2), if passa { "≤" } else { ">" }, fm(lim, 2), if tem_as { if fissurada { "laje fissurada" } else { "sem fissuração" } } else { "estádio I" }),
    });
    blocos.push(Bloco::Kpis(vec![
        kpi("Flecha imediata", fm(wi, 2), Some("mm"), "no centro"),
        kpi("Flecha total", fm(wt, 2), Some("mm"), format!("× {} pela fluência", fm(1.0 + alfa_f, 2))),
        kpi("Limite", fm(lim, 2), Some("mm"), format!("ℓ/{}, ℓ = {} m", fm(limite_n, 0), fm(ell, 2))),
        kpi("h mínimo", hmin.map(|h| fm(h, 1)).unwrap_or_else(|| "—".into()), Some("cm"), "para atender ao limite"),
    ]));

    let mut ck: Vec<Check> = Vec::new();
    ck.push(if passa {
        check(Tom::Ok, format!("Flecha total {} mm ≤ limite {} mm ({}% do limite).", fm(wt, 2), fm(lim, 2), fm(wt / lim * 100.0, 0)))
    } else {
        check(Tom::Ruim, format!("Flecha total {} mm excede o limite de {} mm. {}", fm(wt, 2), fm(lim, 2),
            match hmin { None => "Nem com 2 m de espessura o limite é atendido: confira os dados.".to_string(), Some(h) => format!("Com os mesmos dados, h ≥ {} cm atende.", fm(h, 1)) }))
    });
    if !tem_as {
        ck.push(check(Tom::Aviso, "Sem armadura informada a laje é tratada como não fissurada (estádio I), o que subestima a flecha. Informe As por metro para considerar a fissuração."));
    } else {
        let (ma, mr) = (jn(rig, "Ma") / 100.0, jn(rig, "Mr") / 100.0);
        ck.push(if fissurada {
            check(Tom::Info, format!("Laje fissurada: Ma = {} kN·m/m > Mr = {} kN·m/m; (EI)eq = {}% de Ecs·Ic.", fm(ma, 2), fm(mr, 2), fm(jn(rig, "EI") / jn(rig, "EIc") * 100.0, 0)))
        } else {
            check(Tom::Info, format!("Ma = {} kN·m/m ≤ Mr = {} kN·m/m: laje não fissura.", fm(ma, 2), fm(mr, 2)))
        });
    }
    ck.push(check(Tom::Info, format!("Carga quase permanente g + ψ2·q = {} kN/m²; fluência αf = {}.", fm(jn(&r, "qd"), 2), fm(alfa_f, 3))));
    ck.push(check(Tom::Info, "Coeficientes de Marcus (método aproximado): até 5% de diferença da placa de Kirchhoff nos testes."));
    blocos.push(Bloco::Checks(ck));

    let c = &r["c"];
    blocos.push(Bloco::Colunas(
        vec![Bloco::Figura(Figura { svg: caso_svg(caso, lx, ly), legenda: "Planta · traço grosso = borda engastada".into() })],
        vec![
            Bloco::Titulo("Valores intermediários".into()),
            tabela_kv(vec![
                ("λ = Ly/Lx", fm(ly / lx, 3)), ("kx", fm(jn(c, "KX"), 4)), ("KF", fm(jn(c, "KF"), 5)),
                ("Mx", format!("{} kN·m/m", fm(jn(&r, "Mx") / 100.0, 2))), ("My", format!("{} kN·m/m", fm(jn(&r, "My") / 100.0, 2))),
                ("Ecs", format!("{} MPa", fm(jn(&r["mat"], "Ecs"), 0))), ("D (rigidez à flexão)", format!("{} kN·m", fm(jn(&r, "D") / 100.0, 0))),
            ]),
        ],
    ));

    let passos: Vec<String> = r["passos"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    Resultado { blocos, memoria: memoria("lfl", &passos), base: base(true), json: r, entrada: Default::default(), ..Default::default() }
}

/// Laje em planta, com o caso de Marcus (bordas engastadas em traço grosso) e as cotas Lx e Ly.
fn caso_svg(caso: u32, lx: f64, ly: f64) -> String {
    let (e, d, b, t) = match caso { 2 => (0, 1, 0, 0), 3 => (0, 0, 0, 1), 4 => (1, 1, 0, 0), 5 => (1, 1, 0, 1), 6 => (1, 1, 1, 1), _ => (0, 0, 0, 0) };
    let (w, h) = (300.0, 230.0);
    let esc = (188.0 / lx).min(156.0 / ly);
    let (cw, ch, cx, cy) = (lx * esc, ly * esc, 150.0, 98.0);
    let (x0, x1, y0, y1) = (cx - cw / 2.0, cx + cw / 2.0, cy - ch / 2.0, cy + ch / 2.0);
    let mut o = format!("<svg viewBox=\"0 0 {w} {h}\" width=\"{w}\">");
    o += &format!("<rect x=\"{x0:.1}\" y=\"{y0:.1}\" width=\"{:.1}\" height=\"{:.1}\" style=\"fill:var(--surface);stroke:none\"/>", x1 - x0, y1 - y0);
    let borda = |xa: f64, ya: f64, xb: f64, yb: f64, eng: bool| format!(
        "<line x1=\"{xa:.1}\" y1=\"{ya:.1}\" x2=\"{xb:.1}\" y2=\"{yb:.1}\" style=\"stroke:{};stroke-width:{};stroke-linecap:butt\"/>",
        if eng { "var(--accent)" } else { "var(--ink)" }, if eng { 6.0 } else { 1.6 });
    o += &borda(x0, y0, x0, y1, e == 1);
    o += &borda(x1, y0, x1, y1, d == 1);
    o += &borda(x0, y1, x1, y1, b == 1);
    o += &borda(x0, y0, x1, y0, t == 1);
    let yb = y1 + 22.0;
    o += &format!("<path class=\"dm\" d=\"M{x0:.1} {yb}H{x1:.1}M{x0:.1} {}V{}M{x1:.1} {}V{}\"/>", yb - 4.0, yb + 4.0, yb - 4.0, yb + 4.0);
    o += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">Lx = {} m</text>", (x0 + x1) / 2.0, yb + 16.0, fm(lx, 2));
    let xr = x1 + 22.0;
    o += &format!("<path class=\"dm\" d=\"M{xr:.1} {y0:.1}V{y1:.1}M{:.1} {y0:.1}H{:.1}M{:.1} {y1:.1}H{:.1}\"/>", xr - 4.0, xr + 4.0, xr - 4.0, xr + 4.0);
    o += &format!("<text class=\"dt\" transform=\"translate({:.1} {:.1}) rotate(-90)\" text-anchor=\"middle\">Ly = {} m</text>", xr + 16.0, (y0 + y1) / 2.0, fm(ly, 2));
    o += &format!("<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"fill:var(--muted)\">caso {caso}</text>", (x0 + x1) / 2.0, (y0 + y1) / 2.0 + 4.0);
    o + "</svg>"
}
