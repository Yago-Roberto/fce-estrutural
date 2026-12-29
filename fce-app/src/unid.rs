//! kN ⇄ kgf: os motores trabalham sempre em kN, kPa e MPa; no modo kgf só mudam
//! o que se digita e o que se lê (campos, cartões, tabelas e textos). A conferência está em `tests/unid.rs`.

pub const G: f64 = 9.80665;
pub const KGF_KN: f64 = 1000.0 / G;
pub const KGFCM2_MPA: f64 = 100.0 / G;
pub const KGFCM2_KPA: f64 = 100.0 / (G * 1000.0);

/// Unidades convertíveis, da mais longa para a mais curta (a ordem importa na leitura do texto).
const UNIDADES: [&str; 9] = ["kN·m²", "kN·m/m", "kN·m", "kN/m³", "kN/m²", "kN/m", "kN", "MPa", "kPa"];

pub fn fat(u: &str) -> Option<f64> {
    Some(match u {
        "kN" | "kN·m" | "kN·m/m" | "kN/m" | "kN/m²" | "kN/m³" | "kN·m²" => KGF_KN,
        "MPa" => KGFCM2_MPA,
        "kPa" => KGFCM2_KPA,
        _ => return None,
    })
}

pub fn lbl(u: &str) -> &str {
    match u {
        "kN" => "kgf", "kN·m" => "kgf·m", "kN·m/m" => "kgf·m/m", "kN/m" => "kgf/m", "kN/m²" => "kgf/m²", "kN/m³" => "kgf/m³",
        "kN·m²" => "kgf·m²", "MPa" | "kPa" => "kgf/cm²",
        _ => u,
    }
}

/// Rótulo da unidade no modo atual.
pub fn rotulo(u: &str, kgf: bool) -> String { if kgf { lbl(u).to_string() } else { u.to_string() } }

/// Lê número digitado no formato brasileiro (vírgula decimal, ponto de milhar). NaN se não for número.
pub fn parse_br(s: &str) -> f64 {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() { return f64::NAN; }
    let t = if t.contains(',') { t.replace('.', "").replace(',', ".") }
        else if milhar(&t) { t.replace('.', "") } else { t };
    t.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(f64::NAN)
}

/// `^[+-]?[1-9]\d{0,2}(?:\.\d{3})+$`
fn milhar(t: &str) -> bool {
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    if i < c.len() && (c[i] == '+' || c[i] == '-') { i += 1; }
    if i >= c.len() || !('1'..='9').contains(&c[i]) { return false; }
    i += 1;
    let mut n = 0;
    while i < c.len() && c[i].is_ascii_digit() && n < 2 { i += 1; n += 1; }
    let mut grupos = 0;
    while i < c.len() {
        if c[i] != '.' || !(1..=3).all(|k| i + k < c.len() && c[i + k].is_ascii_digit()) { return false; }
        i += 4;
        grupos += 1;
    }
    grupos >= 1
}

/// Agrupa a parte inteira em milhares com ponto (pt-BR).
fn agrupar(s: &str) -> String {
    let (sinal, resto) = match s.strip_prefix('-') { Some(r) => ("-", r), None => ("", s) };
    let (int, frac) = match resto.split_once('.') { Some((a, b)) => (a, Some(b)), None => (resto, None) };
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 { out.push('.'); }
        out.push(ch);
    }
    match frac { Some(f) => format!("{sinal}{out},{f}"), None => format!("{sinal}{out}") }
}

/// `toLocaleString('pt-BR', {minimumFractionDigits: dec, maximumFractionDigits: dec})`, com o zero sem sinal.
pub fn fmt_br(v: f64, dec: usize) -> String {
    if !v.is_finite() { return "—".into(); }
    let z = if v.abs() < 0.5 * 10f64.powi(-(dec as i32)) { 0.0 } else { v };
    agrupar(&arredonda_icu(z, dec))
}

/// Arredondamento do `Intl.NumberFormat` (ICU): sobre a representação decimal mais curta do número, empate para cima (em módulo).
/// Difere de `toFixed`, que usa o valor binário exato (ex.: 112,35 → "112,4" no `toLocaleString`, "112.3" no `toFixed`).
pub fn arredonda_icu(v: f64, dec: usize) -> String {
    let neg = v < 0.0;
    let s = format!("{}", v.abs());
    let (int, frac) = match s.split_once('.') { Some((a, b)) => (a.to_string(), b.to_string()), None => (s.clone(), String::new()) };
    let mut d: Vec<u8> = int.bytes().collect();
    let mut f: Vec<u8> = frac.bytes().collect();
    let sobe = f.len() > dec && f[dec] >= b'5';
    f.truncate(dec);
    while f.len() < dec { f.push(b'0'); }
    if sobe {
        let mut todos: Vec<u8> = d.iter().chain(f.iter()).cloned().collect();
        let mut i = todos.len();
        loop {
            if i == 0 { todos.insert(0, b'1'); break; }
            i -= 1;
            if todos[i] == b'9' { todos[i] = b'0'; } else { todos[i] += 1; break; }
        }
        let n = todos.len() - dec;
        d = todos[..n].to_vec();
        f = todos[n..].to_vec();
    }
    let int = String::from_utf8(d).unwrap();
    let frac = String::from_utf8(f).unwrap();
    let r = if dec == 0 { int } else { format!("{int}.{frac}") };
    if neg && r.bytes().any(|b| b != b'0' && b != b'.') { format!("-{r}") } else { r }
}

/// Arredonda a `max_dec` casas, tira zeros à direita e usa vírgula (`fmtLimpo`).
pub fn fmt_limpo(v: f64, max_dec: i32) -> String {
    if !v.is_finite() { return String::new(); }
    let p = 10f64.powi(max_dec);
    let mut r = (v * p).round() / p;
    if r.abs() < 0.5 / p { r = 0.0; }
    format!("{}", r).replace('.', ",")
}

/// Valor digitado em kN (modo interno) → texto no modo kgf.
pub fn int_para_texto(val: &str, u: &str, kgf: bool) -> String {
    let Some(f) = fat(u) else { return val.to_string() };
    if !kgf || val.trim().is_empty() { return val.to_string(); }
    let v = parse_br(val);
    if !v.is_finite() { return val.to_string(); }
    let c = v * f;
    fmt_limpo(c, if u == "kPa" && c.abs() > 0.0 && c.abs() < 1.0 { 3 } else { 2 })
}

/// Valor digitado no modo kgf → texto em kN (modo interno).
pub fn texto_para_int(val: &str, u: &str, kgf: bool) -> String {
    let Some(f) = fat(u) else { return val.to_string() };
    if !kgf || val.trim().is_empty() { return val.to_string(); }
    let v = parse_br(val);
    if !v.is_finite() { return val.to_string(); }
    format!("{}", format!("{:.9e}", v / f).parse::<f64>().unwrap_or(v / f)).replace('.', ",")
}

fn dec_para(u: &str, dec_orig: usize, v: f64) -> usize {
    if u == "kPa" { return if v.abs() > 0.0 && v.abs() < 0.05 { dec_orig.max(3) } else { dec_orig.max(2) }; }
    if u == "MPa" { return if dec_orig <= 1 { 1 } else { 2 }; }
    if dec_orig == 0 { 0 } else if v.abs() >= 1000.0 { 0 } else { 1 }
}

fn letra_ou_num(c: char) -> bool {
    c.is_ascii_alphanumeric() || ('\u{C0}'..='\u{FF}').contains(&c) || matches!(c, '·' | '/' | '²' | '³')
}

fn comeca_com(c: &[char], i: usize, s: &str) -> Option<usize> {
    let sc: Vec<char> = s.chars().collect();
    if i + sc.len() <= c.len() && c[i..i + sc.len()] == sc[..] { Some(i + sc.len()) } else { None }
}

/// Tenta casar `numero \s* unidade (?![A-Za-zÀ-ÿ0-9·/²³])` a partir de `i`. Devolve (fim, texto do número, unidade).
fn numero_unidade(c: &[char], i: usize) -> Option<(usize, String, &'static str)> {
    let mut j = i;
    if j < c.len() && (c[j] == '+' || c[j] == '-') { j += 1; }
    let ini = j;
    // alternativa 1: \d{1,3}(?:\.\d{3})+
    let mut fim = None;
    let mut k = j;
    let mut d = 0;
    while k < c.len() && c[k].is_ascii_digit() && d < 3 { k += 1; d += 1; }
    if d >= 1 {
        let mut grupos = 0;
        let mut p = k;
        while p < c.len() && c[p] == '.' && (1..=3).all(|q| p + q < c.len() && c[p + q].is_ascii_digit()) { p += 4; grupos += 1; }
        if grupos >= 1 { fim = Some(p); }
    }
    // alternativa 2: \d+
    let mut fim = match fim { Some(f) => f, None => {
        let mut p = ini; while p < c.len() && c[p].is_ascii_digit() { p += 1; }
        if p == ini { return None; }
        p
    } };
    // (?:,\d+)?
    if fim < c.len() && c[fim] == ',' && fim + 1 < c.len() && c[fim + 1].is_ascii_digit() {
        let mut p = fim + 1; while p < c.len() && c[p].is_ascii_digit() { p += 1; } fim = p;
    }
    let num: String = c[i..fim].iter().collect();
    let mut p = fim;
    while p < c.len() && c[p].is_whitespace() { p += 1; }
    for u in UNIDADES {
        if let Some(e) = comeca_com(c, p, u) {
            if e >= c.len() || !letra_ou_num(c[e]) { return Some((e, num, u)); }
        }
    }
    None
}

/// Converte, num texto qualquer, cada "número unidade" para kgf (e os "(kN)" / "em kN" para o rótulo kgf).
pub fn converter_texto(txt: &str, kgf: bool) -> String {
    if !kgf || txt.is_empty() { return txt.to_string(); }
    let mut c: Vec<char> = txt.chars().collect();
    // 1) protege "1 kN ≈ 101,97 kgf" / "1 kN = ... N"
    let mut prot: Vec<String> = Vec::new();
    let mut out: Vec<char> = Vec::with_capacity(c.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '1' {
            let mut p = i + 1;
            while p < c.len() && c[p].is_whitespace() { p += 1; }
            if let Some(e) = comeca_com(&c, p, "kN") {
                let mut q = e;
                while q < c.len() && c[q].is_whitespace() { q += 1; }
                if q < c.len() && (c[q] == '≈' || c[q] == '=') {
                    q += 1;
                    while q < c.len() && c[q].is_whitespace() { q += 1; }
                    let n0 = q;
                    while q < c.len() && (c[q].is_ascii_digit() || c[q] == '.' || c[q] == ',') { q += 1; }
                    if q > n0 {
                        while q < c.len() && c[q].is_whitespace() { q += 1; }
                        let fim = comeca_com(&c, q, "kgf").or_else(|| comeca_com(&c, q, "N"));
                        if let Some(f) = fim {
                            prot.push(c[i..f].iter().collect());
                            out.extend(format!("@@DVPROT{}@@", prot.len() - 1).chars());
                            i = f;
                            continue;
                        }
                    }
                }
            }
        }
        out.push(c[i]);
        i += 1;
    }
    c = out;
    // 2) número + unidade
    let mut out: Vec<char> = Vec::with_capacity(c.len());
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() || c[i] == '+' || c[i] == '-' {
            if let Some((fim, num, u)) = numero_unidade(&c, i) {
                let v = parse_br(&num);
                if v.is_finite() {
                    let dec_orig = num.find(',').map(|p| num[p + 1..].chars().count()).unwrap_or(0);
                    let vc = v * fat(u).unwrap_or(1.0);
                    out.extend(format!("{} {}", fmt_br(vc, dec_para(u, dec_orig, vc)), lbl(u)).chars());
                } else {
                    out.extend(c[i..fim].iter());
                }
                i = fim;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    c = out;
    // 3) "(kN)" e "em kN"
    let mut out: Vec<char> = Vec::with_capacity(c.len());
    let mut i = 0;
    while i < c.len() {
        let mut p = None;
        if c[i] == '(' { p = Some(i + 1); }
        else if c[i] == 'e' && i + 1 < c.len() && c[i + 1] == 'm' {
            let mut q = i + 2;
            if q < c.len() && c[q].is_whitespace() { while q < c.len() && c[q].is_whitespace() { q += 1; } p = Some(q); }
        }
        if let Some(p) = p {
            let mut achou = false;
            for u in UNIDADES {
                if let Some(e) = comeca_com(&c, p, u) {
                    let ok = e >= c.len() || c[e] == ')' || c[e].is_whitespace() || matches!(c[e], ',' | '.' | ';' | ':');
                    if ok {
                        out.extend(c[i..p].iter());
                        out.extend(lbl(u).chars());
                        i = e;
                        achou = true;
                        break;
                    }
                }
            }
            if achou { continue; }
        }
        out.push(c[i]);
        i += 1;
    }
    let mut s: String = out.into_iter().collect();
    // 4) devolve o que foi protegido
    for (n, original) in prot.iter().enumerate() { s = s.replace(&format!("@@DVPROT{n}@@"), original); }
    s
}

/// Célula numérica de tabela: só o número, convertido pela unidade da coluna. `None` se não for número puro.
pub fn conv_celula(txt: &str, u: &str, kgf: bool) -> Option<String> {
    if !kgf { return None; }
    let t = txt.trim();
    if t.is_empty() || t == "—" || t == "erro" { return None; }
    let c: Vec<char> = t.chars().collect();
    // ^[+-]?(\d{1,3}(\.\d{3})+|\d+)(,\d+)?$ — reaproveita o leitor de número, sem unidade
    let mut j = 0;
    if c[0] == '+' || c[0] == '-' { j = 1; }
    let corpo = &c[j..];
    if corpo.is_empty() { return None; }
    let (int, frac) = match corpo.iter().position(|&x| x == ',') { Some(p) => (&corpo[..p], Some(&corpo[p + 1..])), None => (corpo, None) };
    if let Some(f) = frac { if f.is_empty() || !f.iter().all(|x| x.is_ascii_digit()) { return None; } }
    let so_digitos = int.iter().all(|x| x.is_ascii_digit()) && !int.is_empty();
    let com_milhar = { let s: String = int.iter().collect(); !s.is_empty() && s.split('.').skip(1).all(|g| g.len() == 3 && g.chars().all(|x| x.is_ascii_digit())) && s.split('.').next().map(|g| (1..=3).contains(&g.len()) && g.chars().all(|x| x.is_ascii_digit())).unwrap_or(false) && s.contains('.') };
    if !so_digitos && !com_milhar { return None; }
    let v = parse_br(t);
    if !v.is_finite() { return None; }
    let dec_orig = frac.map(|f| f.len()).unwrap_or(0);
    let vc = v * fat(u).unwrap_or(1.0);
    Some(fmt_br(vc, dec_para(u, dec_orig, vc)))
}
