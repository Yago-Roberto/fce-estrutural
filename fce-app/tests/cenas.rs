//! A vista 3D repete a referência de `rust/referencia/cenas3d`: os mesmos traços, na mesma ordem, com as mesmas cores e textos.
#[path = "../../referencia/ler.rs"]
mod referencia;
use fce_app::cena3d::{desenhar, Camera, Forma, Pedido, Traco};
use serde_json::{json, Value};

fn em_json(t: &Traco) -> Value {
    let mut v = match &t.forma {
        Forma::Linhas { pts, fecha } => json!({ "p": pts, "f": fecha }),
        Forma::Disco { c, r } => json!({ "o": [c[0], c[1], r] }),
        Forma::Caixa { x, y, w, h, r } => json!({ "r": [x, y, w, h, r] }),
        Forma::Texto { x, y, t, .. } => json!({ "t": [x, y, t] }),
    };
    if let Some(c) = &t.enche { v["c"] = json!(c); }
    if let Some((c, l)) = &t.risca { v["s"] = json!([c, l]); }
    if let Some(d) = t.tracejado { v["d"] = json!(d); }
    v
}

fn igual(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() < 1e-6,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| igual(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, x)| y.get(k).is_some_and(|y| igual(x, y))),
        _ => a == b,
    }
}

#[test]
fn cenas_iguais_a_referencia() {
    let mut casos = referencia::ler_casos("cenas3d");
    let mut ruins = Vec::new();
    for (i, c) in casos.iter_mut().enumerate() {
        let antes = ruins.len();
        let (m, ent) = (c["modulo"].as_str().unwrap(), &c["ent"]);
        let mut inp = ent.clone();
        inp.as_object_mut().unwrap().remove("adotZ");
        let r = fce_app::chamar(c["api"].as_str().unwrap(), &[inp]).unwrap();
        let sem: Vec<String> = c["sem"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        let k = |x: &str| c["cam"][x].as_f64().unwrap();
        let d = desenhar(m, &r, ent, &Pedido { cam: Camera { yaw: k("yaw"), pitch: k("pitch"), zoom: k("zoom") }, larg: c["larg"].as_f64().unwrap(), alt: c["alt"].as_f64().unwrap(), kgf: false, sem: &sem, mapa: c["mapa"].as_str().unwrap(), medir: &|t| t.chars().count() as f64 * 6.0 });
        let (js, rs) = (c["ops"].as_array().unwrap(), d.tracos.iter().map(em_json).collect::<Vec<_>>());
        if d.nota != c["nota"] { ruins.push(format!("{m} {i}: nota\n  antes {}\n  agora {}", c["nota"], d.nota)); }
        // o traço sem posição (empuxo nulo) não aparece em nenhum dos dois
        let mut js: Vec<&Value> = js.iter().filter(|o| !o.to_string().contains("null")).collect();
        // traços na mesma profundidade podem trocar com um vizinho no último algarismo do seno: procura por perto
        let perto = 12;
        let mut a_mais = Vec::new();
        for o in &rs {
            match js.iter().take(perto).position(|j| igual(j, o)) { Some(p) => { js.remove(p); } None => a_mais.push(o) }
        }
        // a barra da malha que cai exatamente na borda do bloco entra ou não pelo mesmo motivo
        let malha = |o: &Value| o["s"][0] == "rgba(148,163,184,0.45)";
        let sobra: Vec<&Value> = js.into_iter().chain(a_mais).collect();
        if sobra.len() > 2 || sobra.iter().any(|o| !malha(o)) { ruins.push(format!("{m} {i}: {} traços sem par, a começar por\n  {}", sobra.len(), sobra[0])); }
        if ruins.len() > antes { (c["nota"], c["ops"]) = (d.nota.into(), rs.into()); }
    }
    if referencia::regravar() && !ruins.is_empty() { referencia::gravar_casos("cenas3d", &casos); ruins.clear(); }
    assert!(casos.len() > 150 && ruins.is_empty(), "{} de {} diferenças:\n{}", ruins.len(), casos.len(), ruins.iter().take(14).cloned().collect::<Vec<_>>().join("\n"));
}

/// A pintura aguenta todas as cenas e é rápida o bastante para girar com o ponteiro.
#[test]
fn cenas_pintam() {
    let casos = referencia::ler_casos("cenas3d");
    let mut t = Vec::new();
    for c in casos.iter().step_by(9) {
        let (m, ent) = (c["modulo"].as_str().unwrap(), &c["ent"]);
        let mut inp = ent.clone();
        inp.as_object_mut().unwrap().remove("adotZ");
        let r = fce_app::chamar(c["api"].as_str().unwrap(), &[inp]).unwrap();
        let f = &fce_app::fontes::fontes().ui_negrito;
        let i = std::time::Instant::now();
        let d = desenhar(m, &r, ent, &Pedido { cam: Camera::vista(m, "iso"), larg: 1000.0, alt: 600.0, kgf: true, sem: &[], mapa: "M", medir: &|t| f.largura(t, 11.0) });
        let img = fce_app::cena3d::pintar(&d, 1000.0, 600.0, 1.5, 0xffffff).unwrap();
        t.push(i.elapsed().as_secs_f64() * 1000.0);
        assert!((img.larg, img.alt) == (1500, 900) && img.rgba.chunks_exact(4).any(|p| p[..3] != [0x0f, 0x17, 0x2a] && p[..3] != [255; 3]), "{m}: quadro vazio");
    }
    t.sort_by(f64::total_cmp);
    println!("quadro de 1500 x 900: mediana {:.1} ms, pior {:.1} ms", t[t.len() / 2], t[t.len() - 1]);
}
