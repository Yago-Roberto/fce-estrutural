//! Flexão simples de vigas (seção retangular ou T).
//! Critérios: ABNT NBR 6118:2026. Unidades internas: kN e cm; resistências em MPa; momento em kN·m.

use crate::js::{jmax, jmin, n1, pos, to_fixed};
use crate::nucleo as N;
use serde::{Deserialize, Serialize};
use std::ops::Deref;

pub const ES: f64 = 210000.0; // MPa, módulo de elasticidade do aço
pub const FCK_LISTA: [f64; 15] = [20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0, 60.0, 65.0, 70.0, 75.0, 80.0, 85.0, 90.0];
/// NBR 6118:2026, Tabela 17.3: taxas mínimas (%) para fck = 20, 25, …, 90 (CA-50, d/h = 0,8, γc = 1,4, γs = 1,15).
pub const RHO_TAB: [f64; 15] = N::RHO_TAB; // núcleo comum
pub const BITOLAS: [f64; 8] = [6.3, 8.0, 10.0, 12.5, 16.0, 20.0, 25.0, 32.0]; // mm
pub const TAXA_MIN_ABS: f64 = 0.15; // %
pub const TAXA_MAX: f64 = 4.0; // % de Ac para As + A's

/// Entrada de `dimensionar` e `verificar`. Campos ausentes valem NaN, como `undefined` no JavaScript
/// (a validação os recusa).
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Entrada {
    pub fck: f64, pub fyk: f64, pub gc: f64, pub gs: f64, pub gf: f64,
    /// "R" (retangular) ou "T"
    pub secao: String,
    /// "k" (momento característico, multiplicado por γf) ou "d" (de cálculo)
    pub tipoM: String,
    pub As: f64, pub Asl: f64,
    pub bw: f64, pub h: f64, pub dl: f64, pub bf: f64, pub hf: f64,
    pub M: f64,
    /// Redistribuição de momentos (0,5 a 1,0); `None` = sem redistribuição.
    pub delta: Option<f64>,
}

impl Default for Entrada {
    fn default() -> Self {
        let n = f64::NAN;
        Entrada { fck: n, fyk: n, gc: n, gs: n, gf: n, secao: String::new(), tipoM: String::new(), As: n, Asl: n,
                  bw: n, h: n, dl: n, bf: n, hf: n, M: n, delta: None }
    }
}

/// Propriedades do concreto (NBR 6118:2026, 8.2 e 17.2.2).
#[derive(Debug, Clone, Serialize)]
pub struct Concreto {
    pub fck: f64, pub fcd: f64, pub etac: f64, pub lambda: f64, pub alphac: f64, pub ecu: f64,
    pub sigMPa: f64, pub xiLimNorma: f64, pub fctm: f64, pub fctkSup: f64,
}

/// Concreto + aço + limites de ductilidade.
#[derive(Debug, Clone, Serialize)]
pub struct Materiais {
    #[serde(flatten)]
    pub c: Concreto,
    pub fydMPa: f64, pub eyd: f64, pub xi34: f64, pub xiLim: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xiLimRed: Option<f64>,
    pub sig: f64, pub fyd: f64,
}

impl Deref for Materiais {
    type Target = Concreto;
    fn deref(&self) -> &Concreto { &self.c }
}

#[derive(Debug, Clone, Serialize)]
pub struct Geometria {
    pub T: bool, pub bw: f64, pub h: f64, pub dl: f64, pub d: f64, pub bfe: f64, pub hfe: f64,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Bloco { pub R: f64, pub M: f64 }

/// Resultado do dimensionamento da seção para um momento Md (kN·cm).
#[derive(Debug, Clone, Serialize)]
pub struct ResFlexao {
    pub Md: f64, pub yLim: f64, pub xLim: f64, pub MdLim: f64,
    pub dupla: bool, pub y: f64, pub x: f64, pub xi: f64, pub As: f64, pub Asl: f64,
    #[serde(skip_serializing_if = "Option::is_none")] pub dM: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub epsl: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub siglMPa: Option<f64>,
    /// "dl_grande" quando d' é maior que a linha neutra no limite (armadura de compressão não trabalha)
    #[serde(skip_serializing_if = "Option::is_none")] pub erro: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Barra { pub phi: f64, pub A1: f64, pub n: i64 }

/// Recusa da entrada (o equivalente de `{ ok: false, erros: [...] }`).
#[derive(Debug, Clone, Serialize)]
pub struct Falha {
    pub ok: bool,
    pub erros: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub mat: Option<Materiais>,
    #[serde(skip_serializing_if = "Option::is_none")] pub geo: Option<Geometria>,
}

impl Falha {
    fn de(erros: Vec<String>) -> Falha { Falha { ok: false, erros, mat: None, geo: None } }
}

#[derive(Debug, Clone, Serialize)]
pub struct Dimensionamento {
    pub ok: bool,
    pub mat: Materiais, pub geo: Geometria, pub Md: f64, pub f: ResFlexao,
    pub d: f64, pub Ac: f64, pub W0: f64, pub MdMin: f64, pub AsMdMin: f64, pub AsPiso: f64, pub AsMin: f64,
    pub AsMax: f64, pub rhoTab: f64,
    /// `null` na seção T (a Tabela 17.3 vale para seção retangular)
    pub AsTab: Option<f64>,
    pub As: f64, pub Asl: f64, pub AsAdot: f64, pub xi: f64, pub x: f64, pub y: f64, pub dupla: bool,
    pub razao: f64, pub dominio: u8, pub epsS: f64, pub xi23: f64,
    pub checaMin: bool, pub checaMax: bool,
    pub avisos: Vec<String>,
    pub barrasAs: Vec<Barra>, pub barrasAsl: Vec<Barra>,
    pub passos: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verificacao {
    pub ok: bool, pub verif: bool,
    pub mat: Materiais, pub geo: Geometria, pub Md: f64, pub MRd: f64,
    pub d: f64, pub Ac: f64, pub W0: f64, pub MdMin: f64, pub AsMdMin: f64, pub AsPiso: f64, pub AsMin: f64, pub AsMax: f64,
    pub As: f64, pub Asl: f64, pub AsAdot: f64, pub x: f64, pub y: f64, pub xi: f64, pub dupla: bool,
    pub razao: f64, pub dominio: u8, pub epsS: f64, pub siglMPa: f64,
    pub passaM: bool, pub passaDut: bool, pub checaMin: bool, pub checaMax: bool,
    pub avisos: Vec<String>,
    pub passos: Vec<String>,
}

// ---------- materiais ----------

pub fn concreto(fck: f64, gc: f64) -> Concreto {
    let fcd = fck / gc;
    let (etac, lambda, alphac, ecu) = (N::etac(fck), N::lambda(fck), N::alphac(fck), N::ecu(fck)); // núcleo comum (8.2.10.1, 17.2.2 e)
    let fctm = N::fctm(fck); // 8.2.5
    Concreto {
        fck, fcd, etac, lambda, alphac, ecu,
        sigMPa: alphac * etac * fcd,
        xiLimNorma: N::xi_limite(fck),
        fctm, fctkSup: 1.3 * fctm,
    }
}

pub fn materiais(inp: &Entrada) -> Materiais {
    let c = concreto(inp.fck, inp.gc);
    let fydMPa = inp.fyk / inp.gs;
    let eyd = fydMPa / ES * 1000.0; // permil
    let xi34 = c.ecu / (c.ecu + eyd);
    let mut xiLim = jmin(c.xiLimNorma, xi34);
    let mut delta = None;
    let mut xiLimRed = None;
    // redistribuição de momentos (14.6.4.3): x/d <= (delta - 0,44)/1,25 (<= C50) ou (delta - 0,56)/1,25 (> C50)
    if let Some(dl) = inp.delta {
        if dl.is_finite() && dl > 0.0 && dl < 1.0 {
            delta = Some(dl);
            let red = (dl - if inp.fck <= 50.0 { 0.44 } else { 0.56 }) / 1.25;
            xiLimRed = Some(red);
            xiLim = jmin(xiLim, red);
        }
    }
    let sig = c.sigMPa / 10.0; // kN/cm2
    Materiais { c, fydMPa, eyd, xi34, xiLim, delta, xiLimRed, sig, fyd: fydMPa / 10.0 }
}

// ---------- geometria ----------

pub fn geometria(inp: &Entrada) -> Geometria {
    let T = inp.secao == "T";
    Geometria { T, bw: inp.bw, h: inp.h, dl: inp.dl, d: inp.h - inp.dl,
                bfe: if T { inp.bf } else { inp.bw }, hfe: if T { inp.hf } else { 0.0 } }
}

/// Resultante e momento (em relação à armadura tracionada) do bloco comprimido de profundidade y = λ·x.
pub fn bloco(m: &Materiais, g: &Geometria, y: f64) -> Bloco {
    let yf = jmin(y, g.hfe);
    let yw = jmax(y - g.hfe, 0.0);
    let R = m.sig * (g.bfe * yf + g.bw * yw);
    let M = m.sig * (g.bfe * yf * (g.d - yf / 2.0) + g.bw * yw * (g.d - (g.hfe + y) / 2.0));
    Bloco { R, M }
}

/// Dimensiona As (e A's) para o momento Md em kN·cm.
pub fn flexao(m: &Materiais, g: &Geometria, Md: f64) -> ResFlexao {
    let d = g.d;
    let mut y = f64::NAN;
    let Mcheia = if g.T { m.sig * g.bfe * g.hfe * (d - g.hfe / 2.0) } else { f64::INFINITY };
    if Md <= Mcheia {
        let K = Md / (m.sig * g.bfe * d * d);
        if 1.0 - 2.0 * K >= 0.0 { y = d * (1.0 - (1.0 - 2.0 * K).sqrt()); }
    } else {
        let Mab = m.sig * (g.bfe - g.bw) * g.hfe * (d - g.hfe / 2.0);
        let K = (Md - Mab) / (m.sig * g.bw * d * d);
        if 1.0 - 2.0 * K >= 0.0 { y = d * (1.0 - (1.0 - 2.0 * K).sqrt()); }
    }
    let xi = if y.is_finite() { y / (m.lambda * d) } else { f64::INFINITY };
    let yLim = m.lambda * m.xiLim * d;
    let bl = bloco(m, g, yLim);
    let mut res = ResFlexao {
        Md, yLim, xLim: m.xiLim * d, MdLim: bl.M,
        dupla: false, y: f64::NAN, x: f64::NAN, xi: f64::NAN, As: f64::NAN, Asl: f64::NAN,
        dM: None, epsl: None, siglMPa: None, erro: None,
    };
    if xi <= m.xiLim + 1e-12 {
        let b = bloco(m, g, y);
        res.dupla = false; res.y = y; res.x = y / m.lambda; res.xi = xi;
        res.As = b.R / m.fyd; res.Asl = 0.0;
        return res;
    }
    // armadura dupla: x = limite de ductilidade
    let dM = Md - bl.M;
    let xl = m.xiLim * d;
    let epsl = m.ecu * (xl - g.dl) / xl; // permil
    res.dupla = true; res.y = yLim; res.x = xl; res.xi = m.xiLim; res.dM = Some(dM); res.epsl = Some(epsl);
    if !(epsl > 0.0) {
        res.erro = Some("dl_grande".to_string());
        res.As = f64::NAN; res.Asl = f64::NAN;
        return res;
    }
    let sigl = jmin(ES * epsl / 1000.0, m.fydMPa) / 10.0; // kN/cm2
    res.siglMPa = Some(sigl * 10.0);
    res.Asl = dM / ((d - g.dl) * sigl);
    res.As = bl.R / m.fyd + dM / ((d - g.dl) * m.fyd);
    res
}

/// Módulo resistente da seção bruta em relação à fibra inferior (tracionada).
pub fn moduloW0(g: &Geometria) -> f64 {
    if !g.T { return g.bw * g.h * g.h / 6.0; }
    let A1 = g.bfe * g.hfe;
    let A2 = g.bw * (g.h - g.hfe);
    let y1 = g.hfe / 2.0;
    let y2 = g.hfe + (g.h - g.hfe) / 2.0;
    let yc = (A1 * y1 + A2 * y2) / (A1 + A2);
    let I = g.bfe * g.hfe.powf(3.0) / 12.0 + A1 * (yc - y1).powf(2.0)
        + g.bw * (g.h - g.hfe).powf(3.0) / 12.0 + A2 * (yc - y2).powf(2.0);
    I / (g.h - yc)
}

/// Taxa mínima (%) da Tabela 17.3, interpolada linearmente entre os fck tabelados.
pub fn interpTab(fck: f64) -> f64 { N::rho_min_tab(fck) }

/// Limites largos, só contra erro de digitação: com γs = 1.000.000 a armadura não teria fim. Vazio e negativo cada módulo já recusa.
pub fn conferir_limites(e: &mut Vec<String>, gc: f64, gs: f64, bw: f64, h: f64) {
    if gc > 0.0 && !(0.5..=3.0).contains(&gc) { e.push("γc deve estar entre 0,50 e 3,00.".into()); }
    if gs > 0.0 && !(0.5..=3.0).contains(&gs) { e.push("γs deve estar entre 0,50 e 3,00.".into()); }
    if bw > 1000.0 || h > 1000.0 { e.push("A seção passa de 10 m: confira as medidas, em cm.".into()); }
}

pub fn validar(inp: &Entrada) -> Vec<String> {
    let mut e: Vec<String> = Vec::new();
    conferir_limites(&mut e, inp.gc, inp.gs, inp.bw, inp.h);
    if !pos(inp.fck) || inp.fck < 20.0 || inp.fck > 90.0 { e.push("fck deve estar entre 20 e 90 MPa (NBR 6118).".into()); }
    if !pos(inp.fyk) { e.push("fyk deve ser maior que zero.".into()); }
    if !pos(inp.gc) || !pos(inp.gs) || !pos(inp.gf) { e.push("Os coeficientes de ponderação devem ser maiores que zero.".into()); }
    if !pos(inp.bw) { e.push("bw deve ser maior que zero.".into()); }
    if !pos(inp.h) { e.push("h deve ser maior que zero.".into()); }
    if !(inp.dl.is_finite() && inp.dl >= 0.0) { e.push("d' não pode ser negativo.".into()); }
    else if pos(inp.h) && inp.dl >= inp.h / 2.0 { e.push("d' deve ser menor que h/2.".into()); }
    if !pos(inp.M) { e.push("O momento deve ser maior que zero.".into()); }
    if let Some(dl) = inp.delta {
        if !dl.is_nan() && (dl < 0.5 || dl > 1.0) {
            e.push("δ (redistribuição) deve estar entre 0,50 e 1,00; deixe em branco se não houve redistribuição.".into());
        }
    }
    if inp.secao == "T" {
        if !pos(inp.bf) { e.push("bf deve ser maior que zero.".into()); }
        else if pos(inp.bw) && inp.bf <= inp.bw { e.push("Na seção T, bf deve ser maior que bw.".into()); }
        if !pos(inp.hf) { e.push("hf deve ser maior que zero.".into()); }
        else if pos(inp.h) && inp.hf >= inp.h { e.push("hf deve ser menor que h.".into()); }
    }
    e
}

pub fn bitolas(Aneces: f64) -> Vec<Barra> {
    BITOLAS.iter().map(|&phi| {
        let A1 = std::f64::consts::PI * (phi / 10.0).powf(2.0) / 4.0;
        let n = if Aneces > 0.0 { jmax(2.0, (Aneces / A1 - 1e-9).ceil()) as i64 } else { 0 };
        Barra { phi, A1, n }
    }).collect()
}

fn momento_de_calculo(inp: &Entrada) -> f64 {
    (if inp.tipoM == "k" { inp.gf } else { 1.0 }) * inp.M * 100.0 // kN.cm
}

fn aviso_delta(delta: f64) -> String {
    format!("δ = {} é menor que 0,75 (limite geral de redistribuição da NBR 6118:2026, 14.6.4.3).", n1(delta, 2))
}

pub fn dimensionar(inp: &Entrada) -> Result<Dimensionamento, Falha> {
    let erros = validar(inp);
    if !erros.is_empty() { return Err(Falha::de(erros)); }
    let m = materiais(inp);
    let g = geometria(inp);
    let Md = momento_de_calculo(inp);
    let f = flexao(&m, &g, Md);
    if f.erro.is_some() {
        let msg = format!("O d' é maior que a posição da linha neutra no limite (x = {} cm): a armadura de compressão não trabalha. Aumente h ou reduza d'.",
                          to_fixed(f.xLim, 1));
        return Err(Falha { ok: false, erros: vec![msg], mat: Some(m), geo: Some(g) });
    }
    let Ac = g.bw * g.h + if g.T { (g.bfe - g.bw) * g.hfe } else { 0.0 };
    let W0 = moduloW0(&g);
    let MdMin = 0.8 * W0 * m.fctkSup / 10.0; // kN.cm
    let fm = flexao(&m, &g, MdMin);
    let AsMdMin = fm.As;
    let AsPiso = TAXA_MIN_ABS / 100.0 * Ac;
    let AsMin = jmax(AsMdMin, AsPiso);
    let AsAdot = jmax(f.As, AsMin);
    let AsMax = TAXA_MAX / 100.0 * Ac;
    let rhoTab = interpTab(inp.fck);
    let razao = f.Md / f.MdLim;
    let mut avisos: Vec<String> = Vec::new();
    if f.dupla && razao > 1.33 {
        avisos.push(format!("Md é {} vezes o momento limite (> 1,33): a seção está muito pequena para o momento. Considere aumentar a seção.", n1(razao, 2)));
    }
    if f.dupla && f.siglMPa.unwrap() < m.fydMPa - 1e-6 {
        avisos.push(format!("A armadura de compressão não escoa (σ's = {} MPa); o cálculo já considera essa tensão.", to_fixed(f.siglMPa.unwrap(), 0)));
    }
    if let Some(dl) = inp.delta {
        if dl.is_finite() && dl > 0.0 && dl < 0.75 - 1e-9 { avisos.push(aviso_delta(dl)); }
    }
    let xi23 = m.ecu / (m.ecu + 10.0);
    let dominio: u8 = if f.xi <= xi23 + 1e-12 { 2 } else { 3 };
    let epsS = if dominio == 3 { m.ecu * (1.0 - f.xi) / f.xi } else { 10.0 };
    let d = g.d;
    let mut r = Dimensionamento {
        ok: true, mat: m.clone(), geo: g.clone(), Md, f: f.clone(),
        d, Ac, W0, MdMin, AsMdMin, AsPiso, AsMin, AsMax, rhoTab,
        AsTab: if g.T { None } else { Some(rhoTab / 100.0 * g.bw * g.h) },
        As: f.As, Asl: f.Asl, AsAdot, xi: f.xi, x: f.x, y: f.y, dupla: f.dupla,
        razao, dominio, epsS, xi23,
        checaMin: f.As >= AsMin - 1e-9, checaMax: (AsAdot + f.Asl) <= AsMax + 1e-9,
        avisos,
        barrasAs: bitolas(AsAdot), barrasAsl: bitolas(f.Asl),
        passos: Vec::new(),
    };
    r.passos = passos(inp, &r);
    Ok(r)
}

pub fn verificar(inp: &Entrada) -> Result<Verificacao, Falha> {
    let mut erros = validar(inp);
    if !(inp.As.is_finite() && inp.As > 0.0) { erros.push("As deve ser maior que zero.".into()); }
    if !(inp.Asl.is_finite() && inp.Asl >= 0.0) { erros.push("A's deve ser zero ou maior.".into()); }
    if !erros.is_empty() { return Err(Falha::de(erros)); }
    let m = materiais(inp);
    let g = geometria(inp);
    let Md = momento_de_calculo(inp);
    let (As, Asl, d, dl) = (inp.As, inp.Asl, g.d, g.dl);
    let xi23 = m.ecu / (m.ecu + 10.0);
    struct Estado { N: f64, b: Bloco, y: f64, sigL: f64, epsS: f64 }
    let estado_x = |x: f64| -> Estado {
        let (epsS, epsL);
        if x <= xi23 * d {
            epsS = 10.0;
            epsL = if d - x > 1e-9 { 10.0 * (x - dl) / (d - x) } else { 0.0 };
        } else {
            epsS = m.ecu * (d - x) / x;
            epsL = m.ecu * (x - dl) / x;
        }
        let sigS = jmax(-m.fydMPa, jmin(m.fydMPa, ES * epsS / 1000.0)) / 10.0;
        let sigL = jmax(-m.fydMPa, jmin(m.fydMPa, ES * epsL / 1000.0)) / 10.0;
        let y = jmin(m.lambda * x, g.h);
        let b = bloco(&m, &g, y);
        Estado { N: b.R + Asl * sigL - As * sigS, b, y, sigL, epsS }
    };
    let (mut lo, mut hi) = (1e-6, 10.0 * g.h);
    for _ in 0..70 {
        let mid = (lo + hi) / 2.0;
        if estado_x(mid).N < 0.0 { lo = mid; } else { hi = mid; }
    }
    let x = (lo + hi) / 2.0;
    let st = estado_x(x);
    let MRd = st.b.M + Asl * st.sigL * (d - dl);
    let xi = x / d;
    let Ac = g.bw * g.h + if g.T { (g.bfe - g.bw) * g.hfe } else { 0.0 };
    let W0 = moduloW0(&g);
    let MdMin = 0.8 * W0 * m.fctkSup / 10.0;
    let AsMdMin = flexao(&m, &g, MdMin).As;
    let AsPiso = TAXA_MIN_ABS / 100.0 * Ac;
    let AsMin = jmax(AsMdMin, AsPiso);
    let AsMax = TAXA_MAX / 100.0 * Ac;
    let dominio: u8 = if xi <= xi23 + 1e-12 { 2 } else if xi <= m.xi34 + 1e-12 { 3 } else { 4 };
    let mut avisos: Vec<String> = Vec::new();
    if let Some(dl) = inp.delta {
        if dl.is_finite() && dl > 0.0 && dl < 0.75 - 1e-9 { avisos.push(aviso_delta(dl)); }
    }
    if dominio == 4 {
        avisos.push(format!("Seção superarmada (domínio 4: x/d = {}): ruptura frágil sem escoamento do aço tracionado.", n1(xi, 3)));
    }
    let razao = if MRd > 0.0 { Md / MRd } else { f64::INFINITY };
    let passos = vec![
        "VERIFICAÇÃO DE SEÇÃO ARMADA (NBR 6118:2026)".to_string(),
        format!("Seção {}: bw = {} cm, h = {} cm, d' = {} cm, d = {} cm", if g.T { "T" } else { "retangular" }, n1(g.bw, 1), n1(g.h, 1), n1(g.dl, 1), n1(d, 1)),
        format!("Armadura informada: As = {} cm², A's = {} cm²", n1(As, 2), n1(Asl, 2)),
        format!("Momento solicitante: Md = {} kN.m", n1(Md / 100.0, 2)),
        format!("Equilíbrio no ELU: x = {} cm, λx = {} cm, x/d = {} (domínio {}, limite {})", n1(x, 2), n1(st.y, 2), n1(xi, 3), dominio, n1(m.xiLim, 3)),
        format!("Momento resistente: MRd = {} kN.m   (Md/MRd = {})", n1(MRd / 100.0, 2), n1(razao, 3)),
        format!("As,min = {} cm² (piso 0,15%·Ac = {} cm²)   As,max = {} cm²", n1(AsMin, 2), n1(AsPiso, 2), n1(AsMax, 2)),
    ];
    Ok(Verificacao {
        ok: true, verif: true, mat: m.clone(), geo: g.clone(), Md, MRd,
        d, Ac, W0, MdMin, AsMdMin, AsPiso, AsMin, AsMax,
        As, Asl, AsAdot: As, x, y: st.y, xi, dupla: Asl > 1e-9,
        razao, dominio, epsS: st.epsS, siglMPa: st.sigL * 10.0,
        passaM: MRd >= Md - 1e-9, passaDut: xi <= m.xiLim + 1e-9,
        checaMin: As >= AsMin - 1e-9, checaMax: (As + Asl) <= AsMax + 1e-9,
        avisos, passos,
    })
}

fn passos(inp: &Entrada, r: &Dimensionamento) -> Vec<String> {
    let (m, g, f) = (&r.mat, &r.geo, &r.f);
    let mut L: Vec<String> = Vec::new();
    L.push("DADOS".into());
    L.push(format!("fck = {} MPa   fyk = {} MPa   γc = {}   γs = {}   γf = {}", n1(inp.fck, 0), n1(inp.fyk, 0), n1(inp.gc, 2), n1(inp.gs, 2), n1(inp.gf, 2)));
    L.push(format!("Seção {}: bw = {} cm, h = {} cm, d' = {} cm{}", if g.T { "T" } else { "retangular" }, n1(g.bw, 1), n1(g.h, 1), n1(g.dl, 1),
        if g.T { format!(", bf = {} cm, hf = {} cm", n1(g.bfe, 1), n1(g.hfe, 1)) } else { String::new() }));
    L.push(format!("{}{} kN.m", if inp.tipoM == "k" { format!("Mk = {} kN.m  →  Md = γf·Mk = ", n1(inp.M, 2)) } else { "Md = ".to_string() }, n1(r.Md / 100.0, 2)));
    L.push(String::new());
    L.push("MATERIAIS (NBR 6118:2026)".into());
    L.push(format!("fcd = fck/γc = {} MPa", n1(m.fcd, 2)));
    L.push(format!("ηc = {}   αc = {}   λ = {}", n1(m.etac, 4), n1(m.alphac, 4), n1(m.lambda, 4)));
    L.push(format!("σcd = αc·ηc·fcd = {} MPa", n1(m.sigMPa, 3)));
    L.push(format!("fyd = fyk/γs = {} MPa   εyd = {} ‰   εcu = {} ‰", n1(m.fydMPa, 1), n1(m.eyd, 3), n1(m.ecu, 3)));
    let red_ativa = match m.xiLimRed {
        Some(red) => m.xiLim == red && red < jmin(m.xiLimNorma, m.xi34),
        None => false,
    };
    if red_ativa {
        L.push(format!("x/d limite = {} (redistribuição: δ = {} → x/d ≤ (δ − {})/1,25)", n1(m.xiLim, 3), n1(m.delta.unwrap(), 2), if inp.fck <= 50.0 { "0,44" } else { "0,56" }));
    } else {
        L.push(format!("x/d limite = {}{}", n1(m.xiLim, 3), if m.xiLim < m.xiLimNorma { " (domínio 3/4)" } else { " (ductilidade)" }));
    }
    L.push(String::new());
    L.push("FLEXÃO".into());
    L.push(format!("d = h − d' = {} cm", n1(r.d, 1)));
    L.push(format!("Md,lim (x/d = {}) = {} kN.m   Md/Md,lim = {}", n1(m.xiLim, 3), n1(f.MdLim / 100.0, 2), n1(r.razao, 3)));
    if !f.dupla {
        L.push(format!("Armadura simples:  λx = {} cm,  x = {} cm,  x/d = {}  (domínio {})", n1(f.y, 2), n1(f.x, 2), n1(f.xi, 3), r.dominio));
        L.push(format!("As = Rcc/fyd = {} cm²", n1(f.As, 2)));
    } else {
        L.push(format!("Md > Md,lim → armadura dupla com x/d = {}", n1(m.xiLim, 3)));
        L.push(format!("ΔM = Md − Md,lim = {} kN.m", n1(f.dM.unwrap() / 100.0, 2)));
        L.push(format!("ε's = {} ‰  →  σ's = {} MPa", n1(f.epsl.unwrap(), 3), n1(f.siglMPa.unwrap(), 0)));
        L.push(format!("A's = ΔM / [(d − d')·σ's] = {} cm²", n1(f.Asl, 2)));
        L.push(format!("As = Rcc/fyd + ΔM / [(d − d')·fyd] = {} cm²", n1(f.As, 2)));
    }
    L.push(String::new());
    L.push("ARMADURA MÍNIMA E MÁXIMA".into());
    L.push(format!("fct,m = {} MPa   fctk,sup = 1,3·fct,m = {} MPa", n1(m.fctm, 3), n1(m.fctkSup, 3)));
    L.push(format!("W0 = {} cm³   Md,min = 0,8·W0·fctk,sup = {} kN.m", n1(r.W0, 0), n1(r.MdMin / 100.0, 2)));
    L.push(format!("As(Md,min) = {} cm²   piso 0,15%·Ac = {} cm²   →   As,min = {} cm²", n1(r.AsMdMin, 2), n1(r.AsPiso, 2), n1(r.AsMin, 2)));
    if let Some(a) = r.AsTab {
        L.push(format!("Referência, Tabela 17.3 (CA-50, d/h = 0,8): ρmin = {} %  →  {} cm²", n1(r.rhoTab, 3), n1(a, 2)));
    }
    L.push(format!("As,max = 4% Ac = {} cm²   (Ac = {} cm²)", n1(r.AsMax, 2), n1(r.Ac, 0)));
    L.push(String::new());
    L.push("RESULTADO".into());
    L.push(format!("As = {} cm²{}   A's = {} cm²", n1(r.AsAdot, 2), if r.AsAdot > f.As + 1e-9 { " (adotada a mínima)" } else { "" }, n1(f.Asl, 2)));
    L
}
