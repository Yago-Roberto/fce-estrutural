//! Conferência independente: cada resultado é refeito por outro caminho (equilíbrio, integração da seção, elementos finitos, fórmula fechada),
//! sem chamar nada dos motores além do cálculo que se confere. Os vetores de referência garantem que o programa não mudou; isto aqui garante
//! que a conta está certa. Os casos são sorteados, com sorteio fixo.
#![recursion_limit = "256"]
use serde_json::{json, Value};
use std::f64::consts::PI;

// ---------- apoio ----------
struct Sorte(u64);
impl Sorte {
    fn u(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
    fn de(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.u() }
    fn um<T: Copy>(&mut self, l: &[T]) -> T { l[(self.u() * l.len() as f64) as usize] }
}
fn chama(api: &str, a: Value) -> Value { fce_core::api::chamar(api, &[a]).unwrap() }
fn n(v: &Value, k: &str) -> f64 { let x = if k.starts_with('/') { v.pointer(k) } else { v.get(k) }; x.and_then(|x| x.as_f64()).unwrap_or_else(|| panic!("sem {k}")) }
#[track_caller]
fn perto(nome: &str, obtido: f64, esperado: f64, tol: f64, caso: &Value) {
    let e = (obtido - esperado).abs() / esperado.abs().max(1e-6);
    assert!(e <= tol, "{nome}: programa {obtido:.6}, conferência {esperado:.6} ({:.3} %)\n{caso}", e * 100.0);
}

/// Concreto pela NBR 6118:2026 (8.2.5, 8.2.10 e 17.2.2), escrito de novo aqui. Tensões em kN/cm², deformações em ‰.
struct Conc { fcd: f64, fctm: f64, etac: f64, alfac: f64, lambda: f64, ec2: f64, ecu: f64, n: f64 }
fn concreto(fck: f64, gc: f64) -> Conc {
    let alto = fck > 50.0;
    Conc {
        fcd: fck / gc / 10.0, fctm: if alto { 2.12 * (1.0 + 0.1 * (fck + 8.0)).ln() } else { 0.3 * fck.powf(2.0 / 3.0) } / 10.0,
        etac: if fck > 40.0 { (40.0 / fck).cbrt() } else { 1.0 },
        alfac: if alto { 0.85 * (1.0 - (fck - 50.0) / 200.0) } else { 0.85 }, lambda: if alto { 0.8 - (fck - 50.0) / 400.0 } else { 0.8 },
        ec2: if alto { 2.0 + 0.085 * (fck - 50.0).powf(0.53) } else { 2.0 }, ecu: if alto { 2.6 + 35.0 * ((90.0 - fck) / 100.0).powi(4) } else { 3.5 },
        n: if alto { 1.4 + 23.4 * ((90.0 - fck) / 100.0).powi(4) } else { 2.0 },
    }
}
const ES: f64 = 21000.0;
fn aco(eps: f64, fyd: f64) -> f64 { (eps / 1000.0 * ES).clamp(-fyd, fyd) }

/// Seção R ou T com a mesa em cima. Largura na altura y, medida da borda de cima.
#[derive(Clone, Copy)]
struct Sec { bw: f64, h: f64, bf: f64, hf: f64 }
impl Sec {
    fn b(&self, y: f64) -> f64 { if y < self.hf { self.bf } else { self.bw } }
    /// (área, momento estático em relação ao topo) da faixa de 0 a y.
    fn faixa(&self, y: f64) -> (f64, f64) {
        let a = y.min(self.hf); let r = (y - self.hf).max(0.0);
        (self.bf * a + self.bw * r, self.bf * a * a / 2.0 + self.bw * r * (self.hf + r / 2.0))
    }
    fn yg(&self) -> f64 { let (a, s) = self.faixa(self.h); s / a }
    fn inercia(&self) -> f64 {
        let (yg, hw) = (self.yg(), self.h - self.hf);
        self.bf * self.hf.powi(3) / 12.0 + self.bf * self.hf * (yg - self.hf / 2.0).powi(2) + self.bw * hw.powi(3) / 12.0 + self.bw * hw * (self.hf + hw / 2.0 - yg).powi(2)
    }
}
fn sorteia_secao(s: &mut Sorte) -> (Sec, &'static str) {
    let (bw, h) = (s.um(&[14.0, 20.0, 25.0, 40.0]), s.um(&[40.0, 50.0, 70.0, 100.0]));
    if s.u() < 0.5 { (Sec { bw, h, bf: bw, hf: 0.0 }, "R") } else { (Sec { bw, h, bf: bw + s.um(&[30.0, 60.0, 100.0]), hf: s.um(&[8.0, 10.0, 15.0]) }, "T") }
}

// ---------- flexão simples ----------
#[test]
fn flexao_simples_por_equilibrio() {
    let mut s = Sorte(11);
    let mut feitos = 0;
    for _ in 0..400 {
        let (sec, tipo) = sorteia_secao(&mut s);
        let fck = s.um(&[20.0, 25.0, 30.0, 40.0, 45.0, 50.0, 60.0, 80.0, 90.0]);
        let (dl, m) = (s.um(&[3.0, 4.0, 5.0]), s.de(5.0, 900.0));
        let e = json!({ "fck": fck, "fyk": 500.0, "gc": 1.4, "gs": 1.15, "gf": 1.4, "secao": tipo, "tipoM": "k", "modo": "dim", "As": 1.0, "Asl": 0.0,
            "bw": sec.bw, "h": sec.h, "dl": dl, "bf": if tipo == "T" { sec.bf } else { 0.0 }, "hf": sec.hf, "M": m, "delta": null });
        let r = chama("VigaFlexao.dimensionar", e.clone());
        if r["ok"] != json!(true) { continue; }
        feitos += 1;
        let (c, fyd, d) = (concreto(fck, 1.4), 50.0 / 1.15, sec.h - dl);
        // a flexão sai do programa: x, As e A's. O equilíbrio é refeito com integração do bloco retangular
        let (x, a, al) = (n(&r, "x"), n(&r, "/f/As"), n(&r, "/f/Asl"));
        let (ac, sc) = sec.faixa((c.lambda * x).min(sec.h));
        let sig = c.alfac * c.etac * c.fcd;
        let sl = aco(c.ecu * (x - dl) / x, fyd);
        let limite = if fck <= 50.0 { 0.45 } else { 0.35 };
        assert!(x / d <= limite + 1e-9, "x/d = {} passa do limite\n{e}", x / d);
        perto("N = 0", a * fyd, ac * sig + al * sl, 1e-6, &e);
        perto("M = Md", ac * sig * d - sc * sig + al * sl * (d - dl), 1.4 * m * 100.0, 1e-6, &e);
        if al > 0.0 { perto("armadura dupla só no limite", x / d, limite, 1e-6, &e); }
        // mínima (17.3.5.2.1): Md,mín = 0,8 W0 fctk,sup e nunca menos que 0,15 % da área
        let w0 = sec.inercia() / (sec.h - sec.yg());
        perto("Md,mín", n(&r, "MdMin"), 0.8 * w0 * 1.3 * c.fctm, 1e-6, &e);
        let (mut a0, mut a1) = (0.0, sec.h);
        for _ in 0..80 { let y = (a0 + a1) / 2.0; let (q, w) = sec.faixa(y); if (q * d - w) * sig < n(&r, "MdMin") { a0 = y } else { a1 = y } }
        let as_min = (sec.faixa(a0).0 * sig / fyd).max(0.0015 * sec.faixa(sec.h).0);
        perto("As,mín", n(&r, "AsMin"), as_min, 1e-4, &e);
    }
    assert!(feitos > 200, "{feitos}");
}

// ---------- flexão composta ----------
/// Esforços resistentes para o estado de deformação `t`: 0 a 1 com o aço de baixo em 10 ‰, 1 a 2 com o topo em εcu, 2 a 3 girando no pivô C.
fn resistente(sec: Sec, c: &Conc, fyd: f64, ys: f64, yl: f64, a: f64, al: f64, parabola: bool, t: f64) -> (f64, f64) {
    let (topo, k) = if t <= 1.0 { let e = -10.0 + t * (10.0 + c.ecu); (e, (e + 10.0) / ys) }
        else if t <= 2.0 { let eb = -10.0 + (t - 1.0) * (10.0 + c.ecu * (1.0 - ys / sec.h)); (c.ecu, (c.ecu - eb) / ys) }
        else { let yc = sec.h * (c.ecu - c.ec2) / c.ecu; let e = c.ecu + (t - 2.0) * (c.ec2 - c.ecu); (e, (e - c.ec2) / yc) };
    let eps = |y: f64| topo - k * y;
    // a redução de αc acima de C50 é só do bloco retangular
    let sig0 = if parabola { 0.85 } else { c.alfac } * c.etac * c.fcd;
    let yg = sec.yg();
    let (mut nn, mut mm) = (0.0, 0.0);
    let fatias = 2000;
    if parabola {
        for i in 0..fatias {
            let y = (i as f64 + 0.5) * sec.h / fatias as f64;
            let e = eps(y);
            let sg = if e <= 0.0 { 0.0 } else if e >= c.ec2 { sig0 } else { sig0 * (1.0 - (1.0 - e / c.ec2).powf(c.n)) };
            let f = sg * sec.b(y) * sec.h / fatias as f64;
            nn += f; mm += f * (yg - y);
        }
    } else if topo > 0.0 {
        let x = if k > 1e-12 { topo / k } else { f64::INFINITY };
        let (ar, st) = sec.faixa((c.lambda * x).min(sec.h));
        nn += ar * sig0; mm += (ar * yg - st) * sig0;
    }
    for (ar, y) in [(a, ys), (al, yl)] { let f = ar * aco(eps(y), fyd); nn += f; mm += f * (yg - y); }
    (nn, mm)
}

#[test]
fn flexao_composta_por_integracao() {
    let mut s = Sorte(23);
    let mut feitos = 0;
    for _ in 0..600 {
        let (sec, tipo) = sorteia_secao(&mut s);
        let fck = s.um(&[20.0, 30.0, 40.0, 50.0, 60.0, 90.0]);
        let (dl, dls) = (s.um(&[3.0, 4.0, 5.0]), s.um(&[3.0, 4.0, 6.0]));
        let area = sec.faixa(sec.h).0;
        let (nk, mk, par) = (area * s.de(-0.25, 1.3) * fck / 20.0 * 0.6, s.de(1.0, 0.0025 * area * sec.h / 10.0 * fck / 5.0), s.u() < 0.5);
        let e = json!({ "secao": tipo, "fck": fck, "fyk": 500.0, "gc": 1.4, "gs": 1.15, "gf": 1.4, "bw": sec.bw, "h": sec.h, "bf": sec.bf, "hf": sec.hf,
            "dl": dl, "dls": dls, "N": nk, "M": mk, "esf": "k", "elem": "pilar", "diag": if par { "par" } else { "ret" } });
        let r = chama("VigaComposta.dimensionar", e.clone());
        if r["ok"] != json!(true) { continue; }
        feitos += 1;
        let (c, fyd) = (concreto(fck, 1.4), 50.0 / 1.15);
        let f = |t: f64| resistente(sec, &c, fyd, sec.h - dls, dl, n(&r, "As"), n(&r, "Asl"), par, t);
        let nd = 1.4 * nk;
        let (mut a, mut b) = (0.0, 3.0);
        for _ in 0..60 { let t = (a + b) / 2.0; if f(t).0 < nd { a = t } else { b = t } }
        let (n1, mrd) = f((a + b) / 2.0);
        let md = 1.4 * mk * 100.0;
        // no bloco retangular o N dá um salto quando a linha neutra sai da peça: aí a comparação é pela folga
        if (n1 - nd).abs() > 1e-3 * nd.abs().max(1.0) { continue; }
        assert!(mrd >= md * (1.0 - 2e-3), "MRd = {mrd:.1} < Md = {md:.1}\n{e}");
        if r["folga"] == json!(false) { assert!(mrd <= md * 1.01 + 1.0, "sobra armadura: MRd = {mrd:.1}, Md = {md:.1}\n{e}"); }
    }
    assert!(feitos > 300, "{feitos}");
}

// ---------- força cortante ----------
#[test]
fn cortante_pelas_formulas_da_norma() {
    let mut s = Sorte(37);
    let mut feitos = 0;
    for _ in 0..400 {
        let (fck, bw, d) = (s.um(&[20.0, 25.0, 30.0, 50.0, 60.0, 90.0]), s.um(&[14.0, 20.0, 30.0]), s.de(30.0, 90.0));
        let (modelo, teta, alfa) = if s.u() < 0.5 { ("I", 45.0, s.um(&[90.0, 45.0, 60.0])) } else { ("II", s.de(30.0, 45.0), s.um(&[90.0, 60.0])) };
        let (v, q, lap, direto) = (s.de(20.0, 400.0), s.de(0.0, 60.0), s.um(&[14.0, 20.0, 40.0]), s.u() < 0.5);
        let e = json!({ "fck": fck, "fywk": 500.0, "gc": 1.4, "gs": 1.15, "gf": 1.4, "bw": bw, "d": d, "cob": 3.0, "V": v, "T": 0.0, "comoLaje": false,
            "apoio": if direto { "direto" } else { "indireto" }, "q": q, "lap": lap, "modelo": modelo, "theta": teta, "alpha": alfa, "nr": 2.0, "diam": [5.0, 6.3, 8.0] });
        let r = chama("VigaCisalhamento.projetar", e.clone());
        if r["ok"] != json!(true) { continue; }
        feitos += 1;
        let c = concreto(fck, 1.4);
        let (t, al) = (teta * PI / 180.0, alfa * PI / 180.0);
        let (cot, cota) = (1.0 / t.tan(), if alfa == 90.0 { 0.0 } else { 1.0 / al.tan() });
        let vsd = 1.4 * if direto { (v - q * (lap / 2.0 + d / 2.0) / 100.0).max(0.0) } else { v - q * lap / 200.0 };
        let vrd2 = if modelo == "I" { 0.27 * (1.0 - fck / 250.0) * c.fcd * bw * d } else { 0.54 * (1.0 - fck / 250.0) * c.fcd * bw * d * t.sin().powi(2) * (cota + cot) };
        let vc0 = 0.6 * 0.7 * c.fctm / 1.4 * bw * d;
        let vc = if modelo == "I" || vsd <= vc0 { vc0 } else { (vc0 * (vrd2 - vsd) / (vrd2 - vc0)).max(0.0) };
        let fywd = 50.0 / 1.15;
        let braco = if modelo == "I" { 0.9 * d * (al.sin() + al.cos()) } else { 0.9 * d * (cota + cot) * al.sin() };
        let min = 0.2 * 10.0 * c.fctm / 500.0 * bw * al.sin() * 100.0;
        perto("VRd2", n(&r, "VRd2"), vrd2, 1e-6, &e);
        perto("Vsd", n(&r, "Vsd"), vsd, 1e-6, &e);
        perto("Vc", n(&r, "Vc"), vc, 1e-6, &e);
        perto("Asw/s mínima", n(&r, "aswsMin"), min, 1e-6, &e);
        perto("Asw/s", n(&r, "asws"), min.max((vsd - vc).max(0.0) / braco / fywd * 100.0), 1e-6, &e);
        for o in r["opcoes"].as_array().unwrap().iter().filter(|o| o["ok"] == json!(true)) {
            let asw = 2.0 * PI * (n(o, "D") / 10.0).powi(2) / 4.0 / n(o, "s") * 100.0;
            assert!(asw >= n(&r, "asws") * (1.0 - 1e-6), "opção com menos aço que o pedido: {o}\n{e}");
        }
    }
    assert!(feitos > 300, "{feitos}");
}

/// Tubo de parede fina com a treliça espacial: cada parede leva o fluxo T/(2·Ae). A linha média passa pela barra de canto quando ela fica
/// mais para dentro do que a parede A/u.
#[test]
fn torcao_pela_trelica_espacial() {
    let mut s = Sorte(149);
    let (mut feitos, mut estreitas, mut atende) = (0, 0, 0);
    for _ in 0..400 {
        let (fck, bw, h, cob) = (s.um(&[25.0, 30.0, 40.0, 60.0]), s.um(&[14.0, 19.0, 25.0, 40.0]), s.de(35.0, 90.0), s.um(&[2.5, 3.0, 4.0]));
        let (modelo, teta) = if s.u() < 0.5 { ("I", 45.0) } else { ("II", s.de(30.0, 45.0)) };
        let e = json!({ "fck": fck, "fywk": 500.0, "gc": 1.4, "gs": 1.15, "gf": 1.4, "bw": bw, "d": h - 5.0, "h": h, "cob": cob, "V": 30.0, "T": s.de(1.0, 15.0), "comoLaje": false,
            "apoio": "indireto", "q": 0.0, "lap": 20.0, "modelo": modelo, "theta": teta, "alpha": 90.0, "nr": 2.0, "diam": [5.0, 6.3, 8.0] });
        let r = chama("VigaCisalhamento.projetar", e.clone());
        if r["ok"] != json!(true) { continue; }
        feitos += 1;
        let (t, c1, parede, td) = (&r["tor"], cob + 0.8 + 0.5f64, bw * h / (2.0 * bw + 2.0 * h), 1.4 * n(&e, "T") * 100.0);
        // recuo da linha média: meia parede, ou o eixo da barra se ela estiver mais para dentro
        let recuo = c1.max(parede / 2.0);
        if c1 > parede / 2.0 { estreitas += 1; }
        let (b, a) = (bw - 2.0 * recuo, h - 2.0 * recuo);
        let he = parede.min(b);
        let (fluxo, th, fywd) = (td / (2.0 * b * a), teta * PI / 180.0, 50.0 / 1.15);
        perto("Ae", n(t, "Ae"), a * b, 1e-6, &e);
        perto("estribo", n(t, "A90s"), fluxo * th.tan() / fywd * 100.0, 1e-6, &e);
        perto("longitudinal", n(t, "AslNec"), fluxo * 2.0 * (a + b) / th.tan() / fywd, 1e-6, &e);
        // compressão na diagonal: fluxo/(he·senθ·cosθ), com o limite 0,5·αv2·fcd
        let biela = fluxo / (he * th.sin() * th.cos());
        // opção aceita: o ramo leva a torção e a sua parte do cortante
        for o in r["opcoes"].as_array().unwrap().iter().filter(|o| o["ok"] == json!(true)) {
            atende += 1;
            let ramo = PI * (n(o, "D") / 10.0).powi(2) / 4.0 / n(o, "s") * 100.0;
            assert!(ramo >= (n(t, "A90s") + n(&r, "aswsReq") / 2.0) * (1.0 - 1e-6), "opção sem aço para V + T: {o}\n{e}");
        }
        perto("biela", td / 100.0 / n(t, "TRd2"), biela / (0.5 * (1.0 - fck / 250.0) * concreto(fck, 1.4).fcd), 1e-6, &e);
    }
    assert!(feitos > 300 && estreitas > 100 && atende > 100, "{feitos} {estreitas} {atende}");
}

// ---------- barras: elementos finitos ----------
/// Viga por elementos de barra (rigidez direta, matriz cheia). `x`: nós; `ei`, `q`: por elemento; `p`: força para baixo em cada nó; `preso`:
/// graus de liberdade presos (2k = flecha, 2k + 1 = giro). Devolve deslocamentos, reações e os esforços nas pontas de cada elemento.
fn barras(x: &[f64], ei: &[f64], q: &[f64], p: &[f64], preso: &[usize]) -> (Vec<f64>, Vec<f64>, Vec<[f64; 4]>) {
    let g = 2 * x.len();
    let (mut k, mut f) = (vec![vec![0.0; g]; g], vec![0.0; g]);
    let rig = |e: usize| { let l = x[e + 1] - x[e]; let c = ei[e] / l.powi(3); [[12.0 * c, 6.0 * c * l, -12.0 * c, 6.0 * c * l], [6.0 * c * l, 4.0 * c * l * l, -6.0 * c * l, 2.0 * c * l * l],
        [-12.0 * c, -6.0 * c * l, 12.0 * c, -6.0 * c * l], [6.0 * c * l, 2.0 * c * l * l, -6.0 * c * l, 4.0 * c * l * l]] };
    let fixo = |e: usize| { let l = x[e + 1] - x[e]; let w = q[e]; [w * l / 2.0, w * l * l / 12.0, w * l / 2.0, -w * l * l / 12.0] };
    for e in 0..x.len() - 1 {
        let (r, w) = (rig(e), fixo(e));
        for i in 0..4 { f[2 * e + i] += w[i]; for j in 0..4 { k[2 * e + i][2 * e + j] += r[i][j]; } }
    }
    for (i, v) in p.iter().enumerate() { f[2 * i] += v; }
    let (k0, f0) = (k.clone(), f.clone());
    for &i in preso { for j in 0..g { k[i][j] = 0.0; k[j][i] = 0.0; } k[i][i] = 1.0; f[i] = 0.0; }
    for i in 0..g {
        for l in i + 1..(i + 4).min(g) { let m = k[l][i] / k[i][i]; if m != 0.0 { for c in i..(i + 4).min(g) { k[l][c] -= m * k[i][c]; } f[l] -= m * f[i]; } }
    }
    let mut u = vec![0.0; g];
    for i in (0..g).rev() { u[i] = (f[i] - (i + 1..(i + 4).min(g)).map(|j| k[i][j] * u[j]).sum::<f64>()) / k[i][i]; }
    let reac = (0..g).map(|i| f0[i] - (0..g).map(|j| k0[i][j] * u[j]).sum::<f64>()).collect();
    let pontas = (0..x.len() - 1).map(|e| { let (r, w) = (rig(e), fixo(e)); let mut o = [0.0; 4]; for i in 0..4 { o[i] = (0..4).map(|j| r[i][j] * u[2 * e + j]).sum::<f64>() - w[i]; } o }).collect();
    (u, reac, pontas)
}

#[test]
fn viga_continua_por_elementos_finitos() {
    let mut s = Sorte(41);
    const M: usize = 20;
    for _ in 0..120 {
        let nv = 1 + (s.u() * 5.0) as usize;
        let (mut x, mut ei, mut q, mut p, mut vaos) = (vec![0.0], vec![], vec![], vec![0.0], vec![]);
        let fim = |s: &mut Sorte| s.um(&["apoio", "engaste", "balanco"]);
        let (esq, dir) = (fim(&mut s), fim(&mut s));
        if nv == 1 && esq == "engaste" && dir == "engaste" && s.u() < 0.5 { continue; }
        let bal = [(s.de(0.5, 2.0), s.de(0.0, 30.0), s.de(0.0, 40.0)), (s.de(0.5, 2.0), s.de(0.0, 30.0), s.de(0.0, 40.0))];
        let mut presos = vec![];
        if esq == "balanco" { let (l, w, f) = bal[0]; x.push(l); ei.push(1000.0); q.push(w); p[0] = f; p.push(0.0); }
        let ini = x.len() - 1;
        presos.push(2 * ini);
        if esq == "engaste" { presos.push(2 * ini + 1); }
        for _ in 0..nv {
            let (l, i) = (s.de(2.0, 8.0), s.um(&[1.0, 1.0, 0.5, 2.0]));
            let k0 = x.len() - 1;
            let x0 = x[k0];
            for k in 1..=M { x.push(x0 + l * k as f64 / M as f64); ei.push(1000.0 * i); q.push(0.0); p.push(0.0); }
            let (mut pp, mut qq) = (vec![], vec![]);
            for _ in 0..(s.u() * 3.0) as usize { let (v, k) = (s.de(5.0, 90.0), 1 + (s.u() * (M - 1) as f64) as usize); p[k0 + k] += v; pp.push(json!({ "P": v, "a": l * k as f64 / M as f64 })); }
            for _ in 0..1 + (s.u() * 2.0) as usize {
                let a = (s.u() * (M - 1) as f64) as usize; let b = a + 1 + (s.u() * (M - a) as f64) as usize; let w = s.de(2.0, 40.0);
                for e in a..b.min(M) { q[k0 + e] += w; }
                qq.push(json!({ "q": w, "a": l * a as f64 / M as f64, "c": l * (b.min(M) - a) as f64 / M as f64 }));
            }
            presos.push(2 * (x.len() - 1));
            vaos.push(json!({ "L": l, "I": i, "P": pp, "Q": qq }));
        }
        if dir == "engaste" { presos.push(2 * (x.len() - 1) + 1); }
        if dir == "balanco" { let (l, w, f) = bal[1]; x.push(x[x.len() - 1] + l); ei.push(1000.0); q.push(w); p.push(f); }
        let ponta = |t: &str, b: (f64, f64, f64)| if t == "balanco" { json!({ "tipo": t, "bal": { "L": b.0, "q": b.1, "P": b.2 } }) } else { json!({ "tipo": t }) };
        let e = json!({ "vaos": vaos, "esq": ponta(esq, bal[0]), "dir": ponta(dir, bal[1]), "adot": vec![Value::Null; nv + 1] });
        let r = chama("VigaContinua.analisar", e.clone());
        assert_eq!(r["ok"], json!(true), "{e}");
        let (_, reac, pontas) = barras(&x, &ei, &q, &p, &presos);
        let escala = q.iter().zip(x.windows(2)).map(|(w, d)| w * (d[1] - d[0])).sum::<f64>() + p.iter().sum::<f64>();
        for k in 0..=nv { let v = reac[2 * (ini + k * M)]; let o = n(&r["apoios"][k], "R"); assert!((o - v).abs() < 1e-5 * escala, "reação {k}: {o} e {v}\n{e}"); }
        for (k, v) in r["vaos"].as_array().unwrap().iter().enumerate() {
            let el = &pontas[ini + k * M..ini + (k + 1) * M];
            // momento positivo com tração embaixo: na ponta esquerda do elemento é −M, com o sinal do giro
            let m: Vec<f64> = el.iter().map(|o| o[1]).chain([-el[M - 1][3]]).collect();
            assert!((n(v, "Ml") - m[0]).abs() < 1e-5 * escala && (n(v, "Mr") - m[M]).abs() < 1e-5 * escala, "momentos do vão {k}: {} {} e {} {}\n{e}", n(v, "Ml"), n(v, "Mr"), m[0], m[M]);
            let maior = m.iter().cloned().fold(f64::MIN, f64::max);
            if v["Mmax"].is_object() { let o = n(v, "/Mmax/M"); assert!(o >= maior - 1e-5 * escala && o <= maior + 0.02 * escala, "Mmáx do vão {k}: {o} e {maior}\n{e}"); }
        }
    }
}

// ---------- flecha ----------
#[test]
fn flecha_por_branson_e_elementos_finitos() {
    let mut s = Sorte(53);
    for _ in 0..200 {
        let (sec, _) = sorteia_secao(&mut s);
        let (fck, ae, l): (f64, f64, f64) = (s.um(&[20.0, 25.0, 30.0, 40.0, 50.0]), s.um(&[1.2, 1.0, 0.9, 0.7]), s.de(3.0, 9.0));
        let (d, dl) = (sec.h - s.um(&[4.0, 5.0]), 4.0);
        let (a, al, t0) = (s.de(1.5, 20.0), if s.u() < 0.5 { 0.0 } else { s.de(0.5, 4.0) }, s.um(&[0.5, 1.0, 3.0]));
        const M: usize = 40;
        let (q, pv, k) = (s.de(3.0, 40.0), s.de(0.0, 60.0), 4 + (s.u() * 32.0) as usize);
        let e = json!({ "tipo": "vao", "L": l, "fck": fck, "alphaE": ae, "sec": { "bw": sec.bw, "h": sec.h, "d": d, "dl": dl, "As": a, "Asl": al, "bf": sec.bf, "hf": sec.hf },
            "P": [{ "P": pv, "a": l * k as f64 / M as f64 }], "Q": [{ "q": q, "a": 0.0, "c": l }], "MA": 0.0, "MB": 0.0, "ponderar": false, "AsNegA": null, "AsNegB": null,
            "t0": t0, "t": 70.0, "limiteN": 250.0, "limiteMm": 0.0 });
        let r = chama("VigaFlechas.viga", e.clone());
        assert_eq!(r["ok"], json!(true), "{e}");
        let eci = ae * 5600.0 * fck.sqrt() / 10.0; let ecs = eci * (0.8 + 0.2 * fck / 80.0).min(1.0); // kN/cm²
        let raz = ES / ecs;
        // estádio II: posição da linha neutra por bisseção do momento estático
        let est = |x: f64| { let (ar, st) = sec.faixa(x); ar * x - st + raz * al * (x - dl) - raz * a * (d - x) };
        let (mut a0, mut a1) = (0.0, d);
        for _ in 0..80 { let m = (a0 + a1) / 2.0; if est(m) < 0.0 { a0 = m } else { a1 = m } }
        let x = a0;
        let mut i2 = raz * a * (d - x).powi(2) + raz * al * (x - dl).powi(2);
        for i in 0..4000 { let y = (i as f64 + 0.5) * x / 4000.0; i2 += sec.b(y) * (x - y).powi(2) * x / 4000.0; }
        let ic = sec.inercia();
        let mr = if sec.hf > 0.0 { 1.2 } else { 1.5 } * concreto(fck, 1.4).fctm * ic / (sec.h - sec.yg());
        let xs: Vec<f64> = (0..=M).map(|i| 100.0 * l * i as f64 / M as f64).collect();
        let mut p = vec![0.0; M + 1]; p[k] = pv;
        let resolve = |ei: f64| barras(&xs, &[ei; M], &[q / 100.0; M], &p, &[0, 2 * M]);
        let m: Vec<f64> = resolve(1e8).2.iter().map(|o| o[1]).collect();
        let ma = n(&r, "Ma");
        let maior = m.iter().cloned().fold(0.0, f64::max);
        assert!(ma >= maior - 1e-6 * maior && ma <= maior * 1.01, "Ma: {ma} e {maior}\n{e}");
        let ei = if ma <= mr { ecs * ic } else { let c = (mr / ma).powi(3); (ecs * (c * ic + (1.0 - c) * i2)).min(ecs * ic) };
        perto("EI", n(&r, "EI"), ei, 2e-3, &e);
        let w = resolve(ei).0.iter().step_by(2).cloned().fold(0.0, f64::max) * 10.0;
        perto("flecha imediata", n(&r, "ai"), w, 4e-3, &e);
        let xi0 = 0.68 * 0.996f64.powf(t0) * t0.powf(0.32);
        perto("flecha total", n(&r, "at"), w * (1.0 + (2.0 - xi0) / (1.0 + 50.0 * al / (sec.bw * d))), 5e-3, &e);
    }
}

// ---------- punção ----------
#[test]
fn puncao_interna_pela_formula_fechada() {
    let mut s = Sorte(67);
    let mut feitos = 0;
    let k = |c: f64| { let t = [(0.5, 0.45), (1.0, 0.60), (2.0, 0.70), (3.0, 0.80)]; if c <= 0.5 { return 0.45; }
        if c >= 3.0 { return 0.80; }
        let i = t.iter().rposition(|p| p.0 <= c).unwrap(); t[i].1 + (t[i + 1].1 - t[i].1) * (c - t[i].0) / (t[i + 1].0 - t[i].0) };
    for _ in 0..300 {
        let (c1, c2, h, fck) = (s.um(&[20.0, 30.0, 40.0, 60.0]), s.um(&[20.0, 30.0, 40.0, 60.0]), s.um(&[16.0, 18.0, 20.0, 25.0, 30.0]), s.um(&[25.0, 30.0, 40.0, 50.0]));
        let (f, m1, m2, sx, sy) = (s.de(100.0, 600.0), s.de(0.0, 40.0), s.de(0.0, 40.0), s.um(&[8.0, 10.0, 12.0]), s.um(&[8.0, 10.0, 15.0]));
        let e = json!({ "pos": "interno", "forma": "R", "c1": c1, "c2": c2, "h": h, "c": 2.5, "fck": fck, "fyk": 500, "gc": 1.4, "gs": 1.15, "gf": 1.4, "Fk": f, "M1k": m1, "M2k": m2,
            "pk": 0, "phi": 12.5, "sx": sx, "sy": sy, "tipoArm": "stud", "phiC": 12.5 });
        let r = chama("VigaPun.dimensionar", e.clone());
        if r.get("C1").is_none() { continue; }
        feitos += 1;
        let d = h - 2.5 - 1.25;
        let u = 2.0 * (c1 + c2) + 4.0 * PI * d;
        let w = |a: f64, b: f64| a * a / 2.0 + a * b + 4.0 * b * d + 16.0 * d * d + 2.0 * PI * d * a;
        let (fd, m1d, m2d) = (1.4 * f, 140.0 * m1, 140.0 * m2);
        let tau = 10.0 * (fd / (u * d) + k(c1 / c2) * m1d / (w(c1, c2) * d) + k(c2 / c1) * m2d / (w(c2, c1) * d));
        perto("τSd em C′", n(&r, "/C1/tau"), tau, 1e-4, &e);
        let as1 = PI * 1.25f64.powi(2) / 4.0;
        let ro = ((as1 / sx / (h - 2.5 - 0.625)) * (as1 / sy / (h - 2.5 - 1.875))).sqrt().min(0.02);
        let ro2 = ((as1 / sx / d) * (as1 / sy / d)).sqrt().min(0.02);
        let rd1 = |ro: f64| 0.13 * (1.0 + (20.0 / d).sqrt()).min(2.0) * (100.0 * ro * fck).cbrt();
        let o = n(&r, "/res/tRd1");
        assert!((o - rd1(ro)).abs() < 0.01 * o || (o - rd1(ro2)).abs() < 0.01 * o, "τRd1: {o}, {} ou {}\n{e}", rd1(ro), rd1(ro2));
        perto("τSd em C", n(&r, "/C/tF"), 10.0 * fd / (2.0 * (c1 + c2) * d), 1e-6, &e);
        perto("τRd2", n(&r, "tRd2"), 0.27 * (1.0 - fck / 250.0) * fck / 1.4 * 1.2, 0.21, &e);
    }
    assert!(feitos > 150, "{feitos}");
}

// ---------- pilares: flexão oblíqua por fibras ----------
struct Fibras { cel: Vec<[f64; 3]>, vert: Vec<[f64; 2]>, aco: Vec<[f64; 3]> }
fn dentro(p: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut d = false;
    for i in 0..p.len() { let (a, b) = (p[i], p[(i + 1) % p.len()]); if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) { d = !d; } }
    d
}
impl Fibras {
    fn nova(v: &[[f64; 2]], aco: Vec<[f64; 3]>) -> Fibras {
        let lim = |k: usize| v.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[k]), a.1.max(p[k])));
        let ((x0, x1), (y0, y1)) = (lim(0), lim(1));
        const M: usize = 60;
        let (dx, dy) = ((x1 - x0) / M as f64, (y1 - y0) / M as f64);
        let mut cel = vec![];
        for i in 0..M { for j in 0..M { let (x, y) = (x0 + (i as f64 + 0.5) * dx, y0 + (j as f64 + 0.5) * dy); if dentro(v, x, y) { cel.push([x, y, dx * dy]); } } }
        Fibras { cel, vert: v.to_vec(), aco }
    }
    /// N, momento que comprime +y e momento que comprime +x, para a direção `th` e o estado `t` (o mesmo caminho da flexão composta).
    fn esforcos(&self, c: &Conc, fyd: f64, th: f64, t: f64) -> [f64; 3] {
        let (s, k) = (th.sin(), th.cos());
        let prof = |x: f64, y: f64| x * k + y * s;
        let topo = self.vert.iter().map(|p| prof(p[0], p[1])).fold(f64::MIN, f64::max);
        let h = topo - self.vert.iter().map(|p| prof(p[0], p[1])).fold(f64::MAX, f64::min);
        let ys = topo - self.aco.iter().map(|p| prof(p[0], p[1])).fold(f64::MAX, f64::min);
        let (et, kk) = if t <= 1.0 { let e = -10.0 + t * (10.0 + c.ecu); (e, (e + 10.0) / ys) }
            else if t <= 2.0 { let eb = -10.0 + (t - 1.0) * (10.0 + c.ecu * (1.0 - ys / h)); (c.ecu, (c.ecu - eb) / ys) }
            else { let yc = h * (c.ecu - c.ec2) / c.ecu; let e = c.ecu + (t - 2.0) * (c.ec2 - c.ecu); (e, (e - c.ec2) / yc) };
        let mut o = [0.0; 3];
        let mut soma = |f: f64, x: f64, y: f64| { o[0] += f; o[1] += f * y; o[2] += f * x; };
        for p in &self.cel {
            let e = et - kk * (topo - prof(p[0], p[1]));
            if e > 0.0 { soma(0.85 * c.etac * c.fcd * if e >= c.ec2 { 1.0 } else { 1.0 - (1.0 - e / c.ec2).powf(c.n) } * p[2], p[0], p[1]); }
        }
        for p in &self.aco { soma(p[2] * aco(et - kk * (topo - prof(p[0], p[1])), fyd), p[0], p[1]); }
        o
    }
    fn no_n(&self, c: &Conc, fyd: f64, nd: f64, th: f64) -> [f64; 3] {
        let (mut a, mut b) = (0.0, 3.0);
        for _ in 0..34 { let t = (a + b) / 2.0; if self.esforcos(c, fyd, th, t)[0] < nd { a = t } else { b = t } }
        self.esforcos(c, fyd, th, (a + b) / 2.0)
    }
    /// Momento resistente na direção (mx, my), com N = Nd.
    fn resistente(&self, c: &Conc, fyd: f64, nd: f64, mx: f64, my: f64) -> f64 {
        let alvo = mx.atan2(my);
        // o ângulo do momento cresce com o da linha neutra: procura o que alinha os dois
        let desvio = |th: f64| { let e = self.no_n(c, fyd, nd, th); let mut d = e[1].atan2(e[2]) - alvo; while d > PI { d -= 2.0 * PI; } while d < -PI { d += 2.0 * PI; } (d, e[1].hypot(e[2])) };
        let (mut a, mut b) = (alvo - PI / 2.0, alvo + PI / 2.0);
        for _ in 0..34 { let t = (a + b) / 2.0; if desvio(t).0 < 0.0 { a = t } else { b = t } }
        desvio((a + b) / 2.0).1
    }
}

#[test]
fn pilar_por_fibras() {
    let mut s = Sorte(71);
    let mut feitos = 0;
    for _ in 0..60 {
        let (hx, hy, l) = (s.um(&[20.0, 25.0, 30.0]), s.um(&[30.0, 40.0, 60.0]), s.um(&[280.0, 300.0, 350.0, 420.0]));
        let (fck, metodo) = (s.um(&[25.0, 30.0, 40.0, 60.0]), s.um(&["curvatura", "rigidez"]));
        let (ng, nq) = (hx * hy * fck / 30.0 * s.de(0.2, 0.75), hx * hy * fck / 30.0 * s.de(0.0, 0.3));
        let m: Vec<f64> = (0..4).map(|_| s.de(-20.0, 20.0)).collect();
        let e = json!({ "fck": fck, "fyk": 500, "gc": 1.4, "gs": 1.15, "gpp": 1.4, "gg": 1.4, "gq": 1.4, "gfav": 1, "caa": 2, "cob": 3, "dl": 0, "dagg": 19, "phiFl": 1.5, "pp": true,
            "metodo": metodo, "arranque": true, "grampos": true, "consolo": null, "cortante": null, "trrf": 0, "faces": "1", "mfi": 0.7, "lanceConsolo": 0,
            "lances": [{ "nome": "P", "secao": "R", "vincx": "biapoiado", "vincy": "biapoiado", "phi_adot": 0, "hx": hx, "hy": hy, "D": 40, "t": 20, "L": l, "kx": 1, "ky": 1, "Nk_g": ng, "Nk_q": nq,
                "Mx_t": m[0], "Mx_b": m[1], "My_t": m[2], "My_b": m[3], "Mxq_t": 0, "Mxq_b": 0, "Myq_t": 0, "Myq_b": 0 }] });
        let r = chama("VigaPilares.calcular", e.clone());
        let lr = &r["lances"][0];
        if r["ok"] != json!(true) || lr["sol"]["bars"].as_array().is_none_or(|b| b.is_empty()) { continue; }
        feitos += 1;
        let c = concreto(fck, 1.4);
        let a = PI * (n(lr, "/sol/phi") / 10.0).powi(2) / 4.0;
        let aco: Vec<[f64; 3]> = lr["sol"]["bars"].as_array().unwrap().iter().map(|b| [n(b, "x"), n(b, "y"), a]).collect();
        let f = Fibras::nova(&[[-hx / 2.0, -hy / 2.0], [hx / 2.0, -hy / 2.0], [hx / 2.0, hy / 2.0], [-hx / 2.0, hy / 2.0]], aco);
        for (k, cb) in lr["combos"].as_array().unwrap().iter().enumerate() {
            let nd = n(cb, "Nd");
            let esperado = if cb["modo"] == json!("max") { 1.4 * (25.0 * hx * hy * l * 1e-6 + ng + nq) } else { 25.0 * hx * hy * l * 1e-6 + ng };
            perto("Nd", nd, esperado, 1e-9, &e);
            // 2ª ordem local (15.8.2, 15.8.3.3.2 e 15.8.3.3.3): 1ª ordem com mínimo, αb e a parcela 1/r ou κ
            let nu = nd / (hx * hy * c.fcd);
            for (d, h, mt, mb) in [("dx", hy, m[0], m[1]), ("dy", hx, m[2], m[3])] {
                let g = if cb["modo"] == json!("max") { 1.4 } else { 1.0 };
                let (ma, mi) = if mt.abs() >= mb.abs() { (g * mt, g * mb) } else { (g * mb, g * mt) };
                let min = nd * (1.5 + 0.03 * h) / 100.0;
                let lam = l * 12f64.sqrt() / h;
                let ab = if ma.abs() < min { 1.0 } else { (0.6 + 0.4 * mi / ma).clamp(0.4, 1.0) };
                let l1 = ((25.0 + 12.5 * ma.abs() * 100.0 / nd / h) / ab).clamp(35.0, 90.0);
                let m1 = ma.abs().max(min);
                let base = (ab * m1).max(min);
                let tot = if lam <= l1 { m1 } else if metodo == "curvatura" { m1.max(base + nd * l * l / 10.0 * (0.005 / (h * (nu + 0.5).max(1.0))) / 100.0) } else {
                    // resolve por iteração M = αb·M1/(1 − λ²/(120 κ/ν)), κ/ν = 32 (1 + 5 M/(h N))
                    let mut x = base; for _ in 0..4000 { x = 0.7 * x + 0.3 * (base / (1.0 - lam * lam / (120.0 * 32.0 * (1.0 + 5.0 * x * 100.0 / (h * nd)))).max(0.05)); } m1.max(x)
                };
                perto(&format!("Md,tot {d}"), n(&cb[d], "Md"), tot, 1e-4, &e);
            }
            let (mx, my) = (n(cb, "/dx/Md"), n(cb, "/dy/Md"));
            let mrd = f.resistente(&c, 50.0 / 1.15, nd, mx, my) / 100.0;
            if n(&lr["sol"]["det"][k], "eta") < 90.0 { perto("MRd oblíquo", n(&lr["sol"]["det"][k], "MRd"), mrd, 0.015, &e); }
        }
    }
    assert!(feitos > 30, "{feitos}");
}

// ---------- empuxo e muro ----------
#[test]
fn empuxo_por_cunha_e_integracao() {
    let mut s = Sorte(83);
    for _ in 0..300 {
        let g = |x: f64| x * PI / 180.0;
        let (phi, h, gama) = (s.de(20.0, 42.0), s.de(2.0, 9.0), s.de(16.0, 20.0));
        let (coulomb, passivo) = (s.u() < 0.6, s.u() < 0.3);
        let beta = if s.u() < 0.4 { 0.0 } else { s.de(0.0, phi * 0.6) };
        let (alfa, delta) = if coulomb { (s.de(75.0, 100.0), s.de(0.0, if passivo { phi / 3.0 } else { 2.0 * phi / 3.0 })) } else { (90.0, beta) };
        let (q, zna, gsat) = (s.um(&[0.0, 10.0, 25.0]), if s.u() < 0.5 { None } else { Some(h * s.de(0.1, 0.9)) }, gama + 2.0);
        let est = if passivo { "passivo" } else { "ativo" };
        let e = json!({ "teoria": if coulomb { "coulomb" } else { "rankine" }, "estado": est, "alpha": alfa, "delta": delta, "H": h, "q": q, "gamma": gama, "gammaSat": gsat, "phi": phi, "c": 0,
            "beta": beta, "zNA": zna });
        let r = chama("VigaEmpuxo.calcular", e.clone());
        assert!(r.get("erro").is_none(), "{r}\n{e}");
        // cunha de altura 1: triângulo entre a parede (α), o terrapleno (β) e o plano a ρ. O empuxo é o maior (ativo) ou o menor (passivo)
        // em Rankine a resultante é paralela ao terrapleno nos dois estados; em Coulomb o atrito da parede troca de sinal no passivo
        let (sg, a, b, d, f) = (if passivo { -1.0 } else { 1.0 }, g(alfa), g(beta), if passivo && !coulomb { -g(delta) } else { g(delta) }, g(phi));
        let topo = [-a.cos() / a.sin(), 1.0];
        let mut k = if passivo { f64::MAX } else { 0.0 };
        for i in 1..40000 {
            let ro = b + ((PI / 2.0).min(PI - a) - b) * i as f64 / 40000.0;
            let t = (topo[1] - topo[0] * b.tan()) / (ro.tan() - b.tan());
            let peso = 0.5 * (topo[1] * t - topo[0] * t * ro.tan()).abs();
            let (num, den) = ((ro - sg * f).sin(), (ro - sg * f + a - sg * d).sin());
            if den <= 1e-9 || num <= 0.0 { continue; }
            let p = 2.0 * peso * num / den;
            if passivo { k = k.min(p) } else { k = k.max(p) }
        }
        perto("K", n(&r, "K"), k, 1e-3, &e);
        // resultantes por integração da pressão horizontal em fatias
        let ang = if coulomb { g(90.0 - alfa) + sg * d } else { b };
        let (mut eh, mut m) = (0.0, 0.0);
        for i in 0..4000 {
            let z = (i as f64 + 0.5) * h / 4000.0;
            let na = zna.unwrap_or(f64::MAX);
            let ef = q + gama * z.min(na) + (gsat - 10.0) * (z - na).max(0.0);
            let p = n(&r, "K") * ef * ang.cos() + 10.0 * (z - na).max(0.0);
            eh += p * h / 4000.0; m += p * (h - z) * h / 4000.0;
        }
        perto("Eh", n(&r, "Eh"), eh, 2e-3, &e);
        perto("M na base", n(&r, "Mbase"), m, 2e-3, &e);
        if q == 0.0 || !coulomb { perto("Ev", n(&r, "Ev") + 1000.0, (eh - 5.0 * (h - zna.unwrap_or(h)).powi(2)) * ang.tan() + 1000.0, 2e-3, &e); }
    }
}

/// Área e centro de um polígono.
fn poli(p: &[[f64; 2]]) -> (f64, f64) {
    let (mut a, mut x) = (0.0, 0.0);
    for i in 0..p.len() { let (u, v) = (p[i], p[(i + 1) % p.len()]); let c = u[0] * v[1] - v[0] * u[1]; a += c / 2.0; x += (u[0] + v[0]) * c / 6.0; }
    (a.abs(), x / a)
}
#[test]
fn muro_por_equilibrio() {
    let mut s = Sorte(89);
    for _ in 0..300 {
        let (h, phi, gama, q) = (s.de(2.0, 6.0), s.de(26.0, 38.0), s.de(16.0, 20.0), s.um(&[0.0, 5.0, 10.0]));
        let l = s.u() < 0.5;
        let beta = if l && s.u() < 0.5 { s.de(2.0, 15.0) } else { 0.0 };
        let (b, topo, base, ponta) = (h * s.de(0.5, 0.9), s.de(0.2, 0.5), s.de(0.3, 0.5), if l { h * s.de(0.0, 0.15) } else { 0.0 });
        let e = json!({ "teoria": "rankine", "estado": "ativo", "alpha": 90, "delta": "", "H": h, "q": q, "gamma": gama, "gammaSat": 20, "phi": phi, "c": 0, "beta": beta, "zNA": null, "B": b,
            "bTopo": topo, "hBase": base, "ponta": ponta, "tipoMuro": if l { "L" } else { "gravidade" }, "gConc": 25, "sigAdm": 0 });
        let r = chama("VigaEmpuxo.verificarMuro", e.clone());
        let (fi, be) = (phi * PI / 180.0, beta * PI / 180.0);
        let xi = ponta + topo;
        let dh = if l { (b - xi) * be.tan() } else { 0.0 };
        // peças: (polígono, peso específico), com x a partir do pé
        let pecas: Vec<(Vec<[f64; 2]>, f64)> = if l {
            vec![(vec![[0.0, 0.0], [b, 0.0], [b, base], [0.0, base]], 25.0), (vec![[ponta, base], [xi, base], [xi, h], [ponta, h]], 25.0), (vec![[xi, base], [b, base], [b, h + dh], [xi, h]], gama)]
        } else { vec![(vec![[0.0, 0.0], [b, 0.0], [b, h], [b - topo, h]], 25.0)] };
        let (mut w, mut me) = (0.0, 0.0);
        for (p, g) in &pecas { let (a, x) = poli(p); w += a * g; me += a * g * x; }
        let raiz = (be.cos().powi(2) - fi.cos().powi(2)).sqrt();
        let ka = be.cos() * (be.cos() - raiz) / (be.cos() + raiz);
        let ht = h + dh;
        let (es, eq) = (0.5 * ka * gama * ht * ht, ka * q * ht);
        let (eh, ev) = ((es + eq) * be.cos(), (es + eq) * be.sin());
        let mt = (es * ht / 3.0 + eq * ht / 2.0) * be.cos();
        w += ev; me += ev * b;
        perto("peso", n(&r, "Wef"), w, 1e-6, &e);
        perto("FS ao tombamento", n(&r, "FStomb"), me / mt, 1e-6, &e);
        perto("FS ao deslizamento", n(&r, "FSdesl"), w * (2.0 * phi / 3.0 * PI / 180.0).tan() / eh, 1e-6, &e);
        // tensão na base: carga de um lado e reação linear do outro, sem tração
        let x = (me - mt) / w;
        if x > 0.0 && x < b {
            let sg = if (x - b / 2.0).abs() <= b / 6.0 { w / b * (1.0 + 6.0 * (x - b / 2.0).abs() / b) } else { 2.0 * w / (3.0 * x.min(b - x)) };
            perto("σmáx sem sobrecarga", n(&r, "/sem/sigMax"), sg, 1e-6, &e);
        }
    }
}

// ---------- lajes: Czerny por diferenças finitas ----------
/// Placa de lados 1 e `l`, carga 1 e ν = 0,2, por diferenças finitas (13 pontos). `eng`: engaste em x = 0, x = 1, y = 0, y = l.
/// Devolve os máximos [mx, my, −mx no engaste, −my no engaste, w·D] e os mesmos cinco no meio da placa e das bordas.
fn placa(l: f64, eng: [bool; 4], m: usize) -> ([f64; 5], [f64; 5]) {
    let k = m - 1;
    let (hx, hy) = (1.0 / m as f64, l / m as f64);
    let lb = 2 * k;
    let nn = k * k;
    let mut a = vec![0.0; nn * (2 * lb + 1)];
    let mut f = vec![1.0; nn];
    let (cx, cy, cc) = (1.0 / hx.powi(4), 1.0 / hy.powi(4), 1.0 / (hx * hx * hy * hy));
    let id = |i: usize, j: usize| i * k + j;
    // nó fantasma: igual ao interno no engaste, com sinal trocado no apoio
    let sinal = |b: usize| if eng[b] { 1.0 } else { -1.0 };
    for i in 0..k { for j in 0..k {
        let r = id(i, j);
        let mut poe = |di: i64, dj: i64, v: f64| {
            let (mut p, mut q, mut v) = (i as i64 + di, j as i64 + dj, v);
            if p == -1 || q == -1 || p == k as i64 || q == k as i64 { return; }
            if p == -2 { p = 0; v *= sinal(0); }
            if p == k as i64 + 1 { p = k as i64 - 1; v *= sinal(1); }
            if q == -2 { q = 0; v *= sinal(2); }
            if q == k as i64 + 1 { q = k as i64 - 1; v *= sinal(3); }
            let c = id(p as usize, q as usize);
            a[r * (2 * lb + 1) + (c + lb - r)] += v;
        };
        poe(0, 0, 6.0 * cx + 6.0 * cy + 8.0 * cc);
        for s in [-1, 1] {
            poe(s, 0, -4.0 * cx - 4.0 * cc); poe(0, s, -4.0 * cy - 4.0 * cc); poe(2 * s, 0, cx); poe(0, 2 * s, cy);
            for t in [-1, 1] { poe(s, t, 2.0 * cc); }
        }
    } }
    let w1 = 2 * lb + 1;
    for i in 0..nn {
        let piv = a[i * w1 + lb];
        for r in i + 1..(i + lb + 1).min(nn) {
            let mm = a[r * w1 + (i + lb - r)] / piv;
            if mm == 0.0 { continue; }
            for c in i..(i + lb + 1).min(nn) { a[r * w1 + (c + lb - r)] -= mm * a[i * w1 + (c + lb - i)]; }
            f[r] -= mm * f[i];
        }
    }
    for i in (0..nn).rev() { let s: f64 = (i + 1..(i + lb + 1).min(nn)).map(|c| a[i * w1 + (c + lb - i)] * f[c]).sum(); f[i] = (f[i] - s) / a[i * w1 + lb]; }
    let w = |i: i64, j: i64| if i < 0 || j < 0 || i >= k as i64 || j >= k as i64 { 0.0 } else { f[id(i as usize, j as usize)] };
    let (mut o, mut c) = ([0.0f64; 5], [0.0f64; 5]);
    for i in 0..k as i64 { for j in 0..k as i64 {
        let (kx, ky) = (-(w(i - 1, j) - 2.0 * w(i, j) + w(i + 1, j)) / (hx * hx), -(w(i, j - 1) - 2.0 * w(i, j) + w(i, j + 1)) / (hy * hy));
        if i == k as i64 / 2 && j == i { c = [kx + 0.2 * ky, ky + 0.2 * kx, 0.0, 0.0, w(i, j)]; }
        o[0] = o[0].max(kx + 0.2 * ky); o[1] = o[1].max(ky + 0.2 * kx); o[4] = o[4].max(w(i, j));
        if i == 0 { for (b, p) in [(0, 0), (1, k as i64 - 1)] { if eng[b] { o[2] = o[2].max(2.0 * w(p, j) / (hx * hx)); } } }
        if j == 0 { for (b, p) in [(2, 0), (3, k as i64 - 1)] { if eng[b] { o[3] = o[3].max(2.0 * w(i, p) / (hy * hy)); } } }
    } }
    (c[2], c[3]) = (o[2], o[3]);
    (o, c)
}
/// A tabela de Czerny dá, conforme o caso, o máximo da placa ou o valor do meio do vão, que é menor. Todo coeficiente tem de cair entre os
/// dois (3 % de folga), ou do lado seguro nos patamares da direção maior; e cada coluna tem de ser lisa, o que acusa troca de algarismo.
#[test]
fn czerny_por_diferencas_finitas() {
    let mut fora = vec![];
    for eng in [[false; 4], [false, false, false, true], [false, true, false, false], [false, true, false, true], [false, false, true, true], [true, true, false, false],
        [false, true, true, true], [true, true, false, true], [true; 4]] {
        let mut col = vec![];
        for i in 0..=20 {
            let l = 1.0 + 0.05 * i as f64;
            let t = |b: bool| if b { "E" } else { "A" };
            let e = json!({ "metodo": "czerny", "lx": 4.0, "ly": 4.0 * l, "g": 4.5, "q": 2.0, "gf": 1.4, "h": 12, "c": 2.5, "fck": 25, "fyk": 500, "gc": 1.4, "gs": 1.15, "uso": "piso",
                "bordas": { "esq": t(eng[0]), "dir": t(eng[1]), "inf": t(eng[2]), "sup": t(eng[3]) }, "modo": "razao", "r": 2, "X": { "esq": 0, "dir": 0, "inf": 0, "sup": 0 },
                "padrao45": false, "negAdot": {}, "escolhas": {}, "pp": 3 });
            let r = chama("VigaLajes.dimensionar", e.clone());
            let k = &r["czerny"]["k"];
            let (p, g) = (placa(l, eng, 10), placa(l, eng, 20));
            let mut linha = [0.0; 5];
            for (j, nome) in ["ax", "ay", "bx", "by", "a2"].iter().enumerate() {
                let tab = n(k, nome);
                linha[j] = tab;
                if g.0[j] < 1e-9 { assert!(tab == 0.0, "{nome}\n{e}"); continue; }
                // extrapolação de Richardson; w = p·l⁴/(E·h³·a2), com D = E·h³/[12(1 − ν²)]
                let coef = |a: f64, b: f64| { let v = (4.0 * b - a) / 3.0; if j == 4 { 1.0 / (12.0 * 0.96 * v) } else { 1.0 / v } };
                let (pico, meio) = (coef(p.0[j], g.0[j]), coef(p.1[j], g.1[j]));
                let seguro = if j == 1 { 0.80 } else { 0.96 }; // patamar da tabela na direção maior: coeficiente menor, momento maior
                if tab < seguro * pico.min(meio) || tab > 1.03 * meio.max(pico) || tab > 1.12 * pico { fora.push(format!("caso {} λ {l:.2} {nome}: tabela {tab}, placa {pico:.2} (máximo) e {meio:.2} (meio)", r["czerny"]["caso"])); }
            }
            col.push(linha);
        }
        for j in 0..5 { for i in 1..20 {
            let (a, b, c) = (col[i - 1][j], col[i][j], col[i + 1][j]);
            if b > 0.0 && (b / ((a + c) / 2.0) - 1.0).abs() > 0.035 { fora.push(format!("engastes {eng:?}, λ {:.2}, coluna {j}: {a}, {b}, {c}", 1.0 + 0.05 * i as f64)); }
        } }
    }
    assert!(fora.is_empty(), "{} fora:\n{}", fora.len(), fora.join("\n"));
}

// ---------- sapata ----------
#[test]
fn sapata_por_integracao_da_reacao() {
    let mut s = Sorte(97);
    let mut feitos = 0;
    for _ in 0..300 {
        let (ap, bp) = (s.um(&[20.0, 30.0, 40.0]), s.um(&[20.0, 30.0, 60.0]));
        let (ng, nq, ma, mb) = (s.de(200.0, 1200.0), s.de(0.0, 500.0), s.de(0.0, 250.0), if s.u() < 0.5 { 0.0 } else { s.de(0.0, 120.0) });
        let (gg, gq) = (1.4, s.um(&[1.4, 1.5]));
        let e = json!({ "ap": ap, "bp": bp, "Ng": ng, "Nq": nq, "MAg": ma, "MAq": 0, "MBg": 0, "MBq": mb, "Hk": 0, "sigAdm": s.um(&[150.0, 250.0, 400.0]), "fatPP": 1.05, "majoracao": 0,
            "confirmaMajoracao": false, "dl": 5, "caa": 2, "fck": 30, "fyk": 500, "gc": 1.4, "gs": 1.15, "gg": gg, "gq": gq });
        let r = chama("VigaSapatas.dimensionar", e.clone());
        if r.get("erro").is_some() { continue; }
        feitos += 1;
        let (a, b) = (n(&r, "A"), n(&r, "B"));
        let nt = 1.05 * (ng + nq);
        let k = 1e4 / (a * b); // m² para cm²
        perto("σmáx", n(&r, "sigMax"), k * nt * (1.0 + 600.0 * ma / nt / a + 600.0 * mb / nt / b), 1e-6, &e);
        let nd = gg * ng + gq * nq;
        for (l, p, d, md, t) in [(a, ap, "dA", gg * ma, "TA"), (b, bp, "dB", gq * mb, "TB")] {
            // reação linear sem tração: a borda carregada e o trecho comprimido saem do equilíbrio de N e M
            let ex = 100.0 * md / nd;
            let (borda, cai) = if ex <= l / 6.0 { (nd / l * (1.0 + 6.0 * ex / l), 12.0 * nd * ex / l.powi(3)) } else { let c = 3.0 * (l / 2.0 - ex); (2.0 * nd / c, 2.0 * nd / c / c) };
            let (mut rr, mut m) = (0.0, 0.0);
            for i in 0..4000 { let x = (i as f64 + 0.5) * l / 8000.0; let q = (borda - cai * (l / 2.0 - x)).max(0.0) * l / 8000.0; rr += q; m += q * x; }
            perto(t, n(&r, t), (m - rr * p / 4.0) / n(&r, d), 1e-4, &e);
            // e nunca menos que a flexão na face do pilar, com o mesmo braço
            let c = (l - p) / 2.0;
            let face: f64 = (0..2000).map(|i| { let y = (i as f64 + 0.5) * c / 2000.0; (borda - cai * (c - y)).max(0.0) * y * c / 2000.0 }).sum();
            assert!(n(&r, t) * n(&r, d) >= face * 0.999, "{t}: {} < {}\n{e}", n(&r, t) * n(&r, d), face);
        }
        perto("τSd", n(&r, "tauSd"), 10.0 * nd / (2.0 * (ap + bp) * n(&r, "dB").min(n(&r, "d"))), 0.05, &e);
    }
    assert!(feitos > 200, "{feitos}");
}

// ---------- bloco sobre estacas ----------
#[test]
fn bloco_por_equilibrio_dos_nos() {
    let mut s = Sorte(101);
    let mut feitos = 0;
    for _ in 0..400 {
        let ne = s.um(&[2, 3, 4, 5, 6]);
        let centrado = s.u() < 0.5;
        let (mx, my, ee) = if centrado { (0.0, 0.0, 0.0) } else { (if ne == 2 { 0.0 } else { s.de(0.0, 60.0) }, s.de(0.0, 80.0), 5.0) };
        let e = json!({ "fck": 30, "fyk": 500, "gc": 1.4, "gs": 1.15, "gg": 1.4, "gq": 1.4, "ggfav": 1, "ap": s.um(&[30.0, 40.0, 60.0]), "bp": s.um(&[30.0, 40.0]), "phi": 40, "h": s.um(&[70.0, 90.0, 110.0]), "dl": 8,
            "c": 4, "caa": 2, "Ng": s.de(300.0, 1500.0), "Nq": s.de(0.0, 500.0), "Mxg": mx, "Mxq": 0, "Myg": my, "Myq": 0, "Hx": 0, "Hy": 0, "eexec": ee, "travado": true, "maj": 1, "pp": true,
            "ev": 15, "n": ne, "e": s.um(&[100.0, 120.0]), "giro": 0 });
        let r = chama("VigaBlocos.dimensionar", e.clone());
        let (Some(est), Some(bi), Some(ti)) = (r["estacas"].as_array(), r["bielas"].as_array(), r["tirantes"].as_array()) else { continue };
        feitos += 1;
        let v = |k: &str| -> Vec<f64> { r[k].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect() };
        let pos: Vec<(f64, f64)> = est.iter().map(|p| (n(p, "x"), n(p, "y"))).collect();
        let (nd, d) = (n(&r, "Nd"), n(&r, "d"));
        let rb: Vec<f64> = bi.iter().map(|b| n(b, "Rb")).collect();
        if !centrado { assert!(v("R").iter().cloned().fold(f64::MIN, f64::max) > n(&r, "NdTot") / ne as f64, "{e}"); }
        // o caso que governa equilibra N; com carga centrada, todas as estacas iguais
        if centrado {
            perto("ΣR", v("R").iter().sum(), n(&r, "NdTot"), 1e-9, &e);
            perto("ΣRb", rb.iter().sum(), nd, 1e-9, &e);
            for x in &rb { perto("Rb", *x, nd / ne as f64, 1e-9, &e); }
        }
        for b in bi.iter().filter(|b| b["ativa"] == json!(true) && b["direta"] == json!(false)) {
            let i = n(b, "i") as usize;
            let (dx, dy) = (pos[i].0 - n(b, "qx"), pos[i].1 - n(b, "qy"));
            let ro = dx.hypot(dy);
            if ro < 1.0 { continue; }
            let h = n(b, "Rb") * ro / d;
            perto("H da biela", n(b, "H"), h, 1e-6, &e);
            perto("Fc da biela", n(b, "Fc"), n(b, "Rb").hypot(h), 1e-6, &e);
            // nó da estaca: um tirante, ou dois, têm de poder equilibrar o empuxo da biela sem passar da força para que foram dimensionados
            let puxa: Vec<[f64; 3]> = ti.iter().flat_map(|t| [("i", -1.0), ("j", 1.0)].into_iter().filter(move |p| n(t, p.0) as usize == i).map(move |p| [p.1 * n(t, "ux"), p.1 * n(t, "uy"), n(t, "T")])).collect();
            let (hx, hy, fol) = (h * dx / ro, h * dy / ro, 1e-6 * h);
            let serve = puxa.iter().enumerate().any(|(k, a)| {
                ((hx * a[1] - hy * a[0]).abs() < fol && hx * a[0] + hy * a[1] > 0.0 && a[2] >= h - fol) || puxa[k + 1..].iter().any(|b| {
                    let det = a[0] * b[1] - a[1] * b[0];
                    if det.abs() < 1e-9 { return false; }
                    let (fa, fb) = ((hx * b[1] - hy * b[0]) / det, (a[0] * hy - a[1] * hx) / det);
                    fa >= -fol && fb >= -fol && fa <= a[2] + fol && fb <= b[2] + fol
                })
            });
            assert!(serve, "nó da estaca {i} sem equilíbrio: empuxo ({hx:.2}; {hy:.2}), tirantes {puxa:?}\n{e}");
        }
        for t in ti { assert!(n(t, "As") >= n(t, "Fd") / (50.0 / 1.15) * (1.0 - 1e-9) && n(t, "Fd") >= n(t, "T") * (1.0 - 1e-9), "{t}\n{e}"); }
    }
    assert!(feitos > 200, "{feitos}");
}

// ---------- estacas ----------
#[test]
fn estaca_refeita_camada_a_camada() {
    // K (kPa) e α (%) de Aoki-Velloso, K de Décourt-Quaresma, classe (argila, intermediário, areia) e α de Teixeira para cravada, escavada e raiz
    let solos: [(f64, [f64; 3], usize, Option<[f64; 3]>); 8] = [(1.0, [1000.0, 1.4, 400.0], 2, Some([400.0, 270.0, 260.0])), (2.0, [800.0, 2.0, 400.0], 2, Some([360.0, 240.0, 220.0])),
        (4.0, [600.0, 3.0, 400.0], 2, Some([300.0, 200.0, 190.0])), (7.0, [550.0, 2.2, 250.0], 1, Some([260.0, 160.0, 160.0])), (9.0, [230.0, 3.4, 200.0], 1, Some([160.0, 110.0, 110.0])),
        (11.0, [200.0, 6.0, 120.0], 0, None), (12.0, [350.0, 2.4, 120.0], 0, Some([210.0, 130.0, 140.0])), (14.0, [220.0, 4.0, 120.0], 0, Some([110.0, 100.0, 100.0]))];
    // tipo: F1, F2, α e β de Décourt por classe, coluna e β de Teixeira
    let tipos: [(u32, f64, f64, [f64; 3], [f64; 3], usize, f64); 5] = [(2, 3.0, 6.0, [0.85, 0.6, 0.5], [0.8, 0.65, 0.5], 1, 4.0), (3, 3.0, 3.8, [0.3; 3], [1.0; 3], 1, 4.0),
        (4, 2.5, 3.5, [1.0; 3], [1.0; 3], 0, 4.0), (6, 3.5, 4.5, [0.85, 0.6, 0.5], [0.9, 0.75, 0.6], 1, 4.0), (7, 2.2, 2.4, [0.85, 0.6, 0.5], [1.5; 3], 2, 6.0)];
    let mut s = Sorte(103);
    for _ in 0..300 {
        let (cod, f1, f2, al, be, col, btx) = s.um(&tipos);
        let (dia, quad) = (s.um(&[30.0, 40.0, 50.0, 60.0]), s.u() < 0.3);
        let nc = 8 + (s.u() * 10.0) as usize;
        let mut cam: Vec<(f64, usize)> = vec![];
        for _ in 0..nc { let so = if cam.is_empty() || s.u() < 0.3 { (s.u() * 8.0) as usize } else { cam[cam.len() - 1].1 }; cam.push(((s.u() * 55.0).floor(), so)); }
        let lim = s.u() < 0.5; // ponta não maior que o atrito
        let desp = s.um(&[0.0, 0.5, 1.0, 2.0]);
        let e = json!({ "forma": if quad { "quad" } else { "circ" }, "d": dia, "lado": dia, "b": dia, "h": dia, "tipo": cod, "furos": [{ "nome": "SP", "camadas": cam.iter().enumerate().map(|(i, c)| json!({ "z": i + 1, "N": c.0,
            "solo": solos[c.1].0 })).collect::<Vec<_>>() }], "desp": desp, "pct": 100, "pp": true, "criterio": "fs", "compl": false, "metodo": "todos", "tabAV": "padrao", "fsL": 2, "fsP": 2, "limN": true, "limNAV": true,
            "limTX": true, "rpRl": lim });
        let r = chama("VigaEstacas.dimensionar", e.clone());
        assert!(r["linhas"].is_array(), "{r}\n{e}");
        let l = dia / 100.0;
        let (u, ap) = if quad { (4.0 * l, l * l) } else { (PI * l, PI * l * l / 4.0) };
        for li in r["linhas"].as_array().unwrap() {
            let k = n(li, "z") as usize;
            let (mut qa, mut qd, mut qt) = (0.0, 0.0, 0.0);
            for (i, c) in cam.iter().enumerate().take(k) {
                let (so, t) = (&solos[c.1], ((i + 1) as f64 - desp).clamp(0.0, 1.0));
                qa += so.1[1] / 100.0 * so.1[0] * c.0.min(50.0) / f2 * u * t;
                qd += be[so.2] * 10.0 * (c.0.clamp(3.0, 50.0) / 3.0 + 1.0) * u * t;
                qt += btx * c.0.clamp(4.0, 40.0) * u * t;
            }
            let c = cam[k - 1];
            let so = &solos[c.1];
            let viz: Vec<f64> = (k.saturating_sub(2)..(k + 1).min(nc)).map(|i| cam[i].0.clamp(3.0, 50.0)).collect();
            let (mut sm, mut cm) = (0.0, 0.0);
            for (i, c) in cam.iter().enumerate() { let o = ((i + 1) as f64).min(k as f64 + l) - (i as f64).max(k as f64 - 4.0 * l); if o > 0.0 { sm += o * c.0.clamp(4.0, 40.0); cm += o; } }
            let pontas = [("av", qa, so.1[0] * c.0.min(50.0) / f1 * ap), ("dq", qd, al[so.2] * so.1[2] * viz.iter().sum::<f64>() / viz.len() as f64 * ap),
                ("tx", qt, so.3.map_or(f64::NAN, |a| a[col] * sm / cm * ap))];
            for (m, ql, qp) in pontas {
                if qp.is_nan() { continue; }
                let qp = if lim { qp.min(ql) } else { qp };
                perto(&format!("{m} Ql em z = {k}"), n(&li[m], "Ql"), ql, 1e-9, &e);
                perto(&format!("{m} Qp em z = {k}"), n(&li[m], "Qp"), qp, 1e-9, &e);
                perto(&format!("{m} Padm em z = {k}"), n(&li[m], "Padm"), (ql + qp) / 2.0, 1e-9, &e);
                perto(&format!("{m} líquida em z = {k}"), n(&li[m], "PadmLiq") + 1000.0, (ql + qp) / 2.0 - 25.0 * ap * (k as f64 - desp) + 1000.0, 1e-9, &e);
            }
        }
    }
}

// ---------- viga completa ----------
#[test]
fn viga_completa_pela_envoltoria() {
    let mut s = Sorte(107);
    const M: usize = 20;
    let mut feitos = 0;
    for _ in 0..60 {
        let nv = 1 + (s.u() * 4.0) as usize;
        let (gpp, gg, gq) = (1.35, s.um(&[1.35, 1.4]), 1.5);
        let livre = nv > 1 && s.u() < 0.5;
        let esq = s.um(&["simples", "engaste"]);
        let (mut vaos, mut x, mut ei, mut dados) = (vec![], vec![0.0], vec![], vec![]);
        for i in 0..nv {
            let (l, h, g, q) = (if livre && i == nv - 1 { s.de(1.2, 1.8) } else { s.de(3.5, 6.5) }, s.um(&[45.0, 50.0, 60.0]), s.de(3.0, 12.0), s.de(1.0, 8.0));
            let ps: Vec<(f64, f64, f64)> = if s.u() < 0.5 { vec![] } else { vec![(1.0 + (s.u() * (M - 2) as f64).floor(), s.de(5.0, 30.0), s.de(0.0, 20.0))] };
            let x0 = x[x.len() - 1];
            for k in 1..=M { x.push(x0 + l * k as f64 / M as f64); ei.push(1e5 * 20.0 * f64::powi(h, 3) / 1e6); }
            vaos.push(json!({ "L": l, "secao": "R", "bw": 20, "h": h, "bf": 80, "hf": 12, "g": g, "q": q, "topo": 0, "Tg": 0, "Tq": 0, "Ng": 0, "Nq": 0,
                "ps": ps.iter().map(|p| json!({ "x": l * p.0 / M as f64, "Pg": p.1, "Pq": p.2, "a": l * p.0 / M as f64, "G": p.1, "Q": p.2, "g": p.1, "q": p.2 })).collect::<Vec<_>>(), "ms": [], "furos": [], "alav": null,
                "arm": { "inf": "", "est": "" } }));
            dados.push((25.0 * 0.2 * h / 100.0, g, q, ps));
        }
        let ap: Vec<Value> = (0..=nv).map(|k| json!({ "tipo": if k == 0 { esq } else if k == nv && livre { "livre" } else { "simples" }, "larg": 20, "arm": "" })).collect();
        let e = json!({ "nome": "", "fora": [], "fck": 30, "fyk": 500, "gc": 1.4, "gs": 1.15, "caa": "II", "cob": 3, "modelo": 1, "theta": 45, "t0": 1, "alfaE": 1, "dmax": 19, "kr": 25000, "pp": true, "min1466": false,
            "comb": { "gpp": gpp, "gg": gg, "gq": gq, "gfav": 1, "psi1": 0.4, "psi2": 0.3 }, "vaos": vaos, "apoios": ap });
        let r = chama("VigaVigas.resumo", e.clone());
        if !r["elu"].is_array() { panic!("{r}\n{e}"); }
        feitos += 1;
        let mut presos: Vec<usize> = (0..=nv).filter(|k| !(livre && *k == nv)).map(|k| 2 * k * M).collect();
        if esq == "engaste" { presos.push(1); }
        // um caso por vão e por ação; cada um entra com o coeficiente que piora a seção
        let (nn, mut mx, mut mn) = (x.len(), vec![0.0; nv * (M + 1)], vec![0.0; nv * (M + 1)]);
        let mut re = vec![[0.0f64; 2]; nv + 1];
        for (i, d) in dados.iter().enumerate() {
            let caso = |w: f64, f: &dyn Fn(&(f64, f64, f64)) -> f64| {
                let (mut q, mut p) = (vec![0.0; nn - 1], vec![0.0; nn]);
                for v in &mut q[i * M..(i + 1) * M] { *v = w; }
                for c in &d.3 { p[i * M + c.0 as usize] += f(c); }
                let (_, reac, pt) = barras(&x, &ei, &q, &p, &presos);
                let m: Vec<f64> = (0..nv).flat_map(|v| (0..=M).map(move |k| (v, k))).map(|(v, k)| if k < M { pt[v * M + k][1] } else { -pt[v * M + M - 1][3] }).collect();
                (m, (0..=nv).map(|k| -reac[2 * k * M]).collect::<Vec<f64>>())
            };
            let (pp, g, q) = (caso(d.0, &|_| 0.0), caso(d.1, &|c| c.1), caso(d.2, &|c| c.2));
            let soma = |pp: f64, g: f64, q: f64| { let (a, b) = (gpp * pp + gg * g, pp + g); (a.max(b) + (gq * q).max(0.0), a.min(b) + (gq * q).min(0.0)) };
            for k in 0..mx.len() { let o = soma(pp.0[k], g.0[k], q.0[k]); mx[k] += o.0; mn[k] += o.1; }
            for (k, v) in re.iter_mut().enumerate() { let o = soma(pp.1[k], g.1[k], q.1[k]); v[0] += o.0; v[1] += o.1; }
        }
        let esc = mx.iter().chain(&mn).fold(1.0f64, |a, v| a.max(v.abs()));
        for v in 0..nv { for k in 0..=M {
            let xk = x[v * M + k] - x[v * M];
            let Some(p) = r["elu"][v].as_array().unwrap().iter().find(|p| (n(p, "x") - xk).abs() < 1e-6) else { continue };
            let i = v * (M + 1) + k;
            assert!((n(p, "Mmax") - mx[i]).abs() < 2e-3 * esc && (n(p, "Mmin") - mn[i]).abs() < 2e-3 * esc, "vão {v}, x = {xk:.2}: {} {} e {} {}\n{e}", n(p, "Mmax"), n(p, "Mmin"), mx[i], mn[i]);
        } }
        for (k, v) in re.iter().enumerate() { let a = &r["reacoes"][k]; assert!((n(a, "max") - v[0].max(-v[1])).abs() < 5e-3 * esc.max(100.0) , "reação {k}: {a} e {v:?}\n{e}"); }
    }
    assert!(feitos > 30, "{feitos}");
}

/// Borda e canto: contornos C e C′ reduzidos, módulos plásticos em fórmula fechada e excentricidade do contorno reduzido integrada ponto a ponto.
#[test]
fn puncao_de_borda_e_canto_pela_formula_fechada() {
    let mut s = Sorte(151);
    let mut feitos = 0;
    for _ in 0..300 {
        let (c1, c2, h, canto) = (s.de(20.0, 90.0), s.de(20.0, 90.0), s.de(16.0, 35.0), s.u() < 0.5);
        let e = json!({ "pos": if canto { "canto" } else { "borda" }, "forma": "R", "c1": c1, "c2": c2, "h": h, "c": 2.5, "fck": 30, "fyk": 500, "gc": 1.4, "gs": 1.15, "gf": 1.4, "Fk": s.de(80.0, 400.0),
            "M1k": s.de(0.0, 80.0), "M2k": s.de(0.0, 40.0), "pk": 0, "phi": 12.5, "sx": 12, "sy": 12, "tipoArm": "stud", "phiC": 12.5 });
        let r = chama("VigaPun.dimensionar", e.clone());
        if !r["C"].is_object() { continue; }
        feitos += 1;
        let d = h - 2.5 - 1.25;
        let (a1, a2) = ((1.5 * d).min(c1 / 2.0), (1.5 * d).min(c2 / 2.0));
        let ktab = |x: f64| if x <= 0.5 { 0.45 } else if x <= 1.0 { 0.45 + 0.3 * (x - 0.5) } else if x <= 2.0 { 0.6 + 0.1 * (x - 1.0) } else if x <= 3.0 { 0.7 + 0.1 * (x - 2.0) } else { 0.8 };
        for (nome, dist) in [("C", 0.0), ("C1", 2.0 * d)] {
            let t = &r[nome];
            let volta = if canto { PI / 2.0 } else { PI } * dist;
            let u = if canto { a1 + a2 } else { 2.0 * a1 + c2 } + volta;
            // fórmulas dos módulos com 2d no lugar de `dist`
            let w1 = if canto { c1 * c1 / 4.0 + c1 * c2 / 2.0 + c2 * dist + dist * dist + PI * dist * c1 / 4.0 } else { c1 * c1 / 2.0 + c1 * c2 / 2.0 + c2 * dist + 2.0 * dist * dist + PI * dist * c1 / 2.0 };
            let w2 = if canto { c2 * c2 / 4.0 + c1 * c2 / 2.0 + c1 * dist + dist * dist + PI * dist * c2 / 4.0 } else { c2 * c2 / 4.0 + c1 * c2 + 2.0 * c1 * dist + 2.0 * dist * dist + PI * dist * c2 / 2.0 };
            perto("u*", n(t, "u"), u, 1e-6, &e); perto("Wp1", n(t, "W1"), w1, 1e-6, &e); perto("Wp2", n(t, "W2"), w2, 1e-6, &e);
            // centro do contorno reduzido na direção 1, a partir do centro do pilar (borda livre em −c1/2)
            let (mut mom1, mut mom2) = (0.0, 0.0);
            let lados = if canto { 1.0 } else { 2.0 };
            mom1 += lados * a1 * (c1 / 2.0 - a1 / 2.0) + if canto { a2 } else { c2 } * (c1 / 2.0 + dist);
            mom2 += a1 * (c2 / 2.0 + dist) + a2 * (c2 / 2.0 - a2 / 2.0);
            for i in 0..4000 { let g = (i as f64 + 0.5) / 4000.0 * PI / 2.0; let dl = PI / 2.0 * dist / 4000.0; mom1 += lados * dl * (c1 / 2.0 + dist * g.cos()); mom2 += dl * (c2 / 2.0 + dist * g.sin()); }
            let f = 1.4 * n(&e, "Fk");
            let m1 = (140.0 * n(&e, "M1k") - f * mom1 / u).max(0.0);
            let k1 = ktab(c1 / c2);
            let mut tau = f / (u * d) * 10.0;
            let t1 = k1 * m1 / (w1 * d) * 10.0;
            tau += if canto { t1.max(ktab(c2 / c1) * (140.0 * n(&e, "M2k") - f * mom2 / u).max(0.0) / (w2 * d) * 10.0) } else { t1 + ktab(c2 / (2.0 * c1)) * 140.0 * n(&e, "M2k") / (w2 * d) * 10.0 };
            perto(&format!("tensão em {nome}"), n(t, "tau"), tau, 1e-5, &e);
        }
    }
    assert!(feitos > 200, "{feitos}");
}

// ---------- viga: fissura, furo e alavanca ----------
fn viga(vaos: Value, apoios: Value, pp: bool) -> Value {
    json!({ "nome": "", "fora": [], "fck": 30, "fyk": 500, "gc": 1.4, "gs": 1.15, "caa": "II", "cob": 3, "modelo": 1, "theta": 45, "t0": 1, "alfaE": 1, "dmax": 19, "kr": 25000, "pp": pp, "min1466": false,
        "comb": { "gpp": 1.4, "gg": 1.4, "gq": 1.4, "gfav": 1, "psi1": 0.4, "psi2": 0.3 }, "vaos": vaos, "apoios": apoios })
}
fn vao(l: f64, bw: f64, h: f64, g: f64, q: f64, furos: Value, alav: Value) -> Value {
    json!({ "L": l, "secao": "R", "bw": bw, "h": h, "bf": bw, "hf": 10, "g": g, "q": q, "topo": 0, "Tg": 0, "Tq": 0, "Ng": 0, "Nq": 0, "ps": [], "ms": [], "furos": furos, "alav": alav, "arm": { "inf": "", "est": "" } })
}
fn apoio(tipo: &str, larg: f64) -> Value { json!({ "tipo": tipo, "larg": larg, "arm": "" }) }

#[test]
fn fissura_no_estadio_ii() {
    let mut s = Sorte(157);
    let mut feitos = 0;
    for _ in 0..200 {
        let (l, bw, h, g, q) = (s.de(3.5, 7.0), s.um(&[15.0, 20.0, 30.0]), s.um(&[45.0, 50.0, 60.0]), s.de(5.0, 25.0), s.de(1.0, 12.0));
        let e = viga(json!([vao(l, bw, h, g, q, json!([]), Value::Null)]), json!([apoio("simples", 20.0), apoio("simples", 20.0)]), false);
        let r = chama("VigaVigas.resumo", e.clone());
        if !r["vaos"].is_array() { continue; }
        let v = &r["vaos"][0]; let (i, f) = (&v["inf"], &v["fiss"]);
        let i = if i["arr"].is_object() { &i["arr"] } else { i };
        if i["camadas"].as_array().map_or(0, |c| c.len()) != 1 { continue; }
        feitos += 1;
        let (nb, phi) = (n(i, "n"), n(i, "phi") / 10.0);
        let (a, m) = (nb * PI * phi * phi / 4.0, (g + 0.4 * q) * l * l / 8.0 * 100.0);
        let phit = n(&v["cort"], "phi") / 10.0;
        let y = 3.0 + phit + phi / 2.0; let d = h - y;
        let ae = 15.0;
        let x = { let k = ae * a / bw; -k + (k * k + 2.0 * k * d).sqrt() };
        let sig = m / (a * (d - x / 3.0)); // equilíbrio do binário
        perto("tensão", n(f, "sig"), sig, 1e-4, &e);
        // cada barra envolve um retângulo de 7,5φ para cada lado, sem passar da face nem da metade do vão entre barras
        let passo = (bw - 2.0 * y) / (nb - 1.0);
        let larg: f64 = (0..nb as usize).map(|k| {
            let esq = if k == 0 { y.min(7.5 * phi) } else { (passo / 2.0).min(7.5 * phi) };
            let dir = if k + 1 == nb as usize { y.min(7.5 * phi) } else { (passo / 2.0).min(7.5 * phi) };
            esq + dir }).sum();
        let rho = a / (larg * (y + 7.5 * phi).min(h - x));
        let base = 10.0 * phi / (12.5 * 2.25) * sig / ES;
        let w = (base * 3.0 * sig / concreto(30.0, 1.4).fctm).min(base * (4.0 / rho + 45.0));
        perto("wk", n(f, "wk"), w, 2e-3, &e);
    }
    assert!(feitos > 100, "{feitos}");
}

#[test]
fn furo_grande_por_equilibrio_dos_banzos() {
    let mut s = Sorte(163);
    let mut feitos = 0;
    for _ in 0..300 {
        let (l, bw, h, g) = (s.de(5.0, 8.0), s.um(&[20.0, 25.0]), s.um(&[60.0, 70.0, 80.0]), s.de(8.0, 25.0));
        let (b, hf, x, y) = (s.um(&[20.0, 30.0, 40.0]), s.um(&[15.0, 20.0]), s.de(0.3, 0.7) * l, s.de(0.45, 0.55) * h);
        let e = viga(json!([vao(l, bw, h, g, 0.0, json!([{ "tipo": "ret", "x": x, "b": b, "h": hf, "y": y }]), Value::Null)]), json!([apoio("simples", 20.0), apoio("simples", 20.0)]), false);
        let r = chama("VigaVigas.resumo", e.clone());
        if !r["vaos"].is_array() { continue; }
        let f = &r["vaos"][0]["furos"][0]; let q = &f["quadro"];
        if !q.is_object() { continue; }
        feitos += 1;
        let (hi, hs) = (y - hf / 2.0, h - y - hf / 2.0);
        let v = |x: f64| (1.4 * g * (l / 2.0 - x)).abs();
        let (vd, md) = (v(x - b / 200.0).max(v(x + b / 200.0)), 1.4 * g * x * (l - x) / 2.0 * 100.0);
        perto("V no furo", n(f, "V"), vd, 1e-3, &e);
        perto("M no furo", n(f, "Mmax") * 100.0, md, 2e-3, &e);
        // binário entre os eixos dos banzos: comprimido em cima, tracionado embaixo
        let z = hf + hi / 2.0 + hs / 2.0;
        perto("N em cima", n(&q["sup"], "Nmax"), md / z, 2e-3, &e);
        perto("N embaixo", n(&q["inf"], "Nmin"), -md / z, 2e-3, &e);
        // o corte repartido não pode ser menor que o total, e cada banzo flete em S com V·b/2 nas pontas
        let (vs, vi) = (n(&q["sup"], "V"), n(&q["inf"], "V"));
        assert!(vs + vi >= vd * 0.999 && vs >= 0.8 * vd * 0.999 && vi >= 0.2 * vd * 0.999, "banzos com {vs} + {vi} de {vd}\n{e}");
        assert!(n(&q["sup"], "M") >= vs * b / 200.0 * 0.999 && n(&q["inf"], "M") >= vi * b / 200.0 * 0.999, "{e}");
        perto("suspensão", n(q, "AsCost"), vd / (50.0 / 1.15), 1e-3, &e);
    }
    assert!(feitos > 80, "{feitos}");
}

#[test]
fn viga_alavanca_por_estatica() {
    let mut s = Sorte(167);
    let mut feitos = 0;
    for _ in 0..300 {
        let (ap, l, bw, h) = (s.um(&[20.0, 30.0, 40.0]), s.de(3.0, 6.0), s.um(&[30.0, 40.0]), s.um(&[70.0, 90.0, 110.0]));
        let (g, q, a, b) = (s.de(200.0, 600.0), s.de(0.0, 200.0), s.de(100.0, 200.0), s.de(150.0, 300.0));
        let bal = a / 200.0 + s.de(0.0, 0.3); // da divisa ao eixo da sapata
        let al = json!({ "g": g, "q": q, "ap": ap, "bp": 25, "A": a, "B": b, "sadm": 300 });
        let e = viga(json!([vao(bal, bw, h, 0.0, 0.0, json!([]), al), vao(l, bw, h, 0.0, 0.0, json!([]), Value::Null)]), json!([apoio("livre", 20.0), apoio("simples", a), apoio("simples", 30.0)]), false);
        let r = chama("VigaVigas.resumo", e.clone());
        if !r["vaos"].is_array() { continue; }
        let v = &r["vaos"][0]["alav"];
        if !v.is_object() { continue; }
        feitos += 1;
        // momentos em torno do pilar interno e em torno da sapata
        let exc = bal - ap / 200.0;
        let k = (l + exc) / l;
        perto("excentricidade", n(v, "e"), exc, 1e-6, &e);
        perto("reação", n(v, "R"), (1.05 * g + q) * k, 1e-5, &e);
        perto("tensão no solo", n(v, "sig"), (1.05 * g + q) * k / (a * b / 1e4), 1e-5, &e);
        perto("alívio", n(v, "alivio"), (g + q) * exc / l, 1e-5, &e);
        let (fd, d) = (1.4 * (g + q), h - n(&r["sup"][1]["arr"], "cg"));
        // balanço longo é viga (braço da flexão com bloco retangular); até d é consolo, com z = 0,9d
        let m = 100.0 * fd * exc;
        let sc = 0.85 * concreto(30.0, 1.4).fcd * bw;
        let bloco = d - (d * d - 2.0 * m / sc).max(0.0).sqrt();
        if exc * 100.0 > d && bloco > 0.8 * 0.45 * d { continue; } // armadura dupla: fica com o teste da flexão
        let z = if exc * 100.0 > d { d - bloco / 2.0 } else { 0.9 * d };
        let nec = m / z / (50.0 / 1.15);
        assert!(n(v, "As") >= nec * 0.98, "tirante com {} cm², e o equilíbrio pede {nec}\n{e}", n(v, "As"));
    }
    assert!(feitos > 80, "{feitos}");
}

#[test]
fn consolo_por_biela_e_tirante() {
    let mut s = Sorte(173);
    let mut feitos = 0;
    for _ in 0..200 {
        let (v, h, a, b) = (s.de(50.0, 400.0), s.de(30.0, 80.0), s.de(15.0, 60.0), s.um(&[20.0, 30.0, 40.0]));
        let hk = s.de(0.0, 0.2) * v;
        let mut e = json!({"fck": 30, "fyk": 500, "gc": 1.4, "gs": 1.15, "gpp": 1.4, "gg": 1.4, "gq": 1.4, "gfav": 1, "caa": 2, "cob": 3, "dl": 0, "dagg": 19, "phiFl": 1.5, "pp": true, "metodo": "curvatura", "arranque": true, "grampos": true, "consolo": null, "cortante": null, "trrf": 0, "faces": "1", "mfi": 0.7, "lanceConsolo": 0, "lances": [{"nome": "Térreo", "secao": "R", "vincx": "biapoiado", "vincy": "biapoiado", "phi_adot": 0, "hx": 20, "hy": 40, "D": 40, "t": 20, "L": 300, "kx": 1, "ky": 1, "Nk_g": 420, "Nk_q": 180, "Mx_t": 12, "Mx_b": -6, "My_t": 4, "My_b": -2, "Mxq_t": 0, "Mxq_b": 0, "Myq_t": 0, "Myq_b": 0}]});
        e["consolo"] = json!({ "Vk": v, "Hk": hk, "a": a, "h": h, "b": b });
        let r = chama("VigaPilares.calcular", e.clone());
        let c = &r["consolo"];
        if !c.is_object() || n(c, "ad") > 1.0 { continue; }
        feitos += 1;
        let nec = (1.4 * v * a / (0.9 * n(c, "d")) + 1.4 * hk) / (50.0 / 1.15);
        assert!(n(c, "AsTir") >= nec * 0.98, "tirante com {} cm², e o equilíbrio pede {nec}\n{c}", n(c, "AsTir"));
        assert!(n(c, "AsHor") >= 0.4 * n(c, "AsTir") * 0.999, "{c}");
        perto("cortante no consolo", n(c, "tau"), 1.4 * v / (b * n(c, "d")), 1e-6, c);
    }
    assert!(feitos > 80, "{feitos}");
}

// ---------- lajes: ruptura e elementos finitos ----------
fn laje(metodo: &str, lx: f64, ly: f64, eng: [bool; 4], r: f64) -> Value {
    let t = |b: bool| if b { "E" } else { "A" };
    json!({ "metodo": metodo, "lx": lx, "ly": ly, "g": 4.5, "q": 2.0, "gf": 1.4, "h": 12, "c": 2.5, "fck": 25, "fyk": 500, "gc": 1.4, "gs": 1.15, "uso": "piso",
        "bordas": { "esq": t(eng[0]), "dir": t(eng[1]), "inf": t(eng[2]), "sup": t(eng[3]) }, "modo": "razao", "r": r, "X": { "esq": 0, "dir": 0, "inf": 0, "sup": 0 },
        "padrao45": false, "negAdot": {}, "escolhas": {}, "pp": 3 })
}
/// Johansen: laje isótropa com engastes de razão i equivale à apoiada com os lados reduzidos; a ortotropia entra pela afinidade.
#[test]
fn ruptura_pela_formula_de_johansen() {
    let mut s = Sorte(109);
    for _ in 0..300 {
        let (lx, ly, r) = (s.de(3.0, 6.0), s.de(3.0, 6.0), s.de(1.5, 2.5));
        let eng = [s.u() < 0.5, s.u() < 0.5, s.u() < 0.5, s.u() < 0.5];
        let e = laje("ruptura", lx, ly, eng, r);
        let o = chama("VigaLajes.dimensionar", e.clone());
        assert_eq!(o["ok"], json!(true), "{o}\n{e}");
        let pd = n(&o, "pd");
        // mx = m e my = K·m, com K = (menor/maior)² levado ao vão maior: o lado l paralelo a y vira l/√(my/mx)
        let k = (lx.min(ly) / lx.max(ly)).powi(2);
        let mi = if lx <= ly { k } else { 1.0 / k }; // my/mx
        let red = |a: bool, b: bool| 2.0 / ((1.0 + if a { r } else { 0.0 }).sqrt() + (1.0 + if b { r } else { 0.0 }).sqrt());
        let (a, b) = (lx * red(eng[0], eng[1]), ly / mi.sqrt() * red(eng[2], eng[3]));
        let (a, b) = (a.min(b), a.max(b));
        let mx = pd * a * a / 24.0 * ((3.0 + (a / b).powi(2)).sqrt() - a / b).powi(2);
        perto("Mx", n(&o, "Mx"), mx, 1e-4, &e);
        perto("My", n(&o, "My"), mi * mx, 1e-4, &e);
        for (b, v, l) in [("esq", eng[0], mx), ("dir", eng[1], mx), ("inf", eng[2], mi * mx), ("sup", eng[3], mi * mx)] {
            assert!((n(&o["neg"], b) - if v { r * l } else { 0.0 }).abs() < 1e-3 * mx, "{b}\n{e}");
        }
        // as reações fecham com a carga
        let re = &o["reacoes"]["R"];
        perto("ΣR", (n(re, "esq") + n(re, "dir")) * ly + (n(re, "inf") + n(re, "sup")) * lx, n(&o, "pk") * lx * ly, 0.05, &e);
    }
}
#[test]
fn elementos_finitos_por_diferencas_finitas() {
    for (lx, ly) in [(4.0, 4.0), (4.0, 5.0), (4.0, 7.0), (5.0, 3.5)] {
        for eng in [[false; 4], [false, true, false, true], [true, true, false, false], [false, true, true, true], [true; 4]] {
            let e = laje("mef", lx, ly, eng, 2.0);
            let o = chama("VigaLajes.dimensionar", e.clone());
            assert_eq!(o["ok"], json!(true), "{o}\n{e}");
            let (p, g) = (placa(ly / lx, eng, 12).0, placa(ly / lx, eng, 24).0);
            let v = |j: usize| (4.0 * g[j] - p[j]) / 3.0 * n(&o, "pd") * lx * lx;
            for (b, j) in [("dir", 2), ("sup", 3)] { if v(j) > 1e-6 { perto(&format!("negativo {b}"), n(&o["neg"], b), v(j), 0.01, &e); } }
            // o positivo do programa soma a torção: nunca fica abaixo do da placa, e no vão menor quase não muda
            for (k, j) in [("Mx", 0), ("My", 1)] {
                assert!(n(&o, k) >= v(j) * 0.995, "{k}: {} < {}\n{e}", n(&o, k), v(j));
                if v(j) >= v(1 - j) { perto(k, n(&o, k), v(j), 0.05, &e); }
            }
        }
    }
}
