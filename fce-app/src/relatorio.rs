//! Relatório em texto simples (fonte monoespaçada) a partir do JSON que o motor devolve.
//! Os rótulos são os nomes dos campos do motor (a mesma notação das fórmulas: `As`, `FStomb`, `sigMax`...).
use serde_json::Value;

const MAX_ITENS: usize = 40;
const MAX_INLINE: usize = 12;

/// Número para leitura: até 4 casas decimais (sem zeros à direita); expoente só para valores muito grandes ou pequenos.
pub fn numero(x: f64) -> String {
    if !x.is_finite() { return "—".into(); }
    if x == 0.0 { return "0".into(); }
    let a = x.abs();
    if a >= 1e7 || a < 1e-4 {
        let s = format!("{x:.4e}");
        // 1.2340e-5 -> 1,234e-5
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
        return format!("{}e{}", m.replace('.', ","), e);
    }
    let s = format!("{x:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

fn escalar(v: &Value) -> Option<String> {
    Some(match v {
        Value::Null => "—".into(),
        Value::Bool(b) => if *b { "sim" } else { "não" }.into(),
        Value::Number(n) => numero(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        _ => return None,
    })
}

fn so_escalares(a: &[Value]) -> bool { a.iter().all(|x| !x.is_array() && !x.is_object()) }

fn emitir(v: &Value, nivel: usize, saida: &mut String) {
    let pad = "  ".repeat(nivel);
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                match x {
                    Value::Object(f) if f.is_empty() => saida.push_str(&format!("{pad}{k}: (vazio)\n")),
                    Value::Object(_) => { saida.push_str(&format!("{pad}{k}:\n")); emitir(x, nivel + 1, saida); }
                    Value::Array(a) if a.is_empty() => saida.push_str(&format!("{pad}{k}: (nenhum)\n")),
                    Value::Array(a) if so_escalares(a) => {
                        let itens: Vec<String> = a.iter().take(MAX_INLINE).filter_map(escalar).collect();
                        let resto = if a.len() > MAX_INLINE { format!("  … (+{} valores)", a.len() - MAX_INLINE) } else { String::new() };
                        saida.push_str(&format!("{pad}{k}: [{}]{resto}\n", itens.join("; ")));
                    }
                    Value::Array(a) => {
                        saida.push_str(&format!("{pad}{k} ({} itens):\n", a.len()));
                        for (i, it) in a.iter().take(MAX_ITENS).enumerate() {
                            saida.push_str(&format!("{pad}  [{}]\n", i + 1));
                            emitir(it, nivel + 2, saida);
                        }
                        if a.len() > MAX_ITENS { saida.push_str(&format!("{pad}  … (+{} itens; use \"Copiar JSON\" ou --json para ver tudo)\n", a.len() - MAX_ITENS)); }
                    }
                    _ => saida.push_str(&format!("{pad}{k}: {}\n", escalar(x).unwrap_or_default())),
                }
            }
        }
        Value::Array(a) => {
            for (i, it) in a.iter().take(MAX_ITENS).enumerate() {
                saida.push_str(&format!("{pad}[{}]\n", i + 1));
                emitir(it, nivel + 1, saida);
            }
        }
        _ => saida.push_str(&format!("{pad}{}\n", escalar(v).unwrap_or_default())),
    }
}

/// Texto do resultado de uma função. Recusa da validação e "sem resultado" têm tratamento próprio.
pub fn texto(r: &Value) -> String {
    let mut s = String::new();
    if let Value::Object(o) = r {
        let recusa = o.get("ok") == Some(&Value::Bool(false)) && o.contains_key("erros");
        let erro_simples = o.contains_key("erro") && o.len() <= 2 && o.keys().all(|k| k == "erro" || k == "erros");
        if recusa || erro_simples {
            s.push_str("ENTRADA RECUSADA — corrija os itens abaixo:\n");
            let lista: Vec<&Value> = match (o.get("erros"), o.get("erro")) {
                (Some(Value::Array(a)), _) if !a.is_empty() => a.iter().collect(),
                (_, Some(e)) => vec![e],
                _ => vec![],
            };
            for e in lista { s.push_str(&format!("  • {}\n", e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string()))); }
            return s;
        }
    }
    if r.is_null() { return "Sem resultado: os dados estão fora do alcance das tabelas da norma para este caso.\n".into(); }
    emitir(r, 0, &mut s);
    if s.is_empty() { s.push_str("(sem dados)\n"); }
    s
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn numeros() {
        assert_eq!(numero(1.0), "1");
        assert_eq!(numero(12.5), "12,5");
        assert_eq!(numero(0.123456), "0,1235");
        assert_eq!(numero(1234567.0), "1234567");
        assert_eq!(numero(1.5e9), "1,5e9");
        assert_eq!(numero(0.00001234), "1,234e-5");
        assert_eq!(numero(f64::NAN), "—");
        assert_eq!(numero(-3.10), "-3,1");
    }

    #[test]
    fn recusa_e_nulo() {
        assert!(texto(&json!({"ok": false, "erros": ["a", "b"]})).contains("• b"));
        assert!(texto(&json!({"erro": "Informe o diâmetro"})).contains("• Informe o diâmetro"));
        assert!(texto(&Value::Null).starts_with("Sem resultado"));
    }

    #[test]
    fn aninhado() {
        let t = texto(&json!({"As": 3.2, "ok": true, "v": [1, 2, 3], "g": {"x": null}, "l": [{"a": 1}, {"a": 2}]}));
        assert!(t.contains("As: 3,2\n") && t.contains("ok: sim\n") && t.contains("v: [1; 2; 3]\n") && t.contains("g:\n  x: —\n") && t.contains("l (2 itens):\n  [1]\n    a: 1\n"));
    }
}
