//! Auxiliares que reproduzem a semântica numérica do JavaScript onde ela difere da de Rust.
//! Os motores originais dependem disso (NaN que se propaga em `Math.min`/`Math.max`, `toFixed` que
//! arredonda empates para cima, `Math.round` que arredonda empates para +∞).

/// `Math.min(a, b)`: se algum for NaN, o resultado é NaN (o `f64::min` de Rust ignora o NaN).
pub fn jmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else if a < b { a } else { b }
}

/// `Math.max(a, b)`: se algum for NaN, o resultado é NaN.
pub fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else if a > b { a } else { b }
}

/// `Math.round(x)`: empates vão para +∞ (Rust arredonda para longe de zero).
pub fn jround(x: f64) -> f64 { (x + 0.5).floor() }

/// `typeof v === 'number' && isFinite(v) && v > 0`
pub fn pos(v: f64) -> bool { v.is_finite() && v > 0.0 }

/// `Number.prototype.toFixed(c)`: arredonda empates exatos para cima (em módulo), como o JavaScript.
/// Não reproduz a notação exponencial de |v| ≥ 1e21.
pub fn to_fixed(v: f64, c: usize) -> String {
    if v.is_nan() { return "NaN".to_string(); }
    if v.is_infinite() { return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string(); }
    if v.abs() >= 1e21 { return format!("{}", v); }
    let neg = v < 0.0;
    let a = v.abs();
    let mut s = format!("{:.*}", c, a);
    // Empate exato (…5000…): o Rust arredonda para o par; o JavaScript, para cima.
    let longo = format!("{:.*}", c + 30, a);
    if let Some((inteiro, frac)) = longo.split_once('.') {
        let cauda = &frac[c..];
        if cauda.starts_with('5') && cauda[1..].bytes().all(|b| b == b'0') {
            let mut d: Vec<u8> = inteiro.bytes().chain(frac[..c].bytes()).collect();
            let mut i = d.len();
            loop {
                if i == 0 { d.insert(0, b'1'); break; }
                i -= 1;
                if d[i] == b'9' { d[i] = b'0'; } else { d[i] += 1; break; }
            }
            let ponto = d.len() - c;
            let t = String::from_utf8(d).unwrap();
            s = if c == 0 { t } else { format!("{}.{}", &t[..ponto], &t[ponto..]) };
        }
    }
    if neg { format!("-{}", s) } else { s }
}

/// Formata como o `n1` dos motores JavaScript: `toFixed(c)` com vírgula decimal.
pub fn n1(v: f64, c: usize) -> String { to_fixed(v, c).replace('.', ",") }

/// `Number.prototype.toExponential(c)`: expoente sempre com sinal ("e+5", "e-12"); empates exatos arredondam para cima.
/// Observação: em 2 de ~2.000 casos de teste o V8 difere no último dígito (por exemplo `3.9625.toExponential(3)`
/// dá "3.963e+0" no V8, embora o valor binário esteja um pouco abaixo do empate). Só afeta textos de diagnóstico.
pub fn to_exponential(v: f64, c: usize) -> String {
    if v.is_nan() { return "NaN".to_string(); }
    if v.is_infinite() { return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string(); }
    let a = v.abs();
    let (mut digitos, mut exp): (Vec<u8>, i32);
    let longo = format!("{:.*e}", c + 30, a);
    let (m, e) = longo.split_once('e').unwrap();
    let todos: Vec<u8> = m.bytes().filter(|b| *b != b'.').collect();
    let cauda = &todos[c + 1..];
    if cauda[0] == b'5' && cauda[1..].iter().all(|b| *b == b'0') {
        digitos = todos[..=c].to_vec();
        exp = e.parse().unwrap();
        let mut i = digitos.len();
        loop {
            if i == 0 { digitos.insert(0, b'1'); digitos.pop(); exp += 1; break; }
            i -= 1;
            if digitos[i] == b'9' { digitos[i] = b'0'; } else { digitos[i] += 1; break; }
        }
    } else {
        let curto = format!("{:.*e}", c, a);
        let (m2, e2) = curto.split_once('e').unwrap();
        digitos = m2.bytes().filter(|b| *b != b'.').collect();
        exp = e2.parse().unwrap();
    }
    if a == 0.0 { exp = 0; }
    let mant = if c == 0 { String::from_utf8(digitos).unwrap() } else {
        format!("{}.{}", digitos[0] as char, String::from_utf8(digitos[1..].to_vec()).unwrap())
    };
    format!("{}{}e{}{}", if v < 0.0 { "-" } else { "" }, mant, if exp < 0 { "-" } else { "+" }, exp.abs())
}

/// O `f(v, c)` dos motores JavaScript: "—" se não for finito; zero se |v| < meia unidade da última casa; vírgula decimal.
pub fn ff(v: f64, c: usize) -> String {
    if !v.is_finite() { return "—".to_string(); }
    let lim = 0.5 * 10f64.powf(-(c as f64));
    to_fixed(if v.abs() < lim { 0.0 } else { v }, c).replace('.', ",")
}

/// Valor de `Option<f64>` como o `v || padrão` do JavaScript (0, NaN e ausente caem no padrão).
pub fn ou(v: Option<f64>, padrao: f64) -> f64 {
    match v { Some(x) if x != 0.0 && !x.is_nan() => x, _ => padrao }
}

/// Valor padrão NaN para campos numéricos ausentes (o `undefined` do JavaScript).
pub fn nan() -> f64 { f64::NAN }

/// Desserializa número aceitando `null` como NaN (no JavaScript, `typeof null` não é "number").
pub fn de_num<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    // como o `typeof v === 'number'` do JavaScript: qualquer coisa que não seja número (nulo, texto, lógico...) vira NaN
    let v: serde_json::Value = serde::Deserialize::deserialize(d)?;
    Ok(v.as_f64().unwrap_or(f64::NAN))
}

/// Como `de_num`, mas `null` vira 0: nas comparações `>=` e `<=` o JavaScript converte `null` em 0
/// (`null >= 0` é verdadeiro), e há motores que validam assim (por exemplo `d'` das sapatas).
pub fn de_num_nulo0<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let v: serde_json::Value = serde::Deserialize::deserialize(d)?;
    Ok(if v.is_null() { 0.0 } else { v.as_f64().unwrap_or(f64::NAN) })
}

/// Campo que distingue "ausente" (`None`) de `null` (`Some(Value::Null)`), como `=== undefined` no JavaScript.
/// Uso: `#[serde(default, deserialize_with = "de_valor")]`.
pub fn de_valor<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<serde_json::Value>, D::Error> {
    Ok(Some(serde::Deserialize::deserialize(d)?))
}

/// Verdade em JavaScript (`if (x)`, `!!x`) de um valor JSON; ausente vale falso.
pub fn truthy(v: &Option<serde_json::Value>) -> bool {
    use serde_json::Value;
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `Number(x)` do JavaScript para um valor JSON (nulo = 0; texto vazio = 0; texto não numérico = NaN).
pub fn number(v: &serde_json::Value) -> f64 {
    use serde_json::Value;
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => if *b { 1.0 } else { 0.0 },
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => { let t = s.trim(); if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) } }
        _ => f64::NAN,
    }
}

/// Texto opcional: qualquer valor que não seja texto (número, nulo, lógico...) vale "ausente", como nas comparações `x === 'abc'` do JavaScript.
pub fn de_texto<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let v: serde_json::Value = serde::Deserialize::deserialize(d)?;
    Ok(match v { serde_json::Value::String(s) => Some(s), _ => None })
}

/// Campo numérico em que "ausente" (sem a chave, nulo ou texto vazio) difere de "inválido": `None`, `Some(NaN)` ou o número.
/// Uso: `#[serde(default, deserialize_with = "de_campo")]`.
pub fn de_campo<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    let v: serde_json::Value = serde::Deserialize::deserialize(d)?;
    Ok(match &v { serde_json::Value::Null => None, serde_json::Value::String(s) if s.is_empty() => None, _ => Some(v.as_f64().unwrap_or(f64::NAN)) })
}

/// `String(v)` do JavaScript para um valor JSON simples; ausente = "undefined".
pub fn texto(v: &Option<serde_json::Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(serde_json::Value::Null) => "null".into(),
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.as_f64().map_or("NaN".into(), |x| format!("{x}")),
        Some(o) => o.to_string(),
    }
}
