//! Conversão kN ⇄ kgf nos vetores de `referencia/unid`.
#[path = "../../referencia/ler.rs"]
mod referencia;
use fce_app::unid::*;
use serde_json::Value;

fn vetores() -> Value { referencia::ler("unid") }

#[test]
fn converter_texto_igual_a_referencia() {
    let mut erros = Vec::new();
    for par in vetores()["texto"].as_array().unwrap() {
        let (ent, esp) = (par[0].as_str().unwrap(), par[1].as_str().unwrap());
        let got = converter_texto(ent, true);
        if got != esp { erros.push(format!("{ent:?}\n   esperado: {esp:?}\n   obtido:   {got:?}")); }
    }
    assert!(erros.is_empty(), "{} diferenças:\n{}", erros.len(), erros.join("\n"));
}

#[test]
fn int_e_str_iguais_a_referencia() {
    let v = vetores();
    for (chave, f) in [("int", int_para_texto as fn(&str, &str, bool) -> String), ("str", texto_para_int as fn(&str, &str, bool) -> String)] {
        for t in v[chave].as_array().unwrap() {
            let (val, u, esp) = (t[0].as_str().unwrap(), t[1].as_str().unwrap(), t[2].as_str().unwrap());
            assert_eq!(f(val, u, true), esp, "{chave} {val:?} {u}");
        }
    }
}

#[test]
fn parse_br_igual_a_referencia() {
    for t in vetores()["parse"].as_array().unwrap() {
        let (s, esp) = (t[0].as_str().unwrap(), &t[1]);
        let got = parse_br(s);
        match esp.as_f64() {
            Some(e) => assert!((got - e).abs() < 1e-9, "{s:?}: {got} vs {e}"),
            None => assert!(got.is_nan(), "{s:?}: esperava NaN, deu {got}"),
        }
    }
}

#[test]
fn modo_kn_nao_altera_nada() {
    assert_eq!(converter_texto("Md = 210,0 kN·m", false), "Md = 210,0 kN·m");
    assert_eq!(int_para_texto("150", "kN·m", false), "150");
}

#[test]
fn celula() {
    assert_eq!(conv_celula("150", "kN", true).as_deref(), Some("15.296"));
    assert_eq!(conv_celula("12,5", "MPa", true).as_deref(), Some("127,5"));
    assert_eq!(conv_celula("abc", "kN", true), None);
    assert_eq!(conv_celula("—", "kN", true), None);
}

/// `fmt_br` arredonda como o `toLocaleString('pt-BR')` (ICU): pela representação decimal mais curta, empate para cima.
/// Valores de referência conferidos no Node (`v.toLocaleString('pt-BR', {minimumFractionDigits: c, maximumFractionDigits: c})`).
#[test]
fn fmt_br_arredonda_como_o_icu() {
    for (v, c, esp) in [(112.35, 1, "112,4"), (80.25, 1, "80,3"), (0.125, 2, "0,13"), (1234.5, 0, "1.235"), (9.995, 2, "10,00"),
                        (-2.675, 2, "-2,68"), (1.005, 2, "1,01"), (0.045, 2, "0,05"), (99.95, 1, "100,0"), (-0.04, 1, "0,0")] {
        assert_eq!(fmt_br(v, c), esp, "fmt_br({v}, {c})");
    }
}
