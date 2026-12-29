//! Viga · Cisalhamento e torção (NBR 6118, item 17).
use super::*;
use crate::doc::*;
use crate::formulario::*;
use serde_json::{json, Map, Value};

pub struct Cisalhamento;

fn fd(d: f64) -> String { format!("Ø{}", (d * 10.0).round() / 10.0).replace('.', ",") }
fn rot(o: &Value) -> String { format!("{} c/{}", fd(jn(o, "D")), jn(o, "s")) }

impl Modulo for Cisalhamento {
    fn id(&self) -> &'static str { "cis" }
    fn titulo(&self) -> &'static str { "Cisalhamento e torção" }
    fn grupo(&self) -> &'static str { "Vigas" }
    fn avulsa(&self) -> bool { true }

    fn formulario(&self, kgf: bool) -> Formulario {
        Formulario { secoes: vec![
            secao("Materiais", vec![
                lista("fck", "Concreto", opcoes_fck(kgf), "25"),
                lista("fywk", "Aço do estribo", vec![opcao_aco("CA-50", 500, kgf), opcao_aco("CA-60", 600, kgf), opcao_aco("CA-25", 250, kgf)], "500"),
                num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"), num("gf", "γf", None, "1,4"),
            ], "γf multiplica o cortante digitado. Use γf = 1,0 se o V já for o de cálculo."),
            secao("Seção", vec![
                num("bw", "bw", Some("cm"), "20"), num("d", "d", Some("cm"), "45"), num("cob", "cobrimento", Some("cm"), "3"),
                num_opc("h", "h", Some("cm"), "d + 5"), num_opc("As", "As flexão", Some("cm²"), "opcional"),
            ], "d: altura útil. h é usado na verificação de torção (parede equivalente) e As na verificação como laje (V_Rd1)."),
            secao("Cortante", vec![
                num("V", "V no apoio", Some("kN"), "90"), num("q", "carga q", Some("kN/m"), "30"),
                alterna("apoio", vec![op("direto", "Apoio direto"), op("indireto", "Apoio indireto"), op("livre", "Sem redução")], "direto"),
                num("lap", "Largura do apoio", Some("cm"), "20").se_nao("apoio", "livre"),
                num_opc("T", "Torção T", Some("kN·m"), "0 (opcional)"),
                marca("comoLaje", "Calcular como laje (V_Rd1)", false),
            ], "V é o cortante no eixo do apoio e q, a carga distribuída junto a ele. Informe T (kN·m) para verificar a interação V+T e as armaduras de torção (17.5). \"Calcular como laje\" verifica V_Rd1 (19.4.1)."),
            secao("Modelo de cálculo", vec![
                alterna("modelo", vec![op("I", "Modelo I · θ = 45°"), op("II", "Modelo II · θ variável")], "I"),
                num("theta", "θ (30 a 45)", Some("°"), "45").se("modelo", "II"),
                num("alpha", "Estribos α (45 a 90)", Some("°"), "90"),
            ], ""),
            secao("Estribos", vec![
                num("d1", "Ø 1", Some("mm"), "5"), num("d2", "Ø 2", Some("mm"), "6,3"), num("d3", "Ø 3", Some("mm"), "8"),
                num("nr", "Ramos do estribo", None, "2"),
            ], "Três bitolas, como no CIS: com elas saem as 13 opções (Ø1 c/20, 15, 10; Ø2 c/25, 20, 15, 10; Ø3 c/25, 20, 15, 10, 8, 6)."),
            secao_fechada("Decalagem do diagrama", vec![
                num_opc("Msd", "M_Sd", Some("kN·m"), "na seção"), num_opc("Msdmax", "M_Sd,max", Some("kN·m"), "máx. no trecho"), num_opc("z", "z", Some("cm"), "0,9·d"),
            ], "O deslocamento a_ℓ sai sempre. Com os momentos, sai também a força corrigida F_Sd,cor no banzo tracionado."),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado {
        let mut erros: Vec<String> = Vec::new();
        let modelo = v.txt("modelo").to_string();
        let apoio = v.txt("apoio").to_string();
        let mut inp = Map::new();
        let numo = |k: &str, pad: f64| if vazio(v, k) { pad } else { v.num(k) };
        let mut put = |k: &str, x: f64| { inp.insert(k.to_string(), json!(x)); };
        put("fck", v.num("fck")); put("fywk", v.num("fywk")); put("gc", v.num("gc")); put("gs", v.num("gs")); put("gf", v.num("gf"));
        put("bw", v.num("bw")); put("d", v.num("d")); put("cob", numo("cob", 3.0));
        let (h, d) = (v.num("h"), v.num("d"));
        let as_ = v.num("As");
        put("V", v.num("V")); put("T", numo("T", 0.0)); put("q", numo("q", 0.0));
        put("lap", if apoio != "livre" { v.num("lap") } else { 0.0 });
        put("theta", if modelo == "II" { v.num("theta") } else { 45.0 }); put("alpha", v.num("alpha")); put("nr", v.num("nr"));
        if !vazio(v, "h") { put("h", h); }
        if !vazio(v, "As") { put("As", as_); }
        inp.insert("comoLaje".into(), json!(v.marcado("comoLaje")));
        inp.insert("apoio".into(), json!(apoio));
        inp.insert("modelo".into(), json!(modelo));
        inp.insert("diam".into(), json!([v.num("d1"), v.num("d2"), v.num("d3")]));
        if h.is_finite() && d.is_finite() && h <= d { erros.push("h deve ser maior que d.".into()); }
        if !vazio(v, "h") && !h.is_finite() { erros.push("h inválido.".into()); }
        if !vazio(v, "As") && !(as_ > 0.0) { erros.push("As de flexão inválida.".into()); }
        if vazio(v, "Msd") != vazio(v, "Msdmax") { erros.push("Para a força corrigida, informe M_Sd e M_Sd,max (ou deixe os dois vazios).".into()); }
        if !vazio(v, "Msd") && !vazio(v, "Msdmax") {
            let (m, mx) = (v.num("Msd"), v.num("Msdmax"));
            inp.insert("Msd".into(), json!(m)); inp.insert("Msdmax".into(), json!(mx));
            if !(m >= 0.0) || !(mx > 0.0) { erros.push("M_Sd deve ser maior ou igual a zero e M_Sd,max maior que zero.".into()); }
            else if m > mx { erros.push("M_Sd não pode ser maior que M_Sd,max (o máximo do trecho).".into()); }
        }
        if !vazio(v, "z") { let z = v.num("z"); inp.insert("z".into(), json!(z)); if !(z > 0.0) { erros.push("z deve ser maior que zero.".into()); } }
        if !erros.is_empty() { return super::erros(&erros); }
        let inp = Value::Object(inp);
        let r = match fce_core::api::chamar("VigaCisalhamento.projetar", std::slice::from_ref(&inp)) { Ok(r) => r, Err(e) => return super::erros(&[e]) };
        if !jb(&r, "ok") { return super::erros(&erros_do_motor(&r)); }

        let ri = &r["inp"];
        let (gf, q) = (jn(ri, "gf"), { let q = jn(ri, "q"); if q.is_finite() { q } else { 0.0 } });
        let qd = gf * q;
        let tipo = js(&r, "tipo");
        let modelo = js(&r, "modelo");
        let opcoes: Vec<Value> = r["opcoes"].as_array().cloned().unwrap_or_default();
        let mut melhor: Option<&Value> = None;
        for o in opcoes.iter().filter(|o| jb(o, "ok")) {
            melhor = match melhor {
                None => Some(o),
                Some(m) if jn(o, "aswS") < jn(m, "aswS") - 1e-9 || ((jn(o, "aswS") - jn(m, "aswS")).abs() < 1e-9 && jn(o, "s") > jn(m, "s")) => Some(o),
                m => m,
            };
        }
        let tor = if jtem(&r, "tor") { Some(&r["tor"]) } else { None };
        let ok_biela_vt = tor.map(|t| jb(t, "passaVT")).unwrap_or_else(|| jb(&r, "passaBiela"));
        let asw_total = tor.map_or(jn(&r, "asws"), |t| jn(t, "aswTot90"));
        let mut blocos: Vec<Bloco> = Vec::new();
        let passa = jb(&r, "passaBiela");
        blocos.push(Bloco::Status {
            chips: vec![if ok_biela_vt { chip(Tom::Ok, if tor.is_some() { "Biela V+T atende" } else { "Biela atende" }) } else { chip(Tom::Ruim, if tor.is_some() { "Biela V+T esmagada" } else { "Biela esmagada" }) }],
            texto: format!("V_Sd{} = {} kN {} V_Rd2 = {} kN · Asw/s{} = {} cm²/m ({})", if tipo != "livre" { ",face" } else { "" }, fm(jn(&r, "VsdFace"), 1), if passa { "≤" } else { ">" },
                fm(jn(&r, "VRd2"), 1), if tor.is_some() { " (V+T)" } else { "" }, fm(asw_total, 2), if tor.is_some() { "cortante mais torção" } else if js(&r, "governa") == "mínima" { "taxa mínima" } else { "cálculo" }),
        });
        let red = jn(&r, "red");
        blocos.push(Bloco::Kpis(vec![
            match tor {
                Some(t) => kpi("Asw/s (V+T)", fm(asw_total, 2), Some("cm²/m"), format!("cortante {} · torção {} × {}", fm(jn(&r, "asws"), 2), jn(ri, "nr"), fm(jn(t, "A90s"), 2))),
                None => kpi("Asw/s adotado", fm(asw_total, 2), Some("cm²/m"), format!("cálculo {} · mínima {}", fm(jn(&r, "aswsReq"), 2), fm(jn(&r, "aswsMin"), 2))),
            },
            kpi("V_Sd", fm(jn(&r, "Vsd"), 1), Some("kN"), if red > 0.0 { format!("V − {} kN, × γf", fm(red, 1)) } else { "γf·V".to_string() }),
            kpi("V_Rd2 (biela)", fm(jn(&r, "VRd2"), 1), Some("kN"), format!("{}% utilizado", fm(jn(&r, "razBiela") * 100.0, 0))),
            kpi("s máx", fm(jn(&r, "sMax"), 1), Some("cm"), format!("st máx {} cm", fm(jn(&r, "stMax"), 1))),
        ]));

        // verificações
        let mut c: Vec<Check> = Vec::new();
        let rot_biela = if tipo != "livre" { "V_Sd na face do apoio, sem a redução de d/2" } else { "V_Sd" };
        c.push(if passa { check(Tom::Ok, format!("Diagonal comprimida ({rot_biela}): {} kN ≤ V_Rd2 = {} kN ({}%).", fm(jn(&r, "VsdFace"), 1), fm(jn(&r, "VRd2"), 1), fm(jn(&r, "razBiela") * 100.0, 0))) }
            else { check(Tom::Ruim, format!("Esmagamento da biela ({rot_biela}): {} kN excede V_Rd2 = {} kN. É preciso aumentar bw ou d, ou usar concreto mais resistente; mais estribo não resolve.", fm(jn(&r, "VsdFace"), 1), fm(jn(&r, "VRd2"), 1))) });
        if jb(&r, "aviso5d") { c.push(check(Tom::Aviso, format!("bw = {} cm é maior que 5d = {} cm: pela norma (17.4.1.1.2) isso é laje, e o cisalhamento segue o item de lajes. Este resultado vale só como referência.", fm(jn(ri, "bw"), 0), fm(5.0 * jn(ri, "d"), 0)))); }
        if jn(&r, "Vsw") == 0.0 {
            c.push(check(Tom::Info, format!("V_Sd ≤ V_c = {} kN: o concreto resiste ao cortante; vale a armadura mínima ({} cm²/m).", fm(jn(&r, "Vc"), 1), fm(jn(&r, "aswsMin"), 2))));
        } else {
            c.push(check(Tom::Info, format!("V_c = {} kN{}, V_sw = {} kN → Asw/s = {} cm²/m{}", fm(jn(&r, "Vc"), 1),
                if modelo == "II" { format!(" (interpolado; V_c0 = {} kN)", fm(jn(&r, "Vc0"), 1)) } else { String::new() }, fm(jn(&r, "Vsw"), 1), fm(jn(&r, "aswsReq"), 2),
                if js(&r, "governa") == "mínima" { format!(", abaixo da mínima de {} cm²/m, que governa.", fm(jn(&r, "aswsMin"), 2)) } else { format!(" (a mínima é {}).", fm(jn(&r, "aswsMin"), 2)) })));
        }
        if tipo == "direto" && red > 0.0 {
            c.push(check(Tom::Info, format!("Apoio direto: o cortante de projeto da armadura é V − q·(lap + d)/2 = {} kN − {} kN = {} kN, constante entre a seção a d/2 da face e o apoio. A biela e os espaçamentos máximos usam o cortante da face, {} kN, sem a redução de d/2.",
                fm(jn(ri, "V"), 1), fm(red, 1), fm(jn(&r, "Vk"), 1), fm(jn(&r, "Vface"), 1))));
        } else if tipo == "indireto" && red > 0.0 {
            c.push(check(Tom::Info, format!("Apoio indireto: sem a redução de d/2 (17.4.1.2.1); vale o cortante na face do apoio, V − q·lap/2 = {} kN − {} kN = {} kN.", fm(jn(ri, "V"), 1), fm(red, 1), fm(jn(&r, "Vk"), 1))));
        } else if tipo != "livre" {
            c.push(check(Tom::Aviso, format!("Apoio {tipo} marcado, mas sem carga q ou sem largura de apoio: nenhuma redução foi aplicada.")));
        }
        let m = &r["m"];
        if jb(m, "limitado") { c.push(check(Tom::Info, format!("fywd limitado a 435 MPa (fywk/γs = {} MPa).", fm(jn(m, "fywdBruto"), 1)))); }
        if modelo == "II" { c.push(check(Tom::Info, format!("Modelo II com θ = {}°: diagonal menos inclinada pede menos estribo, mas V_c cai e V_Rd2 diminui (veja a tabela de θ).", fm(jn(&r, "theta"), 0)))); }
        if let Some(mm) = melhor {
            c.push(check(Tom::Ok, format!("Opção mais econômica que atende: {} · {} (Asw/s = {} cm²/m, V_Rd3 = {} kN).", jn(mm, "i"), rot(mm), fm(jn(mm, "aswS"), 2), fm(jn(mm, "cap"), 1))));
        } else if passa {
            c.push(check(Tom::Aviso, "Nenhuma das 13 opções atende com estas bitolas. Veja o motivo na tabela: aumente a bitola ou o número de ramos, ou reduza o espaçamento."));
        }
        let st2 = opcoes.first().map(|o| jn(o, "st")).unwrap_or(f64::NAN);
        if jn(ri, "nr") == 2.0 && st2 > jn(&r, "stMax") + 1e-9 {
            c.push(check(Tom::Aviso, format!("Os dois ramos ficam {} cm afastados, acima de st máx = {} cm: use estribo de 3 ou mais ramos.", fm(st2, 1), fm(jn(&r, "stMax"), 1))));
        }
        let dec = &r["dec"];
        let mut t = format!("Decalagem do diagrama de momentos: a_ℓ = {} cm ({}).", fm(jn(dec, "al"), 1), if modelo == "II" { "modelo II, inclui V_c" } else { "modelo I" });
        if jtem(dec, "F") {
            t += &format!(" Força no banzo tracionado: F_Sd,cor = {} kN + {} kN = {} kN{}", fm(jn(dec, "Fsemcor"), 1), fm(jn(dec, "F") - jn(dec, "Fsemcor"), 1), fm(jn(dec, "F"), 1),
                if jb(dec, "limitada") { format!(", limitada a M_Sd,max/z = {} kN.", fm(jn(dec, "Fmax"), 1)) } else { format!(" (limite M_Sd,max/z = {} kN).", fm(jn(dec, "Fmax"), 1)) });
        }
        c.push(check(Tom::Info, t));
        blocos.push(Bloco::Checks(c));

        // zoneamento
        let mut zn: Option<Value> = None;
        if qd > 0.0 {
            let auto = fce_core::api::chamar("VigaCisalhamento.zonearAuto", &[inp.clone(), json!(40)]).unwrap_or(json!([]));
            let z = fce_core::api::chamar("VigaCisalhamento.zonear", &[inp.clone(), auto]).unwrap_or(Value::Null);
            if jb(&z, "ok") {
                blocos.push(Bloco::Titulo("Zoneamento dos estribos".into()));
                blocos.push(Bloco::Figura(Figura { svg: fig_cis(&r, &z), legenda: String::new() }));
                let zonas = z["zonas"].as_array().cloned().unwrap_or_default();
                let linhas: Vec<Vec<String>> = zonas.iter().enumerate().map(|(j, zz)| vec![
                    format!("{}", j + 1), rot(&zz["o"]), fm(jn(zz, "ini"), 0),
                    if jtem(zz, "fim") { fm(jn(zz, "fim"), 0) } else { "até o fim".into() },
                    if jtem(zz, "comp") { fm(jn(zz, "comp"), 0) } else { "—".into() },
                ]).collect();
                blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Trecho", None, false), col("Estribo", None, false), col("De (cm)", None, true), col("Até (cm)", None, true), col("Compr. (cm)", None, true)], linhas }));
                blocos.push(Bloco::Nota(format!("Distâncias em cm, a partir do eixo do apoio{}. Cada armadura vale até o ponto em que o cortante de cálculo cai à capacidade da armadura seguinte. Escolha automática (trechos de pelo menos 40 cm).",
                    if tipo != "livre" { format!(" (a face do apoio fica a {} cm do eixo)", fm(jn(ri, "lap") / 2.0, 1)) } else { String::new() })));
                zn = Some(z);
            } else if z.is_object() {
                blocos.push(Bloco::Titulo("Zoneamento dos estribos".into()));
                blocos.push(Bloco::Nota(js(&z, "motivo")));
            }
        }

        if jtem(&r, "laje") {
            let l = &r["laje"];
            blocos.push(Bloco::Titulo("Verificação como laje (V_Rd1 · 19.4.1)".into()));
            blocos.push(Bloco::Kpis(vec![
                kpi("V_Rd1", fm(jn(l, "VRd1"), 1), Some("kN"), if jb(l, "dispensaEstribo") { "dispensa estribo" } else { "requer estribo" }),
                kpi("V_Sd / V_Rd1", fm(jn(l, "razLaje"), 2), None, format!("k = {} · ρ1 = {}%", fm(jn(l, "k"), 2), fm(jn(l, "rho1") * 100.0, 2))),
            ]));
        }
        if let Some(tr) = tor {
            blocos.push(Bloco::Titulo("Torção e interação V + T (17.5 e 17.7)".into()));
            blocos.push(Bloco::Kpis(vec![
                kpi("Sd / Rd (V+T)", fm(jn(tr, "razVT"), 2), None, if jb(tr, "passaVT") { "OK (≤ 1,00)" } else { "Excede biela (> 1,00)" }),
                kpi("T_Rd2", fm(jn(tr, "TRd2"), 1), Some("kN·m"), format!("T_Sd = {} kN·m", fm(jn(tr, "Tsd"), 1))),
                kpi("A90/s (1R)", fm(jn(tr, "A90s"), 2), Some("cm²/m"), format!("mín 1R: {} cm²/m", fm(jn(tr, "as90Min1R"), 2))),
                kpi("A_sl,nec", fm(jn(tr, "AslNec"), 2), Some("cm²"), format!("mín: {} cm²", fm(jn(tr, "AslMin"), 2))),
            ]));
            blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Grandeza", None, false), col("Valor", None, true), col("Detalhe", None, false)], linhas: vec![
                vec!["Parede equivalente he".into(), format!("{} cm", fm(jn(tr, "he"), 1)), format!("c1 = {} cm · contorno médio {} × {} cm · ue = {} cm", fm(jn(tr, "c1"), 1), fm(jn(tr, "bnuc"), 1), fm(jn(tr, "hnuc"), 1), fm(jn(tr, "ue"), 1))],
                vec!["Biela V + T (V_Sd/V_Rd2 + T_Sd/T_Rd2)".into(), fm(jn(tr, "razVT"), 2), format!("{} (V) + {} (T) · {}", fm(jn(tr, "razV"), 2), fm(jn(tr, "razT"), 2), if jb(tr, "passaVT") { "atende" } else { "não atende" })],
                vec![format!("Longitudinal por face (Asl,adot = {} cm²)", fm(jn(tr, "AslAdot"), 2)), format!("{} / {} cm²", fm(jn(tr, "AslHor"), 2), fm(jn(tr, "AslVer"), 2)), "horizontal / vertical (por face)".into()],
            ] }));
            blocos.push(Bloco::Figura(Figura { svg: fig_torcao(&r), legenda: "Seção vazada equivalente: contorno médio (tracejado verde) e face interna da parede (tracejado preto)".into() }));
        }

        // opções de estribo
        blocos.push(Bloco::Titulo("Opções de estribo".into()));
        let linhas: Vec<Vec<String>> = opcoes.iter().map(|o| {
            let melhor_i = melhor.map(|m| jn(m, "i") == jn(o, "i")).unwrap_or(false);
            let b = if melhor_i { "**" } else { "" };
            vec![format!("{b}{} · {}", jn(o, "i"), rot(o)), format!("{b}{}", fm(jn(o, "aswS"), 2)), format!("{b}{}", fm(jn(o, "cap"), 1)),
                if jb(o, "ok") { "@ok atende".into() } else { format!("@warn {}", motivo(o)) }]
        }).collect();
        blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Estribo", None, false), col("Asw/s (cm²/m)", None, true), col("V_Rd3 (kN)", Some("kN"), true), col("Situação", None, false)], linhas }));
        blocos.push(Bloco::Nota(format!("Asw/s em cm²/m e V_Rd3 em kN. V_Rd3 = V_c + V_sw da armadura; \"atende\" exige V_Rd3 ≥ V_Sd, Asw/s ≥ mínima, s ≤ s máx, 5 mm ≤ Ø ≤ bw/10 e ramos a no máximo st máx.{}",
            if tor.is_some() { " Com torção, V_Rd3 e a mínima usam só o que sobra de cada ramo depois de A90/s." } else { "" })));
        if modelo == "II" {
            blocos.push(Bloco::Titulo("Efeito do ângulo θ (modelo II)".into()));
            let tab = r["tabTheta"].as_array().cloned().unwrap_or_default();
            let linhas: Vec<Vec<String>> = tab.iter().map(|x| vec![
                format!("{}°{}", jn(x, "theta"), if jb(x, "ok") { "" } else { " (biela)" }), fm(jn(x, "VRd2"), 1), fm(jn(x, "Vc"), 1),
                if jb(x, "ok") { fm(jn(x, "aswS"), 2) } else { "—".into() },
            ]).collect();
            blocos.push(Bloco::Tabela(Tabela { cab: vec![col("θ", None, false), col("V_Rd2 (kN)", Some("kN"), true), col("V_c (kN)", Some("kN"), true), col("Asw/s (cm²/m)", None, true)], linhas }));
            blocos.push(Bloco::Nota(format!("Forças em kN e Asw/s em cm²/m. Armadura de cálculo, sem a taxa mínima ({} cm²/m).", fm(jn(&r, "aswsMin"), 2))));
        }

        Resultado {
            blocos,
            memoria: memoria("cis", &memoria_linhas(&r, zn.as_ref())),
            base: base_normativa("cisalhamento", &[
                &format!("Conferido: lido no texto completo da {}. A confirmar: deduzido por mim, porque a fórmula não saiu legível na cópia do texto; confira na norma impressa.", fce_core::nucleo::rotulo_completo("nbr6118")),
                "• Vigas de concreto armado em flexão simples, sem protensão, sem torção e sem esforço normal: V_c0 = 0,6·fctd·bw·d vale para flexão simples; a flexo-compressão (V_c majorado) e a flexotração (V_c = 0) não estão previstas.",
                "• Cargas concentradas perto do apoio (redução por a/2d) e armadura de suspensão não entram; a norma não admite essas reduções na verificação da biela. O zoneamento supõe cortante variando linearmente (carga q uniforme).",
                "• A escolha final de detalhamento (ancoragem, dobras, estribos suplementares) é do projetista.",
                "• Conferido contra cálculo à mão e contra reconstrução independente em N e mm (400 casos).",
                "• A norma manda tratar como laje a viga com bw > 5d (17.4.1.1.2); o programa avisa, mas calcula como viga.",
            ], None),
            json: r,
            ..Default::default()
        }
    }
}

fn motivo(o: &Value) -> String {
    let f = &o["f"];
    let mut m: Vec<&str> = Vec::new();
    let torcao = jtem(f, "t");
    if torcao && !jb(f, "t") { m.push("torção"); } else if !jb(f, "v") { m.push(if torcao { "cortante com torção" } else { "cortante" }); }
    if !jb(f, "min") { m.push("mínima"); }
    if !jb(f, "s") { m.push("espaçamento"); }
    if !jb(f, "fi") { m.push("bitola"); }
    if !jb(f, "st") { m.push("ramos afastados"); }
    m.join(", ")
}

fn memoria_linhas(r: &Value, zn: Option<&Value>) -> Vec<String> {
    let (i, m) = (&r["inp"], &r["m"]);
    let mut l: Vec<String> = Vec::new();
    let tipo = js(r, "tipo");
    let modelo = js(r, "modelo");
    l.push(format!("Materiais: fck = {} MPa, fcd = {} MPa, fct,m = {} MPa, fctk,inf = {} MPa, fctd = {} MPa", fm(jn(m, "fck"), 0), fm(jn(m, "fcd"), 2), fm(jn(m, "fctm"), 3), fm(jn(m, "fctkinf"), 3), fm(jn(m, "fctd"), 3)));
    l.push(format!("Aço dos estribos: fywk = {} MPa, fywd = {} MPa{}", fm(jn(m, "fywk"), 0), fm(jn(m, "fywd"), 1), if jb(m, "limitado") { format!(" (limitado; fywk/γs = {} MPa)", fm(jn(m, "fywdBruto"), 1)) } else { String::new() }));
    l.push(format!("Seção: bw = {} cm, d = {} cm · estribos a {}°, {} ramos · modelo {}{}", fm(jn(i, "bw"), 1), fm(jn(i, "d"), 1), fm(jn(r, "alpha"), 0), jn(i, "nr"), modelo,
        if modelo == "II" { format!(", θ = {}°", fm(jn(r, "theta"), 0)) } else { ", θ = 45°".to_string() }));
    l.push(String::new());
    l.push(format!("Apoio: {} · V no eixo do apoio = {} kN", match tipo.as_str() { "direto" => "direto", "indireto" => "indireto", _ => "sem redução" }, fm(jn(i, "V"), 2)));
    if tipo != "livre" { l.push(format!("Face do apoio: V_face = V − q·lap/2 = {} kN − {} kN/m × {}/200 = {} kN", fm(jn(i, "V"), 2), fm(jn(i, "q"), 2), fm(jn(i, "lap"), 1), fm(jn(r, "Vface"), 2))); }
    if tipo == "direto" { l.push(format!("A d/2 da face (apoio direto): V = V_face − q·d/2 = {} kN − {} kN/m × {}/200 = {} kN, constante até o eixo", fm(jn(r, "Vface"), 2), fm(jn(i, "q"), 2), fm(jn(i, "d"), 1), fm(jn(r, "Vk"), 2))); }
    l.push(format!("V_Sd (armadura) = γf·V = {} × {} kN = {} kN   (τ_Sd = {} MPa)", fm(jn(i, "gf"), 2), fm(jn(r, "Vk"), 2), fm(jn(r, "Vsd"), 2), fm(jn(r, "tauSd"), 3)));
    if tipo != "livre" { l.push(format!("V_Sd,face (biela, s máx, st máx; sem a redução de d/2) = {} × {} kN = {} kN", fm(jn(i, "gf"), 2), fm(jn(r, "Vface"), 2), fm(jn(r, "VsdFace"), 2))); }
    l.push(String::new());
    l.push(format!("αv2 = 1 − fck/250 = {}", fm(jn(m, "av2"), 3)));
    l.push(format!("V_Rd2 = {} = {} kN   {}", if modelo == "I" { "0,27·αv2·fcd·bw·d" } else { "0,54·αv2·fcd·bw·d·sen²θ·(cotα + cotθ)" }, fm(jn(r, "VRd2"), 2),
        if jb(r, "passaBiela") { "(V_Sd,face ≤ V_Rd2: biela atende)" } else { "(V_Sd,face > V_Rd2: biela NÃO atende)" }));
    l.push(format!("V_c0 = 0,6·fctd·bw·d = {} kN{}", fm(jn(r, "Vc0"), 2), if modelo == "II" { format!("; V_c1 = {} kN (interpolado entre V_c0 e 0 de V_Sd = V_c0 a V_Rd2)", fm(jn(r, "Vc"), 2)) } else { String::new() }));
    l.push(format!("V_sw = V_Sd − V_c = {} kN", fm(jn(r, "Vsw"), 2)));
    l.push(format!("Asw/s = V_sw / (0,9·d·fywd·{}) = {} cm²/m", if modelo == "I" { "(senα + cosα)" } else { "senα·(cotα + cotθ)" }, fm(jn(r, "aswsReq"), 3)));
    l.push(format!("ρsw,mín = 0,2·fct,m/fywk = {} %  →  Asw/s mín = ρsw,mín·bw·senα = {} cm²/m", fm(jn(r, "rhoMin") * 100.0, 4), fm(jn(r, "aswsMin"), 3)));
    l.push(format!("Asw/s adotado = {} cm²/m (governa: {})   → {} cm²/m por ramo", fm(jn(r, "asws"), 3), js(r, "governa"), fm(jn(r, "aswsPorRamo"), 3)));
    l.push(format!("s máx = {} cm; st máx = {} cm; {} mm ≤ φt ≤ {} mm", fm(jn(r, "sMax"), 1), fm(jn(r, "stMax"), 1), fm(jn(r, "fiMin"), 0), fm(jn(r, "fiMax"), 0)));
    let dec = &r["dec"];
    l.push(format!("Decalagem a_ℓ = {} cm{}", fm(jn(dec, "al"), 1), if jtem(dec, "F") {
        format!("; F_Sd,cor = {} kN (M_Sd/z + V_Sd·a_ℓ/d), limite M_Sd,max/z = {} kN{}", fm(jn(dec, "F"), 1), fm(jn(dec, "Fmax"), 1), if jb(dec, "limitada") { " → limitada" } else { "" })
    } else { String::new() }));
    if let Some(z) = zn {
        l.push(String::new());
        l.push(format!("Zoneamento (q de cálculo = {} kN/m; distâncias a partir do eixo do apoio):", fm(jn(z, "qd"), 2)));
        for (j, zz) in z["zonas"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let o = &zz["o"];
            l.push(format!("  {}. {} (opção {}, V_Rd3 = {} kN): de {} cm {}", j + 1, rot(o), jn(o, "i"), fm(jn(o, "cap"), 1), fm(jn(zz, "ini"), 0),
                if jtem(zz, "fim") { format!("até {} cm ({} cm)", fm(jn(zz, "fim"), 0), fm(jn(zz, "comp"), 0)) } else { "até o fim".to_string() }));
        }
    }
    l
}

fn passo_nice(xmax: f64) -> f64 {
    for c in [5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0] { if xmax / c <= 8.0 { return c; } }
    500.0
}

/// Diagrama de cortante de cálculo e a capacidade da armadura de cada trecho (porte de `figCis`).
fn fig_cis(r: &Value, z: &Value) -> String {
    let (wv, mx, mr, top, hh) = (640.0_f64, 52.0_f64, 18.0_f64, 26.0_f64, 132.0_f64);
    let w = wv - mx - mr;
    let h = top + hh + 86.0;
    let qd = jn(z, "qd");
    let (vsd0, vsd) = (jn(r, "Vsd0"), jn(r, "Vsd"));
    let zs: Vec<Value> = z["zonas"].as_array().cloned().unwrap_or_default();
    let last = zs.last().cloned().unwrap_or(Value::Null);
    let ri = &r["inp"];
    let tipo = js(r, "tipo");
    let x_red = match tipo.as_str() { "direto" => (jn(ri, "lap") + jn(ri, "d")) / 2.0, "indireto" => jn(ri, "lap") / 2.0, _ => 0.0 };
    let reduz = jn(r, "red") > 0.0 && x_red > 0.0;
    let x_v0 = vsd0 / qd * 100.0;
    let xmax = x_v0.min((jn(&last, "ini") * 1.2).max(jn(&last, "ini") + 60.0).max(x_red + 40.0));
    let vmax = vsd0.max(jn(&zs[0]["o"], "cap")) * 1.1;
    let xx = |x: f64| mx + x / xmax * w;
    let yy = |v: f64| top + hh * (1.0 - v / vmax);
    let vx = |x: f64| vsd0 - qd * x / 100.0;
    let mut o = format!("<svg viewBox=\"0 0 {wv} {h}\" width=\"{wv}\">");
    o += &format!("<line class=\"bz\" x1=\"{mx}\" x2=\"{}\" y1=\"{:.1}\" y2=\"{:.1}\"/>", mx + w, yy(0.0), yy(0.0));
    let pas = passo_nice(xmax);
    let mut t = 0.0;
    while t <= xmax + 1e-9 {
        o += &format!("<line class=\"bz\" x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{:.1}\" y2=\"{:.1}\"/>", xx(t), xx(t), yy(0.0), yy(0.0) + 4.0);
        o += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>", xx(t), yy(0.0) + 17.0, fm(t, 0));
        t += pas;
    }
    o += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">distância a partir do eixo do apoio (cm)</text>", mx + w, yy(0.0) + 33.0);
    let v_top = vmax / 1.1;
    let v1 = if v_top >= 20.0 { (v_top / 10.0).round() * 10.0 } else { v_top.round() };
    for (k, v) in [0.0, v1].iter().enumerate() {
        if k == 1 && *v <= 0.0 { continue; }
        o += &format!("<text class=\"dt\" x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>", mx - 6.0, yy(*v) + 4.0, fm(*v, 0));
    }
    o += &format!("<text class=\"dt\" x=\"{}\" y=\"{}\" text-anchor=\"end\">kN</text>", mx - 6.0, top - 10.0);
    let pts: Vec<(f64, f64)> = if reduz { vec![(0.0, vsd), (x_red, vsd), (xmax, vx(xmax))] } else { vec![(0.0, vsd0), (xmax, vx(xmax))] };
    let lista: Vec<String> = pts.iter().map(|p| format!("{:.1} {:.1}", xx(p.0), yy(p.1))).collect();
    o += &format!("<path class=\"dgf\" d=\"M{}L{:.1} {:.1}L{:.1} {:.1}Z\"/>", lista.join("L"), xx(xmax), yy(0.0), xx(0.0), yy(0.0));
    if reduz {
        o += &format!("<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" style=\"stroke:var(--muted);stroke-width:1.2;stroke-dasharray:4 3\"/>", xx(0.0), yy(vsd0), xx(xmax), yy(vx(xmax)));
    }
    o += &format!("<polyline class=\"dgl\" points=\"{}\"/>", lista.join(" "));
    let mut d = String::new();
    for (j, zn) in zs.iter().enumerate() {
        let x0 = if j == 0 { 0.0 } else { jn(zn, "ini") };
        let x1 = if jtem(zn, "fim") { jn(zn, "fim").min(xmax) } else { xmax };
        let cap = jn(&zn["o"], "cap");
        d += &format!("{}{:.1} {:.1}L{:.1} {:.1}", if j == 0 { "M" } else { "L" }, xx(x0), yy(cap), xx(x1), yy(cap));
    }
    o += &format!("<path d=\"{d}\" style=\"fill:none;stroke:var(--ok);stroke-width:2;stroke-linejoin:round\"/>");
    for (j, zn) in zs.iter().enumerate() {
        let x0 = if j == 0 { 0.0 } else { jn(zn, "ini") };
        let x1 = if jtem(zn, "fim") { jn(zn, "fim").min(xmax) } else { xmax };
        if x0 >= xmax { continue; }
        if xx(x1) - xx(x0) >= 58.0 {
            o += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"fill:var(--ok)\">{}</text>", (xx(x0) + xx(x1)) / 2.0, yy(jn(&zn["o"], "cap")) - 6.0, rot(&zn["o"]));
        }
    }
    if reduz {
        o += &format!("<line x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{top}\" y2=\"{:.1}\" style=\"stroke:var(--accent);stroke-width:1;stroke-dasharray:2 3\"/>", xx(x_red), xx(x_red), yy(0.0));
        o += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{:.1}\" style=\"fill:var(--accent)\">{}</text>", xx(x_red) + 4.0, yy(0.0) - 7.0, if tipo == "direto" { "d/2 da face" } else { "face do apoio" });
    }
    o += &format!("<g transform=\"translate({mx} {})\"><line x1=\"0\" x2=\"26\" y1=\"-4\" y2=\"-4\" class=\"dgl\"/><text class=\"dt\" x=\"32\" y=\"0\">cortante de cálculo V_Sd{}</text></g>", h - 28.0,
        if reduz { " (reduzido junto ao apoio; tracejado = sem redução)" } else { "" });
    o += &format!("<g transform=\"translate({mx} {})\"><line x1=\"0\" x2=\"26\" y1=\"-4\" y2=\"-4\" style=\"stroke:var(--ok);stroke-width:2\"/><text class=\"dt\" x=\"32\" y=\"0\">capacidade V_Rd3 da armadura de cada trecho</text></g>", h - 8.0);
    o + "</svg>"
}

/// Seção com a parede equivalente da torção (porte de `figTorcao`).
fn fig_torcao(r: &Value) -> String {
    let t = &r["tor"];
    let bw = jn(&r["inp"], "bw");
    let (h, he) = (jn(t, "h"), jn(t, "he"));
    let (w, hh, pad) = (280.0_f64, 220.0_f64, 34.0_f64);
    let sc = ((w - 2.0 * pad) / bw).min((hh - 2.0 * pad) / h);
    let (sw, sh) = (bw * sc, h * sc);
    let (ox, oy) = ((w - sw) / 2.0, (hh - sh) / 2.0);
    let she = he * sc;
    let rec = (bw - jn(t, "bnuc")) / 2.0 * sc; // da face ao contorno médio
    format!("<svg viewBox=\"0 0 {w} {hh}\" width=\"{w}\" height=\"{hh}\">\
<rect x=\"{ox}\" y=\"{oy}\" width=\"{sw}\" height=\"{sh}\" fill=\"rgba(120,140,165,0.16)\" stroke=\"var(--ink)\" stroke-width=\"1.5\"/>\
<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"var(--surface)\" stroke=\"var(--ink)\" stroke-width=\"1\" stroke-dasharray=\"3,2\"/>\
<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"var(--accent)\" stroke-width=\"1.5\" stroke-dasharray=\"5,3\"/>\
<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"var(--muted)\">bw = {} cm · he = {} cm</text>\
<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"var(--accent)\">{} × {} cm · Ae = {} cm²</text></svg>",
        ox + rec + she / 2.0, oy + rec + she / 2.0, (sw - 2.0 * rec - she).max(0.0), (sh - 2.0 * rec - she).max(0.0),
        ox + rec, oy + rec, (sw - 2.0 * rec).max(0.0), (sh - 2.0 * rec).max(0.0),
        w / 2.0, oy - 8.0, fm(bw, 1), fm(he, 1),
        w / 2.0, oy + sh + 16.0, fm(jn(t, "bnuc"), 1), fm(jn(t, "hnuc"), 1), fm(jn(t, "Ae"), 0))
}
