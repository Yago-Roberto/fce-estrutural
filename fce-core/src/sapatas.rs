//! Sapatas rígidas isoladas: planta, altura, tensões no solo, armaduras pelo método das bielas com a segunda camada,
//! ancoragem, arranque, deslizamento e quantitativo. ABNT NBR 6118:2026 (22.6) e NBR 6122:2022.
//!
//! Unidades: cm, kN, kN·m, kPa (solo) e MPa. A é o lado paralelo a ap e MA gira a base nessa direção; B e MB, a outra. As ações entram
//! separadas em permanente e variável; a forma com um Nk só (Nk, MA, MB, gf) continua valendo e conta tudo como permanente.

use crate::js::{de_campo, de_valor, jmax, jmin, n1, texto, truthy};
use crate::nucleo as N;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BITOLAS: [f64; 7] = [6.3, 8.0, 10.0, 12.5, 16.0, 20.0, 25.0];

fn arred5(x: f64) -> f64 { (x / 5.0).ceil() * 5.0 }
fn br(v: f64, c: usize) -> String { if v.is_finite() { n1(v, c) } else { "-".into() } }

/// Quanto o momento aumenta a tração do tirante em relação à carga centrada, N·(L − a)/(8d). A reação do solo é linear, sem tração, e a
/// metade mais carregada da base pede T·d = M − R·a/4: R é a reação dessa metade, M o momento dela em relação ao eixo e a/4 a posição da
/// carga no pilar, a mesma da carga centrada (a favor da segurança, porque o momento leva a compressão do pilar para a borda).
/// Com a base toda comprimida dá 1 + (e/L)·(4L − 3a)/(L − a).
fn fator_momento(e: f64, L: f64, a: f64) -> f64 {
    if e <= 0.0 || L <= a { return 1.0; }
    let x = jmin(e / L, 0.5);
    let (r, m) = if x <= 1.0 / 6.0 { ((1.0 + 3.0 * x) / 2.0, (1.0 + 4.0 * x) / 8.0) } else {
        let b = 3.0 * (0.5 - x); // trecho comprimido, em L
        if b <= 0.5 { (1.0, x) } else { let (p0, pc) = (2.0 / b, 2.0 * (b - 0.5) / (b * b)); ((p0 + pc) / 4.0, pc / 24.0 + p0 / 12.0) }
    };
    (m * L - r * a / 4.0) * 8.0 / (L - a)
}

/// Campo ausente, nulo ou vazio usa o pré-dimensionamento; valor inválido dá erro com o nome do campo.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Entrada {
    #[serde(deserialize_with = "de_campo")] pub ap: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub bp: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub Ng: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub Nq: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub MAg: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub MAq: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub MBg: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub MBq: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub gg: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub gq: Option<f64>,
    // forma com um Nk só
    #[serde(deserialize_with = "de_campo")] pub Nk: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub MA: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub MB: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub gf: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub Hk: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub mu: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub phiArranque: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub majoracao: Option<f64>,
    #[serde(deserialize_with = "de_valor")] pub confirmaMajoracao: Option<Value>,
    #[serde(deserialize_with = "de_campo")] pub sigAdm: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub fatPP: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub A: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub B: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub h: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub h0: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub dl: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub fck: Option<f64>,
    #[serde(deserialize_with = "de_valor")] pub fyk: Option<Value>,
    #[serde(deserialize_with = "de_campo")] pub gc: Option<f64>,
    #[serde(deserialize_with = "de_campo")] pub gs: Option<f64>,
    #[serde(deserialize_with = "de_valor")] pub caa: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Erro { pub erro: String, pub erros: Vec<String> }
fn erro1(m: &str) -> Erro { Erro { erro: m.to_string(), erros: vec![m.to_string()] } }

#[derive(Debug, Clone, Serialize)]
pub struct Opcao { pub phi: f64, pub n: f64, pub s: f64, pub Asef: f64, pub ab: f64, pub lb: f64, pub lbnec: f64, pub ldisp: f64, pub cob: f64, pub okAnc: bool, pub okEsp: bool, pub ok: bool, pub fend: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Arranque { pub phi: f64, pub lb: f64, pub disp: f64, pub ok: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Quant { pub n: f64, pub phi: f64, pub s: f64, pub Asef: f64, pub reto: f64, pub gancho: f64, pub compUnit: f64, pub pesoUnit: f64, pub pesoTotal: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Verif {
    pub nome: &'static str, pub item: &'static str, pub valor: f64, pub limite: f64, pub unid: &'static str, pub ok: bool, pub tipo: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")] pub pendente: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Dimensionamento {
    pub ap: f64, pub bp: f64, pub A: f64, pub B: f64, pub A_sug: f64, pub B_sug: f64, pub h: f64, pub h0: f64, pub h0Min: f64, pub d: f64, pub dA: f64, pub dB: f64,
    pub hMinRig: f64, pub rigida: bool, pub dimMinOk: bool, pub h0Ok: bool,
    pub Nk: f64, pub Ng: f64, pub Nq: f64, pub gg: f64, pub gq: f64, pub Ntot: f64, pub Nd: f64, pub MAd: f64, pub MBd: f64, pub MA: f64, pub MB: f64,
    pub cobMin: f64, pub cnom: f64, pub Hk: f64, pub mu: Option<f64>, pub fsDesl: Option<f64>,
    pub sigAdm: f64, pub majoracao: f64, pub limSolo: f64, pub sigMed: f64, pub sigMax: f64, pub sigMin: f64,
    pub eA: f64, pub eB: f64, pub semDescol: bool, pub okSolo: bool,
    pub tauSd: f64, pub tauRd2: f64, pub okBiela: bool,
    pub TA: f64, pub TB: f64, pub AsA_calc: f64, pub AsB_calc: f64, pub AsA_min: f64, pub AsB_min: f64, pub AsA: f64, pub AsB: f64,
    pub opA: Vec<Opcao>, pub opB: Vec<Opcao>, pub escA: Opcao, pub escB: Opcao, pub detOkA: bool, pub detOkB: bool,
    pub eAd: f64, pub eBd: f64, pub fMomA: f64, pub fMomB: f64, pub fbd: f64, pub eta1: f64, pub rhoMin: f64,
    pub arranque: Option<Arranque>, pub quantA: Quant, pub quantB: Quant, pub pesoAco: f64, pub pesoAcoPerdas: f64,
    pub volConc: f64, pub volLastro: f64,
    pub verifs: Vec<Verif>, pub ok: bool, pub status: &'static str, pub avisos: Vec<String>, pub pendencias: Vec<String>,
}

fn req(erros: &mut Vec<String>, nome: &str, v: Option<f64>, min: Option<f64>, max: Option<f64>, excl: bool) -> f64 {
    let v = match v.filter(|x| x.is_finite()) { Some(x) => x, None => { erros.push(format!("{nome}: informe um número válido.")); return f64::NAN; } };
    if let Some(m) = min { if if excl { v <= m } else { v < m } { erros.push(format!("{nome}: valor {} fora da faixa permitida (mínimo {}{}).", br(v, 3), br(m, 3), if excl { ", exclusivo" } else { "" })); } }
    if let Some(m) = max { if v > m { erros.push(format!("{nome}: valor {} fora da faixa permitida (máximo {}).", br(v, 3), br(m, 3))); } }
    v
}

fn opcoes(AsNec: f64, AsCalc: f64, larguraCm: f64, balancoCm: f64, dl: f64, anc: &dyn Fn(f64, f64) -> N::Ancoragem) -> Vec<Opcao> {
    BITOLAS.iter().map(|&phi| {
        let ab = std::f64::consts::PI * phi * phi / 400.0;
        let n = jmax(2.0, (AsNec / ab - 1e-9).ceil());
        let s = (larguraCm - 2.0 * dl) / (n - 1.0);
        let Asef = n * ab;
        let an = anc(phi, jmin(1.0, AsCalc / Asef));
        let cob = jmax(dl - phi / 20.0, 0.0);
        let ldisp = balancoCm / 2.0 - cob;
        let okAnc = an.lbnec <= ldisp + 1e-9;
        let okEsp = s >= 7.0 - 1e-9 && s <= 20.0 + 1e-9;
        Opcao { phi, n, s, Asef, ab, lb: an.lb, lbnec: an.lbnec, ldisp, cob, okAnc, okEsp, ok: okEsp && okAnc, fend: phi >= 25.0 }
    }).collect()
}
/// Primeira bitola executável com espaçamento de pelo menos 10 cm; sem ela, a primeira executável; sem nenhuma, a menos ruim.
fn escolher(ops: &[Opcao]) -> Opcao {
    if let Some(o) = ops.iter().find(|o| o.ok && o.s >= 10.0 - 1e-9).or_else(|| ops.iter().find(|o| o.ok)) { return o.clone(); }
    let (mut melhor, mut nota0) = (&ops[0], f64::INFINITY);
    for o in ops {
        let nota = (if o.okAnc { 0.0 } else { 1000.0 + jmax(0.0, o.lbnec - o.ldisp) }) + (if o.s < 7.0 { (7.0 - o.s) * 10.0 } else { 0.0 }) + (if o.s > 20.0 { (o.s - 20.0) * 10.0 } else { 0.0 });
        if nota < nota0 { nota0 = nota; melhor = o; }
    }
    melhor.clone()
}

struct Calc { dA: f64, dB: f64, TA: f64, TB: f64, AsA_calc: f64, AsB_calc: f64, AsA: f64, AsB: f64, opA: Vec<Opcao>, opB: Vec<Opcao>, escA: Opcao, escB: Opcao }

/// Acima disto (cm) é erro de digitação, e a malha teria milhões de barras.
const LADO_MAX: f64 = 3000.0;

pub fn dimensionar(p: &Entrada) -> Result<Dimensionamento, Erro> {
    let (mut erros, mut avisos, mut pendencias): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
    let e = &mut erros;
    let (z, um) = (Some(0.0), Some(1.0));
    let ap = req(e, "ap do pilar (cm)", p.ap, z, None, true);
    let bp = req(e, "bp do pilar (cm)", p.bp, z, None, true);
    let junto = p.Ng.is_none() && p.Nk.is_some(); // forma com um Nk só
    let Ng = if junto { req(e, "Nk (kN)", p.Nk, z, None, true) } else { req(e, "Ngk permanente (kN)", p.Ng, z, None, true) };
    let Nq = if junto || p.Nq.is_none() { 0.0 } else { req(e, "Nqk variável (kN)", p.Nq, z, None, false) };
    let sigAdm = req(e, "σ admissível do solo (kPa)", p.sigAdm, z, None, true);
    let fck = req(e, "fck (MPa)", p.fck, Some(20.0), Some(90.0), false);
    let fyk = p.fyk.as_ref().and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    if ![250.0, 500.0, 600.0].contains(&fyk) { e.push(format!("fyk (MPa): use 250 (CA-25), 500 (CA-50) ou 600 (CA-60). Valor recebido: {}.", texto(&p.fyk))); }
    let gc = req(e, "γc", p.gc, um, Some(1.6), false);
    let gs = req(e, "γs", p.gs, um, Some(1.3), false);
    let gg = if junto { req(e, "γf", p.gf, Some(0.9), Some(1.6), false) } else { req(e, "γg", p.gg, Some(0.9), Some(1.6), false) };
    let gq = if junto { gg } else { req(e, "γq", p.gq, Some(0.9), Some(1.6), false) };
    let dl = req(e, "d' centroide da armadura (cm)", p.dl, z, None, true);
    let fatPP = req(e, "Fator de peso próprio", p.fatPP, um, Some(1.5), false);
    let mut mom = |nome: &str, v: Option<f64>| if v.is_none() { 0.0 } else { req(e, &format!("{nome} (kN·m)"), v, None, None, false) };
    let MAg = if junto { mom("MA", p.MA) } else { mom("MA permanente", p.MAg) };
    let MAq = if junto { 0.0 } else { mom("MA variável", p.MAq) };
    let MBg = if junto { mom("MB", p.MB) } else { mom("MB permanente", p.MBg) };
    let MBq = if junto { 0.0 } else { mom("MB variável", p.MBq) };
    let Hk = if p.Hk.is_none() { 0.0 } else { req(e, "Hk horizontal (kN)", p.Hk, z, None, false) };
    let mut opc = |nome: &str, v: Option<f64>, min: f64, max: Option<f64>, excl: bool| v.map(|_| req(e, nome, v, Some(min), max, excl));
    let mu = opc("μ de atrito na base", p.mu, 0.0, um, true);
    let phiArr = opc("Ø do arranque do pilar (mm)", p.phiArranque, 5.0, Some(40.0), false);
    let majoracao = opc("Majoração da σadm (fração)", p.majoracao, 0.0, Some(0.30), false).unwrap_or(0.0);
    let Amanual = opc("A da sapata (cm)", p.A, 0.0, None, true);
    let Bmanual = opc("B da sapata (cm)", p.B, 0.0, None, true);
    let hmanual = opc("h da sapata (cm)", p.h, 0.0, None, true);
    let h0manual = opc("h0 de borda (cm)", p.h0, 0.0, None, true);
    let caa_dada = match &p.caa { None | Some(Value::Null) => false, Some(Value::String(s)) => !s.is_empty(), _ => true };
    let caa = if caa_dada { N::caa_num(p.caa.as_ref().unwrap()) } else { None };
    if caa_dada && caa.is_none() { e.push("Classe de agressividade: use de 1 a 4.".into()); }
    if !erros.is_empty() { return Err(Erro { erro: erros[0].clone(), erros }); }
    let (Nk, MA, MB) = (Ng + Nq, MAg + MAq, MBg + MBq);

    if fatPP == 1.0 { avisos.push("Fator de peso próprio igual a 1,00: o peso da sapata e do solo sobre ela precisa já estar incluído em Nk (NBR 6122:2022, 5.6 pede considerar o peso ou no mínimo 5% da carga vertical permanente).".into()); }
    let Ntot = Nk * fatPP;
    let limSolo = sigAdm * (1.0 + majoracao);
    if majoracao > 0.0 {
        avisos.push(format!("σadm majorada em {}%. A NBR 6122:2022, 6.3.2 só admite até 15% com vento como ação variável principal e fator de segurança global de pelo menos 1,6, e até 30% apenas em galpões, torres, reservatórios elevados, silos, torres eólicas e de telecomunicações e tanques.", br(majoracao * 100.0, 0)));
        if !truthy(&p.confirmaMajoracao) { pendencias.push("Majoração da σadm sem confirmação da condição do item 6.3.2 da NBR 6122:2022.".into()); }
    }

    // Pré-dimensionamento com balanços iguais; com momento cresce de 5 em 5 cm até a base ficar comprimida e σmáx caber
    let A_nec_cm2 = (Ntot / sigAdm) * 1e4;
    let diff = ap - bp;
    let B_sug0 = (-diff + (diff * diff + 4.0 * A_nec_cm2).sqrt()) / 2.0;
    let mut A_sug = jmax(60.0, arred5(B_sug0 + diff));
    let mut B_sug = jmax(60.0, arred5(B_sug0));
    let tensoes = |A: f64, B: f64| {
        let t = crate::nucleo::tensao_solo(Ntot, A / 100.0, B / 100.0, MA.abs() / Ntot, MB.abs() / Ntot);
        (t.sigMed, t.sigMax, t.sigMin, t.eA, t.eB, t.k)
    };
    if Amanual.is_none() && Bmanual.is_none() {
        for passo in 0..200 {
            let t = tensoes(A_sug, B_sug);
            if t.1 <= limSolo + 1e-9 && t.5 <= 1.0 + 1e-9 { break; }
            if MA.abs() >= MB.abs() { A_sug += 5.0; if passo % 2 == 1 { B_sug += 5.0; } } else { B_sug += 5.0; if passo % 2 == 1 { A_sug += 5.0; } }
        }
    }
    let (A, B) = (Amanual.unwrap_or(A_sug), Bmanual.unwrap_or(B_sug));
    if A < ap || B < bp { return Err(erro1("A sapata deve ser maior ou igual ao pilar (A ≥ ap e B ≥ bp).")); }
    if jmax(A, B) > LADO_MAX { return Err(erro1("A sapata passaria de 30 m de lado: confira a carga, a tensão admissível do solo e as medidas, em cm.")); }
    let dimMinOk = A >= 60.0 - 1e-9 && B >= 60.0 - 1e-9;
    if !dimMinOk { avisos.push("Dimensão em planta menor que 60 cm reprova pela NBR 6122:2022, 7.7.1.".into()); }

    let hMinRig = jmax((A - ap) / 3.0, (B - bp) / 3.0);
    let h = hmanual.unwrap_or_else(|| jmax(30.0, arred5(jmax(hMinRig, 25.0))));
    if h > LADO_MAX { return Err(erro1("A altura da sapata passa de 30 m: confira a medida, em cm.")); }
    if h <= dl { return Err(erro1("A altura h deve ser maior que d'.")); }
    let rigida = h >= hMinRig - 1e-9;
    if !rigida { avisos.push(format!("Altura h = {} cm menor que (L menos ap)/3 = {} cm: fora do critério de sapata rígida (NBR 6118:2026, 22.6.1). As armaduras abaixo seguem o modelo de bielas só como referência, sem valer para sapata flexível.", br(h, 0), br(hMinRig, 1))); }
    let h0 = h0manual.unwrap_or_else(|| jmax(15.0, arred5(h / 3.0)));
    if h0 > h { return Err(erro1("h0 de borda não pode ser maior que h.")); }
    let h0Min = jmax(15.0, h / 3.0);
    let h0Ok = h0 >= h0Min - 1e-9;
    if !h0Ok { avisos.push(format!("Altura de borda h0 = {} cm menor que o mínimo adotado de {} cm (máx. entre 15 cm e h/3, critério declarado do programa).", br(h0, 1), br(h0Min, 1))); }

    let (sigMed, sigMax, sigMin, eA, eB, k) = tensoes(A, B);
    let semDescol = k <= 1.0 + 1e-9;
    if !semDescol { avisos.push("Há descolamento na base (eA/A mais eB/B maior que 1/6, σmín negativa na distribuição linear). O programa exige a base toda comprimida, critério mais restritivo que o mínimo de área comprimida da NBR 6122:2022, 7.6.2. Aumente as dimensões em planta.".into()); }
    let okSolo = sigMax <= limSolo + 1e-9 && semDescol;
    if sigMax > limSolo + 1e-9 { avisos.push(format!("σmáx = {} kPa excede o limite de {} kPa. Aumente A e B. As armaduras abaixo valem só para a geometria informada.", br(sigMax, 1), br(limSolo, 1))); }

    // Deslizamento: triagem por atrito, só com a carga permanente
    let (mut fsDesl, mut okDesl) = (None, true);
    if Hk > 0.0 {
        match mu {
            None => { pendencias.push("Hk maior que zero sem μ de atrito na base: deslizamento não verificado.".into()); okDesl = false; }
            Some(m) => {
                let fs = m * Ng * fatPP / Hk;
                fsDesl = Some(fs); okDesl = fs >= 1.5 - 1e-9;
                if !okDesl { avisos.push(format!("Fator de segurança de deslizamento por atrito = {}, menor que 1,50 (critério declarado do programa, só com a carga permanente e sem empuxo passivo).", br(fs, 2))); }
            }
        }
    }
    if Nq > 0.0 && (MA != 0.0 || MB != 0.0) && okSolo {
        let Nper = Ng * fatPP;
        if 6.0 * MA.abs() / Nper / (A / 100.0) + 6.0 * MB.abs() / Nper / (B / 100.0) > 1.0 + 1e-9 {
            avisos.push("Se a carga normal variável faltar com os momentos atuando, a base descola: confira a combinação com Ngk e os momentos totais.".into());
        }
    }

    let (Nd, MAd, MBd) = (gg * Ng + gq * Nq, gg * MAg + gq * MAq, gg * MBg + gq * MBq);
    let d = h - dl;
    let (fcd, fyd) = (fck / gc, fyk / gs);
    let av2 = 1.0 - fck / 250.0;
    let tauRd2 = 0.27 * av2 * fcd;
    let u0 = 2.0 * (ap + bp);
    let anc = |phi: f64, razao: f64| N::ancoragem(phi, fck, fyk, gc, gs, "boa", Some(1.0), Some(razao));
    let anc0 = anc(10.0, 1.0);
    let (eAd, eBd) = (MAd.abs() / Nd * 100.0, MBd.abs() / Nd * 100.0);
    let (fMomA, fMomB) = (fator_momento(eAd, A, ap), fator_momento(eBd, B, bp));
    if MA.abs() > 1e-9 || MB.abs() > 1e-9 {
        avisos.push(format!("Com momento, a tração da armadura vem do equilíbrio da metade mais carregada da base, com reação trapezoidal: vezes {} na direção A e vezes {} na direção B em relação à carga centrada, com e igual a Md/Nd.", br(fMomA, 2), br(fMomB, 2)));
    }
    let rhoMin = N::rho_min_tab(fck);
    let rmin = rhoMin / 100.0;
    let (AsA_min, AsB_min) = (rmin * B * h, rmin * A * h);
    let fyd_kNcm2 = fyd / 10.0;

    // Segunda camada: as barras da direção B apoiam sobre as de A; repete até a bitola estabilizar
    let (mut phiA, mut phiB) = (12.5, 12.5);
    let mut calc: Option<Calc> = None;
    for _ in 0..6 {
        let (dA, dB) = (d, d - (phiA + phiB) / 20.0);
        if dB <= 0.0 { return Err(erro1("Altura útil da segunda camada nula ou negativa: aumente h ou reduza d'.")); }
        let TA = Nd * (A - ap) / (8.0 * dA) * fMomA;
        let TB = Nd * (B - bp) / (8.0 * dB) * fMomB;
        let (AsA_calc, AsB_calc) = (TA / fyd_kNcm2, TB / fyd_kNcm2);
        let (AsA, AsB) = (jmax(AsA_calc, AsA_min), jmax(AsB_calc, AsB_min));
        let opA = opcoes(AsA, AsA_calc, B, A - ap, dl, &anc);
        let opB = opcoes(AsB, AsB_calc, A, B - bp, dl, &anc);
        let (escA, escB) = (escolher(&opA), escolher(&opB));
        let (fa, fb) = (escA.phi, escB.phi);
        calc = Some(Calc { dA, dB, TA, TB, AsA_calc, AsB_calc, AsA, AsB, opA, opB, escA, escB });
        if fa == phiA && fb == phiB { break; }
        phiA = fa; phiB = fb;
    }
    let c = calc.unwrap();
    let tauSd = (Nd * 10.0) / (u0 * jmin(c.dA, c.dB));
    let okBiela = tauSd <= tauRd2 + 1e-9;
    if !okBiela { avisos.push(format!("Tensão diagonal junto ao pilar τSd = {} MPa maior que τRd2 = {} MPa. Aumente h ou fck.", br(tauSd, 2), br(tauRd2, 2))); }
    let (detOkA, detOkB) = (c.escA.ok, c.escB.ok);
    for (dir, o) in [("A", &c.escA), ("B", &c.escB)] {
        if !o.ok { avisos.push(format!("Detalhamento da direção {dir} sem arranjo executável pelos critérios declarados (espaçamento entre 7 e 20 cm e ancoragem reta sem aproveitar o gancho). Melhor opção: {} Ø{} c/{} cm, lb,nec = {} cm contra {} cm disponíveis.", o.n, br(o.phi, 1), br(o.s, 1), br(o.lbnec, 1), br(o.ldisp, 1))); }
    }
    if c.escA.fend || c.escB.fend { pendencias.push("Barra Ø25 escolhida: verificar o fendilhamento no plano horizontal (NBR 6118:2026, 22.6.4.1.1), fora do cálculo automático.".into()); }
    let cobMin = jmin(c.escA.cob, c.escB.cob);
    let cnom = caa.map_or(4.0, |n| N::cobrimento("solo", &Value::from(n), false)["cnom"].as_f64().unwrap_or(f64::NAN) / 10.0);
    if cobMin < cnom - 1e-9 { pendencias.push(format!("Cobrimento nominal estimado de {} cm (d' menos o raio da barra), abaixo de {} cm: conferir a classe de agressividade e o cobrimento mínimo do elemento em contato com o solo.", br(cobMin, 1), br(cnom, 1))); }
    let (AsMaxA, AsMaxB) = (0.04 * B * h, 0.04 * A * h);
    let okAsMax = c.AsA <= AsMaxA + 1e-9 && c.AsB <= AsMaxB + 1e-9;
    if !okAsMax { avisos.push("Armadura necessária acima de 4% da seção (critério declarado por analogia ao limite de armadura longitudinal): aumente a sapata.".into()); }

    let mut arranque = None;
    match phiArr {
        None => pendencias.push("Arranque do pilar não verificado: informe a bitola do arranque para a triagem de ancoragem na altura da sapata (NBR 6118:2026, 22.6.4.1.2).".into()),
        Some(phi) => {
            let (lb, disp) = (anc(phi, 1.0).lb, h - dl);
            let ok = lb <= disp + 1e-9;
            if !ok { pendencias.push(format!("Triagem do arranque: lb integral de tração do Ø{} é {} cm, maior que a altura disponível de {} cm. A triagem é conservadora (sem gancho, sem redução pela tensão real da barra e sem distinguir tração de compressão): confira o arranque pelo projeto do pilar ou aumente h.", br(phi, 1), br(lb, 1), br(disp, 1))); }
            arranque = Some(Arranque { phi, lb, disp, ok });
        }
    }

    let quant = |o: &Opcao, comp: f64| {
        let reto = jmax(comp - 2.0 * o.cob, 0.0);
        let gancho = 8.0 * o.phi / 10.0;
        let compUnit = reto + 2.0 * gancho;
        let pesoUnit = o.ab * compUnit * 0.00785;
        Quant { n: o.n, phi: o.phi, s: o.s, Asef: o.Asef, reto, gancho, compUnit, pesoUnit, pesoTotal: pesoUnit * o.n }
    };
    let (quantA, quantB) = (quant(&c.escA, A), quant(&c.escB, B));
    let pesoAco = quantA.pesoTotal + quantB.pesoTotal;
    let volConc = (A * B * h0 + (h - h0) / 3.0 * (A * B + ap * bp + (A * B * ap * bp).sqrt())) / 1e6;
    let volLastro = ((A + 10.0) * (B + 10.0) * 5.0) / 1e6;

    let vf = |nome, item, valor, limite, unid, ok, tipo| Verif { nome, item, valor, limite, unid, ok, tipo, pendente: None };
    let mut verifs = vec![
        vf("Tensão máxima no solo", "NBR 6122:2022, 6.3", sigMax, limSolo, "kPa", sigMax <= limSolo + 1e-9, "max"),
        vf("Base toda comprimida (núcleo central)", "NBR 6122:2022, 7.6.2, critério do programa", sigMin, 0.0, "kPa", semDescol, "min"),
        vf("Dimensão mínima em planta", "NBR 6122:2022, 7.7.1", jmin(A, B), 60.0, "cm", dimMinOk, "min"),
        vf("Critério de sapata rígida", "NBR 6118:2026, 22.6.1", h, hMinRig, "cm", rigida, "min"),
        vf("Altura de borda h0", "critério declarado do programa", h0, h0Min, "cm", h0Ok, "min"),
        vf("Compressão diagonal junto ao pilar", "NBR 6118:2026, 22.6.2.2 e 19.5.3.1", tauSd, tauRd2, "MPa", okBiela, "max"),
        vf("Detalhamento direção A (espaçamento e ancoragem)", "NBR 6118:2026, 9.4.2 e 22.6.4.1.1", c.escA.lbnec, c.escA.ldisp, "cm", detOkA, "max"),
        vf("Detalhamento direção B (espaçamento e ancoragem)", "NBR 6118:2026, 9.4.2 e 22.6.4.1.1", c.escB.lbnec, c.escB.ldisp, "cm", detOkB, "max"),
        vf("Armadura máxima de 4% da seção", "critério declarado por analogia", jmax(c.AsA / AsMaxA, c.AsB / AsMaxB) * 100.0, 100.0, "%", okAsMax, "max"),
    ];
    if Hk > 0.0 { verifs.push(Verif { pendente: Some(mu.is_none()), ..vf("Deslizamento por atrito (fator de segurança)", "triagem declarada do programa", fsDesl.unwrap_or(0.0), 1.5, "-", okDesl && mu.is_some(), "min") }); }
    if let Some(a) = &arranque { verifs.push(Verif { pendente: Some(!a.ok), ..vf("Arranque do pilar (triagem lb integral)", "NBR 6118:2026, 22.6.4.1.2", a.lb, a.disp, "cm", a.ok, "max") }); }
    let ok = !verifs.iter().any(|v| !v.ok && v.pendente != Some(true));
    let status = if !ok { "Revisar" } else if !pendencias.is_empty() { "Pendente" } else { "Atende" };

    Ok(Dimensionamento {
        ap, bp, A, B, A_sug, B_sug, h, h0, h0Min, d, dA: c.dA, dB: c.dB, hMinRig, rigida, dimMinOk, h0Ok,
        Nk, Ng, Nq, gg, gq, Ntot, Nd, MAd, MBd, MA, MB, cobMin, cnom, Hk, mu, fsDesl,
        sigAdm, majoracao, limSolo, sigMed, sigMax, sigMin, eA, eB, semDescol, okSolo, tauSd, tauRd2, okBiela,
        TA: c.TA, TB: c.TB, AsA_calc: c.AsA_calc, AsB_calc: c.AsB_calc, AsA_min, AsB_min, AsA: c.AsA, AsB: c.AsB,
        opA: c.opA, opB: c.opB, escA: c.escA, escB: c.escB, detOkA, detOkB, eAd, eBd, fMomA, fMomB, fbd: anc0.fbd, eta1: anc0.eta1, rhoMin,
        arranque, quantA, quantB, pesoAco, pesoAcoPerdas: pesoAco * 1.10, volConc, volLastro, verifs, ok, status, avisos, pendencias,
    })
}
