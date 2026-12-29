//! Os arquivos dos programas beta viram projetos deste: casos de tests/betas.json.
use fce_app::{betas, projeto as pj};
use serde_json::Value;

/// Mesmo conteúdo; campo que falta de um lado vale nulo, e número compara como número.
fn igual(a: &Value, b: &Value, onde: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => { let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap()); assert!((x - y).abs() <= 1e-9 * x.abs().max(1.0), "{onde}: {x} e {y}"); }
        (Value::Array(x), Value::Array(y)) => { assert_eq!(x.len(), y.len(), "{onde}: tamanhos diferentes\n{a}\n{b}"); for (i, (p, q)) in x.iter().zip(y).enumerate() { igual(p, q, &format!("{onde}[{i}]")); } }
        (Value::Object(x), Value::Object(y)) => { for k in x.keys().chain(y.keys()) { igual(a.get(k).unwrap_or(&Value::Null), b.get(k).unwrap_or(&Value::Null), &format!("{onde}.{k}")); } }
        _ => assert_eq!(a, b, "{onde}"),
    }
}

#[test]
fn le_os_arquivos_dos_betas() {
    let casos: Vec<Value> = serde_json::from_str(include_str!("betas.json")).unwrap();
    assert!(casos.len() >= 40);
    for c in &casos {
        let nome = c["nome"].as_str().unwrap();
        assert!(betas::eh(&c["arquivo"]), "{nome}: não reconheceu");
        match (betas::ler(&c["arquivo"]), c["itens"].as_array()) {
            (Ok(l), Some(e)) => {
                assert_eq!(l.len(), e.len(), "{nome}");
                for (x, y) in l.iter().zip(e) {
                    assert_eq!(y["modulo"], x.modulo, "{nome}");
                    igual(&x.dados, &y["dados"], nome);
                    igual(&serde_json::json!(x.notas), &y["notas"], &format!("{nome}: notas"));
                }
                let (p, notas) = pj::importar(&c["arquivo"]).unwrap_or_else(|e| panic!("{nome}: {e}"));
                assert!(pj::elementos(&p).len() == e.len() && notas.len() == l.iter().map(|x| x.notas.len()).sum::<usize>(), "{nome}");
            }
            (Err(_), None) => {}
            (Ok(_), None) => panic!("{nome}: devia ser recusado"),
            (Err(e), Some(_)) => panic!("{nome}: {e}"),
        }
    }
}
