//! DXF da Viga completa: elevação com os estribos no lugar, barras extraídas em cima e embaixo, cortes, dobras, relação do aço e
//! notas. O resultado vem de `fce_core::vigas::detalhe`, que traz o traçado de cada barra.
use super::{b, camada, curto, inteiro, js, l, n, num, s, tam, Arquivo, Caixa, Camada, Escrita};
use fce_core::js::{jmax, jmin, jround};
use serde_json::Value;

/// Gancho de 90° medido por fora: pino, barra e reta de 8Ø.
fn perna(phi: f64) -> f64 { (if phi < 20.0 { 2.5 } else { 4.0 } + 9.0) * phi / 10.0 }
fn topo(p: &Value, i: usize) -> f64 { p["vaos"][i]["topo"].as_f64().unwrap_or(0.0) }

/// `a` e `b`: pontas do trecho reto, em cm a partir do eixo de P1; `g`: perna dobrada em cada ponta (por fora); `alca`: alça horizontal.
struct Barra<'a> { q: &'a Value, a: f64, b: f64, eixo: usize, g: [f64; 2], alca: [bool; 2] }

fn barras<'a>(r: &'a Value, p: &Value, x: &dyn Fn(usize) -> f64) -> Vec<Barra<'a>> {
    let nv = l(p, "vaos").len();
    let mut o = vec![];
    for q in l(&r["ferros"], "itens") {
        let (f, phi, vao) = (&q["forma"], n(q, "phi"), n(q, "vao") as usize);
        match s(q, "onde") {
            "inf" | "porta" | "pele" => {
                let g = |k: &str| if b(f, k) { perna(phi) } else { 0.0 };
                o.push(Barra { q, a: x(vao) + n(f, "x0") * 100.0, b: x(vao) + n(f, "x1") * 100.0, eixo: vao, g: [g("g0"), g("g1")], alca: [false; 2] });
            }
            "sup" => {
                let k = n(f, "no") as usize;
                let Some(c) = l(r, "cortesSup").iter().chain(l(r, "cortesDir")).find(|z| z.is_object() && (z["pos"] == q["pos"] || z["pos2"] == q["pos"])) else { continue };
                let (gancho, degrau) = (b(c, "gancho"), n(c, "degrau"));
                let cauda = if gancho && degrau == 0.0 { n(&p["apoios"][k], "larg") / 2.0 - n(p, "cob") } else { 0.0 };
                let deg = if gancho { degrau } else { 0.0 };
                let (mut a, mut z) = (x(k) - n(f, "esq") * 100.0, x(k) + n(f, "dir") * 100.0);
                let (e, d) = (b(f, "g0") || cauda > 0.0 && k == 0, b(f, "g1") || cauda > 0.0 && k == nv);
                if k == 0 { a -= cauda; }
                if k == nv { z += cauda; }
                o.push(Barra { q, a, b: z, eixo: k, g: [if e { perna(phi) + deg } else { 0.0 }, if d { perna(phi) + deg } else { 0.0 }], alca: [b(f, "a0"), b(f, "a1")] });
            }
            _ => {}
        }
    }
    o
}

#[derive(PartialEq)]
enum Dobra { Reta, U, Fechado }
/// Estribos fechados (b × h por fora, gancho em cada ponta) e grampos em U (perna dobrada para os dois lados de b).
struct Peca<'a> { q: &'a Value, vezes: f64, tipo: Dobra, b: f64, h: f64, gancho: f64 }

fn pecas<'a>(r: &'a Value, p: &Value) -> Vec<Peca<'a>> {
    l(&r["ferros"], "itens").iter().filter(|q| ["est", "costura", "grampo", "furo"].contains(&s(q, "onde"))).map(|q| {
        let (i, phi, cm, onde) = (n(q, "vao") as usize, n(q, "phi"), n(q, "cm"), s(q, "onde"));
        let mut bw = n(&p["vaos"][i], "bw") - 2.0 * n(p, "cob");
        let gancho = jmax(5.0 * phi / 10.0, 5.0);
        let k = if onde == "est" && n(&r["vaos"][i]["cort"], "ramos") == 4.0 { 2.0 } else { 1.0 };
        if onde == "furo" && !s(q, "desc").contains("estribo") { return Peca { q, vezes: k, tipo: Dobra::Reta, b: cm, h: 0.0, gancho }; }
        if onde == "grampo" { return Peca { q, vezes: k, tipo: Dobra::U, b: bw, h: (cm - bw) / 2.0, gancho }; }
        if k == 2.0 { bw = bw * 2.0 / 3.0; }
        Peca { q, vezes: k, tipo: Dobra::Fechado, b: bw, h: (cm / k - 2.0 * gancho - 0.3 * phi - 2.0 * bw) / 2.0, gancho }
    }).collect()
}

enum Traco { Linha(&'static str, [f64; 4]), Circulo(&'static str, f64, f64, f64), Texto(f64, f64, f64, String, i32) }

/// Largura estimada do texto.
fn tw(t: &str, h: f64) -> f64 { t.split('\n').map(tam).fold(f64::NEG_INFINITY, jmax) * h * 0.72 }

/// O desenho em cm da elevação, com o texto na altura `u`.
struct Folha { u: f64, th: f64, pr: Vec<Traco>, bx: Caixa }
impl Folha {
    fn ln(&mut self, c: &'static str, x1: f64, y1: f64, x2: f64, y2: f64) { self.pr.push(Traco::Linha(c, [x1, y1, x2, y2])); self.bx.ponto(x1, y1); self.bx.ponto(x2, y2); }
    fn cir(&mut self, c: &'static str, x: f64, y: f64, a: f64) { self.pr.push(Traco::Circulo(c, x, y, a)); self.bx.ponto(x - a, y - a); self.bx.ponto(x + a, y + a); }
    fn tx(&mut self, x: f64, y: f64, h: f64, t: &str, al: i32) {
        self.pr.push(Traco::Texto(x, y, h, t.into(), al));
        let w = tw(t, h);
        let x0 = match (al - 1) % 3 { 0 => x, 1 => x - w / 2.0, _ => x - w };
        self.bx.ponto(x0, y); self.bx.ponto(x0 + w, y - t.split('\n').count() as f64 * h * 1.67);
    }
    fn ret(&mut self, c: &'static str, x1: f64, y1: f64, x2: f64, y2: f64) { self.ln(c, x1, y1, x2, y1); self.ln(c, x2, y1, x2, y2); self.ln(c, x2, y2, x1, y2); self.ln(c, x1, y2, x1, y1); }
    fn pol(&mut self, c: &'static str, p: &[[f64; 2]]) { for (i, a) in p.iter().enumerate() { let q = p[(i + 1) % p.len()]; self.ln(c, a[0], a[1], q[0], q[1]); } }
    fn eixo(&mut self, x: f64, y1: f64, y2: f64) {
        let (mut y, mut k) = (y1, 0);
        while y > y2 { let z = jmax(y2, y - if k % 2 == 1 { 0.8 } else { 4.0 } * self.u); self.ln("EIXO_MOLDURA", x, y, x, z); y = z - 1.2 * self.u; k += 1; }
    }
    fn marca(&mut self, x: f64, y: f64) { let d = 0.45 * self.u; self.ln("ANOTACAO", x - d, y - d, x + d, y + d); }
    fn cota_h(&mut self, x1: f64, x2: f64, y: f64, t: &str) { self.ln("ANOTACAO", x1, y, x2, y); self.marca(x1, y); self.marca(x2, y); self.tx((x1 + x2) / 2.0, y + 1.5 * self.u, self.th, t, 2); }
    fn cota_v(&mut self, y1: f64, y2: f64, x: f64, t: &str) { self.ln("ANOTACAO", x, y1, x, y2); self.marca(x, y1); self.marca(x, y2); self.tx(x + -0.8 * self.u, (y1 + y2) / 2.0 + 0.45 * self.u, self.th, t, 3); }
}

/// Uma peça das fileiras de baixo: largura, altura e o desenho a partir do canto de cima.
struct Celula<'a> { w: f64, h: f64, f: Box<dyn Fn(&mut Folha, f64, f64) + 'a> }

fn chamada(q: &Value) -> String { format!("{} {} Ø{} C={}", js(n(q, "n")), s(q, "pos"), curto(n(q, "phi")), js(n(q, "cm"))) }

fn contorno(v: &Value) -> Vec<[f64; 2]> {
    let (a, h, sec) = (n(v, "bw") / 2.0, n(v, "h"), s(v, "secao"));
    if sec == "R" { return vec![[-a, 0.0], [a, 0.0], [a, h], [-a, h]]; }
    let (e, m) = (if sec == "T" { n(v, "bf") / 2.0 } else { n(v, "bf") - a }, h - n(v, "hf"));
    match sec {
        "T" => vec![[-a, 0.0], [a, 0.0], [a, m], [e, m], [e, h], [-e, h], [-e, m], [-a, m]],
        "L" => vec![[-a, 0.0], [a, 0.0], [a, m], [e, m], [e, h], [-a, h]],
        _ => vec![[-a, 0.0], [e, 0.0], [e, n(v, "hf")], [a, n(v, "hf")], [a, h], [-a, h]],
    }
}

/// Barras de uma seção: distância ao eixo da alma e distância da face, os cantos primeiro.
fn fila(p: &Value, a: &Value, bw: f64, phit: f64) -> Vec<[f64; 2]> {
    let f = n(a, "phi") / 10.0;
    let (u, av) = (n(p, "cob") + phit / 10.0 + f / 2.0, jmax(jmax(2.0, f), 0.5 * n(p, "dmax") / 10.0));
    let mut o = vec![];
    for (k, q) in l(a, "camadas").iter().enumerate() {
        let q = q.as_f64().unwrap_or(0.0) as usize;
        for z in 0..q {
            let j = if z % 2 == 1 { q - 1 - (z >> 1) } else { z >> 1 };
            o.push([if q == 1 { -bw / 2.0 + u } else { -bw / 2.0 + u + (bw - 2.0 * u) * j as f64 / (q as f64 - 1.0) }, u + k as f64 * (f + av)]);
        }
    }
    o
}

/// Um lado do corte: o arranjo, quantas barras aparecem e as posições com a quantidade de cada uma.
struct Lado<'a> { arr: &'a Value, n: usize, pos: Vec<(&'a str, f64)> }
impl Lado<'_> {
    fn texto(&self) -> String { format!("{} Ø{}", self.pos.iter().map(|q| format!("{} {}", js(q.1), q.0)).collect::<Vec<_>>().join(" + "), curto(n(self.arr, "phi"))) }
}

struct Escala { u: f64, sf: f64, larg: f64, den: f64, sec_den: f64 }

fn montar(r: &Value, p: &Value, prancha: bool, esc: &Escala) -> Folha {
    let (vaos, ap, rv, u, sf, cob) = (l(p, "vaos"), l(p, "apoios"), l(r, "vaos"), esc.u, esc.sf, n(p, "cob"));
    let (nv, th) = (vaos.len(), 0.85 * u);
    let mut ini = vec![0.0];
    for v in vaos { ini.push(ini[ini.len() - 1] + n(v, "L") * 100.0); }
    let x = |k: usize| ini[k];
    let tp = |i: usize| topo(p, i);
    let fd = |i: usize| tp(i) - n(&vaos[i], "h");
    let livre = |k: usize| s(&ap[k], "tipo") == "livre";
    let meia = |k: usize| if livre(k) { 0.0 } else { n(&ap[k], "larg") / 2.0 };
    let bars = barras(r, p, &x);
    let mut d = Folha { u, th, pr: vec![], bx: Caixa::vazia() };

    let (mut cume, mut fundo) = (f64::NEG_INFINITY, f64::INFINITY);
    for i in 0..nv { cume = jmax(cume, tp(i)); fundo = jmin(fundo, fd(i)); }
    let (xe, xd, alav) = (x(0) - meia(0), x(nv) + meia(nv), vaos.iter().any(|v| v["alav"].is_object()));

    // ---- elevação: contorno, apoios, mesa e furos
    // até onde o topo do vão i vai no apoio k, além do eixo
    let ponta = |i: usize, k: usize| {
        if k == 0 || k == nv { return meia(k); }
        let o = if k == i { i - 1 } else { i + 1 };
        if tp(i) > tp(o) + 0.1 { meia(k) } else if tp(i) < tp(o) - 0.1 { -meia(k) } else { 0.0 }
    };
    let alt_furo = |f: &Value| if s(f, "tipo") == "circ" { n(f, "b") } else { n(f, "h") };
    for (i, v) in vaos.iter().enumerate() {
        let (a, z) = (x(i) + meia(i), x(i + 1) - meia(i + 1));
        d.ln("CONCRETO", x(i) - ponta(i, i), tp(i), x(i + 1) + ponta(i, i + 1), tp(i));
        d.ln("CONCRETO", a, fd(i), z, fd(i));
        if s(v, "secao") != "R" { let y = if s(v, "secao") == "LI" { fd(i) + n(v, "hf") } else { tp(i) - n(v, "hf") }; d.ln("CONCRETO", a, y, z, y); }
        if i + 1 < nv && (tp(i) - tp(i + 1)).abs() > 0.1 { let xs = x(i + 1) + ponta(i, i + 1); d.ln("CONCRETO", xs, tp(i), xs, tp(i + 1)); }
        for (j, f) in l(v, "furos").iter().enumerate() {
            let (cx, cy, h, bf) = (x(i) + n(f, "x") * 100.0, fd(i) + n(f, "y"), alt_furo(f), n(f, "b"));
            if s(f, "tipo") == "circ" { d.cir("CORTE", cx, cy, bf / 2.0) } else { d.ret("CORTE", cx - bf / 2.0, cy - h / 2.0, cx + bf / 2.0, cy + h / 2.0) }
            d.tx(cx, cy + 0.5 * u, th, &format!("F{}", j + 1), 2);
            let q = &rv[i]["furos"][j]["quadro"];
            for (z, lado) in [("sup", 1.0), ("inf", -1.0)] {
                let z = &q[z];
                if z["arr"].is_object() { let (y, c) = (cy + lado * (h / 2.0 + cob), n(z, "comp") / 2.0); d.ln("ARMADURA", cx - c, y, cx + c, y); }
            }
        }
    }
    let pe = 30.0;                                // trecho do pilar desenhado abaixo da viga, só ilustrativo
    for k in 0..=nv {
        let (esq, dir) = ((k > 0).then(|| fd(k - 1)), (k < nv).then(|| fd(k)));
        let (zf, m) = (jmin(esq.unwrap_or(f64::INFINITY), dir.unwrap_or(f64::INFINITY)), meia(k));
        if livre(k) { let i = if k > 0 { nv - 1 } else { 0 }; d.ln("CONCRETO", x(k), tp(i), x(k), fd(i)); continue; }
        // sapata da divisa: o vão vizinho é o balanço da viga alavanca
        let mut sap = None;
        if k > 0 && vaos[k - 1]["alav"].is_object() && livre(k - 1) { sap = Some(&vaos[k - 1]["alav"]); }
        if k < nv && vaos[k]["alav"].is_object() && livre(k + 1) { sap = Some(&vaos[k]["alav"]); }
        if let Some(sp) = sap {
            let a = n(sp, "A") / 2.0;
            d.ret("CONCRETO", x(k) - a, zf - 40.0, x(k) + a, zf);
            if esq.unwrap_or(0.0) > zf { d.ln("CONCRETO", x(k) - m, esq.unwrap_or(0.0), x(k) - m, zf); }
            if dir.unwrap_or(0.0) > zf { d.ln("CONCRETO", x(k) + m, dir.unwrap_or(0.0), x(k) + m, zf); }
        } else {
            d.ln("CONCRETO", x(k) - m, esq.unwrap_or(tp(0)), x(k) - m, zf - pe); d.ln("CONCRETO", x(k) + m, dir.unwrap_or(tp(nv - 1)), x(k) + m, zf - pe);
            d.ln("CONCRETO", x(k) - m, zf - pe, x(k) + m, zf - pe);
        }
        d.eixo(x(k), cume + 2.0 * u, fundo - 40.0 - 2.0 * u); d.tx(x(k), fundo - 40.0 - 2.6 * u, u, &format!("P{}", k + 1), 2);
    }
    for (i, v) in vaos.iter().enumerate() {
        if !v["alav"].is_object() { continue; }
        let x1 = if livre(i) { x(i) } else { x(i + 1) };
        let x2 = x1 + if livre(i) { 1.0 } else { -1.0 } * n(&v["alav"], "ap");
        d.ln("CONCRETO", x1, tp(i), x1, tp(i) + pe); d.ln("CONCRETO", x2, tp(i), x2, tp(i) + pe); d.ln("CONCRETO", x1, tp(i) + pe, x2, tp(i) + pe);
    }

    // ---- estribos no espaçamento do cálculo, interrompidos nos furos
    let yz = fundo - 40.0 - 8.0 * u;
    for (i, v) in vaos.iter().enumerate() {
        let (c, comp) = (&rv[i]["cort"], n(v, "L") * 100.0);
        let (ya, yb, zonas) = (tp(i) - cob, fd(i) + cob, l(c, "zonas"));
        let mut xs = vec![];
        for (j, z) in zonas.iter().enumerate() {
            let (x0, x1, nz) = (n(z, "x0"), n(z, "x1"), n(z, "n"));
            for q in 0..nz as usize { xs.push((x0 + (x1 - x0) * q as f64 / nz) * 100.0); }
            let t = format!("{} {} Ø{} c/{}", js(if zonas.len() == 1 { n(c, "nTotal") } else { nz + if j == 0 { 1.0 } else { 0.0 } }), s(c, "pos"), curto(n(c, "phi")), curto(n(z, "s")));
            let (za, zb) = (x(i) + x0 * 100.0, x(i) + x1 * 100.0);
            d.ln("ANOTACAO", za, yz, zb, yz); d.marca(za, yz); d.marca(zb, yz);
            d.tx((za + zb) / 2.0, yz + if tw(&t, th) < zb - za || j % 2 == 0 { 1.5 } else { -0.4 } * u, th, &t, 2);
        }
        xs.push(comp);
        for mut e in xs {
            if e == 0.0 && livre(i) { e = cob; }
            if e == comp && livre(i + 1) { e -= cob; }
            let mut trechos = vec![[yb, ya]];
            for f in l(v, "furos") {
                let (h, y) = (alt_furo(f), fd(i) + n(f, "y"));
                if (e - n(f, "x") * 100.0).abs() < n(f, "b") / 2.0 { trechos = vec![[yb, y - h / 2.0 - 1.0], [y + h / 2.0 + 1.0, ya]]; }
            }
            for t in trechos { if t[1] > t[0] { d.ln("ARMADURA", x(i) + e, t[0], x(i) + e, t[1]); } }
        }
    }
    // ---- cotas: apoios e vãos livres, depois eixos
    let y1 = yz - 5.0 * u; let y2 = y1 - 4.0 * u;
    let mut faces = vec![];
    for k in 0..=nv { faces.push(x(k) - meia(k)); if meia(k) != 0.0 { faces.push(x(k) + meia(k)); } }
    for q in faces.windows(2) { if q[1] - q[0] > 0.1 { d.cota_h(q[0], q[1], y1, &curto(q[1] - q[0])); } }
    for (i, v) in vaos.iter().enumerate() { d.cota_h(x(i), x(i + 1), y2, &format!("V{}  {}/{}  L={}", i + 1, curto(n(v, "bw")), curto(n(v, "h")), curto(n(v, "L") * 100.0))); }

    // ---- barras extraídas: em cima, as dos apoios e o porta-estribo; embaixo, as do vão e as laterais. Uma linha para cada grupo que não encoste
    let faixa = |d: &mut Folha, onde: &str, y0: f64, sobe: bool| -> f64 {
        let lista: Vec<&Barra> = bars.iter().filter(|q| s(q.q, "onde") == onde).collect();
        let mut linhas: Vec<Vec<[f64; 2]>> = vec![];
        let alt = lista.iter().fold(0.0, |a, q| jmax(a, jmax(q.g[0], q.g[1])));
        let passo = jmax(5.2 * u, alt + 4.0 * u);
        for q in lista {
            let t = chamada(q.q) + if q.alca[0] || q.alca[1] { " (alça horizontal)" } else { "" };
            let (w, m) = (jmax(q.b - q.a, tw(&t, th)) / 2.0 + 2.0 * u, (q.a + q.b) / 2.0);
            let mut z = 0;
            while z < linhas.len() && linhas[z].iter().any(|t| m - w < t[1] && m + w > t[0]) { z += 1; }
            if z == linhas.len() { linhas.push(vec![]); }
            linhas[z].push([m - w, m + w]);
            let y = if sobe { y0 + z as f64 * passo + if alt != 0.0 { alt } else { 2.0 * u } } else { y0 - z as f64 * passo };
            let (g, ex, dt) = (if sobe { -1.0 } else { 1.0 }, x(q.eixo), if sobe { 0.0 } else { 1.2 * u });
            d.ln("ARMADURA", q.a, y, q.b, y);
            if q.g[0] != 0.0 { d.ln("ARMADURA", q.a, y, q.a, y + g * q.g[0]); d.tx(q.a - 0.4 * u, y + g * q.g[0] + dt, th, &inteiro(q.g[0]), 3); }
            if q.g[1] != 0.0 { d.ln("ARMADURA", q.b, y, q.b, y + g * q.g[1]); d.tx(q.b + 0.4 * u, y + g * q.g[1] + dt, th, &inteiro(q.g[1]), 1); }
            if q.alca[0] { d.cir("ARMADURA", q.a + 0.4 * u, y, 0.4 * u); }
            if q.alca[1] { d.cir("ARMADURA", q.b - 0.4 * u, y, 0.4 * u); }
            d.tx(m, y + 1.6 * u, th, &t, 2);
            // distâncias das pontas ao eixo do apoio: em cima, para os dois lados; embaixo, do começo até o eixo da esquerda
            if onde == "sup" {
                let (e, f) = (jround(ex - q.a), jround(q.b - ex));
                d.ln("ANOTACAO", ex, y - 0.6 * u, ex, y + 0.6 * u);
                if e > 0.0 { let t = js(e); d.tx(if q.g[0] != 0.0 && e < tw(&t, th) + u { q.a } else { ex } - 0.4 * u, y - 0.3 * u, th, &t, 3); }
                if f > 0.0 { let t = js(f); d.tx(if q.g[1] != 0.0 && f < tw(&t, th) + u { q.b } else { ex } + 0.4 * u, y - 0.3 * u, th, &t, 1); }
            } else {
                let (t, i, dobra) = (jround(q.b - q.a), jround(q.a - ex), q.g[0] != 0.0 || q.g[1] != 0.0);
                if dobra || i > cob {
                    let t = (if dobra { format!("reto {}", js(t)) } else { String::new() }) + &if i > cob && onde == "inf" { format!("a {} do eixo de P{}", js(i), q.eixo + 1) } else { String::new() };
                    d.tx(m, y - 0.3 * u, th, &t, 2);
                }
            }
        }
        linhas.len() as f64 * passo
    };
    let acima = cume + if alav { pe } else { 0.0 } + 6.0 * u;
    let mut hs = faixa(&mut d, "sup", acima, true);
    hs += faixa(&mut d, "porta", acima + hs, true);
    let yb0 = y2 - 5.0 * u;
    let mut hb = faixa(&mut d, "inf", yb0, false);
    hb += faixa(&mut d, "pele", yb0 - hb, false);
    let yt = acima + hs + 5.5 * u;
    let nome = s(p, "nome");
    d.tx(xe, yt + 5.6 * u, 1.8 * u, &format!("DETALHAMENTO DE VIGA{}", if nome.is_empty() { String::new() } else { format!(" {nome}") }), 1);
    d.tx(xe, yt + 1.6 * u, 1.3 * u, &if prancha { format!("ELEVAÇÃO 1:{}", js(esc.den)) } else { "ELEVAÇÃO (cm real)".into() }, 1);

    // ---- cortes, dobras, relação do aço e notas em fileiras, da esquerda para a direita
    let mut cel: Vec<Celula> = vec![];
    let mut letras = 0u8;
    let mut corte = |d: &mut Folha, i: usize, xc: f64, titulo: String, cima: Lado, baixo: Lado| -> Celula {
        let letra = if letras < 26 { ((b'A' + letras) as char).to_string() } else { format!("A{}", (b'A' + letras - 26) as char) };
        letras += 1;
        let (v, rr) = (&vaos[i], &rv[i]);
        let (c, cont, pele, bw, hv, ret) = (&rr["cort"], contorno(v), &rr["pele"], n(v, "bw"), n(v, "h"), s(v, "secao") == "R");
        let x0 = cont.iter().fold(f64::INFINITY, |a, q| jmin(a, q[0])) * sf;
        let (w, h) = (cont.iter().fold(f64::NEG_INFINITY, |a, q| jmax(a, q[0])) * sf - x0, hv * sf);
        let mut txt = vec![cima.texto()];
        if pele.is_object() { txt.push(format!("2x{} {} Ø{}", js(n(pele, "n")), s(pele, "pos"), curto(n(pele, "phi")))); }
        txt.push(format!("{} Ø{}{}", s(c, "pos"), curto(n(c, "phi")), if n(c, "ramos") == 4.0 { ", 4 ramos" } else { "" }));
        txt.push(baixo.texto());
        let t = format!("CORTE {letra}{}", if prancha { format!(" 1:{}", js(esc.sec_den)) } else { String::new() });
        let lt = txt.iter().map(|t| tw(t, th)).fold(f64::NEG_INFINITY, jmax);
        d.ln("EIXO_MOLDURA", xc, tp(i) + 0.5 * u, xc, tp(i) + 2.5 * u); d.ln("EIXO_MOLDURA", xc, fd(i) - 0.5 * u, xc, fd(i) - 2.5 * u); d.tx(xc + 0.4 * u, tp(i) + 2.6 * u, u, &letra, 1);
        let mesa = if ret { 0.0 } else { 3.5 * u };
        let phit = n(c, "phi");
        let pontos: Vec<([f64; 2], f64)> = fila(p, cima.arr, bw, phit).into_iter().take(cima.n).map(|q| ([q[0], hv - q[1]], n(cima.arr, "phi")))
            .chain(fila(p, baixo.arr, bw, phit).into_iter().take(baixo.n).map(|q| (q, n(baixo.arr, "phi")))).collect();
        Celula { w: jmax(jmax(6.0 * u + w + 2.0 * u + lt, tw(&t, 1.2 * u)), tw(&titulo, th)), h: h + 9.5 * u + mesa, f: Box::new(move |d, xc, yc| {
            d.tx(xc, yc, 1.2 * u, &t, 1); d.tx(xc, yc - 2.1 * u, th, &titulo, 1);
            let (ox, oy) = (xc + 6.0 * u - x0, yc - 5.0 * u - mesa - h);
            let pt = |a: f64, b: f64| [ox + a * sf, oy + b * sf];
            d.pol("CORTE", &cont.iter().map(|q| pt(q[0], q[1])).collect::<Vec<_>>());
            let (bi, y0) = (bw - 2.0 * cob, -bw / 2.0 + cob);
            for y in if n(c, "ramos") == 4.0 { vec![[y0, y0 + bi * 2.0 / 3.0], [y0 + bi / 3.0, y0 + bi]] } else { vec![[y0, y0 + bi]] } {
                let (a, z) = (pt(y[0], cob), pt(y[1], hv - cob)); d.ret("ARMADURA", a[0], a[1], z[0], z[1]);
            }
            for (q, phi) in &pontos { let a = pt(q[0], q[1]); d.cir("ARMADURA", a[0], a[1], phi / 20.0 * sf); }
            if pele.is_object() {
                let fp = n(pele, "phi");
                for z in 1..=n(pele, "n") as usize { for lado in [-1.0, 1.0] {
                    let a = pt(lado * (bw / 2.0 - cob - phit / 10.0 - fp / 20.0), n(&rr["inf"]["arr"], "cg") + z as f64 * n(pele, "esp"));
                    d.cir("ARMADURA", a[0], a[1], fp / 20.0 * sf);
                } }
            }
            let (e, z) = (pt(-bw / 2.0, 0.0), pt(bw / 2.0, hv));
            d.cota_h(e[0], z[0], e[1] - 3.0 * u, &curto(bw)); d.cota_v(e[1], z[1], ox + x0 - 1.5 * u, &curto(hv));
            if !ret { d.cota_h(ox + x0, ox + x0 + w, z[1] + 1.5 * u, &format!("bf {}, hf {}", curto(n(v, "bf")), curto(n(v, "hf")))); }
            for (j, t) in txt.iter().enumerate() { d.tx(ox + x0 + w + 1.5 * u, z[1] - j as f64 * jmax(1.8 * u, (h - 1.5 * u) / (txt.len() as f64 - 1.0)), th, t, 1); }
        }) }
    };
    let duas = |a: &'_ Value, ka: &str, kb: &str| -> Vec<(String, f64)> {
        let mut o = vec![(s(a, "pos").to_string(), n(a, ka))];
        if n(a, kb) > 0.0 { o.push((s(a, "pos2").to_string(), n(a, kb))); }
        o
    };
    fn emp(q: &[(String, f64)]) -> Vec<(&str, f64)> { q.iter().map(|q| (q.0.as_str(), q.1)).collect() }
    for (i, v) in vaos.iter().enumerate() {
        let (rr, k) = (&rv[i], &rv[i]["corte"]);
        let (porta, inf) = (&rr["porta"], &rr["inf"]["arr"]);
        let np = n(porta, "n");
        let c = corte(&mut d, i, x(i) + n(v, "L") * 50.0, format!("V{}, meio do vão", i + 1), Lado { arr: porta, n: np as usize, pos: vec![(s(rr, "portaPos"), np)] },
            Lado { arr: inf, n: n(inf, "n") as usize, pos: emp(&duas(k, "corridas", "cortadas")) });
        cel.push(c);
    }
    for (z, c) in l(r, "cortesSup").iter().chain(l(r, "cortesDir")).enumerate() {
        if !c.is_object() { continue; }
        let no = z % (nv + 1);
        let sup = &r[if z > nv { "supDir" } else { "sup" }][no];
        let i = n(if n(c, "degrau") != 0.0 { c } else { sup }, "vao") as usize;
        let fora = if b(c, "divisa") { 4.0 } else { meia(no) + 2.0 };   // na sapata da divisa o corte fica junto do eixo
        let (arr, k, inf) = (&sup["arr"], &rv[i]["corte"], &rv[i]["inf"]["arr"]);
        let c = corte(&mut d, i, if no == i { x(no) + fora } else { x(no) - fora }, format!("V{}, no apoio P{}", i + 1, no + 1), Lado { arr, n: n(arr, "n") as usize, pos: emp(&duas(c, "longas", "curtas")) },
            Lado { arr: inf, n: n(k, "corridas") as usize, pos: vec![(s(k, "pos"), n(k, "corridas"))] });
        cel.push(c);
    }
    for o in pecas(r, p) {
        let (q, reta) = (o.q, o.tipo == Dobra::Reta);
        let deitado = o.tipo == Dobra::U || s(q, "onde") == "costura";      // a perna corre ao longo da viga
        let (w, h) = if deitado { (o.h * sf, jmax(o.b, 1.0) * sf) } else if reta { (jmin(n(q, "cm"), 40.0 * u), 0.0) } else { (o.b * sf, o.h * sf) };
        let t1 = chamada(q);
        let t2 = format!("V{}, {}{}", n(q, "vao") + 1.0, s(q, "desc"), if o.vezes == 2.0 { format!(", 2 peças de C={}", curto(n(q, "cm") / 2.0)) } else { String::new() });
        cel.push(Celula { w: jmax(jmax(w + 7.0 * u, tw(&t1, u)), tw(&t2, th)), h: h + 9.5 * u, f: Box::new(move |d, xc, yc| {
            d.tx(xc, yc, u, &t1, 1); d.tx(xc, yc - 1.8 * u, th, &t2, 1);
            let (a, z, c) = (xc + 5.0 * u, yc - 5.0 * u - h, "ESQUEMA");
            if reta { return d.ln(c, a, z, a + w, z); }
            if o.tipo == Dobra::U { d.ln(c, a, z, a + w, z); d.ln(c, a + w, z, a + w, z + h); d.ln(c, a + w, z + h, a, z + h); }
            else { d.ret(c, a, z, a + w, z + h); let g = o.gancho * sf * 0.7; d.ln(c, a, z + h - 0.25 * u, a + g, z + h - 0.25 * u - g); d.ln(c, a + 0.25 * u, z + h, a + 0.25 * u + g, z + h - g); }
            d.cota_h(a, a + w, z - 3.0 * u, &inteiro(if deitado { o.h } else { o.b })); d.cota_v(z, z + h, a - 1.5 * u, &inteiro(if deitado { o.b } else { o.h }));
        }) });
    }

    // relação do aço, em colunas de até 22 linhas, e resumo por bitola
    let fyk = n(p, "fyk");
    let aco = if fyk >= 600.0 { "CA-60" } else if fyk >= 400.0 { "CA-50" } else { "CA-25" };
    let rh = 2.2 * u;
    let tabela = |titulo: String, cols: Vec<f64>, linhas: Vec<Vec<String>>| -> Celula {
        let w = cols.iter().fold(0.0, |a, c| a + c * u);
        Celula { w, h: rh * linhas.len() as f64 + 2.6 * u, f: Box::new(move |d, xc, yc| {
            d.tx(xc, yc, 1.2 * u, &titulo, 1);
            let y = yc - 2.6 * u;
            for (i, l) in linhas.iter().enumerate() {
                let yl = y - i as f64 * rh; d.ln("ANOTACAO", xc, yl, xc + w, yl);
                let mut e = xc;
                for (j, t) in l.iter().enumerate() { d.tx(if j > 0 { e + cols[j] * u / 2.0 } else { e + 0.6 * u }, yl - 0.5 * u, th, t, if j > 0 { 2 } else { 1 }); e += cols[j] * u; }
            }
            let y9 = y - linhas.len() as f64 * rh; d.ln("ANOTACAO", xc, y9, xc + w, y9);
            let mut e = xc; d.ln("ANOTACAO", e, y, e, y9);
            for c in &cols { e += c * u; d.ln("ANOTACAO", e, y, e, y9); }
        }) }
    };
    let itens = l(&r["ferros"], "itens");
    let onde = |q: &Value| if ["sup", "grampo"].contains(&s(q, "onde")) { s(q, "desc").to_string() } else { format!("V{}, {}", n(q, "vao") + 1.0, s(q, "desc")) };
    let cd = itens.iter().map(|q| tam(&onde(q))).fold(f64::NEG_INFINITY, jmax) * 0.62 + 1.2;
    let texto = |t: &[&str]| t.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    for (k, parte) in itens.chunks(22).enumerate() {
        let mut linhas = vec![texto(&["POS", "ONDE", "Ø mm", "Q", "C (cm)", "total (m)", "kg"])];
        for q in parte { let (nq, cm) = (n(q, "n"), n(q, "cm")); linhas.push(vec![s(q, "pos").into(), onde(q), curto(n(q, "phi")), js(nq), js(cm), num(nq * cm / 100.0, 1), num(n(q, "kg"), 1)]); }
        cel.push(tabela(format!("RELAÇÃO DO AÇO {aco}{}", if k > 0 { " (continuação)" } else { "" }), vec![5.0, cd, 5.0, 5.0, 7.0, 8.0, 7.0], linhas));
    }
    let mut fi: Vec<[f64; 3]> = vec![];
    for q in itens {
        let phi = n(q, "phi");
        let k = fi.iter().position(|f| f[0] == phi).unwrap_or_else(|| { fi.push([phi, 0.0, 0.0]); fi.len() - 1 });
        fi[k][1] += n(q, "n") * n(q, "cm") / 100.0; fi[k][2] += n(q, "kg");
    }
    fi.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let kg = n(&r["ferros"], "kg");
    let mut linhas = vec![texto(&["Ø mm", "total (m)", "kg"])];
    linhas.extend(fi.iter().map(|f| vec![curto(f[0]), num(f[1], 1), num(f[2], 1)]));
    linhas.push(vec!["Total".into(), String::new(), num(kg, 1)]); linhas.push(vec!["+ 10 %".into(), String::new(), num(kg * 1.1, 1)]);
    cel.push(tabela("RESUMO".into(), vec![8.0, 9.0, 9.0], linhas));

    let notas = notas(r, p, aco);
    cel.push(Celula { w: LC * th * 0.72, h: notas.len() as f64 * th * 1.67 + 2.6 * u, f: Box::new(move |d, xc, yc| { d.tx(xc, yc, 1.2 * u, "NOTAS", 1); d.tx(xc, yc - 2.6 * u, th, &notas.join("\n"), 1); }) });

    let (mut xc, mut yc, mut alt, lim) = (xe, yb0 - hb - 4.0 * u, 0.0, xe + jmax(esc.larg, xd - xe));
    for c in &cel {
        if xc > xe && xc + c.w > lim { xc = xe; yc -= alt + 3.0 * u; alt = 0.0; }
        (c.f)(&mut d, xc, yc); xc += c.w + 4.0 * u; alt = jmax(alt, c.h);
    }
    drop(cel);
    d
}

/// Letras por linha das notas.
const LC: f64 = 84.0;

/// Notas do desenho, numeradas e já quebradas em linhas.
fn notas(r: &Value, p: &Value, aco: &str) -> Vec<String> {
    let itens = l(&r["ferros"], "itens");
    let (estado, pior) = (s(r, "estado"), &r["pior"]);
    let st = match estado { "ok" => "atende", "atencao" => "atende com atenção", "falha" => "NÃO ATENDE", e => e };
    let onde = if estado == "ok" || !pior.is_object() { String::new() } else { format!(" ({}{})", pior["vao"].as_f64().map_or(String::new(), |v| format!("V{}, ", v + 1.0)), s(pior, "nome").to_lowercase()) };
    let mut o = vec![
        format!("Verificação da viga: {st}{onde}. Conferir antes de executar."),
        format!("Concreto C{}, aço {aco}, cobrimento {} cm. Cotas em cm, bitolas em mm.{}", curto(n(p, "fck")), curto(n(p, "cob")), if aco == "CA-50" && itens.iter().any(|q| n(q, "phi") == 5.0) { " Ø5 é fornecido em CA-60." } else { "" }),
        "Dobras cotadas por fora. O comprimento C das barras já desconta a curvatura dos ganchos, por isso não é a soma das cotas.".into(),
        "Números sob as barras de cima: distância das pontas ao eixo do apoio.".into(),
        "Estribos contados de eixo a eixo dos apoios. A altura do pilar desenhada é só ilustrativa.".into(),
    ];
    for (i, v) in l(p, "vaos").iter().enumerate() { for (j, f) in l(v, "furos").iter().enumerate() {
        let med = if s(f, "tipo") == "circ" { format!("Ø{}", curto(n(f, "b"))) } else { format!("{} x {}", curto(n(f, "b")), curto(n(f, "h"))) };
        o.push(format!("F{} em V{}: {med} cm, centro a {} do eixo de P{} e a {} da face de baixo.", j + 1, i + 1, curto(n(f, "x") * 100.0), i + 1, curto(n(f, "y"))));
    } }
    if itens.iter().any(|q| s(q, "onde") == "furo") { o.push("Reforço de furo: a elevação mostra só as barras dos banzos. Os estribos dos banzos vão ao longo do furo e os de suspensão junto dos dois lados.".into()); }
    o.extend(l(r, "avisos").iter().filter_map(|t| t.as_str().map(String::from)));
    let mut linhas = vec![];
    for (i, t) in o.iter().enumerate() {
        let mut l = format!("{}- ", i + 1);
        for q in t.split_whitespace() { if tam(&l) + tam(q) > LC { linhas.push(l); l = "   ".into(); } l.push_str(q); l.push(' '); }
        linhas.push(l);
    }
    linhas.iter().map(|l| l.trim_end().to_string()).collect()
}

const FOLHAS: [(&str, f64, f64); 4] = [("A3", 42.0, 29.7), ("A2", 59.4, 42.0), ("A1", 84.1, 59.4), ("A0", 118.9, 84.1)];
const ESCALAS: [f64; 6] = [50.0, 75.0, 100.0, 150.0, 200.0, 300.0];

/// `r`: `fce_core::vigas::detalhe(p)`. `prancha`: folha A3 a A0, a menor em que cabe, com carimbo; senão, o desenho em cm real.
pub fn gerar(r: &Value, p: &Value, prancha: bool) -> String {
    let maior = l(p, "vaos").iter().fold(0.0, |a, v| jmax(jmax(a, n(v, "h")), n(v, if s(v, "secao") == "R" { "bw" } else { "bf" })));
    let (d, k, folha) = if prancha { escolher(r, p, maior) } else { (montar(r, p, false, &Escala { u: 5.0, sf: 1.0, larg: 900.0, den: 1.0, sec_den: 1.0 }), 1.0, None) };
    let (dx, dy) = folha.map_or((0.0, 0.0), |f| (1.8 - d.bx.x0 * k, f.2 - 1.7 - d.bx.y1 * k));
    let mut o = Escrita::default();
    for t in &d.pr {
        match t {
            Traco::Linha(c, q) => o.linha(c, q[0] * k + dx, q[1] * k + dy, q[2] * k + dx, q[3] * k + dy),
            Traco::Circulo(c, x, y, a) => o.circulo(c, x * k + dx, y * k + dy, a * k),
            Traco::Texto(x, y, h, t, al) => o.texto("ANOTACAO", x * k + dx, y * k + dy, h * k, t, *al),
        }
    }
    if let Some((nf, w, h)) = folha {
        const M: &str = "EIXO_MOLDURA";
        for (a, b, c, e) in [(0.0, 0.0, w, h), (1.0, 1.0, w - 1.0, h - 1.0), (w - 19.0, 1.0, w - 1.0, 4.6)] { o.linha(M, a, b, c, b); o.linha(M, c, b, c, e); o.linha(M, c, e, a, e); o.linha(M, a, e, a, b); }
        let nome = s(p, "nome");
        let elemento = if nome.is_empty() { "ELEMENTO:".into() } else { format!("ELEMENTO: {nome}") };
        for (i, t) in ["OBRA:", &elemento, "EMISSÃO:", &format!("FOLHA: {nf}"), "DATA:", "ESCALA: INDICADA"].iter().enumerate() {
            let (x, y) = (w - 19.0 + (i % 2) as f64 * 9.0, 4.6 - (i / 2) as f64 * 1.2);
            if i > 1 && i % 2 == 0 { o.linha(M, w - 19.0, y, w - 1.0, y); }
            o.texto("ANOTACAO", x + 0.25, y - 0.45, 0.22, t, 1);
        }
        o.linha(M, w - 10.0, 1.0, w - 10.0, 4.6);
    }
    let camadas: Vec<Camada> = [("ANOTACAO", 2), ("CONCRETO", 3), ("CORTE", 5), ("ESQUEMA", 6), ("EIXO_MOLDURA", 1), ("ARMADURA", 1)].iter().map(|c| camada(c.0, c.1, "")).collect();
    super::montar(&Arquivo { camadas: &camadas, ents: &o.0, ..Default::default() })
}

type NaFolha = (Folha, f64, Option<(&'static str, f64, f64)>);
/// A maior escala que cabe, na menor folha; se nada couber, 1:300 em A0.
fn escolher(r: &Value, p: &Value, maior: f64) -> NaFolha {
    let mut ultima = None;
    for e in ESCALAS {
        let sd = [20.0, 25.0, 50.0, 75.0, 100.0].into_iter().find(|q| *q <= e && maior / q <= 9.0).unwrap_or(e);
        for f in FOLHAS {
            let (uw, uh) = (f.1 - 3.6, f.2 - 3.4 - 4.2);             // margens e a faixa do carimbo
            let t = montar(r, p, true, &Escala { u: 0.22 * e, sf: e / sd, larg: uw * e, den: e, sec_den: sd });
            let cabe = (t.bx.x1 - t.bx.x0) / e <= uw + 0.3 && (t.bx.y1 - t.bx.y0) / e <= uh;
            let q = (t, 1.0 / e, Some(f));
            if cabe { return q; }
            ultima = Some(q);
        }
    }
    ultima.unwrap()
}
