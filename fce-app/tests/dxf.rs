//! O DXF repete a referência de `rust/referencia/dxf`: as mesmas entidades, na mesma ordem, com os mesmos textos.
#[path = "../../referencia/ler.rs"]
mod referencia;
use fce_app::dxf;
use serde_json::Value;

/// Compara linha por linha. Uma coordenada pode diferir de 1 na última casa, pelo arredondamento (duas casas nas fundações, três nos outros).
fn diferenca(js: &str, rs: &str) -> Option<String> {
    let (a, b): (Vec<&str>, Vec<&str>) = (js.split("\r\n").collect(), rs.split("\r\n").collect());
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        if x == y { continue; }
        let passo = if x.rsplit('.').next().map_or(0, str::len) == 2 { 0.011 } else { 0.0011 };
        let coordenada = i % 2 == 1 && ["10", "20", "11", "21", "12", "22", "40"].contains(&a[i - 1]);
        if coordenada && matches!((x.parse::<f64>(), y.parse::<f64>()), (Ok(x), Ok(y)) if (x - y).abs() < passo) { continue; }
        return Some(format!("linha {} (código {}): referência {x:?}, programa {y:?}", i + 1, if i > 0 { a[i - 1] } else { "" }));
    }
    (a.len() != b.len()).then(|| format!("{} linhas na referência e {} no programa", a.len(), b.len()))
}

fn gerar(c: &Value) -> String {
    let (ent, prancha) = (&c["ent"], c["modo"] == "prancha");
    match c["modulo"].as_str().unwrap() {
        "projeto" => {
            let t = |v: &Value, k: &str| v[k].as_str().unwrap().to_string();
            dxf::projeto::juntar(&ent.as_array().unwrap().iter().map(|x| (t(x, "grupo"), t(x, "nome"), t(x, "dxf"))).collect::<Vec<_>>())
        }
        "conjunto" => fce_app::projeto::dxf(ent).0.unwrap(),
        m => {
            let api = match m { "vigas" => "VigaVigas.resumo", "pilares" => "VigaPilares.calcular", "lajes" => "VigaLajes.dimensionar", "sapatas" => "VigaSapatas.dimensionar", "blocos" => "VigaBlocos.dimensionar", "estacas" => "VigaEstacas.dimensionar", _ => "VigaEmpuxo.analisar" };
            let (r, mut ent) = (fce_core::api::chamar(api, std::slice::from_ref(ent)).unwrap(), ent.clone());
            if m == "estacas" { ent["aval"] = fce_core::fundacoes::avaliarEstaca(&r, &ent, &c["caa"]); }
            dxf::gerar(m, &r, &ent, prancha).unwrap_or_default()
        }
    }
}

#[test]
fn dxf_igual_a_referencia() {
    let mut casos = referencia::ler_casos("dxf");
    let mut ruins = Vec::new();
    for (i, c) in casos.iter_mut().enumerate() {
        let novo = gerar(c);
        if let Some(d) = diferenca(c["dxf"].as_str().unwrap(), &novo) {
            ruins.push(format!("{} {i} ({}): {d}", c["modulo"], c["modo"]));
            c["dxf"] = novo.into();
        }
    }
    if referencia::regravar() && !ruins.is_empty() { referencia::gravar_casos("dxf", &casos); ruins.clear(); }
    assert!(casos.len() > 200 && ruins.is_empty(), "{} de {} diferentes:\n{}", ruins.len(), casos.len(), ruins.iter().take(14).cloned().collect::<Vec<_>>().join("\n"));
}
