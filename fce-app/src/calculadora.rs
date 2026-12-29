//! Calculadora: avalia a conta digitada. Aceita vírgula ou ponto decimal, + − × ÷ ^ ! %, parênteses, π, e, Ans e funções
//! (sen, cos, tan, asen, acos, atan, ln, log, exp, raiz, abs), com ângulos em graus ou radianos.
use crate::unid::parse_br;

struct Conta { c: Vec<char>, i: usize, ans: f64, graus: bool, fundo: usize }

const ERRO: &str = "Conta incompleta ou com erro";

/// O valor da conta, ou o que há de errado.
pub fn avaliar(t: &str, ans: f64, graus: bool) -> Result<f64, String> {
    let c: Vec<char> = t.to_lowercase().chars().filter(|c| !c.is_whitespace()).map(|c| match c { '×' | '·' => '*', '÷' => '/', '−' | '–' => '-', c => c }).collect();
    if c.is_empty() || c.len() > 500 { return Err(ERRO.into()); }
    let mut k = Conta { c, i: 0, ans, graus, fundo: 0 };
    let v = k.soma()?;
    if k.i < k.c.len() { return Err(ERRO.into()); }
    if v.is_finite() { Ok(v) } else { Err("Sem resultado real".into()) }
}

impl Conta {
    fn ve(&self) -> Option<char> { self.c.get(self.i).copied() }
    fn come(&mut self, x: char) -> bool { if self.ve() == Some(x) { self.i += 1; true } else { false } }

    fn soma(&mut self) -> Result<f64, String> {
        self.fundo += 1;
        if self.fundo > 100 { return Err(ERRO.into()); }
        let mut v = self.produto()?;
        loop { if self.come('+') { v += self.produto()?; } else if self.come('-') { v -= self.produto()?; } else { self.fundo -= 1; return Ok(v); } }
    }
    fn produto(&mut self) -> Result<f64, String> {
        let mut v = self.sinal()?;
        loop {
            if self.come('*') { v *= self.sinal()?; }
            else if self.come('/') { let d = self.sinal()?; if d == 0.0 { return Err("Divisão por zero".into()); } v /= d; }
            // 2π, 3(4+1): vezes subentendido
            else if self.ve().is_some_and(|c| c == '(' || c == 'π' || c == '√' || c.is_alphabetic()) { v *= self.potencia()?; }
            else { return Ok(v); }
        }
    }
    /// O sinal vem depois da potência: −2² = −4.
    fn sinal(&mut self) -> Result<f64, String> {
        let mut neg = false;
        loop { if self.come('-') { neg = !neg; } else if !self.come('+') { break; } }
        let v = self.potencia()?;
        Ok(if neg { -v } else { v })
    }
    fn potencia(&mut self) -> Result<f64, String> {
        let b = self.sufixo()?;
        if !self.come('^') { return Ok(b); }
        self.fundo += 1;
        if self.fundo > 100 { return Err(ERRO.into()); }
        let e = self.sinal()?;
        self.fundo -= 1;
        Ok(b.powf(e))
    }
    fn sufixo(&mut self) -> Result<f64, String> {
        let mut v = self.valor()?;
        loop {
            if self.come('!') {
                if v < 0.0 || v != v.floor() || v > 170.0 { return Err("Fatorial só de inteiro de 0 a 170".into()); }
                v = (1..=v as u32).fold(1.0, |a, k| a * k as f64);
            } else if self.come('%') { v /= 100.0; } else if self.come('²') { v *= v; } else if self.come('³') { v = v * v * v; } else { return Ok(v); }
        }
    }
    fn valor(&mut self) -> Result<f64, String> {
        let Some(c) = self.ve() else { return Err(ERRO.into()) };
        if c == '(' { self.i += 1; let v = self.soma()?; self.come(')'); return Ok(v); }   // o ) final pode faltar
        if c == 'π' { self.i += 1; return Ok(std::f64::consts::PI); }
        if c == '√' { self.i += 1; return self.funcao("raiz"); }
        let ini = self.i;
        if c.is_ascii_digit() || c == ',' || c == '.' {
            while self.ve().is_some_and(|c| c.is_ascii_digit() || c == ',' || c == '.') { self.i += 1; }
            let v = parse_br(&self.c[ini..self.i].iter().collect::<String>());
            return if v.is_nan() { Err("Número inválido".into()) } else { Ok(v) };
        }
        while self.ve().is_some_and(|c| c.is_alphabetic()) || (self.ve() == Some('1') && self.c[ini..self.i] == ['l', 'o', 'g'] && self.c.get(self.i + 1) == Some(&'0')) { self.i += if self.ve() == Some('1') { 2 } else { 1 }; }
        let nome: String = self.c[ini..self.i].iter().collect();
        match nome.as_str() { "pi" => Ok(std::f64::consts::PI), "e" => Ok(std::f64::consts::E), "ans" => Ok(self.ans), "" => Err(ERRO.into()), n => self.funcao(n) }
    }
    fn funcao(&mut self, n: &str) -> Result<f64, String> {
        if !matches!(n, "sen" | "sin" | "cos" | "tan" | "tg" | "asen" | "asin" | "arcsen" | "acos" | "arccos" | "atan" | "arctan" | "arctg" | "ln" | "log" | "log10" | "exp" | "raiz" | "sqrt" | "abs") { return Err(format!("Não conheço \"{n}\"")); }
        self.fundo += 1;
        if self.fundo > 100 { return Err(ERRO.into()); }
        let x = self.valor()?;
        self.fundo -= 1;
        let k = if self.graus { std::f64::consts::PI / 180.0 } else { 1.0 };
        // tan 90° e sen 180° sairiam com o resto do arredondamento de π
        let limpa = |v: f64| if v.abs() < 1e-15 { 0.0 } else { v };
        Ok(match n {
            "sen" | "sin" => limpa((x * k).sin()), "cos" => limpa((x * k).cos()),
            "tan" | "tg" => { let c = limpa((x * k).cos()); if c == 0.0 { return Err("Tangente não existe nesse ângulo".into()); } limpa((x * k).sin()) / c }
            "asen" | "asin" | "arcsen" => x.asin() / k, "acos" | "arccos" => x.acos() / k, "atan" | "arctan" | "arctg" => x.atan() / k,
            "ln" => x.ln(), "log" | "log10" => x.log10(), "exp" => x.exp(), "raiz" | "sqrt" => x.sqrt(), _ => x.abs(),
        })
    }
}

/// Resultado com vírgula e até 12 algarismos, sem separador de milhar (para poder colar nos campos).
pub fn texto(v: f64) -> String {
    if v == 0.0 { return "0".into(); }
    let a = v.abs();
    if !(1e-6..1e15).contains(&a) {
        let t = format!("{v:.9e}"); let (m, e) = t.split_once('e').unwrap_or((&t, "0"));
        return format!("{}·10^{e}", m.trim_end_matches('0').trim_end_matches('.').replace('.', ","));
    }
    let casas = (11 - a.log10().floor() as i32).clamp(0, 17) as usize;
    let t = format!("{v:.casas$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    t.replace('.', ",")
}

/// A calculadora em uso: o último resultado (`ans`), as contas feitas e a medida dos ângulos.
pub struct Fita {
    pub graus: bool,
    ans: f64,
    /// Conta e resultado, da mais antiga para a mais nova.
    pub contas: Vec<(String, String)>,
}

/// Contas guardadas na lista.
const MAX_CONTAS: usize = 30;

impl Default for Fita { fn default() -> Self { Fita { graus: true, ans: 0.0, contas: Vec::new() } } }

impl Fita {
    /// O resultado enquanto se digita; nada se a conta está pela metade ou é só um número.
    pub fn previa(&self, t: &str) -> Option<String> { avaliar(t, self.ans, self.graus).ok().map(texto).filter(|r| r != t.trim()) }
    /// Faz a conta e guarda na lista.
    pub fn igual(&mut self, t: &str) -> Result<String, String> {
        let v = avaliar(t, self.ans, self.graus)?;
        self.ans = v;
        let r = texto(v);
        self.contas.push((t.trim().replace('*', "×").replace('/', "÷").replace('-', "−"), r.clone()));
        if self.contas.len() > MAX_CONTAS { self.contas.remove(0); }
        Ok(r)
    }
}

/// Texto que continua a conta anterior em vez de começar outra.
pub fn continua(t: &str) -> bool { t.starts_with(['+', '-', '−', '*', '×', '/', '÷', '^', '!', '%', '²', '³']) }

/// Onde começa o que a tecla de apagar tira do fim: o nome inteiro de uma função, ou uma letra.
pub fn apagar_de(t: &str) -> usize {
    let nome = t.strip_suffix('(').map(|x| x.trim_end_matches(|c: char| c.is_alphabetic() || c == '√').len()).filter(|i| i + 1 < t.len());
    nome.unwrap_or_else(|| if t.to_lowercase().ends_with("ans") { t.len() - 3 } else { t.char_indices().last().map_or(0, |c| c.0) })
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn contas() {
        for (t, v) in [("1+2*3", 7.0), ("-2^2", -4.0), ("2^3^2", 512.0), ("2^-1", 0.5), ("(1+2)*3", 9.0), ("0,5*20*50^2/6", 4166.666666666667), ("5!", 120.0), ("10%", 0.1), ("2π", 2.0 * std::f64::consts::PI), ("3(4+1)", 15.0),
            ("sen(30)", 0.5), ("cos 60", 0.5), ("tan(45)", 1.0), ("asen(0,5)", 30.0), ("raiz(16)+√9", 7.0), ("log(1000)", 3.0), ("log10(100)", 2.0), ("ln(e)", 1.0), ("ans/2", 21.0), ("1.234,5", 1234.5), ("12×3÷4", 9.0), ("(2+3", 5.0), ("5²", 25.0), ("--3", 3.0), ("sen(180)", 0.0), ("abs(-4)", 4.0), ("2e", 2.0 * std::f64::consts::E), ("1/2*4", 2.0)] {
            let r = avaliar(t, 42.0, true).unwrap_or_else(|e| panic!("{t}: {e}"));
            assert!((r - v).abs() < 1e-12 * v.abs().max(1.0), "{t} = {r}, esperado {v}");
        }
        assert!((avaliar("sen(pi/2)", 0.0, false).unwrap() - 1.0).abs() < 1e-15);
        for t in ["", "1+", "1/0", "raiz(-1)", "abc(2)", "2)", "tan(90)", "1,2,3x", "3,5!", "*2", "ln(0)"] { assert!(avaliar(t, 0.0, true).is_err(), "{t}"); }
        assert!(avaliar(&"(".repeat(400), 0.0, true).is_err() && avaliar(&"-raiz".repeat(90), 0.0, true).is_err());
        for (v, t) in [(0.1 + 0.2, "0,3"), (1234567.891, "1234567,891"), (4166.666666666667, "4166,66666667"), (-0.25, "-0,25"), (1e20, "1·10^20"), (2.5e-9, "2,5·10^-9"), (100.0, "100"), (0.0, "0")] { assert_eq!(texto(v), t); }
    }
    #[test]
    fn fita() {
        let mut f = Fita::default();
        assert_eq!((f.previa("2+3").as_deref(), f.previa("2+"), f.previa("5"), f.previa("sen(30").as_deref()), (Some("5"), None, None, Some("0,5")));
        assert_eq!(f.igual("20*50^3/12").unwrap(), "208333,333333");
        // o Ans guarda o valor inteiro, não o texto arredondado
        assert_eq!(f.igual("ans*12").unwrap(), "2500000");
        assert_eq!(f.contas[0], ("20×50^3÷12".to_string(), "208333,333333".to_string()));
        assert!(f.igual("1/0").is_err() && f.contas.len() == 2);
        // o texto do resultado volta como conta, mesmo com expoente
        let t = f.igual("1e").and(f.igual("10^20*3")).unwrap();
        assert_eq!(avaliar(&t, 0.0, true), Ok(3e20));
        for _ in 0..40 { f.igual("1+1").unwrap(); }
        assert_eq!(f.contas.len(), 30);
        f.graus = false;
        assert_eq!(f.previa("cos(π)").as_deref(), Some("-1"));
        for (t, r) in [("2+asen(", "2+"), ("√(", ""), ("3×(", "3×"), ("5+Ans", "5+"), ("2π", "2"), ("12", "1"), ("", "")] { assert_eq!(&t[..apagar_de(t)], r, "{t}"); }
        assert!(continua("÷") && !continua("7") && !continua("(") && !continua(""));
    }
}
