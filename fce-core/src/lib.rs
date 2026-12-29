#![recursion_limit = "512"]
//! Núcleo de cálculo do FCE em Rust.
//!
//! Um motor por módulo. Os motores nasceram em JavaScript e foram portados na mesma ordem de
//! operações. Os nomes de campos ficaram como eram (por isso `non_snake_case`): são os dos arquivos e dos vetores de referência que
//! `tests/golden.rs` repete. A origem deles está em docs/VALIDACAO.md.
//!
//! Unidades internas: kN e cm; resistências em MPa; momentos de entrada em kN·m.
#![allow(non_snake_case)]

use serde::Serialize;

pub mod api;
pub mod cisalhamento;
pub mod composta;
pub mod continua;
pub mod empuxo;
pub mod estacas;
pub mod flechas;
pub mod flexao;
pub mod fundacoes;
pub mod pilares;
pub mod placa;
pub mod pun;
pub mod blocos;
pub mod js;
pub mod lajes;
pub mod nucleo;
pub mod normas_extra;
pub mod sapatas;
pub mod vigas;
mod czerny;

/// Entrada recusada pela validação: o equivalente de `{ ok: false, erros: [...] }` dos arquivos.
#[derive(Debug, Clone, Serialize)]
pub struct Recusa {
    pub ok: bool,
    pub erros: Vec<String>,
}

impl Recusa {
    pub fn nova(erros: Vec<String>) -> Recusa { Recusa { ok: false, erros } }
}

/// Entrada que o resultado devolve como foi recebida (campo `entrada`): guarda o JSON original
/// ao lado dos campos já lidos. `Deref` dá acesso direto aos campos.
#[derive(Debug, Clone)]
pub struct Eco<T> {
    pub raw: serde_json::Value,
    pub v: T,
}

impl<T> std::ops::Deref for Eco<T> {
    type Target = T;
    fn deref(&self) -> &T { &self.v }
}

impl<T: serde::Serialize> Eco<T> {
    /// Monta a entrada a partir dos campos (o JSON devolvido é o dos campos preenchidos).
    pub fn nova(v: T) -> Eco<T> { Eco { raw: serde_json::to_value(&v).unwrap_or(serde_json::Value::Null), v } }
}

impl<'de, T: serde::de::DeserializeOwned> serde::Deserialize<'de> for Eco<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Eco<T>, D::Error> {
        let raw = <serde_json::Value as serde::Deserialize>::deserialize(d)?;
        let v: T = serde_json::from_value(raw.clone()).map_err(serde::de::Error::custom)?;
        Ok(Eco { raw, v })
    }
}

impl<T> Serialize for Eco<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { serde::Serialize::serialize(&self.raw, s) }
}
