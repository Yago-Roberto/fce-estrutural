//! Sapatas (id `sap`, grupo Fundações). Sapata rígida isolada: dimensões, altura e armadura
//! pelo método das bielas (NBR 6118, 22.6; NBR 6122:2022).
use super::fundacao::{self, tom};
use super::{base_normativa, erros, fm, jb, jlista, jn, jtem, js, memoria, opcao_aco, opcoes_fck, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use serde_json::{json, Value};

pub struct Sapatas;

impl Modulo for Sapatas {
    fn id(&self) -> &'static str { "sap" }
    fn titulo(&self) -> &'static str { "Sapatas" }
    fn grupo(&self) -> &'static str { "Fundações" }

    fn formulario(&self, kgf: bool) -> Formulario {
        let mut mat = vec![
            lista("fck", "Concreto", opcoes_fck(kgf), "30"),
            lista("fyk", "Aço", vec![opcao_aco("CA-50", 500, kgf), opcao_aco("CA-60", 600, kgf), opcao_aco("CA-25", 250, kgf)], "500"),
            num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"), fundacao::caa(), num("dl", "d' até o eixo", Some("cm"), "5"),
        ];
        mat.extend(fundacao::combinacao());
        Formulario { secoes: vec![
            secao("Pilar e solo", vec![
                num("ap", "Pilar em A", Some("cm"), "20"), num("bp", "Pilar em B", Some("cm"), "40"),
                num("sigAdm", "σadm do solo", Some("kPa"), "250"), num("fatPP", "Fator do peso próprio", None, "1,05"),
            ], "A e B são os lados da base. O fator aumenta a carga para contar o peso da sapata e do solo em cima dela."),
            secao("Cargas", vec![num("Ngk", "Permanente G", Some("kN"), "450"), num("Nqk", "Variável Q", Some("kN"), "200")], "Valores característicos."),
            secao_fechada("Momentos e força horizontal", vec![
                num("MAg", "Em A, permanente", Some("kN·m"), "0"), num("MAq", "Em A, variável", Some("kN·m"), "0"),
                num("MBg", "Em B, permanente", Some("kN·m"), "0"), num("MBq", "Em B, variável", Some("kN·m"), "0"),
                num("Hk", "Força horizontal", Some("kN"), "0"), num_opc("mu", "Atrito na base μ", None, "ex.: 0,40"),
            ], "O momento em A inclina a sapata na direção do lado A. A força horizontal só entra no deslizamento: some à mão o momento que ela causa na base.")
                .com_resumo(|v| match ["MAg", "MAq", "MBg", "MBq", "Hk"].iter().filter(|k| !vazio(v, k) && v.num(k) != 0.0).count() { 0 => "não há".into(), 1 => "1 valor".into(), n => format!("{n} valores") }),
            secao_fechada("Majoração da σadm", vec![
                lista("majoracao", "NBR 6122:2022, 6.3.2", vec![op("0", "Nenhuma (padrão)"), op("0.15", "15 %: vento principal e FS global ≥ 1,6"), op("0.3", "30 %: só os casos listados na norma")], "0"),
                marca("confMaj", "Confirmo que o caso se enquadra em 6.3.2", false).se_nao("majoracao", "0"),
            ], "").com_resumo(|v| match v.txt("majoracao") { "0.15" => "15 %", "0.3" => "30 %", _ => "nenhuma" }.into()),
            secao_fechada("Geometria", vec![
                num_opc("A", "Lado A", Some("cm"), "automático"), num_opc("B", "Lado B", Some("cm"), "automático"),
                num_opc("h", "Altura h", Some("cm"), "automático"), num_opc("h0", "Borda h0", Some("cm"), "automático"), num_opc("phiArr", "Ø do arranque", Some("mm"), "não verificado"),
            ], "Em branco, o programa escolhe. Com o Ø do arranque do pilar, confere se ele ancora na altura da sapata.")
                .com_resumo(|v| if ["A", "B", "h", "h0"].iter().all(|k| vazio(v, k)) { "automática".into() } else { ["A", "B", "h"].map(|k| if vazio(v, k) { "auto" } else { v.txt(k).trim() }).join(" × ") }),
            secao_fechada("Materiais e ações", mat, &format!("d' vai da face até o centro da armadura. {}", fundacao::DICA_COMB)).com_resumo(super::materiais),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular(v) }
}

fn entrada(v: &Valores) -> Value {
    let (gg, gq, _) = fundacao::coef(v);
    let mut m = json!({
        "ap": v.num("ap"), "bp": v.num("bp"), "Ng": v.num("Ngk"), "sigAdm": v.num("sigAdm"), "fatPP": if vazio(v, "fatPP") { 1.05 } else { v.num("fatPP") },
        "majoracao": v.txt("majoracao").parse::<f64>().unwrap_or(0.0), "confirmaMajoracao": v.marcado("confMaj"), "dl": v.num("dl"), "caa": v.num("caa"),
        "fck": v.num("fck"), "fyk": v.num("fyk"), "gc": v.num("gc"), "gs": v.num("gs"), "gg": gg, "gq": gq,
    });
    for (k, id) in [("Nq", "Nqk"), ("MAg", "MAg"), ("MAq", "MAq"), ("MBg", "MBg"), ("MBq", "MBq"), ("Hk", "Hk")] { m[k] = json!(if vazio(v, id) { 0.0 } else { v.num(id) }); }
    // um número ilegível vira texto, para o motor recusar em vez de tratar como campo em branco
    for (k, id) in [("mu", "mu"), ("A", "A"), ("B", "B"), ("h", "h"), ("h0", "h0"), ("phiArranque", "phiArr")] {
        if !vazio(v, id) { let x = v.num(id); m[k] = if x.is_finite() { json!(x) } else { json!(v.txt(id)) }; }
    }
    m
}

pub(super) fn fp(p: f64) -> String { format!("Ø{}", (p * 10.0).round() / 10.0).replace('.', ",") }
fn barras(e: &Value) -> String { format!("{} {} c/{}", fm(jn(e, "n"), 0), fp(jn(e, "phi")), fm(jn(e, "s"), 1)) }

fn calcular(v: &Valores) -> Resultado {
    let p = entrada(v);
    let r = match fce_core::api::chamar("VigaSapatas.dimensionar", std::slice::from_ref(&p)) { Ok(r) => r, Err(e) => return erros(&[e]) };
    if jtem(&r, "erro") {
        let l = jlista(&r, "erros");
        return erros(&if l.is_empty() { vec![js(&r, "erro")] } else { l });
    }
    let f = |k: &str, c: usize| fm(jn(&r, k), c);
    let (ea, eb) = (&r["escA"], &r["escB"]);
    let verifs = r["verifs"].as_array().cloned().unwrap_or_default();
    let falhas = verifs.iter().filter(|x| !jb(x, "ok") && !jb(x, "pendente")).count();
    let (status, pend) = (js(&r, "status"), jlista(&r, "pendencias"));
    let mut blocos: Vec<Bloco> = vec![Bloco::Status {
        chips: vec![chip(tom(&status), if status == "Revisar" { "Não atende" } else { status.as_str() })],
        texto: format!("Sapata {} × {} × {} cm{}", f("A", 0), f("B", 0), f("h", 0), match falhas { 0 if pend.is_empty() => format!(". As {} verificações passam.", verifs.len()), 0 => ". Falta conferir o que está marcado abaixo.".into(), 1 => ". Uma verificação não passa.".into(), k => format!(". {k} verificações não passam.") }),
    }];
    blocos.push(Bloco::Kpis(vec![
        kpi("Altura na borda", f("h0", 0), Some("cm"), ""),
        kpi("Tensão no solo", f("sigMax", 1), Some("kPa"), format!("limite {}", f("limSolo", 0))),
        kpi("Armadura em A", barras(ea), None, ""),
        kpi("Armadura em B", barras(eb), None, ""),
    ]));
    let ck: Vec<Check> = pend.iter().chain(jlista(&r, "avisos").iter()).map(|a| check(Tom::Aviso, a.clone())).collect();
    if !ck.is_empty() { blocos.push(Bloco::Checks(ck)); }
    blocos.push(Bloco::Figura(Figura { svg: fig_sapata(&r), legenda: "Planta (pilar em verde) e corte na direção A, em escala; barras de face a face com ganchos.".into() }));

    let arm = |rot: &str, d: &str, e: &Value| vec![rot.to_string(), f(&format!("As{d}_calc"), 2), f(&format!("As{d}_min"), 2), format!("{} cm", barras(e)), format!("**{}", fm(jn(e, "Asef"), 2)), format!("{} / {}", fm(jn(e, "lbnec"), 0), fm(jn(e, "ldisp"), 0))];
    blocos.push(Bloco::Titulo("Armadura inferior".into()));
    blocos.push(Bloco::Tabela(Tabela {
        cab: vec![col("Direção", None, false), col("As calc (cm²)", None, true), col("As mín (cm²)", None, true), col("Barras", None, false), col("As,ef (cm²)", None, true), col("lb,nec / disp. (cm)", None, true)],
        linhas: vec![arm("Paralela a A", "A", ea), arm("Paralela a B", "B", eb)],
    }));
    blocos.push(Bloco::Nota("Barras de face a face, com gancho nas duas pontas (22.6.4.1.1); as de B ficam sobre as de A. A ancoragem até a face do pilar não conta com o gancho.".into()));
    blocos.push(Bloco::Titulo("Verificações".into()));
    blocos.push(super::tabela_verificacoes(&verifs, v.kgf, |_, _| 2));
    let qt = |rot: &str, q: &Value| vec![rot.to_string(), format!("{} {}", fm(jn(q, "n"), 0), fp(jn(q, "phi"))), fm(jn(q, "compUnit"), 0), fm(jn(q, "pesoTotal"), 1)];
    blocos.push(Bloco::Titulo("Quantitativo".into()));
    blocos.push(Bloco::Tabela(Tabela {
        cab: vec![col("Barras", None, false), col("Quantidade", None, false), col("Comprimento (cm)", None, true), col("Massa (kg)", None, true)],
        linhas: vec![qt("Direção A", &r["quantA"]), qt("Direção B", &r["quantB"]), vec!["Aço".into(), String::new(), String::new(), format!("**{}", f("pesoAco", 1))]],
    }));
    blocos.push(Bloco::Nota(format!("Com 10 % de perdas, {} kg. Concreto {} m³ e lastro de 5 cm {} m³. O arranque do pilar não entra.", f("pesoAcoPerdas", 1), f("volConc", 2), f("volLastro", 2))));

    let mem = memoria_linhas(&p, &r, &verifs);
    let nota_base = [
        "Sapata rígida isolada com o pilar centrado; os momentos são os informados (já com o efeito de 2ª ordem do pilar, se houver). A σadm é dado de entrada: o programa não verifica a capacidade de carga do solo.",
        "Sapatas flexíveis, de divisa, associadas, corridas e com pilar excêntrico não são cobertas.",
    ];
    let usos = super::usos(&verifs, |n| [("Tensão máxima", "Tensão no solo"), ("Dimensão mínima", "Lado mínimo"), ("Critério de sapata", "Altura para ser rígida"), ("Altura de borda", "Altura na borda"), ("Compressão diagonal", "Compressão diagonal"),
        ("Detalhamento direção A", "Ancoragem em A"), ("Detalhamento direção B", "Ancoragem em B"), ("Desliza", "Deslizamento"), ("Arranque", "Arranque do pilar"), ("Ancoragem do arranque", "Arranque do pilar")].iter().find(|(a, _)| n.starts_with(a)).map(|x| x.1));
    Resultado { blocos, usos, memoria: memoria("sap", &mem), base: base_normativa("sapatas", &nota_base, None), json: r, entrada: p, ..Default::default() }
}

fn memoria_linhas(p: &Value, r: &Value, verifs: &[Value]) -> Vec<String> {
    let f = |k: &str, c: usize| fm(jn(r, k), c);
    let pf = |k: &str, c: usize| fm(jn(p, k), c);
    let mut l = vec![
        "=== CÁLCULO ===".to_string(),
        format!("Ações: Nk = {} kN + {} kN = {} kN; MA = {} kN·m e MB = {} kN·m; na base N = {} × Nk = {} kN", pf("Ng", 1), pf("Nq", 1), f("Nk", 1), f("MA", 2), f("MB", 2), pf("fatPP", 2), f("Ntot", 1)),
        format!("De cálculo (γg = {}, γq = {}): Nd = {} kN; MAd = {} kN·m e MBd = {} kN·m", f("gg", 2), f("gq", 2), f("Nd", 1), f("MAd", 2), f("MBd", 2)),
        format!("Sapata A × B = {} × {} cm; h = {} cm (rígida a partir de {} cm); h0 = {} cm; dA = {} e dB = {} cm", f("A", 0), f("B", 0), f("h", 0), f("hMinRig", 1), f("h0", 0), f("dA", 1), f("dB", 1)),
        format!("Solo: σmáx = {} kPa; σmín = {} kPa; limite {} kPa; eA = {} cm; eB = {} cm{}", f("sigMax", 1), f("sigMin", 1), f("limSolo", 1), fm(100.0 * jn(r, "eA"), 1), fm(100.0 * jn(r, "eB"), 1), if jb(r, "semDescol") { "" } else { "; a base descola em parte" }),
        format!("Compressão junto ao pilar: τSd = {} MPa; τRd2 = {} MPa", f("tauSd", 2), f("tauRd2", 2)),
        format!("Tração: TA = {} kN (fator do momento {}) e TB = {} kN (fator {})", f("TA", 1), f("fMomA", 2), f("TB", 1), f("fMomB", 2)),
    ];
    for d in ["A", "B"] {
        let e = &r[format!("esc{d}")];
        l.push(format!("Armadura {d}: calculada {}, mínima {} cm²; {} = {} cm²; lb,nec = {} cm; disponível {} cm", f(&format!("As{d}_calc"), 2), f(&format!("As{d}_min"), 2), barras(e), fm(jn(e, "Asef"), 2), fm(jn(e, "lbnec"), 1), fm(jn(e, "ldisp"), 1)));
    }
    if r["arranque"].is_object() { let a = &r["arranque"]; l.push(format!("Arranque {}: lb = {} cm; altura disponível {} cm", fp(jn(a, "phi")), fm(jn(a, "lb"), 1), fm(jn(a, "disp"), 1))); }
    if r["fsDesl"].is_number() { l.push(format!("Deslizamento: FS = μ × N permanente / Hk = {}", f("fsDesl", 2))); }
    l.push(String::new());
    l.push("Verificações:".into());
    for (k, x) in verifs.iter().enumerate() {
        let u = js(x, "unid");
        l.push(format!("  {}. {}: {} {u} (limite {} {u}) {} · {}", k + 1, js(x, "nome"), fm(jn(x, "valor"), 2), fm(jn(x, "limite"), 2), if jb(x, "pendente") { "pendente" } else if jb(x, "ok") { "atende" } else { "não atende" }, js(x, "item")));
    }
    l.push(format!("Situação: {}", js(r, "status")));
    l
}

/// Planta (esquerda) e corte na direção A (direita).
fn fig_sapata(r: &Value) -> String {
    let (a, b, ap, bp, h, h0, d) = (jn(r, "A"), jn(r, "B"), jn(r, "ap"), jn(r, "bp"), jn(r, "h"), jn(r, "h0"), jn(r, "d"));
    let dl = (h - d).max(0.0);
    let (w, hv) = (540.0, 232.0);
    let mut t = format!("<svg viewBox=\"0 0 {w} {hv}\" width=\"{w}\">");
    // planta
    let sc = (180.0 / a).min(140.0 / b);
    let (wa, hb, wp, hp) = (a * sc, b * sc, ap * sc, bp * sc);
    let (cx, cy) = (150.0, 112.0);
    t += &format!("<text class=\"lb\" x=\"{cx}\" y=\"14\" text-anchor=\"middle\" style=\"font-weight:600\">Planta</text>");
    t += &format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{wa:.1}\" height=\"{hb:.1}\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.6\"/>", cx - wa / 2.0, cy - hb / 2.0);
    t += &format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{wp:.1}\" height=\"{hp:.1}\" style=\"fill:var(--accent-soft);stroke:var(--accent);stroke-width:1.6\"/>", cx - wp / 2.0, cy - hp / 2.0);
    let yb = cy + hb / 2.0 + 14.0;
    let (x0, x1) = (cx - wa / 2.0, cx + wa / 2.0);
    t += &format!("<path class=\"dm\" d=\"M{x0:.1} {yb:.1}H{x1:.1}M{x0:.1} {:.1}V{:.1}M{x1:.1} {:.1}V{:.1}\"/>", yb - 4.0, yb + 4.0, yb - 4.0, yb + 4.0);
    t += &format!("<text class=\"dt\" x=\"{cx}\" y=\"{:.1}\" text-anchor=\"middle\">A = {} cm</text>", yb + 15.0, fm(a, 0));
    let xl = cx - wa / 2.0 - 14.0;
    let (y0, y1) = (cy - hb / 2.0, cy + hb / 2.0);
    t += &format!("<path class=\"dm\" d=\"M{xl:.1} {y0:.1}V{y1:.1}M{:.1} {y0:.1}H{:.1}M{:.1} {y1:.1}H{:.1}\"/>", xl - 4.0, xl + 4.0, xl - 4.0, xl + 4.0);
    t += &format!("<text class=\"dt\" transform=\"translate({:.1} {cy}) rotate(-90)\" text-anchor=\"middle\">B = {} cm</text>", xl - 8.0, fm(b, 0));
    // corte
    let (ox, base) = (400.0, 176.0);
    let s2 = (180.0 / a).min(96.0 / h);
    let (ca, cp, ch, ch0) = (a * s2, ap * s2, h * s2, h0 * s2);
    t += &format!("<text class=\"lb\" x=\"{ox}\" y=\"14\" text-anchor=\"middle\" style=\"font-weight:600\">Corte (direção A)</text>");
    let pts = format!("{:.1},{base} {:.1},{base} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
        ox - ca / 2.0, ox + ca / 2.0, ox + ca / 2.0, base - ch0, ox + cp / 2.0 + 4.0, base - ch, ox - cp / 2.0 - 4.0, base - ch, ox - ca / 2.0, base - ch0);
    t += &format!("<polygon points=\"{pts}\" style=\"fill:var(--surface);stroke:var(--ink);stroke-width:1.6;stroke-linejoin:round\"/>");
    t += &format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{cp:.1}\" height=\"26\" style=\"fill:var(--accent-soft);stroke:var(--accent);stroke-width:1.6\"/>", ox - cp / 2.0, base - ch - 26.0);
    // armadura inferior com ganchos
    let (cov, ya) = (3.0 * s2, base - dl * s2);
    t += &format!("<path d=\"M{:.1} {:.1}V{ya:.1}H{:.1}V{:.1}\" style=\"fill:none;stroke:var(--accent-strong);stroke-width:2.4;stroke-linejoin:round\"/>",
        ox - ca / 2.0 + cov, ya - 11.0, ox + ca / 2.0 - cov, ya - 11.0);
    // cotas: h à direita, h0 à esquerda
    let xr = ox + ca / 2.0 + 14.0;
    t += &format!("<path class=\"dm\" d=\"M{xr:.1} {base}V{:.1}M{:.1} {base}H{:.1}M{:.1} {:.1}H{:.1}\"/>", base - ch, xr - 4.0, xr + 4.0, xr - 4.0, base - ch, xr + 4.0);
    t += &format!("<text class=\"dt\" transform=\"translate({:.1} {:.1}) rotate(-90)\" text-anchor=\"middle\">h = {} cm</text>", xr + 15.0, base - ch / 2.0, fm(h, 0));
    let xe = ox - ca / 2.0 - 14.0;
    t += &format!("<path class=\"dm\" d=\"M{xe:.1} {base}V{:.1}M{:.1} {base}H{:.1}M{:.1} {:.1}H{:.1}\"/>", base - ch0, xe - 4.0, xe + 4.0, xe - 4.0, base - ch0, xe + 4.0);
    t += &format!("<text class=\"dt\" transform=\"translate({:.1} {:.1}) rotate(-90)\" text-anchor=\"middle\">h0 = {} cm</text>", xe - 8.0, base - ch0 / 2.0, fm(h0, 0));
    t += &format!("<text class=\"dt\" x=\"{ox}\" y=\"{:.1}\" text-anchor=\"middle\">As na face inferior (d' = {} cm)</text>", base + 18.0, fm(dl, 0));
    t + "</svg>"
}
