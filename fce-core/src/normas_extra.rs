//! Verificações de incêndio (ABNT NBR 15200:2024) e número mínimo de furos SPT (NBR 8036:1983).
//! Dimensões em mm; TRRF em minutos.

use crate::js::{de_num, de_valor, jmax, jmin, nan, number, ou, to_fixed};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const VIGAS_TAB4: [(f64, f64, &[(f64, f64)]); 5] = [
    (30.0, 80.0, &[(80.0, 25.0), (120.0, 20.0), (160.0, 15.0), (190.0, 15.0)]),
    (60.0, 100.0, &[(120.0, 40.0), (160.0, 35.0), (190.0, 30.0), (300.0, 25.0)]),
    (90.0, 100.0, &[(140.0, 60.0), (190.0, 45.0), (300.0, 40.0), (400.0, 35.0)]),
    (120.0, 120.0, &[(190.0, 68.0), (240.0, 60.0), (300.0, 55.0), (500.0, 50.0)]),
    (180.0, 140.0, &[(240.0, 80.0), (300.0, 70.0), (400.0, 65.0), (600.0, 60.0)]),
];
const VIGAS_TAB5: [(f64, f64, &[(f64, f64)]); 5] = [
    (30.0, 80.0, &[(80.0, 15.0), (160.0, 12.0)]),
    (60.0, 100.0, &[(120.0, 25.0), (190.0, 12.0)]),
    (90.0, 100.0, &[(140.0, 37.0), (250.0, 25.0)]),
    (120.0, 120.0, &[(190.0, 45.0), (300.0, 35.0), (450.0, 35.0), (500.0, 30.0)]),
    (180.0, 140.0, &[(240.0, 60.0), (400.0, 50.0), (550.0, 50.0), (600.0, 40.0)]),
];
const LAJES_HMIN: [(f64, f64); 5] = [(30.0, 60.0), (60.0, 80.0), (90.0, 100.0), (120.0, 120.0), (180.0, 150.0)];
const LAJES_C1_TAB6: [(f64, [f64; 3]); 5] = [(30.0, [10.0, 10.0, 10.0]), (60.0, [10.0, 15.0, 20.0]), (90.0, [15.0, 20.0, 30.0]), (120.0, [20.0, 25.0, 40.0]), (180.0, [30.0, 40.0, 55.0])];
const LAJES_C1_TAB7: [(f64, f64); 5] = [(30.0, 10.0), (60.0, 10.0), (90.0, 15.0), (120.0, 20.0), (180.0, 30.0)];
const PILARES_TAB12: [(f64, f64, f64); 5] = [(30.0, 155.0, 25.0), (60.0, 155.0, 25.0), (90.0, 155.0, 25.0), (120.0, 175.0, 35.0), (180.0, 230.0, 55.0)];

fn busca<T: Copy>(tab: &[(f64, T)], k: f64) -> Option<T> { tab.iter().find(|x| x.0 == k).map(|x| x.1) }

/// `Number(o.trrf)` do JavaScript; `None` quando vale zero/NaN (`!trrf`).
fn trrf_de(v: &Option<Value>) -> Option<f64> {
    let t = match v { None => f64::NAN, Some(x) => number(x) };
    if t == 0.0 || t.is_nan() { None } else { Some(t) }
}

fn c1ReqViga(pares: &[(f64, f64)], bw: f64) -> Option<f64> {
    if bw < pares[0].0 { return None; }
    for i in 0..pares.len() {
        if (bw - pares[i].0).abs() < 1e-6 { return Some(pares[i].1); }
        if i + 1 < pares.len() && bw > pares[i].0 && bw < pares[i + 1].0 {
            let t = (bw - pares[i].0) / (pares[i + 1].0 - pares[i].0);
            return Some(pares[i].1 + t * (pares[i + 1].1 - pares[i].1));
        }
    }
    Some(pares[pares.len() - 1].1)
}

// ---------- vigas ----------
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct EntradaViga {
    #[serde(deserialize_with = "de_valor")] pub trrf: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub continua: Option<Value>,
    #[serde(deserialize_with = "de_num")] pub bw_mm: f64,
    #[serde(deserialize_with = "de_num")] pub c1_mm: f64,
}
impl Default for EntradaViga { fn default() -> Self { EntradaViga { trrf: None, continua: None, bw_mm: nan(), c1_mm: nan() } } }

#[derive(Debug, Clone, Serialize)]
pub struct ResViga {
    pub trrf: f64, pub tabela: &'static str, pub bw: f64, pub c1: f64, pub bwmin: f64, pub bmin: f64, pub c1Req: Option<f64>, pub c1lReq: Option<f64>,
    pub okBwMin: bool, pub okBmin: bool, pub okC1: bool, pub ok: bool,
}

pub fn verificarViga(o: &EntradaViga) -> Option<ResViga> {
    let trrf = trrf_de(&o.trrf)?;
    let cont = crate::js::truthy(&o.continua);
    let tab = if cont { &VIGAS_TAB5 } else { &VIGAS_TAB4 };
    let row = tab.iter().find(|r| r.0 == trrf)?;
    let (bw, c1) = (o.bw_mm, o.c1_mm);
    let okBwMin = bw >= row.1 - 1e-6;
    let c1Req = c1ReqViga(row.2, bw);
    let okBmin = c1Req.is_some();
    let okC1 = okBmin && (c1 >= c1Req.unwrap() - 1e-6);
    // 8.2.2: com uma camada só e largura até a coluna 3 da Tabela 4 (2 da Tabela 5), a barra de canto pede 10 mm a mais até a face lateral
    let c1lReq = c1Req.filter(|_| bw <= row.2[if cont { 1 } else { 2 }].0 + 1e-6).map(|c| c + 10.0);
    Some(ResViga { trrf, tabela: if cont { "Tabela 5 (viga contínua)" } else { "Tabela 4 (viga biapoiada)" }, bw, c1, bwmin: row.1, bmin: row.2[0].0, c1Req, c1lReq,
                   okBwMin, okBmin, okC1, ok: okBwMin && okBmin && okC1 })
}

// ---------- lajes ----------
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct EntradaLaje {
    #[serde(deserialize_with = "de_valor")] pub trrf: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub continua: Option<Value>,
    #[serde(deserialize_with = "de_valor")] pub livre: Option<Value>,
    #[serde(deserialize_with = "de_num")] pub lx: f64,
    #[serde(deserialize_with = "de_num")] pub ly: f64,
    #[serde(deserialize_with = "de_num")] pub h_mm: f64,
    #[serde(deserialize_with = "de_num")] pub c1_mm: f64,
}
impl Default for EntradaLaje { fn default() -> Self { EntradaLaje { trrf: None, continua: None, livre: None, lx: nan(), ly: nan(), h_mm: nan(), c1_mm: nan() } } }

#[derive(Debug, Clone, Serialize)]
pub struct ResLaje { pub trrf: f64, pub tabela: &'static str, pub h: f64, pub hmin: f64, pub c1: f64, pub c1min: f64, pub ratio: f64, pub okH: bool, pub okC1: bool, pub ok: bool }

pub fn verificarLaje(o: &EntradaLaje) -> Option<ResLaje> {
    let trrf = trrf_de(&o.trrf)?;
    let hmin = busca(&LAJES_HMIN, trrf)?;
    let ratio = if o.lx > 0.0 && o.ly > 0.0 { jmax(o.lx, o.ly) / jmin(o.lx, o.ly) } else { 1.0 };
    let cont = crate::js::truthy(&o.continua);
    let c1min = if cont { busca(&LAJES_C1_TAB7, trrf)? } else {
        let idx = if crate::js::truthy(&o.livre) { 2 } else if ratio <= 1.5 { 0 } else if ratio <= 2.0 { 1 } else { 2 };
        busca(&LAJES_C1_TAB6, trrf)?[idx]
    };
    let okH = o.h_mm >= hmin - 1e-6;
    let okC1 = o.c1_mm >= c1min - 1e-6;
    Some(ResLaje { trrf, tabela: if cont { "Tabela 7 (laje contínua)" } else { "Tabela 6 (laje simplesmente apoiada)" }, h: o.h_mm, hmin, c1: o.c1_mm, c1min, ratio, okH, okC1, ok: okH && okC1 })
}

// ---------- pilares ----------
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct EntradaPilar {
    #[serde(deserialize_with = "de_valor")] pub trrf: Option<Value>,
    #[serde(deserialize_with = "crate::js::de_texto")] pub faces: Option<String>,
    #[serde(deserialize_with = "de_valor")] pub circ: Option<Value>,
    #[serde(deserialize_with = "de_num")] pub D_mm: f64,
    #[serde(deserialize_with = "de_num")] pub b_mm: f64,
    #[serde(deserialize_with = "de_num")] pub h_mm: f64,
    #[serde(deserialize_with = "de_num")] pub c1_mm: f64,
    #[serde(deserialize_with = "de_num")] pub Ac_mm2: f64,
    #[serde(deserialize_with = "de_num")] pub m_fi: f64,
    #[serde(deserialize_with = "de_num")] pub le_fi_m: f64,
    #[serde(deserialize_with = "de_num")] pub n_barras: f64,
    #[serde(deserialize_with = "de_num")] pub rho: f64,
    #[serde(deserialize_with = "de_num")] pub e1_mm: f64,
}
impl Default for EntradaPilar {
    fn default() -> Self {
        EntradaPilar { trrf: None, faces: None, circ: None, D_mm: nan(), b_mm: nan(), h_mm: nan(), c1_mm: nan(), Ac_mm2: nan(), m_fi: nan(), le_fi_m: nan(), n_barras: nan(), rho: nan(), e1_mm: nan() }
    }
}

/// Pilar: resultado tabular (1 face exposta) ou analítico (mais de uma face).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum ResPilar { Tabular(PilarTabular), Analitico(PilarAnalitico) }

#[derive(Debug, Clone, Serialize)]
pub struct PilarTabular { pub modo: &'static str, pub trrf: f64, pub tabela: &'static str, pub dimMin: f64, pub bmin: f64, pub c1: f64, pub c1min: f64, pub okB: bool, pub okC1: bool, pub ok: bool }

#[derive(Debug, Clone, Serialize)]
pub struct PilarAnalitico {
    pub modo: &'static str, pub trrf: f64, pub tabela: &'static str, pub trf: f64, pub bp: f64, pub c1: f64, pub mfi: f64, pub le_fi: f64, pub n: f64,
    pub avisos: Vec<String>, pub ok: bool, pub okTrf: bool,
}

pub fn verificarPilar(o: &EntradaPilar) -> Option<ResPilar> {
    let trrf = trrf_de(&o.trrf)?;
    let circ = crate::js::truthy(&o.circ);
    if o.faces.as_deref() != Some("multi") {
        let row = PILARES_TAB12.iter().find(|r| r.0 == trrf)?;
        let dimMin = if circ { o.D_mm } else { jmin(o.b_mm, o.h_mm) };
        let okB = dimMin >= row.1 - 1e-6;
        let okC1 = o.c1_mm >= row.2 - 1e-6;
        return Some(ResPilar::Tabular(PilarTabular { modo: "tabular", trrf, tabela: "Tabela 12 (1 face exposta)", dimMin, bmin: row.1, c1: o.c1_mm, c1min: row.2, okB, okC1, ok: okB && okC1 }));
    }
    let pi = std::f64::consts::PI;
    let b = if circ { o.D_mm * pi.sqrt() / 2.0 } else { jmin(o.b_mm, o.h_mm) };
    let h = if circ { b } else { jmax(o.b_mm, o.h_mm) };
    let Ac = ou(Some(o.Ac_mm2), if circ { pi * o.D_mm * o.D_mm / 4.0 } else { b * h });
    let bp = if h <= 1.5 * b { 2.0 * Ac / (b + h) } else { 1.2 * b };
    let c1 = o.c1_mm;
    let mfi = if o.m_fi >= 0.0 && o.m_fi <= 1.5 { o.m_fi } else { 0.70 };
    let le_fi = o.le_fi_m;
    let n = ou(Some(o.n_barras), 4.0);
    let Rm = 83.0 * (1.0 - mfi);
    let Ra = 1.60 * (c1 - 30.0);
    let Rl = 9.60 * (5.0 - le_fi);
    let Rb = if bp > 450.0 { 40.5 } else { 0.09 * bp };
    let Rn = if n > 4.0 { 12.0 } else { 0.0 };
    let soma = Rm + Ra + Rl + Rb + Rn;
    let trf = if soma > 0.0 { 120.0 * (soma / 120.0).powf(1.8) } else { 0.0 };
    let mut avisos: Vec<String> = Vec::new();
    if o.rho > 0.04 + 1e-6 { avisos.push(format!("As/Ac = {}% > 4% (limite de 8.3.2).", to_fixed(o.rho * 100.0, 2))); }
    if c1 < 25.0 || c1 > 80.0 { avisos.push(format!("c1 = {} mm fora de 25–80 mm.", to_fixed(c1, 0))); }
    if bp < 190.0 - 1e-6 { avisos.push(format!("b' = {} mm < 190 mm.", to_fixed(bp, 0))); }
    if le_fi > 6.0 + 1e-6 { avisos.push(format!("ℓef,fi = {} m > 6 m.", to_fixed(le_fi, 2))); }
    if o.e1_mm > 0.15 * b + 1e-6 { avisos.push(format!("e1 = {} mm > 0,15·b = {} mm.", to_fixed(o.e1_mm, 0), to_fixed(0.15 * b, 0))); }
    let ok = trf >= trrf - 1e-6 && avisos.is_empty();
    Some(ResPilar::Analitico(PilarAnalitico { modo: "analitico", trrf, tabela: "Item 8.3.2 (>1 face exposta)", trf, bp, c1, mfi, le_fi, n, avisos, ok, okTrf: trf >= trrf - 1e-6 }))
}

// ---------- furos SPT (NBR 8036:1983) ----------
#[derive(Debug, Clone, Serialize)]
pub struct MinFuros { pub min: f64, pub regra: &'static str, pub acima2400: bool }

pub fn minFurosSPT(area_m2: f64) -> Option<MinFuros> {
    if !(area_m2 > 0.0) { return None; }
    Some(if area_m2 <= 200.0 { MinFuros { min: 2.0, regra: "área ≤ 200 m² → mínimo absoluto de 2 furos (NBR 8036:1983, 4.1.1.2)", acima2400: false } }
    else if area_m2 <= 400.0 { MinFuros { min: 3.0, regra: "200 < área ≤ 400 m² → mínimo absoluto de 3 furos (NBR 8036:1983, 4.1.1.2)", acima2400: false } }
    else if area_m2 <= 1200.0 { MinFuros { min: (area_m2 / 200.0).ceil(), regra: "mínimo 1 furo a cada 200 m² até 1.200 m² (NBR 8036:1983, 4.1.1.2)", acima2400: false } }
    else if area_m2 <= 2400.0 { MinFuros { min: 6.0 + ((area_m2 - 1200.0) / 400.0).ceil(), regra: "6 furos até 1.200 m² + 1 furo a cada 400 m² excedente (NBR 8036:1983, 4.1.1.2)", acima2400: false } }
    else { MinFuros { min: 9.0, regra: "área > 2.400 m²: mínimo de 9 furos até 2.400 m², exigindo plano específico (NBR 8036:1983, 4.1.1.2)", acima2400: true } })
}
