//! Verificações locais da viga: furos na alma e viga alavanca. São as funções `furos`, `vierendeel` e `alavanca`
//! do motor de vigas.
use super::*;

pub(super) fn altura_furo(f: &Furo) -> f64 { if f.tipo == "circ" { f.b } else { f.h } }
fn r1(a: &Arr, q: f64) -> f64 { q * area(a.phi) }
fn alto(a: &Arr) -> f64 { a.y1 + (a.camadas.len() as f64 - 1.0) * (a.phi / 10.0 + a.av) + a.phi / 20.0 }
fn cm(x: f64) -> String { to_fixed((x * 10.0 - 1e-6).ceil() / 10.0, 1).replace('.', ",").replacen(",0", "", 1) }

pub(super) struct Est { pub phi: f64, pub s: f64, pub n: f64, pub As: f64 }
pub(super) struct Banzo { pub h: f64, pub tem: f64, pub Nmax: f64, pub Nmin: f64, pub V: f64, pub M: f64, pub lambda: f64, pub uso: f64, pub arr: Option<Arr>, pub extra: f64, pub comp: Option<f64>, pub VRd2: Option<f64>, pub req: Option<f64>, pub est: Option<Est> }
pub(super) struct Quadro { pub z: f64, pub uso: f64, pub falha: Option<String>, pub sup: Banzo, pub inf: Banzo, pub AsCost: f64, pub cost: Option<(f64, f64)> }
pub(super) struct FuroR { pub n: usize, pub tipo: String, pub x: f64, pub b: f64, pub h: f64, pub y: f64, pub hi: f64, pub hs: f64, pub dist: f64, pub folga: f64, pub tracao: bool, pub V: f64, pub Mmax: f64, pub Mmin: f64, pub minInf: f64, pub minSup: f64,
    pub dispensa: bool, pub uso: f64, pub estado: &'static str, pub motivo: String, pub quadro: Option<Quadro> }
pub(super) struct AlavR { pub no: usize, pub viz: usize, pub e: f64, pub F: f64, pub R: f64, pub sig: f64, pub sadm: f64, pub A: f64, pub B: f64, pub passa: f64, pub fora: bool, pub alivio: f64, pub fno: f64, pub sno: f64, pub As: f64, pub tir: Option<(f64, bool)>, pub cost: Option<Costura>, pub Rs: f64, pub lb: f64, pub nec: f64, pub disp: f64 }

/// Costura do consolo: estribos horizontais (n, bitola, espaçamento) e o comprimento de cada perna, em cm.
pub(super) struct Costura { pub req: f64, pub n: f64, pub phi: f64, pub s: f64, pub As: f64, pub comp: f64 }

/// Tirante do balanço curto da alavanca (a ≤ d), em cm², e se o consolo é muito curto (a < 0,5d).
pub(super) fn tirante(p: &Projeto, m: &Mat, i: usize, d: f64) -> Option<(f64, bool)> {
    let v = &p.vaos[i]; let al = v.alav.as_ref()?; let a = if al.esq { v.L - x_divisa(v) } else { x_divisa(v) }; let F = p.comb.gg * al.g + p.comb.gq * al.q;
    if a * 100.0 > d { return None; }
    let mc = a * 100.0 < 0.5 * d;
    Some((jmax(0.1 + a * 100.0 / d, if mc { 0.8 / 1.4 } else { 0.0 }) * F / m.fyd, mc))
}
fn costura(p: &Projeto, m: &Mat, i: usize, t: (f64, bool), As: f64, d: f64) -> Costura {
    let alt = 2.0 * d / 3.0; let smax = jmin(20.0, d / 5.0); let req = (if t.1 { 0.5 } else { 0.4 }) * jmax(t.0, As);
    for phi in [6.3, 8.0, 10.0, 12.5] {
        let q = jmax((req / (2.0 * area(phi)) - 1e-6).ceil(), (alt / smax - 1e-6).ceil()); if alt / q < 5.0 { continue; }
        return Costura { req, n: q, phi, s: alt / q, As: 2.0 * q * area(phi), comp: p.vaos[i].L * 100.0 - p.cob + lb(m, phi, "ma") };
    }
    Costura { req, n: 0.0, phi: 0.0, s: 0.0, As: 0.0, comp: 0.0 }
}

/// O que as verificações locais leem do cálculo da viga, no vão `i`.
pub(super) struct Ctx<'a> {
    pub p: &'a Projeto, pub m: &'a Mat, pub E: &'a Esf, pub sec: &'a Sec, pub i: usize, pub vs: &'a [PtSec], pub inf: &'a Arr, pub porta: &'a Arr, pub corte: &'a CorteInf, pub cort: &'a Cort,
    /// barras de cima nos dois apoios do vão, com o corte delas
    pub sup: [Option<(&'a Arr, &'a CorteSup)>; 2], pub nor: Option<Normal>, pub tor: bool,
}

pub(super) fn furos(c: &Ctx) -> Vec<FuroR> {
    let (p, i) = (c.p, c.i); let v = &p.vaos[i]; let L = v.L * 100.0;
    let lf = v.furos.as_deref().unwrap_or(&[]);
    lf.iter().enumerate().map(|(z, f)| {
        let hf = altura_furo(f);
        let mut o = FuroR { n: z + 1, tipo: f.tipo.clone(), x: f.x, b: f.b, h: hf, y: f.y, hi: f.y - hf / 2.0, hs: v.h - f.y - hf / 2.0, dist: f64::INFINITY, folga: f64::INFINITY, tracao: true, V: 0.0, Mmax: 0.0, Mmin: 0.0, minInf: 0.0, minSup: 0.0,
            dispensa: false, uso: 0.0, estado: "ok", motivo: String::new(), quadro: None };
        let (xa, xb) = (f.x * 100.0 - f.b / 2.0, f.x * 100.0 + f.b / 2.0); let mut lista: Vec<(f64, String)> = vec![];
        if p.apoios[i].tipo != "livre" { o.dist = jmin(o.dist, xa - p.apoios[i].larg / 2.0); }
        if p.apoios[i + 1].tipo != "livre" { o.dist = jmin(o.dist, L - xb - p.apoios[i + 1].larg / 2.0); }
        for (k, g) in lf.iter().enumerate() { if k != z { o.folga = jmin(o.folga, jmax(g.x * 100.0 - g.b / 2.0 - xb, xa - g.x * 100.0 - g.b / 2.0)); } }
        let mut viu = false;
        for (k, q) in c.E.elu[i].iter().enumerate() {
            if q.x * 100.0 < xa - 1e-6 || q.x * 100.0 > xb + 1e-6 { continue; }
            o.V = jmax(jmax(o.V, q.Vmax.abs()), q.Vmin.abs());
            if q.Mmax > 0.05 && o.hs < c.vs[k].fp.as_ref().unwrap().x { o.tracao = false; }
            if q.Mmin < -0.05 && o.hi < c.vs[k].fn_.as_ref().unwrap().x { o.tracao = false; }
            if (q.x - f.x).abs() < 1e-9 { if viu { o.Mmax = jmax(o.Mmax, q.Mmax); o.Mmin = jmin(o.Mmin, q.Mmin); } else { o.Mmax = q.Mmax; o.Mmin = q.Mmin; viu = true; } }
        }
        let face = jmax(5.0, 2.0 * p.cob); let bi = alto(c.inf); let mut bs = alto(c.porta); let mut Ai = r1(c.inf, c.corte.corridas); let mut As = c.porta.As; let mut cs = c.porta.cg;
        let lbi = lb(c.m, c.inf.phi, "boa");
        if let (Some(x0), Some(x1)) = (c.corte.x0, c.corte.x1) { if c.corte.cortadas > 0.0 && x0 * 100.0 <= xa - lbi && x1 * 100.0 >= xb + lbi { Ai += r1(c.inf, c.corte.cortadas); } }
        for (e, s) in c.sup.iter().enumerate() {
            let Some((s, ct)) = s else { continue };
            let (perto, longe) = if e == 0 { (xa, xb) } else { (L - xb, L - xa) }; let mut a = 0.0;
            let vai = |l: (f64, f64)| (if e == 0 { l.1 } else { l.0 }) * 100.0;
            if vai(ct.L1) > perto { bs = jmax(bs, alto(s)); }
            if vai(ct.L1) >= longe + ct.lb { a += r1(s, ct.longas); }
            if let Some(l2) = ct.L2 { if vai(l2) >= longe + ct.lb { a += r1(s, ct.curtas); } }
            if a > As { As = a; cs = s.cg; }
        }
        o.minInf = jmax(face, bi + p.cob); o.minSup = jmax(face, bs + p.cob);
        if o.hi < o.minInf - 1e-6 { lista.push((o.minInf / jmax(0.1, o.hi), format!("deixe pelo menos {} cm de concreto embaixo do furo", cm(o.minInf)))); }
        if o.hs < o.minSup - 1e-6 { lista.push((o.minSup / jmax(0.1, o.hs), format!("deixe pelo menos {} cm de concreto em cima do furo", cm(o.minSup)))); }
        o.dispensa = lista.is_empty() && o.tracao && o.dist >= 2.0 * v.h - 1e-6 && jmax(f.b, hf) <= jmin(if f.tipo == "circ" { 12.5 } else { 12.0 }, v.h / 3.0) + 1e-6 && o.folga >= 2.0 * v.h - 1e-6;
        if o.dispensa { o.motivo = "dispensado de verificação".into(); return o; }
        if hf > v.h / 3.0 + 1e-6 { lista.push((3.0 * hf / v.h, "altura maior que h/3".into())); }
        if o.dist < 2.0 * v.h - 1e-6 { lista.push((2.0 * v.h / jmax(0.1, o.dist), "a menos de 2h da face do apoio".into())); }
        if o.folga < v.h - 1e-6 { lista.push((v.h / jmax(0.1, o.folga), "a menos de h do furo vizinho".into())); }
        if c.tor { lista.push((1.01, "furo deste tamanho em vão com torção não é calculado".into())); }
        if !lista.is_empty() { let mut b = &lista[0]; for x in &lista { if x.0 > b.0 { b = x; } } o.uso = jmin(9.99, b.0); o.motivo = b.1.clone(); o.estado = "falha"; return o; }
        let q = vierendeel(c, &o, Ai, As, c.inf.cg, cs);
        o.uso = q.uso; o.estado = if q.uso > 1.0005 { "falha" } else { "atencao" };
        o.motivo = match &q.falha { Some(t) if !t.is_empty() => t.clone(), _ => "reforço calculado como quadro; confirme com bielas e tirantes".into() };
        o.quadro = Some(q);
        o
    }).collect()
}

struct Hip { N: f64, comp: bool, V: f64, M: f64 }
fn reprova(uso_q: &mut f64, falha: &mut Option<String>, uso: f64, txt: String) {
    if uso > *uso_q { *uso_q = jmin(9.99, uso); }
    if uso > 1.0005 && falha.as_deref().unwrap_or("").is_empty() { *falha = Some(txt); }
}

fn vierendeel(c: &Ctx, o: &FuroR, Ai: f64, As: f64, ci: f64, cs: f64) -> Quadro {
    let (p, m) = (c.p, c.m); let v = &p.vaos[c.i]; let z = o.h + (o.hs + o.hi) / 2.0; let ys = c.sec.yg - o.hs / 2.0; let yi = z - ys;
    let ns = match &c.nor { Some(x) => vec![x.min, x.max], None => vec![0.0] }; let I = o.hs.powf(3.0) + o.hi.powf(3.0);
    let mut hip: Vec<(f64, f64)> = vec![];
    for N in ns { for M in [o.Mmax, o.Mmin] { let t = (M * 100.0 + N * yi) / z; hip.push((t, N - t)); } }
    let (mut uso, mut falha) = (0.0, None);
    let sup = banzo(c, o, &hip, I, o.hs, true, As, cs, "de cima", &mut uso, &mut falha);
    let inf = banzo(c, o, &hip, I, o.hi, false, Ai, ci, "de baixo", &mut uso, &mut falha);
    let AsCost = o.V / m.fywd; let mut cost = None;
    for phi in PHI_EST {
        if cost.is_some() || phi < c.cort.phi { continue; }
        let q = jmax(2.0, (AsCost / (c.cort.ramos * area(phi)) - 1e-6).ceil()); if (q - 1.0) * 5.0 > v.h / 2.0 { continue; }
        cost = Some((q, phi)); reprova(&mut uso, &mut falha, AsCost / (q * c.cort.ramos * area(phi)), String::new());
    }
    if cost.is_none() { reprova(&mut uso, &mut falha, 9.99, "a suspensão ao lado do furo não cabe em h/2".into()); }
    Quadro { z, uso, falha, sup, inf, AsCost, cost }
}

fn banzo(c: &Ctx, o: &FuroR, hip: &[(f64, f64)], I: f64, h: f64, em_cima: bool, tem: f64, cg_f: f64, rot: &str, uso_q: &mut f64, falha: &mut Option<String>) -> Banzo {
    let (p, m) = (c.p, c.m); let v = &p.vaos[c.i]; let fI = h.powf(3.0) / I;
    let l: Vec<Hip> = hip.iter().map(|q| {
        let N = if em_cima { q.0 } else { q.1 }; let comp = N >= -1e-9; let V = jmax(if comp { 0.8 } else { 0.2 }, fI) * o.V; let M = V * o.b / 200.0;
        Hip { N, comp, V, M: if comp { jmax(M, N * (1.5 + 0.03 * h) / 100.0) } else { M } }
    }).collect();
    let mut b = Banzo { h, tem, Nmax: maxv(&l.iter().map(|q| q.N).collect::<Vec<_>>()), Nmin: minv(&l.iter().map(|q| q.N).collect::<Vec<_>>()), V: maxv(&l.iter().map(|q| q.V).collect::<Vec<_>>()), M: maxv(&l.iter().map(|q| q.M).collect::<Vec<_>>()),
        lambda: 12f64.sqrt() * o.b / h, uso: 0.0, arr: None, extra: 0.0, comp: None, VRd2: None, req: None, est: None };
    let mut op: Vec<Arr> = vec![];
    for phi in [10.0, 12.5, 16.0, 20.0, 25.0] { for q in 2..=8 { if let Some(mut a) = arranjo(q as f64, phi, v.bw, p.cob, 8.0, p.dmax) { if a.camadas.len() == 1 && a.cg < h / 2.0 - 1.0 && 2.0 * a.As <= 0.08 * v.bw * h { a.nota = a.As + 0.12 * q as f64; op.push(a); } } } }
    op.sort_by(|a, b| a.nota.partial_cmp(&b.nota).unwrap_or(std::cmp::Ordering::Equal));
    let uso = |a: &Arr| -> f64 {
        let mut u: f64 = 0.0; let (fora, cf) = (jmax(a.As, tem), jmax(a.cg, cg_f));
        if cf >= h / 2.0 { return 9.99; }
        for q in &l {
            for t in [(fora, a.As, cf, a.cg), (a.As, fora, a.cg, cf)] {
                let inp = composta::Entrada { secao: "R".into(), fck: p.fck, fyk: p.fyk, gc: p.gc, gs: p.gs, gf: 1.0, esf: Some("d".into()), bw: v.bw, h, dl: t.3, dls: Some(t.2), N: q.N, M: jmax(q.M, 0.01), elem: Some("pilar".into()), diag: Some("ret".into()), ..Default::default() };
                u = jmax(u, match composta::verificar(&inp, t.0, t.1) { Ok(x) if x.MRd > 0.0 => jmin(9.99, x.Md / x.MRd), _ => 9.99 });
            }
        }
        u
    };
    for a in &op { let u = uso(a); if u <= 1.0 { b.arr = Some(a.clone()); b.uso = u; break; } }
    let Some(ar) = b.arr.clone() else { reprova(uso_q, falha, 9.99, format!("o banzo {rot} não resiste: use um furo menor ou uma viga mais alta")); return b };
    reprova(uso_q, falha, b.uso, String::new());
    b.extra = jmax(0.0, ((ar.As - tem) / area(ar.phi) - 1e-6).ceil()); if b.extra == 1.0 { b.extra = 2.0; }
    let d = h - jmax(ar.cg, cg_f); let zn = zona(v.h, if em_cima { v.h - ar.cg } else { h - ar.cg });
    b.comp = Some(arred5(o.b + 2.0 * lb(m, ar.phi, zn)));
    if b.Nmax > 0.0 { reprova(uso_q, falha, b.lambda / 35.0, format!("o banzo {rot} fica esbelto: use um furo mais curto")); }
    let (mut vrd2, mut req, mut smax) = (0.0, 0.0, 30.0);
    for q in &l {
        let k = cortante_secao(m, v.bw, d, q.V, p.modelo, p.theta);
        vrd2 = k.VRd2; req = jmax(jmax(req, k.min), (q.V - if q.comp { k.Vc } else { 0.0 }) / k.den); smax = jmin(smax, if q.V <= 0.67 * k.VRd2 { 0.6 * d } else { jmin(0.3 * d, 20.0) });
    }
    b.VRd2 = Some(vrd2); b.req = Some(req);
    reprova(uso_q, falha, b.V / vrd2, format!("a biela do banzo {rot} não resiste ao cortante"));
    for phi in [5.0, 6.3, 8.0] {
        if b.est.is_some() { break; }
        let s = (jmin(smax, 2.0 * area(phi) / req) + 1e-9).floor(); if s < 5.0 { continue; }
        b.est = Some(Est { phi, s, n: (o.b / s - 1e-6).ceil() + 1.0, As: 2.0 * area(phi) / s });
    }
    match &b.est { Some(e) => reprova(uso_q, falha, req / e.As, String::new()), None => reprova(uso_q, falha, 9.99, format!("os estribos do banzo {rot} não cabem")) }
    b
}

/// Viga alavanca: o balanço leva o pilar da divisa e P(no) é a sapata.
pub(super) fn alavanca(c: &Ctx) -> Option<AlavR> {
    let (p, m, E, i) = (c.p, c.m, c.E, c.i); let v = &p.vaos[i]; let a = v.alav.as_ref()?; let n = p.vaos.len();
    let (no, viz) = if a.esq { (i + 1, i + 2) } else { (i, i - 1) }; let q = &E.reacoes[no]; let s = c.sup[if a.esq { 1 } else { 0 }];
    let d = c.sec.h - s.map_or(c.porta.cg, |s| s.0.cg);
    let e = if a.esq { v.L - x_divisa(v) } else { x_divisa(v) }; let F = p.comb.gg * a.g + p.comb.gq * a.q;
    let R = 1.05 * q.Gk + q.Qkmax; let sig = R / (a.A * a.B / 1e4);
    let els: Vec<El> = p.vaos.iter().enumerate().map(|(k, w)| El { L: w.L, EI: E.EI[k], w: 0.0, P: if k == i { vec![PtP { x: x_divisa(v), P: a.g + a.q }] } else { vec![] }, M: vec![] }).collect();
    let nos: Vec<No> = p.apoios.iter().map(|w| vinculo(&w.tipo, p.kr)).collect();
    let sol = resolver_portico(&els, &nos)?;
    let alivio = -((if viz < n { sol.pontas[viz][0] } else { 0.0 }) + (if viz > 0 { sol.pontas[viz - 1][2] } else { 0.0 }));
    let tir = tirante(p, m, i, d); let As = s.map_or(0.0, |s| s.0.As); let cost = tir.map(|t| costura(p, m, i, t, As, d));
    let phi = s.map_or(c.porta.phi, |s| s.0.phi); let l0 = lb(m, phi, s.map_or("ma", |s| s.1.zona));
    let Rs = jmax(c.cort.al / c.cort.d * F, tir.map_or(0.0, |t| t.0 * m.fyd));
    let nec = jmax(jmax(jmax(0.7 * l0 * jmin(1.0, Rs / m.fyd / jmax(1e-9, As)), 0.3 * l0), phi), 10.0);
    Some(AlavR { no, viz, e, F, R, sig, sadm: a.sadm, A: a.A, B: a.B, passa: a.A / 2.0 - v.L * 100.0, fora: e * 100.0 > a.A / 2.0 + 1e-9, alivio, fno: 0.72 * m.av2 * m.fcd, sno: F / (a.ap * jmin(a.bp, v.bw)), As, tir, cost, Rs, lb: l0, nec, disp: a.ap - p.cob })
}

pub(super) fn furo_json(f: &FuroR) -> Value {
    let fin = |x: f64| if x.is_finite() { json!(x) } else { Value::Null };
    let bz = |b: &Banzo| json!({ "h": b.h, "tem": b.tem, "Nmax": b.Nmax, "Nmin": b.Nmin, "V": b.V, "M": b.M, "lambda": b.lambda, "uso": b.uso,
        "arr": b.arr.as_ref().map_or(Value::Null, |a| json!({ "n": a.n, "phi": a.phi, "As": a.As, "camadas": a.camadas, "cg": a.cg, "naoCabe": a.nao_cabe })), "extra": b.extra, "comp": b.comp, "VRd2": b.VRd2, "req": b.req,
        "est": b.est.as_ref().map_or(Value::Null, |e| json!({ "phi": e.phi, "s": e.s, "n": e.n })) });
    json!({ "n": f.n, "tipo": f.tipo, "x": f.x, "b": f.b, "h": f.h, "y": f.y, "hi": f.hi, "hs": f.hs, "dist": fin(f.dist), "folga": fin(f.folga), "tracao": f.tracao, "V": f.V, "Mmax": f.Mmax, "Mmin": f.Mmin, "minInf": f.minInf, "minSup": f.minSup,
        "dispensa": f.dispensa, "uso": f.uso, "estado": f.estado, "motivo": f.motivo,
        "quadro": f.quadro.as_ref().map_or(Value::Null, |q| json!({ "z": q.z, "sup": bz(&q.sup), "inf": bz(&q.inf), "AsCost": q.AsCost, "cost": q.cost.map_or(Value::Null, |k| json!({ "n": k.0, "phi": k.1 })) })) })
}
pub(super) fn alav_json(a: &AlavR) -> Value {
    json!({ "no": a.no, "viz": a.viz, "e": a.e, "F": a.F, "R": a.R, "sig": a.sig, "sadm": a.sadm, "A": a.A, "B": a.B, "passa": a.passa, "fora": a.fora, "alivio": a.alivio, "fno": a.fno, "sno": a.sno, "As": a.As, "tir": a.tir.map(|t| t.0), "muitoCurto": a.tir.is_some_and(|t| t.1),
        "cost": a.cost.as_ref().map(|c| json!({ "req": c.req, "n": c.n, "phi": c.phi, "s": c.s, "As": c.As, "comp": c.comp })), "Rs": a.Rs, "lb": a.lb, "nec": a.nec, "disp": a.disp })
}
