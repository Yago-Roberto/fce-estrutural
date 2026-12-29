//! Viga contínua (id `cont`, grupo Vigas). Esforços e reações pelo método das rotações dos
//! apoios, com balanços, cargas parciais e concentradas, momentos adotados (redistribuição) e envoltória com alternância de q.
use super::{erros, erros_do_motor, fm, jb, jn, js, jtem, memoria, opcoes_fck, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use crate::unid::KGF_KN;
use serde_json::{json, Value};

pub struct Continua;

fn numeros(de: u32, ate: u32) -> Vec<Opcao> { (de..=ate).map(|i| op(&i.to_string(), &i.to_string())).collect() }

fn extremo(id: &str, titulo: &str) -> Secao {
    let (l, g, q, pg, pq) = (format!("{id}L"), format!("{id}g"), format!("{id}q"), format!("{id}Pg"), format!("{id}Pq"));
    secao(titulo, vec![
        lista(id, "Tipo", vec![op("apoio", "Apoio simples"), op("engaste", "Engaste"), op("balanco", "Balanço")], "apoio"),
        num(&l, "Comprimento", Some("m"), "1,5").se(id, "balanco"),
        num(&g, "g perm.", Some("kN/m"), "7").se(id, "balanco"),
        num(&q, "q acid.", Some("kN/m"), "3").se(id, "balanco"),
        num_opc(&pg, "P perm. na ponta", Some("kN"), "0").se(id, "balanco"),
        num_opc(&pq, "P acid. na ponta", Some("kN"), "0").se(id, "balanco"),
    ], "")
}

impl Modulo for Continua {
    fn id(&self) -> &'static str { "cont" }
    fn titulo(&self) -> &'static str { "Só esforços" }
    fn grupo(&self) -> &'static str { "Vigas" }
    fn avulsa(&self) -> bool { true }

    fn formulario(&self, kgf: bool) -> Formulario {
        let vaos = |l: &'static str| vec![l, "1", "17", "8"];
        Formulario { secoes: vec![
            secao("Vãos", vec![
                marca("iConst", "Inércia constante em todos os vãos", true),
                grade("vaos", "Vãos e carga uniforme em todo o vão", vec![
                    coluna("L", "L", Some("m")), coluna("I", "I rel.", None), coluna("g", "g perm.", Some("kN/m")), coluna("q", "q acid.", Some("kN/m")),
                ], vec![vaos("5"), vaos("6"), vaos("5")], 1, 10),
            ], "Cada linha é um vão, da esquerda para a direita (de 1 a 10). I rel. (inércia relativa) só vale com a inércia constante desligada. g é permanente e q é acidental; a análise usa g + q."),
            extremo("esq", "Extremidade esquerda"),
            extremo("dir", "Extremidade direita"),
            secao("Cargas concentradas", vec![
                grade("P", "Concentradas nos vãos", vec![
                    coluna_lista("v", "vão", numeros(1, 10)), coluna("g", "P perm.", Some("kN")), coluna("q", "P acid.", Some("kN")), coluna("a", "posição a", Some("m")),
                ], vec![vec!["2", "40", "20", "3"]], 0, 30).linha_nova_vazia(),
            ], "A posição a é medida do apoio esquerdo do vão."),
            secao_fechada("Cargas distribuídas parciais", vec![
                grade("Qp", "Além da carga uniforme", vec![
                    coluna_lista("v", "vão", numeros(1, 10)), coluna("g", "g perm.", Some("kN/m")), coluna("q", "q acid.", Some("kN/m")),
                    coluna("a", "início", Some("m")), coluna("c", "compr.", Some("m")),
                ], vec![], 0, 30).linha_nova_vazia(),
            ], "Somam-se à carga uniforme. Início em branco = 0; comprimento em branco = até o fim do vão."),
            secao_fechada("Redistribuição e envoltória", vec![
                lista("fck", "Concreto (limite de x/d)", opcoes_fck(kgf), "30"),
                grade("adot", "Momentos adotados nos apoios", vec![
                    coluna_lista("ap", "apoio", numeros(1, 11)), coluna("M", "M adotado", Some("kN·m")),
                ], vec![], 0, 11).linha_nova_vazia(),
                marca("alt", "Envoltória com alternância da sobrecarga q (vãos ≥ 2)", false),
            ], "Apoio em branco = momento elástico; com valor, os esforços dos vãos são recalculados com ele (redistribuição). A alternância liga e desliga a parcela q de cada vão (2^n combinações)."),
            secao_fechada("Levar ao cálculo", vec![
                lista("lev_alvo", "Cálculo", vec![op("flex", "Flexão"), op("cis", "Cisalhamento"), op("fl", "Flecha")], "flex"),
                lista("lev_m", "Momento", (1..=10).map(|i| op(&format!("v{i}"), &format!("Vão {i}"))).chain((1..=11).map(|i| op(&format!("a{i}"), &format!("Apoio {i}")))).collect(), "v1").se("lev_alvo", "flex"),
                lista("lev_vao", "Vão", numeros(1, 10), "1").se_nao("lev_alvo", "flex"),
                lista("lev_lado", "Extremo", vec![op("e", "Esquerdo"), op("d", "Direito")], "e").se("lev_alvo", "cis"),
                num("lev_psi2", "ψ2", None, "0,3").se("lev_alvo", "fl"),
            ], "O botão embaixo passa o valor à seção avulsa. O momento e o cortante vão como característicos. Na flecha, vão as cargas do vão e os momentos das pontas em g + ψ2·q.")
                .com_resumo(|v| match v.txt("lev_alvo") { "cis" => "cisalhamento", "fl" => "flecha", _ => "flexão" }.into()),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado { calcular(v) }
}

/// Leva um valor desta viga para a seção avulsa escolhida em `lev_alvo`: flexão, cisalhamento ou flecha.
pub fn levar(v: &Valores, json: &Value, destino: &mut Valores) -> Result<String, String> {
    let vaos = json["vaos"].as_array().ok_or("Corrija os dados da viga antes de levar.")?;
    let apoios = json["apoios"].as_array().ok_or("Corrija os dados da viga antes de levar.")?;
    let kgf = v.kgf;
    let na_tela = |x: f64, u: &str| crate::unid::int_para_texto(&crate::unid::fmt_limpo(x, 2), u, kgf);
    let n = vaos.len();
    let fim = |t: String| Ok(crate::unid::converter_texto(&t, kgf));
    if v.txt("lev_alvo") == "flex" {
        let (tipo, i) = v.txt("lev_m").split_at(v.txt("lev_m").len().min(1));
        let i: usize = i.parse().unwrap_or(0);
        let (m, delta) = if tipo == "a" {
            let a = apoios.get(i.wrapping_sub(1)).ok_or(format!("A viga tem {} apoios.", n + 1))?;
            (jn(a, "S"), Some(jn(a, "delta")).filter(|d| (0.5..1.0 - 1e-9).contains(d)))
        } else {
            let x = vaos.get(i.wrapping_sub(1)).ok_or(tem_vaos(n))?;
            if !jtem(x, "Mmax") { return Err(format!("O vão {i} não tem momento positivo.")); }
            (jn(&x["Mmax"], "M"), None)
        };
        let onde = format!("{} {i}", if tipo == "a" { "apoio" } else { "vão" });
        if m.abs() <= 0.005 { return Err(format!("O momento é nulo no {onde}.")); }
        destino.definir("M", &na_tela(m.abs(), "kN·m"));
        destino.definir("tipoM", "k");
        destino.definir("delta", &delta.map_or(String::new(), |d| fm(d, 2)));
        // momento negativo: a mesa fica tracionada
        let era_t = m < 0.0 && destino.txt("secao") == "T";
        if era_t { destino.definir("secao", "R"); }
        return fim(format!("Mk = {} kN·m do {onde}.{}{}", fm(m, 2), if era_t { " A mesa fica tracionada: a seção passou a retangular." } else { "" }, if delta.is_some() { " δ preenchido." } else { "" }));
    }
    let i = v.txt("lev_vao").parse::<usize>().unwrap_or(0);
    let x = vaos.get(i.wrapping_sub(1)).ok_or(tem_vaos(n))?;
    if v.txt("lev_alvo") == "cis" {
        let esq = v.txt("lev_lado") != "d";
        let ent = entrada(v, 1.0, None).map_err(|e| e.join(" "))?;
        let vao = &ent["vaos"][i - 1];
        // só a carga que chega ao apoio
        let q: f64 = vao["Q"].as_array().into_iter().flatten().filter(|c| if esq { jn(c, "a") <= 1e-9 } else { jn(c, "a") + jn(c, "c") >= jn(vao, "L") - 1e-9 }).map(|c| jn(c, "q")).sum();
        let vk = jn(x, if esq { "VA" } else { "VB" }).abs();
        destino.definir("V", &na_tela(vk, "kN"));
        destino.definir("q", &na_tela(q.max(0.0), "kN/m"));
        destino.definir("apoio", if q > 0.0 { "direto" } else { "livre" });
        return fim(format!("Vk = {} kN e q = {} kN/m do vão {i}, extremo {}.", fm(vk, 2), fm(q, 2), if esq { "esquerdo" } else { "direito" }));
    }
    let psi = v.num("lev_psi2");
    if !(0.0..=1.0).contains(&psi) { return Err("ψ2 deve estar entre 0 e 1.".into()); }
    let r = fce_core::api::chamar("VigaContinua.analisar", &[entrada(v, psi, None).map_err(|e| e.join(" "))?])?;
    if !jb(&r, "ok") { return Err(erros_do_motor(&r).join(" ")); }
    let (ma, mb) = (jn(&r["apoios"][i - 1], "S"), jn(&r["apoios"][i], "S"));
    // as células vão como estão digitadas: a unidade da tela é a mesma nos dois módulos
    let cel = |id: &str, l: usize, c: usize| v.cel(id, l, c).trim().to_string();
    let do_vao = |id: &str| (0..v.linhas(id)).filter(|l| cel(id, *l, 0).parse() == Ok(i)).collect::<Vec<_>>();
    let mut q = vec![vec![cel("vaos", i - 1, 2), cel("vaos", i - 1, 3), String::new(), String::new()]];
    q.extend(do_vao("Qp").into_iter().map(|l| (1..5).map(|c| cel("Qp", l, c)).collect()));
    q.retain(|l| !(l[0].is_empty() && l[1].is_empty()));
    let p: Vec<Vec<String>> = do_vao("P").into_iter().map(|l| (1..4).map(|c| cel("P", l, c)).collect::<Vec<_>>()).filter(|l| !(l[0].is_empty() && l[1].is_empty())).collect();
    if q.len() > 12 || p.len() > 12 { return Err("A flecha aceita até 12 cargas de cada tipo no vão.".into()); }
    destino.definir("tipo", "vao");
    destino.definir("L", &cel("vaos", i - 1, 0));
    destino.definir("MA", &na_tela(ma, "kN·m"));
    destino.definir("MB", &na_tela(mb, "kN·m"));
    destino.definir("psi", v.txt("lev_psi2"));
    destino.definir("pond", "0");
    destino.def_grade("Q", q);
    destino.def_grade("P", p);
    fim(format!("Vão {i} com as cargas em g + {}·q. Confira a seção e a armadura.", fm(psi, 2)))
}
fn tem_vaos(n: usize) -> String { if n == 1 { "A viga tem 1 vão.".into() } else { format!("A viga tem {n} vãos.") } }

/// Monta a entrada do motor. `fator_q` multiplica a parcela acidental; `mascara` (bit i = vão i) liga a parcela q só nos vãos marcados.
fn entrada(v: &Valores, fator_q: f64, mascara: Option<u32>) -> Result<Value, Vec<String>> {
    let n = v.linhas("vaos");
    let em_branco = |id: &str, r: usize, c: usize| v.cel(id, r, c).trim().is_empty();
    let val = |id: &str, r: usize, c: usize| if em_branco(id, r, c) { 0.0 } else { v.cel_num(id, r, c) };
    let mut erros: Vec<String> = Vec::new();
    let const_i = v.marcado("iConst");
    let mut vaos: Vec<(f64, f64, Vec<Value>, Vec<Value>)> = Vec::new();
    for i in 0..n {
        let fq = match mascara { None => fator_q, Some(m) => if m & (1 << i) != 0 { fator_q } else { 0.0 } };
        let l = v.cel_num("vaos", i, 0);
        let inercia = if const_i { 1.0 } else { v.cel_num("vaos", i, 1) };
        let (g, q) = (val("vaos", i, 2), val("vaos", i, 3));
        let mut qs: Vec<Value> = Vec::new();
        if !(em_branco("vaos", i, 2) && em_branco("vaos", i, 3)) { qs.push(json!({ "q": g + fq * q, "a": 0.0, "c": l })); }
        vaos.push((l, inercia, Vec::new(), qs));
    }
    let n_i = n as i64;
    let no_vao = |s: &str, erros: &mut Vec<String>, rot: &str, linha: usize| -> Option<usize> {
        let x = s.trim().parse::<i64>().unwrap_or(0);
        if x >= 1 && x <= n_i { Some((x - 1) as usize) } else { erros.push(format!("{rot} {}: informe um vão de 1 a {n}.", linha + 1)); None }
    };
    for r in 0..v.linhas("P") {
        if (1..4).all(|c| em_branco("P", r, c)) { continue; }
        let Some(i) = no_vao(v.cel("P", r, 0), &mut erros, "Carga concentrada", r) else { continue };
        let fq = match mascara { None => fator_q, Some(m) => if m & (1 << i) != 0 { fator_q } else { 0.0 } };
        vaos[i].2.push(json!({ "P": val("P", r, 1) + fq * val("P", r, 2), "a": v.cel_num("P", r, 3) }));
    }
    for r in 0..v.linhas("Qp") {
        if (1..5).all(|c| em_branco("Qp", r, c)) { continue; }
        let Some(i) = no_vao(v.cel("Qp", r, 0), &mut erros, "Carga distribuída parcial", r) else { continue };
        let fq = match mascara { None => fator_q, Some(m) => if m & (1 << i) != 0 { fator_q } else { 0.0 } };
        let l = vaos[i].0;
        if em_branco("Qp", r, 1) && em_branco("Qp", r, 2) { vaos[i].3.push(json!({ "q": Value::Null, "a": v.cel_num("Qp", r, 3), "c": v.cel_num("Qp", r, 4) })); continue; }
        let a = val("Qp", r, 3);
        let c = if em_branco("Qp", r, 4) { l - a } else { v.cel_num("Qp", r, 4) };
        vaos[i].3.push(json!({ "q": val("Qp", r, 1) + fq * val("Qp", r, 2), "a": a, "c": c }));
    }
    let ext = |id: &str| -> Value {
        let tipo = v.txt(id);
        if tipo != "balanco" { return json!({ "tipo": tipo }); }
        let o = |k: &str| { let x = format!("{id}{k}"); if v.txt(&x).trim().is_empty() { 0.0 } else { v.num(&x) } };
        json!({ "tipo": "balanco", "bal": { "L": v.num(&format!("{id}L")), "q": o("g") + fator_q * o("q"), "P": o("Pg") + fator_q * o("Pq") } })
    };
    let mut adot: Vec<Value> = vec![Value::Null; n + 1];
    for r in 0..v.linhas("adot") {
        if em_branco("adot", r, 1) { continue; }
        let ap = v.cel("adot", r, 0).trim().parse::<usize>().unwrap_or(0);
        if ap >= 1 && ap <= n + 1 { adot[ap - 1] = json!(v.cel_num("adot", r, 1)); }
        else { erros.push(format!("Momento adotado, linha {}: o apoio deve estar entre 1 e {}.", r + 1, n + 1)); }
    }
    if !erros.is_empty() { return Err(erros); }
    let vaos_json: Vec<Value> = vaos.into_iter().map(|(l, i, p, q)| json!({ "L": l, "I": i, "P": p, "Q": q })).collect();
    Ok(json!({ "vaos": vaos_json, "esq": ext("esq"), "dir": ext("dir"), "adot": adot }))
}

fn calcular(v: &Valores) -> Resultado {
    let ent = match entrada(v, 1.0, None) { Ok(e) => e, Err(e) => return erros(&e) };
    let r = match fce_core::api::chamar("VigaContinua.analisar", std::slice::from_ref(&ent)) { Ok(r) => r, Err(e) => return erros(&[e]) };
    if !jb(&r, "ok") { return erros(&erros_do_motor(&r)); }
    let n = jn(&r, "N") as usize;
    let arr = |x: &Value| x.as_array().cloned().unwrap_or_default();
    let (vaos, apoios) = (arr(&r["vaos"]), arr(&r["apoios"]));
    let fck = v.num("fck");
    let carga = jn(&r, "carga");
    let avisos: Vec<String> = arr(&r["avisos"]).iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let tem_adot = jb(&r, "temAdot");
    let ck = &r["checks"];

    let mut blocos: Vec<Bloco> = Vec::new();
    blocos.push(Bloco::Status {
        chips: vec![if !avisos.is_empty() { chip(Tom::Aviso, "Verifique os avisos") } else if tem_adot { chip(Tom::Aviso, "Com momentos adotados") } else { chip(Tom::Ok, "Análise elástica") }],
        texto: format!("{n} {} · carga total {} kN", if n == 1 { "vão" } else { "vãos" }, fm(carga, 1)),
    });

    // destaques
    let (mut mp, mut mn, mut vm): (Option<(f64, String)>, Option<(f64, String)>, Option<(f64, String)>) = (None, None, None);
    for (k, vv) in vaos.iter().enumerate() {
        if jtem(vv, "Mmax") { let m = jn(&vv["Mmax"], "M"); if mp.as_ref().is_none_or(|p| m > p.0) { mp = Some((m, format!("vão {}, x = {} m", k + 1, fm(jn(&vv["Mmax"], "x"), 2)))); } }
        if jtem(vv, "Mmin") { let m = jn(&vv["Mmin"], "M"); if mn.as_ref().is_none_or(|p| m < p.0) { mn = Some((m, format!("vão {}, x = {} m", k + 1, fm(jn(&vv["Mmin"], "x"), 2)))); } }
        let (va, vb) = (jn(vv, "VA").abs(), jn(vv, "VB").abs());
        if vm.as_ref().is_none_or(|p| va > p.0) { vm = Some((va, format!("apoio {}, à direita", k + 1))); }
        if vm.as_ref().is_none_or(|p| vb > p.0) { vm = Some((vb, format!("apoio {}, à esquerda", k + 2))); }
    }
    for a in &apoios {
        let (s, i) = (jn(a, "S"), jn(a, "i") as usize);
        if s < -0.005 && mn.as_ref().is_none_or(|p| s < p.0) { mn = Some((s, format!("apoio {}", i + 1))); }
        if s > 0.005 && mp.as_ref().is_none_or(|p| s > p.0) { mp = Some((s, format!("apoio {}", i + 1))); }
    }
    if jtem(&r, "balEsq") { let be = &r["balEsq"]; let ve = jn(be, "q") * jn(be, "L") + jn(be, "P"); if vm.as_ref().is_none_or(|p| ve > p.0) { vm = Some((ve, "apoio 1, balanço".into())); } }
    if jtem(&r, "balDir") { let bd = &r["balDir"]; let vd = jn(bd, "q") * jn(bd, "L") + jn(bd, "P"); if vm.as_ref().is_none_or(|p| vd > p.0) { vm = Some((vd, format!("apoio {}, balanço", n + 1))); } }
    let some = |o: &Option<(f64, String)>, vazio: &str| match o { Some((x, t)) => (fm(*x, 1), t.clone()), None => ("—".to_string(), vazio.to_string()) };
    let (mp_v, mp_t) = some(&mp, "sem momento positivo");
    let (mn_v, mn_t) = some(&mn, "sem momento negativo");
    let (vm_v, vm_t) = some(&vm, "");
    blocos.push(Bloco::Kpis(vec![
        kpi("M⁺ máx", mp_v, Some("kN·m"), mp_t), kpi("M⁻ máx", mn_v, Some("kN·m"), mn_t), kpi("V máx", vm_v, Some("kN"), vm_t),
        kpi("Σ reações", fm(jn(&r, "somaR"), 1), Some("kN"), if jn(ck, "eqForca") < 1e-9 { "= Σ cargas" } else { "difere das cargas" }),
    ]));

    let mut cks: Vec<Check> = Vec::new();
    cks.push(if jn(ck, "eqForca") < 1e-9 { check(Tom::Ok, format!("Soma das reações = soma das cargas ({} kN).", fm(carga, 2))) }
        else { check(Tom::Ruim, format!("Soma das reações ({} kN) difere da soma das cargas ({} kN).", fm(jn(&r, "somaR"), 2), fm(carga, 2))) });
    cks.push(if jn(ck, "eqMom") < 1e-9 { check(Tom::Ok, "Equilíbrio de momentos da viga inteira confere.") } else { check(Tom::Ruim, "Equilíbrio de momentos não confere.") });
    cks.push(if jn(ck, "compat") < 1e-9 { check(Tom::Ok, "Compatibilidade: as rotações dos dois lados de cada apoio coincidem (solução elástica).") }
        else { check(Tom::Ruim, format!("As rotações nos apoios não são compatíveis (erro relativo {:.1e}).", jn(ck, "compat"))) });
    if tem_adot { cks.push(check(Tom::Info, "Com momentos adotados o equilíbrio de cada vão se mantém, mas a compatibilidade de rotações deixa de valer na parte redistribuída; verifique a ductilidade da seção.")); }
    for a in &apoios {
        if jtem(a, "delta") {
            let d = jn(a, "delta");
            if d < 1.0 - 1e-9 && d >= 0.5 {
                cks.push(check(Tom::Info, format!("Apoio {}: δ = {}; na seção com momento reduzido, x/d ≤ {} (concreto C{}).", jn(a, "i") as usize + 1, fm(d, 2), fm(fce_core::continua::limiteXdRedistribuicao(d, fck), 3), fm(fck, 0))));
            }
        }
    }
    for a in &avisos { cks.push(check(Tom::Aviso, a.clone())); }
    blocos.push(Bloco::Checks(cks));
    blocos.push(Bloco::Figura(Figura { svg: fig_continua(&r, &ent, v.kgf), legenda: String::new() }));
    blocos.push(Bloco::Nota("\"Levar ao cálculo\", embaixo, passa o momento, o cortante ou o vão escolhido à seção avulsa.".into()));

    // apoios
    blocos.push(Bloco::Titulo("Apoios".into()));
    let adot_ent = arr(&ent["adot"]);
    let la: Vec<Vec<String>> = apoios.iter().map(|a| {
        let i = jn(a, "i") as usize;
        let tipo = js(a, "tipo");
        let nome = if tipo == "interno" || tipo == "apoio" { format!("{}", i + 1) } else { format!("{} · {tipo}", i + 1) };
        let adotado = if jb(a, "fixo") || adot_ent.get(i).is_none_or(|x| x.is_null()) { "—".to_string() } else { fm(jn(a, "S"), 2) };
        vec![nome, fm(jn(a, "Sel"), 2), adotado, if jtem(a, "delta") { fm(jn(a, "delta"), 2) } else { "—".into() }, fm(jn(a, "R"), 2)]
    }).collect();
    blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Apoio", None, false), col("M elástico (kN·m)", Some("kN·m"), true), col("M adotado (kN·m)", Some("kN·m"), true), col("δ", None, true), col("Reação (kN)", Some("kN"), true)], linhas: la }));
    blocos.push(Bloco::Nota("Momentos em kN·m, reações em kN. Para redistribuir, informe o momento adotado do apoio em \"Redistribuição e envoltória\"; os esforços dos vãos são recalculados com ele.".into()));

    // envoltória com alternância
    if v.marcado("alt") && n >= 2 && n <= 10 {
        let comb = 1u32 << n;
        let (mut e_pos, mut e_neg, mut e_r) = (vec![f64::NEG_INFINITY; n], vec![f64::INFINITY; n + 1], vec![f64::NEG_INFINITY; n + 1]);
        for m in 0..comb {
            let Ok(ei) = entrada(v, 1.0, Some(m)) else { continue };
            let Ok(rc) = fce_core::api::chamar("VigaContinua.analisar", &[ei]) else { continue };
            if !jb(&rc, "ok") { continue; }
            for (k, vv) in arr(&rc["vaos"]).iter().enumerate() { if jtem(vv, "Mmax") && k < n { e_pos[k] = e_pos[k].max(jn(&vv["Mmax"], "M")); } }
            for (i, a) in arr(&rc["apoios"]).iter().enumerate() { if i <= n { e_neg[i] = e_neg[i].min(jn(a, "S")); e_r[i] = e_r[i].max(jn(a, "R")); } }
        }
        let f = |x: f64| if x.is_finite() { fm(x, 2) } else { "—".to_string() };
        let mut le: Vec<Vec<String>> = (0..n).map(|i| vec![format!("Vão {}", i + 1), f(e_pos[i]), "—".into(), "—".into()]).collect();
        le.extend((0..=n).map(|i| vec![format!("Apoio {}", i + 1), "—".into(), f(e_neg[i]), f(e_r[i])]));
        blocos.push(Bloco::Titulo(format!("Envoltória com alternância de sobrecarga q ({comb} combinações)")));
        blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Trecho / apoio", None, false), col("M⁺ máx (kN·m)", Some("kN·m"), true), col("M⁻ máx (kN·m)", Some("kN·m"), true), col("R máx (kN)", Some("kN"), true)], linhas: le }));
        blocos.push(Bloco::Nota("Cada vão liga ou desliga a parcela acidental q; a parcela permanente g atua sempre. Balanços mantêm g + q.".into()));
    }

    // vãos
    blocos.push(Bloco::Titulo("Vãos".into()));
    let lv: Vec<Vec<String>> = vaos.iter().enumerate().map(|(k, vv)| {
        let zeros: Vec<String> = arr(&vv["zeros"]).iter().filter_map(|x| x.as_f64()).map(|x| fm(x, 2)).collect();
        vec![format!("{}", k + 1), fm(jn(vv, "VA"), 2), fm(jn(vv, "VB"), 2),
            if jtem(vv, "Mmax") { fm(jn(&vv["Mmax"], "M"), 2) } else { "—".into() },
            if jtem(vv, "Mmax") { fm(jn(&vv["Mmax"], "x"), 2) } else { "—".into() },
            if zeros.is_empty() { "—".into() } else { zeros.join(" · ") }]
    }).collect();
    blocos.push(Bloco::Tabela(Tabela { cab: vec![col("Vão", None, false), col("VA (kN)", Some("kN"), true), col("VB (kN)", Some("kN"), true), col("M⁺ máx (kN·m)", Some("kN·m"), true), col("x do M⁺ (m)", None, true), col("M = 0 em x (m)", None, true)], linhas: lv }));
    blocos.push(Bloco::Nota("VA e VB: reações do vão em cada extremidade. x medido do apoio esquerdo do vão. Os pontos de M = 0 servem para o decalamento e a ancoragem da armadura.".into()));

    let passos: Vec<String> = arr(&r["passos"]).iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let base = vec![
        Bloco::Titulo("Premissas e limites".into()),
        Bloco::Nota("• Análise elástica linear pelo método das rotações dos apoios, com EI constante em cada vão e apoios indeformáveis (sem rigidez dos pilares, sem fissuração).".into()),
        Bloco::Nota("• Momentos de engastamento exatos para cargas distribuídas totais ou parciais e concentradas em qualquer posição; extremidades apoiadas resolvidas por condensação estática exata.".into()),
        Bloco::Nota("• Balanços entram pela geometria (comprimento, carga distribuída e carga na ponta); o momento e a reação são calculados, em vez de digitados.".into()),
        Bloco::Nota("• Cada cálculo é um único carregamento. Para sobrecarga alternada use a envoltória com alternância de q.".into()),
        Bloco::Nota("• Redistribuição: δ ≥ 0,75 e x/d ≤ (δ − 0,44)/1,25 (até C50) ou (δ − 0,56)/1,25 (acima), item 14.6.4.3 da NBR 6118:2026, conferidos no texto da norma.".into()),
        Bloco::Nota("• Conferido contra verificação independente de equilíbrio e compatibilidade de rotações (400 casos).".into()),
    ];
    Resultado { blocos, memoria: memoria("cont", &passos), base, json: r, entrada: Default::default(), ..Default::default() }
}

// ---------------------------------------------------------------------------------------------- desenho

fn seta(x: f64, y1: f64, y2: f64) -> String {
    let d = if y2 > y1 { 1.0 } else { -1.0 };
    format!("<path class=\"ar\" d=\"M{x:.1} {y1}V{y2}M{:.1} {}L{x:.1} {y2}L{:.1} {}\"/>", x - 3.0, y2 - 4.0 * d, x + 3.0, y2 - 4.0 * d)
}

fn fig_continua(r: &Value, ent: &Value, kgf: bool) -> String {
    let fk = if kgf { KGF_KN } else { 1.0 };
    let (wv, mx) = (640.0, 30.0);
    let x_tot = jn(r, "xTot");
    let sx = (wv - 2.0 * mx) / x_tot;
    let n = jn(r, "N") as usize;
    let xf = |x: f64| mx + x * sx;
    let arr = |x: &Value| x.as_array().cloned().unwrap_or_default();
    let num_arr = |x: &Value| -> Vec<f64> { arr(x).iter().filter_map(|y| y.as_f64()).collect() };
    let x_ap = num_arr(&r["xAp"]);
    let apoios = arr(&r["apoios"]);
    let vaos = arr(&r["vaos"]);
    let (yb, h1, h2, h3) = (74.0, 148.0, 150.0, 150.0);
    let h = h1 + h2 + h3;
    let dec = if kgf { 0 } else { 2 };
    let mut o = format!("<svg viewBox=\"0 0 {wv} {h}\" width=\"{wv}\">");
    o += "<defs><pattern id=\"hc\" width=\"5\" height=\"5\" patternUnits=\"userSpaceOnUse\" patternTransform=\"rotate(45)\"><line x1=\"0\" y1=\"0\" x2=\"0\" y2=\"5\" style=\"stroke:var(--muted);stroke-width:1.2\"/></pattern></defs>";
    for a in &apoios { o += &format!("<line class=\"gd\" x1=\"{0:.1}\" x2=\"{0:.1}\" y1=\"{1}\" y2=\"{h}\"/>", xf(jn(a, "x")), yb + 16.0); }
    o += &format!("<line x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{yb}\" y2=\"{yb}\" style=\"stroke:var(--ink);stroke-width:3.5;stroke-linecap:round\"/>", xf(0.0), xf(x_tot));
    for a in &apoios {
        let x = xf(jn(a, "x"));
        if js(a, "tipo") == "engaste" {
            let x0 = if jn(a, "i") == 0.0 { x - 9.0 } else { x };
            o += &format!("<rect x=\"{x0:.1}\" y=\"{}\" width=\"9\" height=\"34\" fill=\"url(#hc)\" style=\"stroke:var(--ink);stroke-width:1.2\"/>", yb - 17.0);
        } else {
            o += &format!("<path d=\"M{x:.1} {}L{:.1} {}L{:.1} {}Z\" style=\"fill:var(--surface-2);stroke:var(--ink);stroke-width:1.2\"/>", yb + 2.0, x - 8.0, yb + 16.0, x + 8.0, yb + 16.0);
        }
        o += &format!("<text class=\"dt\" x=\"{x:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>", yb + 29.0, jn(a, "i") as usize + 1);
    }
    let evaos = arr(&ent["vaos"]);
    for i in 0..n {
        let (xa, xb, yc) = (xf(x_ap[i]), xf(x_ap[i + 1]), yb + 40.0);
        o += &format!("<path class=\"dm\" d=\"M{xa:.1} {yc}H{xb:.1}M{xa:.1} {}V{}M{xb:.1} {}V{}\"/>", yc - 3.0, yc + 3.0, yc - 3.0, yc + 3.0);
        o += &format!("<text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">{} m</text>", (xa + xb) / 2.0, yc + 15.0, fm(jn(&evaos[i], "L"), 2));
    }
    let distrib = |x1: f64, x2: f64, q: f64, xs_p: &[f64]| -> String {
        let yt = yb - 30.0;
        let k = (((x2 - x1) / 16.0).floor() as i32).max(2);
        let mut lx = (x1 + x2) / 2.0;
        for xp in xs_p {
            if (xp - lx).abs() < 42.0 { let alt = x1 + (x2 - x1) * 0.2; lx = if (xp - alt).abs() < 42.0 { x1 + (x2 - x1) * 0.8 } else { alt }; }
        }
        let mut s = format!("<line class=\"ar\" x1=\"{x1:.1}\" x2=\"{x2:.1}\" y1=\"{yt}\" y2=\"{yt}\"/>");
        for i in 0..=k {
            let x = x1 + (x2 - x1) * i as f64 / k as f64;
            s += &if q >= 0.0 { seta(x, yt, yb - 3.0) } else { seta(x, yb - 3.0, yt) };
        }
        s += &format!("<text class=\"lb\" x=\"{lx:.1}\" y=\"{}\" text-anchor=\"middle\">q = {}</text>", yt - 5.0, fm(q * fk, dec));
        s
    };
    let conc = |x: f64, p: f64| -> String {
        let s = if p >= 0.0 { seta(x, yb - 46.0, yb - 3.0) } else { seta(x, yb - 3.0, yb - 46.0) };
        s + &format!("<text class=\"lb\" x=\"{x:.1}\" y=\"{}\" text-anchor=\"middle\">P = {}</text>", yb - 51.0, fm(p * fk, dec))
    };
    for (j, vv) in evaos.iter().enumerate() {
        let off = x_ap[j];
        let ps = arr(&vv["P"]);
        let xs_p: Vec<f64> = ps.iter().filter(|p| jn(p, "P") != 0.0).map(|p| xf(off + jn(p, "a"))).collect();
        for q in arr(&vv["Q"]) { let qq = jn(&q, "q"); if qq != 0.0 && qq.is_finite() { o += &distrib(xf(off + jn(&q, "a")), xf(off + jn(&q, "a") + jn(&q, "c")), qq, &xs_p); } }
        for p in &ps { if jn(p, "P") != 0.0 { o += &conc(xf(off + jn(p, "a")), jn(p, "P")); } }
    }
    if jtem(r, "balEsq") {
        let be = &r["balEsq"];
        if jn(be, "q") != 0.0 { o += &distrib(xf(0.0), xf(jn(be, "L")), jn(be, "q"), &[]); }
        if jn(be, "P") != 0.0 { o += &conc(xf(0.0), jn(be, "P")); }
    }
    if jtem(r, "balDir") {
        let bd = &r["balDir"];
        if jn(bd, "q") != 0.0 { o += &distrib(xf(x_ap[n]), xf(x_tot), jn(bd, "q"), &[]); }
        if jn(bd, "P") != 0.0 { o += &conc(xf(x_tot), jn(bd, "P")); }
    }

    // diagramas: `sinal` +1 = positivo para baixo (momento); -1 = positivo para cima (cortante)
    let painel = |y2: f64, titulo: &str, pts: &[(f64, f64)], sinal: f64, rot: &[(f64, f64, &str, f64)]| -> String {
        let vs: Vec<f64> = pts.iter().map(|p| p.1).collect();
        let (mxp, mnp) = (vs.iter().cloned().fold(0.0, f64::max), vs.iter().cloned().fold(0.0, f64::min));
        let tot = mxp - mnp;
        let k = if tot > 1e-9 { 100.0 / tot } else { 0.0 };
        let y0 = if sinal > 0.0 { y2 + 34.0 + (-mnp) * k } else { y2 + 34.0 + mxp * k };
        let yy = |v: f64| y0 + sinal * v * k;
        let mut s = format!("<text class=\"dt\" x=\"{mx}\" y=\"{}\">{titulo}</text>", y2 + 14.0);
        s += &format!("<line class=\"bz\" x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{y0:.1}\" y2=\"{y0:.1}\"/>", xf(0.0), xf(x_tot));
        let lin: Vec<String> = pts.iter().map(|p| format!("{:.1} {:.1}", xf(p.0), yy(p.1))).collect();
        s += &format!("<path class=\"dgf\" d=\"M{:.1} {y0:.1}L{}L{:.1} {y0:.1}Z\"/>", xf(pts[0].0), lin.join("L"), xf(pts[pts.len() - 1].0));
        s += &format!("<polyline class=\"dgl\" points=\"{}\"/>", lin.join(" "));
        for (x, v, anc, dy) in rot {
            s += &format!("<text class=\"halo\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{anc}\">{}</text>", xf(*x), yy(*v) + dy, fm(v * fk, 1));
        }
        s
    };
    let pares = |x: &Value| -> Vec<(f64, f64)> { arr(x).iter().filter_map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?))).collect() };
    let mut rm: Vec<(f64, f64, &str, f64)> = Vec::new();
    for a in &apoios {
        let s = jn(a, "S");
        if s.abs() < 0.005 { continue; }
        let (i, x) = (jn(a, "i") as usize, jn(a, "x"));
        let anc = if i == 0 && x < 1e-9 { "start" } else if i == n && (x - x_tot).abs() < 1e-9 { "end" } else { "middle" };
        rm.push((x + match anc { "start" => 0.08, "end" => -0.08, _ => 0.0 }, s, anc, if s < 0.0 { -6.0 } else { 14.0 }));
    }
    for (j, vv) in vaos.iter().enumerate() {
        if jtem(vv, "Mmax") { rm.push((x_ap[j] + jn(&vv["Mmax"], "x"), jn(&vv["Mmax"], "M"), "middle", 14.0)); }
        if jtem(vv, "Mmin") { rm.push((x_ap[j] + jn(&vv["Mmin"], "x"), jn(&vv["Mmin"], "M"), "middle", -6.0)); }
    }
    o += &painel(h1, &format!("Momentos fletores ({}) · tração embaixo = positivo, desenhado para baixo", if kgf { "kgf·m" } else { "kN·m" }), &pares(&r["diag"]["M"]), 1.0, &rm);
    let mut rv: Vec<(f64, f64, &str, f64)> = Vec::new();
    for (j, vv) in vaos.iter().enumerate() {
        let vp = pares(&vv["Vpts"]);
        let (Some(first), Some(last)) = (vp.first(), vp.last()) else { continue };
        let (xa, xb) = (x_ap[j], x_ap[j + 1]);
        if first.1.abs() > 0.005 { rv.push((xa + 0.04, first.1, "start", if first.1 >= 0.0 { -5.0 } else { 13.0 })); }
        if last.1.abs() > 0.005 { rv.push((xb - 0.04, last.1, "end", if last.1 >= 0.0 { -5.0 } else { 13.0 })); }
    }
    if jtem(r, "balEsq") { let be = &r["balEsq"]; rv.push((x_ap[0] - 0.04, -(jn(be, "q") * jn(be, "L") + jn(be, "P")), "end", 13.0)); }
    if jtem(r, "balDir") { let bd = &r["balDir"]; rv.push((x_ap[n] + 0.04, jn(bd, "q") * jn(bd, "L") + jn(bd, "P"), "start", -5.0)); }
    o += &painel(h1 + h2, &format!("Esforço cortante ({}) · positivo para cima", if kgf { "kgf" } else { "kN" }), &pares(&r["diag"]["V"]), -1.0, &rv);
    o += &format!("<text class=\"dt\" x=\"{mx}\" y=\"{}\">cargas: q em {} · P em {}</text>", 14.0, if kgf { "kgf/m" } else { "kN/m" }, if kgf { "kgf" } else { "kN" });
    o + "</svg>"
}
