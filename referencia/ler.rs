//! Vetores de referência dos testes: `referencia/<nome>.json.gz`. A origem deles está em docs/VALIDACAO.md.
//! Com a variável `FCE_REGRAVAR=1`, os testes gravam a resposta atual do programa no lugar da antiga. Só use quando a
//! mudança do resultado for desejada e conferida, e explique no CHANGELOG.
#![allow(dead_code)]
use serde_json::Value;
use std::path::PathBuf;

fn arquivo(nome: &str) -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../referencia").join(format!("{nome}.json.gz")) }

pub fn existe(nome: &str) -> bool { arquivo(nome).exists() }

pub fn regravar() -> bool { std::env::var("FCE_REGRAVAR").is_ok_and(|v| v == "1") }

/// O gzip tem 10 bytes de cabeçalho (sem nome nem extras, como `gravar` escreve) e 8 no fim: soma de conferência e tamanho.
pub fn ler(nome: &str) -> Value {
    let arq = arquivo(nome);
    let b = std::fs::read(&arq).unwrap_or_else(|e| panic!("falta a referência {}: {e}", arq.display()));
    assert!(b.len() > 18 && b[..4] == [0x1f, 0x8b, 8, 0], "{nome}: gzip fora do formato esperado");
    let t = miniz_oxide::inflate::decompress_to_vec(&b[10..b.len() - 8]).unwrap_or_else(|e| panic!("{nome}: {e}"));
    assert_eq!(crc32(&t).to_le_bytes(), b[b.len() - 8..b.len() - 4], "{nome}: arquivo corrompido");
    serde_json::from_slice(&t).unwrap_or_else(|e| panic!("{nome}: {e}"))
}

/// Lista de casos, um por linha.
pub fn ler_casos(nome: &str) -> Vec<Value> {
    match ler(nome) { Value::Array(v) => v, _ => panic!("{nome}: esperava uma lista de casos") }
}

/// 11 algarismos, e inteiro sem ".0": regravar só mexe no que mudou.
fn enxuto(v: &Value) -> Value {
    match v {
        Value::Array(a) => a.iter().map(enxuto).collect(),
        Value::Object(o) => o.iter().map(|(k, x)| (k.clone(), enxuto(x))).collect(),
        Value::Number(n) if !n.is_i64() => match n.as_f64().map(|x| format!("{x:.10e}").parse::<f64>().unwrap_or(x)) {
            Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => Value::from(x as i64),
            Some(x) => Value::from(x),
            None => v.clone(),
        },
        _ => v.clone(),
    }
}

pub fn gravar_casos(nome: &str, casos: &[Value]) {
    let t = format!("[\n{}\n]\n", casos.iter().map(|c| { let mut c = c.clone(); if let Some(o) = c.get_mut("out") { *o = enxuto(o); } c.to_string() }).collect::<Vec<_>>().join(",\n"));
    let mut b = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 2, 255];
    b.extend(miniz_oxide::deflate::compress_to_vec(t.as_bytes(), 9));
    b.extend(crc32(t.as_bytes()).to_le_bytes());
    b.extend((t.len() as u32).to_le_bytes());
    std::fs::write(arquivo(nome), b).unwrap();
}

fn crc32(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, &x| (0..8).fold(c ^ x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }))
}
