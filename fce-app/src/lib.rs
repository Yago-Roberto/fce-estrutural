//! Camada comum da linha de comando (`fce-cli`) e da janela (`fce`): casos de exemplo, campos do
//! formulário, leitura do que o usuário digitou e texto do relatório. Nada aqui depende de janela, então tudo
//! é testado sem tela (`tests/`).
use serde_json::{Map, Value};

pub mod betas;
pub mod calculadora;
pub mod cena3d;
pub mod colar;
pub mod doc;
pub mod dxf;
pub mod figuras;
pub mod fontes;
pub mod formulario;
pub mod icones;
pub mod impresso;
pub mod medir;
pub mod modulos;
pub mod pdf;
pub mod projeto;
pub mod relatorio;
pub mod render;
pub mod tema;
pub mod unid;

pub use fce_core::api::{chamar, Api, APIS};

/// Versão do programa (a mesma do restante do FCE).
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

const EXEMPLOS: &str = include_str!("../exemplos.json");

/// Casos de exemplo: `funcao -> argumentos`. Um por função de uso direto.
pub fn exemplos() -> Map<String, Value> {
    match serde_json::from_str::<Value>(EXEMPLOS) { Ok(Value::Object(m)) => m, _ => Map::new() }
}

/// Funções de uso direto que têm exemplo, na ordem de `APIS`.
pub fn funcoes_principais() -> Vec<&'static Api> {
    let ex = exemplos();
    APIS.iter().filter(|f| f.principal && ex.contains_key(f.nome)).collect()
}

pub fn exemplo(funcao: &str) -> Option<Vec<Value>> {
    match exemplos().get(funcao) { Some(Value::Array(a)) => Some(a.clone()), _ => None }
}

pub fn api(funcao: &str) -> Option<&'static Api> { APIS.iter().find(|f| f.nome == funcao) }

/// Tipo original de um campo: define como o texto digitado volta a ser JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo { Numero, Booleano, Texto, Nulo, Json }

/// Um campo do formulário: uma chave do primeiro argumento (se for objeto) ou um argumento inteiro.
#[derive(Debug, Clone, PartialEq)]
pub struct Campo {
    /// Rótulo mostrado (a chave, ou `arg2`...).
    pub nome: String,
    /// Posição do argumento a que pertence.
    pub arg: usize,
    /// Chave dentro do argumento-objeto; `None` quando o campo é o argumento inteiro.
    pub chave: Option<String>,
    pub tipo: Tipo,
    /// Texto mostrado na caixa de edição.
    pub valor: String,
}

fn campo_de(nome: &str, arg: usize, chave: Option<&str>, v: &Value) -> Campo {
    let (tipo, valor) = match v {
        Value::Number(n) => (Tipo::Numero, n.to_string()),
        Value::Bool(b) => (Tipo::Booleano, if *b { "sim" } else { "não" }.to_string()),
        Value::String(s) => (Tipo::Texto, s.clone()),
        Value::Null => (Tipo::Nulo, String::new()),
        _ => (Tipo::Json, v.to_string()),
    };
    Campo { nome: nome.into(), arg, chave: chave.map(str::to_string), tipo, valor }
}

/// Campos do formulário para os argumentos `args`: se o primeiro é um objeto, um campo por chave dele; os
/// demais argumentos (e o primeiro, se não for objeto) entram um campo cada, como `arg1`, `arg2`...
pub fn campos(args: &[Value]) -> Vec<Campo> {
    let mut v = Vec::new();
    for (i, a) in args.iter().enumerate() {
        match (i, a) {
            (0, Value::Object(o)) => for (k, x) in o { v.push(campo_de(k, 0, Some(k), x)); },
            _ => v.push(campo_de(&format!("arg{}", i + 1), i, None, a)),
        }
    }
    v
}

fn numero(t: &str) -> Option<Value> {
    let x: f64 = t.replace(',', ".").parse().ok()?;
    if !x.is_finite() { return None; }
    if x.fract() == 0.0 && x.abs() < 1e15 { Some(Value::from(x as i64)) } else { serde_json::Number::from_f64(x).map(Value::Number) }
}

fn booleano(t: &str) -> Option<bool> {
    match t.to_lowercase().as_str() { "sim" | "s" | "true" | "verdadeiro" => Some(true), "não" | "nao" | "n" | "false" | "falso" => Some(false), _ => None }
}

/// Lê um valor digitado conforme o tipo do campo no exemplo. Um campo que era nulo aceita vazio (nulo),
/// número, sim/não ou texto.
fn ler(c: &Campo) -> Result<Value, String> {
    let t = c.valor.trim();
    match c.tipo {
        Tipo::Numero => numero(t).ok_or_else(|| format!("{}: \"{}\" não é um número", c.nome, c.valor)),
        Tipo::Booleano => booleano(t).map(Value::Bool).ok_or_else(|| format!("{}: use sim ou não", c.nome)),
        Tipo::Texto => Ok(Value::String(c.valor.clone())),
        Tipo::Nulo => Ok(if t.is_empty() || t == "null" { Value::Null }
            else if let Some(n) = numero(t) { n }
            else if let Some(b) = booleano(t) { Value::Bool(b) }
            else { Value::String(c.valor.clone()) }),
        Tipo::Json => serde_json::from_str(t).map_err(|e| format!("{}: JSON inválido ({e})", c.nome)),
    }
}

/// Monta os argumentos a partir dos campos (o inverso de `campos`). Junta todos os erros de leitura.
pub fn montar(campos: &[Campo]) -> Result<Vec<Value>, String> {
    let n = campos.iter().map(|c| c.arg + 1).max().unwrap_or(0);
    let mut args: Vec<Value> = vec![Value::Null; n];
    let mut erros = Vec::new();
    for c in campos {
        match ler(c) {
            Ok(v) => match &c.chave {
                Some(k) => {
                    if !args[c.arg].is_object() { args[c.arg] = Value::Object(Map::new()); }
                    if let Value::Object(o) = &mut args[c.arg] { o.insert(k.clone(), v); }
                }
                None => args[c.arg] = v,
            },
            Err(e) => erros.push(e),
        }
    }
    if erros.is_empty() { Ok(args) } else { Err(erros.join("\n")) }
}

/// Cabeçalho do relatório: programa, função e unidades.
pub fn cabecalho(funcao: &str) -> String {
    let resumo = api(funcao).map(|f| f.resumo).unwrap_or(funcao);
    format!("FCE {VERSAO} — {resumo}\n{}\n{}\n\n", fce_core::api::unidades(funcao), "-".repeat(72))
}

/// Executa e devolve o relatório em texto, com cabeçalho. `Err` é erro de uso (função inexistente, argumentos fora da forma).
pub fn executar(funcao: &str, args: &[Value]) -> Result<String, String> {
    let r = chamar(funcao, args)?;
    Ok(cabecalho(funcao) + &relatorio::texto(&r))
}

/// Arquivo de caso: `{ "funcao": "...", "args": [...] }`. Também aceita só o objeto de entrada (usa a função dada).
pub fn ler_caso(json: &str, funcao_padrao: &str) -> Result<(String, Vec<Value>), String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("JSON inválido: {e}"))?;
    match v {
        Value::Object(ref o) if o.contains_key("funcao") && o.contains_key("args") => {
            let f = o["funcao"].as_str().ok_or("campo \"funcao\" deve ser texto")?.to_string();
            let a = o["args"].as_array().ok_or("campo \"args\" deve ser uma lista")?.clone();
            Ok((f, a))
        }
        Value::Array(a) => Ok((funcao_padrao.to_string(), a)),
        Value::Object(_) => Ok((funcao_padrao.to_string(), vec![v])),
        _ => Err("o caso deve ser um objeto ou uma lista de argumentos".into()),
    }
}

pub fn escrever_caso(funcao: &str, args: &[Value]) -> String {
    serde_json::to_string_pretty(&serde_json::json!({ "versao": VERSAO, "funcao": funcao, "args": args })).unwrap_or_default() + "\n"
}

/// Ícone do programa: pontos RGBA, largura e altura.
pub fn icone() -> Option<(Vec<u8>, i32, i32)> {
    let p = tiny_skia::Pixmap::decode_png(include_bytes!("../logo/logo.png")).ok()?;
    let d = p.pixels().iter().flat_map(|c| { let c = c.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    Some((d, p.width() as i32, p.height() as i32))
}

#[test]
fn icone_abre() {
    let (d, w, h) = icone().unwrap();
    assert!(w == 128 && h == 128 && d.len() == 128 * 128 * 4 && d[3] == 0 && d[64 * 128 * 4 + 64 * 4 + 3] == 255, "cantos transparentes e fundo opaco");
}
