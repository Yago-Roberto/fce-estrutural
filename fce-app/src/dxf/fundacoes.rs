//! DXF de Sapatas, Blocos, Estacas e do muro de Contenções: vistas, esquemas de dobra e relação do aço.
//! O texto segue o tamanho no papel: cada desenho é montado para uma escala, e a prancha usa a menor que cabe na folha.
use super::{b, camada, inteiro, js, l, n, num, s, tam, unicode, Arquivo, Caixa, Camada, Escrita};
use fce_core::blocos::raio_ate_face;
use fce_core::js::{jmax, jmin, to_fixed};
use serde_json::Value;
use std::f64::consts::PI;

fn fmt(v: f64, c: usize) -> String { if v.is_finite() { num(v, c) } else { "-".into() } }
fn aco(fyk: f64) -> &'static str { if fyk == 250.0 { "CA-25" } else if fyk == 600.0 { "CA-60" } else { "CA-50" } }
fn bitola(phi: f64) -> String { js(phi).replace('.', ",") }
fn teto(v: f64) -> f64 { (v - 1e-9).ceil() }

/// Trecho da reta x = v (vertical) ou y = v dentro do polígono convexo do bloco.
fn faixa(poly: &[[f64; 2]], vertical: bool, v: f64) -> Option<[f64; 2]> {
    let (k, o) = if vertical { (0, 1) } else { (1, 0) };
    let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if (a[k] - v) * (b[k] - v) > 0.0 || a[k] == b[k] { continue; }
        let s = a[o] + (b[o] - a[o]) * (v - a[k]) / (b[k] - a[k]);
        min = jmin(min, s); max = jmax(max, s);
    }
    (max > min).then_some([min, max])
}

#[derive(Clone, Copy, PartialEq)]
enum Forma { Reta(f64), Gancho1(f64, f64), Gancho2(f64, f64), Estribo(f64, f64) }
impl Forma {
    fn gancho(self) -> f64 { match self { Forma::Gancho1(_, g) | Forma::Gancho2(_, g) => g, _ => 0.0 } }
    /// Largura no esquema: o trecho reto ou o lado do estribo.
    fn largura(self) -> f64 { match self { Forma::Reta(r) | Forma::Gancho1(r, _) | Forma::Gancho2(r, _) => r, Forma::Estribo(a, _) => a } }
}
struct Barra { descricao: String, tipo: String, phi: f64, n: f64, comp: f64, esp: Option<f64>, forma: Forma }
/// Barras iguais em bitola e forma, com o comprimento de corte arredondado para cima por trecho cotado.
struct Posicao { num: usize, phi: f64, n: f64, c: f64, forma: Forma, descricoes: Vec<String>, esps: Vec<f64> }
impl Posicao {
    /// `barra`: quantidade e espaçamento de uma barra só; sem ela, a posição inteira.
    fn chamada(&self, barra: Option<(f64, Option<f64>)>) -> String {
        let (q, e) = barra.unwrap_or((self.n, if self.esps.len() == 1 { Some(self.esps[0]) } else { None }));
        format!("{} N{} Ø{}{} C={}", js(q), self.num, bitola(self.phi), e.filter(|e| *e != 0.0 && !e.is_nan()).map_or(String::new(), |e| format!(" C/{}", inteiro(e))), js(self.c))
    }
}
struct Resumo { phi: f64, total: f64, m: f64, peso: f64 }
struct Relacao { aco: &'static str, lista: Vec<Posicao>, resumo: Vec<Resumo>, peso: f64, total: f64, de: Vec<(String, usize)> }
impl Relacao {
    fn de(&self, descricao: &str) -> Option<&Posicao> { self.de.iter().rev().find(|x| x.0 == descricao).map(|x| &self.lista[x.1]) }
}

fn posicoes(barras: &[Barra], aco: &'static str) -> Relacao {
    let mut r = Relacao { aco, lista: vec![], resumo: vec![], peso: 0.0, total: 0.0, de: vec![] };
    for b in barras {
        let (forma, c) = match b.forma {
            Forma::Gancho2(x, g) if g > 0.0 => { let (x, g) = (teto(x), teto(g)); (Forma::Gancho2(x, g), x + 2.0 * g) }
            Forma::Gancho1(x, g) if g > 0.0 => { let (x, g) = (teto(x), teto(g)); (Forma::Gancho1(x, g), x + g) }
            Forma::Estribo(x, y) => { let (x, y) = (teto(x), teto(y)); (Forma::Estribo(x, y), 2.0 * x + 2.0 * y) }
            _ => { let x = teto(b.comp); (Forma::Reta(x), x) }
        };
        let k = r.lista.iter().position(|p| p.phi == b.phi && p.forma == forma).unwrap_or_else(|| {
            r.lista.push(Posicao { num: r.lista.len() + 1, phi: b.phi, n: 0.0, c, forma, descricoes: vec![], esps: vec![] }); r.lista.len() - 1
        });
        let p = &mut r.lista[k];
        p.n += b.n;
        if !p.descricoes.contains(&b.descricao) { p.descricoes.push(b.descricao.clone()); }
        if let Some(e) = b.esp { if e != 0.0 && !e.is_nan() && !p.esps.contains(&e) { p.esps.push(e); } }
        r.de.push((b.descricao.clone(), k));
    }
    for p in &r.lista {
        let t = p.n * p.c; r.total += t;
        match r.resumo.iter_mut().find(|x| x.phi == p.phi) { Some(x) => x.total += t, None => r.resumo.push(Resumo { phi: p.phi, total: t, m: 0.0, peso: 0.0 }) }
    }
    for x in &mut r.resumo { x.m = x.total / 100.0; x.peso = x.total * (PI * x.phi * x.phi / 400.0) * 0.00785; r.peso += x.peso; }
    r.resumo.sort_by(|a, b| a.phi.total_cmp(&b.phi));
    r
}

enum Prim { Linha(&'static str, [f64; 4]), Circulo(&'static str, [f64; 3]), Texto { cam: &'static str, x: f64, y: f64, h: f64, t: String, rot: bool }, Celula([f64; 4]) }
fn caixa(p: &[Prim]) -> Caixa {
    let mut q = Caixa::vazia();
    for p in p { match p {
        Prim::Linha(_, c) => { q.ponto(c[0], c[1]); q.ponto(c[2], c[3]); }
        Prim::Circulo(_, c) => { q.ponto(c[0] - c[2], c[1] - c[2]); q.ponto(c[0] + c[2], c[1] + c[2]); }
        Prim::Texto { x, y, h, t, .. } => { q.ponto(*x, y - h); q.ponto(x + tam(t) * 0.60 * h, *y); }
        Prim::Celula(c) => { q.ponto(c[0], c[1]); q.ponto(c[0] + c[2], c[1] + c[3]); }
    } }
    q
}

/// Desenho em cm real; a altura do texto vem em cm de papel vezes a escala. O y cresce para cima e as vistas descem com y negativo.
struct Desenho { p: Vec<Prim>, u: f64 }
struct Metricas { chamada: String, descricao: String, larg_forma: f64, alt_forma: f64, largura: f64, altura: f64 }
impl Desenho {
    fn novo(u: f64) -> Desenho { Desenho { p: vec![], u } }
    fn ln(&mut self, c: &'static str, x1: f64, y1: f64, x2: f64, y2: f64) { self.p.push(Prim::Linha(c, [x1, y1, x2, y2])); }
    fn circ(&mut self, c: &'static str, x: f64, y: f64, r: f64) { self.p.push(Prim::Circulo(c, [x, y, r])); }
    fn ret(&mut self, c: &'static str, x: f64, y: f64, w: f64, h: f64) { self.ln(c, x, y, x + w, y); self.ln(c, x + w, y, x + w, y + h); self.ln(c, x + w, y + h, x, y + h); self.ln(c, x, y + h, x, y); }
    /// Moldura do elemento, só na prancha. Vai do canto do desenho à margem direita `x1`.
    fn celula(&mut self, x1: f64) { let (q, u) = (caixa(&self.p), self.u); let y = q.y0 - 1.0 * u; self.p.push(Prim::Celula([-1.2 * u, y, x1 + 2.4 * u, 0.75 * u - y])); }
    fn poli(&mut self, c: &'static str, pts: &[[f64; 2]], ox: f64, oy: f64) { for (k, a) in pts.iter().enumerate() { let b = pts[(k + 1) % pts.len()]; self.ln(c, a[0] + ox, a[1] + oy, b[0] + ox, b[1] + oy); } }
    fn tx(&mut self, cam: &'static str, x: f64, y: f64, h: f64, t: impl Into<String>) { self.p.push(Prim::Texto { cam, x, y, h: h * self.u, t: t.into(), rot: false }); }
    fn tv(&mut self, cam: &'static str, x: f64, y: f64, h: f64, t: &str) { self.p.push(Prim::Texto { cam, x, y, h: h * self.u, t: t.into(), rot: true }); }
    fn larg(&self, t: &str, h: f64) -> f64 { tam(t) * 0.60 * h * self.u }
    fn tc(&mut self, c: &'static str, cx: f64, y: f64, h: f64, t: &str) { self.tx(c, cx - self.larg(t, h) / 2.0, y, h, t); }
    /// Texto quebrado na largura; devolve a altura ocupada.
    fn tw(&mut self, c: &'static str, x: f64, y: f64, larg: f64, h: f64, t: &str) -> f64 {
        let max = jmax(8.0, (larg / (0.60 * h * self.u)).floor()) as usize;
        let (mut linhas, mut a): (Vec<String>, Vec<char>) = (vec![], vec![]);
        for p in t.split_whitespace() {
            let p: Vec<char> = p.chars().collect();
            if !a.is_empty() && a.len() + 1 + p.len() > max { linhas.push(a.iter().collect()); a = p; } else { if !a.is_empty() { a.push(' '); } a.extend(p); }
            while a.len() > max { linhas.push(a.drain(..max).collect()); }
        }
        if !a.is_empty() { linhas.push(a.iter().collect()); }
        let q = linhas.len() as f64;
        for (i, t) in linhas.into_iter().enumerate() { self.tx(c, x, y - i as f64 * h * 1.45 * self.u, h, t); }
        q * h * 1.45 * self.u
    }
    fn segmentos(&mut self, c: &'static str, q: [f64; 4], padrao: &[f64]) {
        let (dx, dy) = (q[2] - q[0], q[3] - q[1]); let comp = dx.hypot(dy);
        if comp < 1e-9 { return; }
        let (ux, uy, mut s, mut k) = (dx / comp, dy / comp, 0.0, 0);
        while s < comp {
            let fim = jmin(comp, s + padrao[k % padrao.len()] * self.u);
            if k % 2 == 0 { self.ln(c, q[0] + ux * s, q[1] + uy * s, q[0] + ux * fim, q[1] + uy * fim); }
            s = fim; k += 1;
        }
    }
    fn eixo(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) { self.segmentos("EIXO", [x1, y1, x2, y2], &[1.1, 0.28, 0.16, 0.28]); }
    fn tracejado(&mut self, c: &'static str, x1: f64, y1: f64, x2: f64, y2: f64) { self.segmentos(c, [x1, y1, x2, y2], &[0.42, 0.28]); }
    fn circ_tracejado(&mut self, c: &'static str, cx: f64, cy: f64, r: f64) {
        for k in (0..48).step_by(2) {
            let (a, b) = (k as f64 / 48.0 * 2.0 * PI, (k + 1) as f64 / 48.0 * 2.0 * PI);
            self.ln(c, cx + r * a.cos(), cy + r * a.sin(), cx + r * b.cos(), cy + r * b.sin());
        }
    }
    fn cota_h(&mut self, x1: f64, x2: f64, y: f64, v: f64) {
        let d = 0.16 * self.u;
        self.ln("COTAS", x1, y, x2, y); self.ln("COTAS", x1, y - d, x1, y + d); self.ln("COTAS", x2, y - d, x2, y + d);
        self.tc("COTAS", (x1 + x2) / 2.0, y + 0.42 * self.u, 0.20, &inteiro(v));
    }
    fn cota_v(&mut self, y1: f64, y2: f64, x: f64, v: f64) {
        let (d, t) = (0.16 * self.u, inteiro(v));
        self.ln("COTAS", x, y1, x, y2); self.ln("COTAS", x - d, y1, x + d, y1); self.ln("COTAS", x - d, y2, x + d, y2);
        self.tv("COTAS", x + 0.14 * self.u, (y1 + y2) / 2.0 + self.larg(&t, 0.20) / 2.0, 0.20, &t);
    }
    /// Seta e letra do corte; `ux`, `uy` unitários.
    fn indicacao(&mut self, cx: f64, cy: f64, letra: &str, ux: f64, uy: f64) {
        let u = self.u; let (px, py) = (cx + ux * 1.15 * u, cy + uy * 1.15 * u);
        self.ln("CORTE", cx, cy, px, py);
        for z in [-1.0, 1.0] { self.ln("CORTE", px, py, cx + ux * 0.82 * u + z * uy * 0.20 * u, cy + uy * 0.82 * u - z * ux * 0.20 * u); }
        self.circ("CORTE", cx + ux * 1.65 * u, cy + uy * 1.65 * u, 0.42 * u);
        self.tc("CORTE", cx + ux * 1.65 * u, cy + uy * 1.65 * u + 0.13 * u, 0.26, letra);
    }
    fn metricas(&self, p: &Posicao, larg_max: f64) -> Metricas {
        let (u, chamada, descricao) = (self.u, p.chamada(None), p.descricoes.join(" + "));
        let larg_forma = p.forma.largura();
        let alt_forma = match p.forma { Forma::Estribo(_, b) => b, f if f.gancho() > 0.0 => f.gancho(), _ => 0.35 * u };
        let inteira = self.larg(&descricao, 0.17); let larg_desc = jmin(inteira, larg_max);
        let linhas = jmax(1.0, (inteira / jmax(1.0, larg_desc)).ceil());
        Metricas { largura: jmax(jmax(larg_forma + 1.1 * u, self.larg(&chamada, 0.23)), larg_desc), altura: 0.44 * u + alt_forma + 0.46 * u + linhas * 0.26 * u + 0.30 * u, chamada, descricao, larg_forma, alt_forma }
    }
    /// Esquema de dobra com a chamada em cima e as cotas dos trechos; devolve a altura.
    fn esquema(&mut self, p: &Posicao, x: f64, topo: f64, larg_max: f64) -> f64 {
        const E: &str = "ESQUEMA_DOBRA"; const C: &str = "COTAS";
        let (u, m) = (self.u, self.metricas(p, larg_max));
        self.tc("CHAMADA", x + m.larg_forma / 2.0, topo, 0.23, &m.chamada);
        let y = topo - 0.44 * u;
        match p.forma {
            Forma::Gancho1(r, g) | Forma::Gancho2(r, g) => {
                let t = js(g); let yt = y - g / 2.0 + self.larg(&t, 0.18) / 2.0;
                self.ln(E, x, y, x + r, y);
                if matches!(p.forma, Forma::Gancho2(..)) { self.ln(E, x, y, x, y - g); self.tv(C, x - 0.34 * u, yt, 0.18, &t); }
                self.ln(E, x + r, y, x + r, y - g); self.tv(C, x + r + 0.16 * u, yt, 0.18, &t);
                self.tc(C, x + r / 2.0, y - g - 0.14 * u, 0.20, &js(r));
            }
            Forma::Estribo(a, b) => {
                self.ret(E, x, y - b, a, b);
                self.tc(C, x + a / 2.0, y - b - 0.14 * u, 0.20, &js(a));
                let t = js(b); self.tv(C, x + a + 0.16 * u, y - b / 2.0 + self.larg(&t, 0.20) / 2.0, 0.20, &t);
            }
            Forma::Reta(r) => {
                self.ln(E, x, y, x + r, y); self.ln(E, x, y, x, y - 0.35 * u); self.ln(E, x + r, y, x + r, y - 0.35 * u);
                self.tc(C, x + r / 2.0, y - 0.49 * u, 0.20, &js(r));
            }
        }
        self.tw("TEXTO", x, topo - 0.44 * u - m.alt_forma - 0.62 * u, jmax(m.larg_forma, 8.0 * u), 0.17, &m.descricao);
        m.altura
    }
    /// Tabela com título; devolve a cota do fim.
    fn tabela(&mut self, x: f64, topo: f64, titulo: &str, cols: &[(&str, f64)], linhas: &[Vec<String>], rodape: &str) -> f64 {
        const T: &str = "TABELA";
        let (u, mut y) = (self.u, topo);
        let larg = cols.iter().fold(0.0, |a, c| a + c.1) * u; let alt = 0.52 * u;
        let grade = |d: &mut Desenho, y: f64, a: f64| {
            d.ret(T, x, y - a, larg, a);
            let mut cx = x;
            for (i, c) in cols.iter().enumerate() { if i > 0 { d.ln(T, cx, y - a, cx, y); } cx += c.1 * u; }
        };
        grade(self, y, 0.62 * u); self.tc(T, x + larg / 2.0, y - 0.12 * u, 0.24, titulo); y -= 0.62 * u;
        grade(self, y, alt);
        let mut cx = x; for c in cols { self.tc(T, cx + c.1 * u / 2.0, y - 0.13 * u, 0.18, c.0); cx += c.1 * u; }
        y -= alt;
        for l in linhas {
            grade(self, y, alt);
            let mut cx = x; for (t, c) in l.iter().zip(cols) { self.tc(T, cx + c.1 * u / 2.0, y - 0.13 * u, 0.20, t); cx += c.1 * u; }
            y -= alt;
        }
        if !rodape.is_empty() { y -= self.tw("TEXTO", x, y - 0.18 * u, larg, 0.17, rodape) + 0.18 * u; }
        y
    }
    fn tabela_aco(&mut self, x: f64, topo: f64, elemento: &str, r: &Relacao) -> f64 {
        let mut ls: Vec<Vec<String>> = r.lista.iter().map(|p| vec![r.aco.into(), format!("N{}", p.num), bitola(p.phi), js(p.n), js(p.c), js(p.n * p.c)]).collect();
        if ls.is_empty() { ls.push(vec!["-".into(); 6]); }
        let y = self.tabela(x, topo, &format!("RELAÇÃO DO AÇO - {elemento}"), &[("AÇO", 2.4), ("N", 1.5), ("Ø mm", 1.9), ("Quantidade", 1.7), ("UNITÁRIO cm", 3.1), ("TOTAL cm", 2.9)], &ls, "");
        let mut ls: Vec<Vec<String>> = r.resumo.iter().map(|x| vec![r.aco.into(), bitola(x.phi), fmt(x.m, 2), fmt(x.peso, 2), fmt(x.peso * 1.10, 2)]).collect();
        ls.push(vec!["TOTAL".into(), "-".into(), fmt(r.total / 100.0, 2), fmt(r.peso, 2), fmt(r.peso * 1.10, 2)]);
        self.tabela(x, y - 0.45 * self.u, "RESUMO DO AÇO", &[("AÇO", 2.4), ("Ø mm", 1.9), ("C.TOTAL m", 3.1), ("PESO kg", 2.9), ("PESO+10% kg", 3.2)], &ls, "")
    }
}

struct Opcoes<'a> { prancha: bool, a0: bool, escala: Option<f64>, titulo: &'a str, conteudo: &'a str, camadas: &'a [(&'a str, i32)], notas: Vec<String> }
fn folha(a0: bool) -> [f64; 2] { if a0 { [118.9, 84.1] } else { [84.1, 59.4] } }

/// Prancha na primeira escala que cabe, a partir da preferida; desenho solto em cm real, com o texto na referência 5.
fn montar(leiaute: &dyn Fn(f64, &str) -> Desenho, o: &Opcoes) -> String {
    if !o.prancha { return emitir(&leiaute(5.0, "cm real (desenho solto)"), 5.0, o.a0, o); }
    const ESCALAS: [f64; 18] = [10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 50.0, 60.0, 75.0, 100.0, 125.0, 150.0, 200.0, 250.0, 300.0, 400.0, 500.0];
    let dim = folha(o.a0);
    for e in ESCALAS.into_iter().filter(|e| o.escala.is_none_or(|p| *e >= p)) {
        let d = leiaute(e, &format!("1:{}", js(e))); let q = caixa(&d.p);
        if (q.x1 - q.x0) / e <= dim[0] - 3.0 && (q.y1 - q.y0) / e <= dim[1] - 11.0 { return emitir(&d, e, o.a0, o); }
    }
    emitir(&leiaute(500.0, "1:500"), 500.0, true, o)
}

fn emitir(d: &Desenho, escala: f64, a0: bool, op: &Opcoes) -> String {
    let ([w, h], q) = (folha(a0), caixa(&d.p));
    let (f, tx, ty) = if op.prancha { let f = 1.0 / escala; (f, 2.6 - q.x0 * f, (h - 2.4) - q.y1 * f) } else { (1.0, -q.x0, -q.y0) };
    // a folha usa as mesmas primitivas, com o texto já em cm de papel
    let mut fo = Desenho::novo(1.0);
    for p in &d.p { match p {
        Prim::Linha(c, q) => fo.ln(c, q[0] * f + tx, q[1] * f + ty, q[2] * f + tx, q[3] * f + ty),
        Prim::Circulo(c, q) => fo.circ(c, q[0] * f + tx, q[1] * f + ty, q[2] * f),
        Prim::Texto { cam, x, y, h, t, rot } => fo.p.push(Prim::Texto { cam, x: x * f + tx, y: y * f + ty, h: h * f, t: t.clone(), rot: *rot }),
        Prim::Celula(q) => if op.prancha { fo.ret("MOLDURA", q[0] * f + tx, q[1] * f + ty, q[2] * f, q[3] * f) },
    } }
    if op.prancha { moldura(&mut fo, w, h, a0, op); }

    let mut o = Escrita::default();
    let c2 = |v: f64| to_fixed(v, 2);
    for p in &fo.p { match p {
        Prim::Linha(c, q) => { o.ent("LINE", c, "AcDbLine"); o.par(10, c2(q[0])); o.par(20, c2(q[1])); o.par(30, "0.00"); o.par(11, c2(q[2])); o.par(21, c2(q[3])); o.par(31, "0.00"); }
        Prim::Circulo(c, q) => { o.ent("CIRCLE", c, "AcDbCircle"); o.par(10, c2(q[0])); o.par(20, c2(q[1])); o.par(30, "0.00"); o.par(40, c2(q[2])); }
        Prim::Texto { cam, x, y, h, t, rot } => {
            o.ent("MTEXT", cam, "AcDbMText");
            o.par(10, c2(*x)); o.par(20, c2(*y)); o.par(30, "0.00"); o.par(40, to_fixed(*h, 3)); o.par(41, "0.00"); o.par(71, "1"); o.par(72, "1");
            if *rot { o.par(50, "90.0"); }
            let t = unicode(&t.replace('\\', "\\\\").replace('{', "\\{").replace('}', "\\}"));        // só ASCII daqui em diante
            let mut t = &t[..];
            while t.len() > 250 { o.par(3, &t[..250]); t = &t[250..]; }
            o.par(1, t); o.par(7, "Standard");
        }
        Prim::Celula(_) => {}
    } }
    let mut camadas: Vec<Camada> = [("TEXTO", 2), ("CHAMADA", 2), ("COTAS", 2), ("TABELA", 2), ("CONCRETO", 3), ("CORTE", 5), ("ESQUEMA_DOBRA", 6), ("EIXO", 1), ("MOLDURA", 1)].map(|c| camada(c.0, c.1, "")).to_vec();
    camadas.extend(op.camadas.iter().map(|c| camada(c.0, c.1, "")));
    super::montar(&Arquivo { camadas: &camadas, ents: &o.0, ext: Some(caixa(&fo.p)), ..Default::default() })
}

/// Folha, margem, título, notas e carimbo com os campos de obra vazios.
fn moldura(d: &mut Desenho, w: f64, h: f64, a0: bool, op: &Opcoes) {
    const M: &str = "MOLDURA"; const T: &str = "TEXTO";
    d.ret(M, 0.0, 0.0, w, h); d.ret(M, 2.0, 1.0, w - 3.0, h - 2.0);
    d.tx(T, 2.4, h - 1.7, 0.32, format!("FCE {} - {} - FOLHA {} {}x{} cm", op.titulo, op.conteudo, if a0 { "A0" } else { "A1" }, js(w).replace('.', ","), js(h).replace('.', ",")));
    let mut linhas: Vec<String> = vec![];
    for (i, nota) in op.notas.iter().enumerate() {
        let mut t: Vec<char> = format!("{}- {nota}", i + 1).chars().collect();
        while t.len() > 88 {
            let c = t[..=88].iter().rposition(|c| *c == ' ').filter(|c| *c >= 20).unwrap_or(88);
            linhas.push(t[..c].iter().collect());
            t = "   ".chars().chain(t[c + 1..].iter().copied()).collect();
        }
        linhas.push(t.iter().collect());
    }
    let (x, y) = (w - 1.0 - 34.0, 1.0 + 5.0 + linhas.len() as f64 * 0.30);
    d.tx(T, x, y + 0.45, 0.24, "NOTAS:");
    for (i, t) in linhas.into_iter().enumerate() { d.tx(T, x, y - i as f64 * 0.30, 0.19, t); }
    let (cx, cy, cw, ch) = (w - 1.0 - 26.0, 1.0, 26.0, 4.6);
    d.ret(M, cx, cy, cw, ch);
    let conteudo = format!("CONTEÚDO: {}", op.conteudo);
    for (i, (a, b)) in [("EMISSÃO:", "DATA:"), ("OBRA:", "FOLHA:"), (conteudo.as_str(), "ESCALA: INDICADA"), ("RESP. TÉCNICO:", "DESENHO: FCE")].into_iter().enumerate() {
        let y = cy + ch - (i + 1) as f64 * (ch / 4.0);
        if i < 3 { d.ln(M, cx, y, cx + cw, y); }
        d.ln(M, cx + 17.0, y, cx + 17.0, y + ch / 4.0);
        d.tx(T, cx + 0.3, y + ch / 4.0 - 0.28, 0.20, a); d.tx(T, cx + 17.3, y + ch / 4.0 - 0.28, 0.20, b);
    }
}

/// `r`: resultado de `VigaSapatas.dimensionar(inp)`.
pub fn sapata(r: &Value, inp: &Value, prancha: bool) -> String {
    let aco = aco(n(inp, "fyk"));
    let (qa, qb, ea, eb) = (&r["quantA"], &r["quantB"], &r["escA"], &r["escB"]);
    let malha = |t: &str, q: &Value, e: &Value| Barra { descricao: format!("Malha inferior direção {t} (paralela a {t})"), tipo: String::new(), phi: n(q, "phi"), n: n(q, "n"), comp: n(q, "compUnit"), esp: e["s"].as_f64(), forma: Forma::Gancho2(n(q, "reto"), n(q, "gancho")) };
    let barras = [malha("A", qa, ea), malha("B", qb, eb)];
    let rel = posicoes(&barras, aco);
    let (Some(pa), Some(pb)) = (rel.de(&barras[0].descricao), rel.de(&barras[1].descricao)) else { return String::new() };
    let [cha, chb] = [(pa, &barras[0]), (pb, &barras[1])].map(|(p, b)| p.chamada(Some((b.n, b.esp))));
    let (la, lb, ap, bp, h, h0, dl, status) = (n(r, "A"), n(r, "B"), n(r, "ap"), n(r, "bp"), n(r, "h"), n(r, "h0"), n(inp, "dl"), s(r, "status"));
    let elemento = format!("SAPATA {}x{}/{}", inteiro(la), inteiro(lb), inteiro(h));
    let arranque = Some(&r["arranque"]).filter(|a| a.is_object());

    let leiaute = |escala: f64, rotulo: &str| {
        let mut desenho = Desenho::novo(escala); let d = &mut desenho; let u = escala;
        let planta_w = la + 6.0 * u; let tab_w = 13.5 * u;
        let x_corte = planta_w + 3.0 * u; let x_tab = x_corte + planta_w + 3.0 * u;
        d.tx("TEXTO", 0.0, 0.0, 0.36, format!("{elemento} (1x)"));
        d.tx("TEXTO", 0.0, -0.55 * u, 0.22, format!("ESC. {rotulo}   Status: {status}   fck {} MPa, aço {aco}", fmt(n(inp, "fck"), 0)));
        let yv = -1.5 * u;

        // planta de locação: eixos, malha por direção e cotas
        {
            let (x0, y0) = (3.0 * u, yv - 1.6 * u - lb); let (cx, cy) = (x0 + la / 2.0, y0 + lb / 2.0);
            d.eixo(x0 - 2.2 * u, cy, x0 + la + 2.2 * u, cy); d.eixo(cx, y0 - 2.2 * u, cx, y0 + lb + 2.2 * u);
            d.ret("CONCRETO", x0, y0, la, lb); d.ret("PILAR", cx - ap / 2.0, cy - bp / 2.0, ap, bp);
            d.tc("TEXTO", cx, cy + 0.12 * u, 0.20, &format!("{}/{}", inteiro(ap), inteiro(bp)));
            for i in 0..n(ea, "n") as usize { let y = y0 + dl + i as f64 * n(ea, "s"); d.ln("ARM_A", x0 + n(ea, "cob"), y, x0 + la - n(ea, "cob"), y); }
            for j in 0..n(eb, "n") as usize { let x = x0 + dl + j as f64 * n(eb, "s"); d.ln("ARM_B", x, y0 + n(eb, "cob"), x, y0 + lb - n(eb, "cob")); }
            d.indicacao(x0, cy, "A", -1.0, 0.0); d.indicacao(x0 + la, cy, "A", 1.0, 0.0);
            let yc = y0 + lb + 0.85 * u;
            d.cota_h(x0, cx - ap / 2.0, yc, (la - ap) / 2.0); d.cota_h(cx - ap / 2.0, cx + ap / 2.0, yc, ap); d.cota_h(cx + ap / 2.0, x0 + la, yc, (la - ap) / 2.0);
            d.cota_h(x0, x0 + la, y0 - 1.1 * u, la); d.cota_v(y0, y0 + lb, x0 - 1.1 * u, lb);
            let mut y = y0 - 2.3 * u;
            d.tc("TEXTO", cx, y, 0.28, "PLANTA DE LOCAÇÃO"); y -= 0.75 * u;
            d.tc("CHAMADA", cx, y, 0.22, &format!("{cha} (malha A)")); y -= 0.55 * u;
            d.tc("CHAMADA", cx, y, 0.22, &format!("{chb} (malha B)")); y -= 0.55 * u;
            let malha = |t: &str, e: &Value| format!("Direção {t}: {} Ø{} c/{} cm, As,ef = {} cm². ", js(n(e, "n")), fmt(n(e, "phi"), 1), fmt(n(e, "s"), 1), fmt(n(e, "Asef"), 2));
            d.tw("TEXTO", 0.0, y - 0.2 * u, planta_w, 0.18, &format!("{}{}Pilar centrado; balanços cotados na planta.", malha("A", ea), malha("B", eb)));
        }

        // corte A, com os esquemas acima e abaixo
        {
            let x0 = x_corte + 3.0 * u; let mut y = yv;
            y -= d.esquema(pa, x0, y, la) + 0.35 * u;
            let topo_p = y - 0.4 * u; let topo = topo_p - 55.0; let base = topo - h;
            let (p1, p2) = (x0 + (la - ap) / 2.0, x0 + (la + ap) / 2.0);
            d.ret("PILAR", p1, topo, ap, 55.0); d.cota_h(p1, p2, topo_p + 0.55 * u, ap);
            d.ret("SOLO", x0 - 5.0, base - 5.0, la + 10.0, 5.0); d.tx("TEXTO", x0 + la + 8.0, base - 2.0, 0.18, "lastro 5 cm");
            d.poli("CONCRETO", &[[x0, base], [x0 + la, base], [x0 + la, base + h0], [p2, topo], [p1, topo], [x0, base + h0]], 0.0, 0.0);
            let (xa, xb, ya, g) = (x0 + n(ea, "cob"), x0 + la - n(ea, "cob"), base + dl, n(qa, "gancho"));
            d.ln("ARM_A", xa, ya + g, xa, ya); d.ln("ARM_A", xa, ya, xb, ya); d.ln("ARM_A", xb, ya, xb, ya + g);
            let zb = dl + (n(ea, "phi") + n(eb, "phi")) / 20.0;
            for j in 0..n(eb, "n") as usize { d.circ("ARM_B", x0 + dl + j as f64 * n(eb, "s"), base + zb, jmax(n(eb, "phi") / 20.0, 0.14 * u)); }
            d.tx("CHAMADA", x0, topo + 0.35 * u, 0.20, format!("{cha}   {chb}"));
            if let Some(a) = arranque {
                let xs = [p1 + 4.0, p2 - 4.0];
                for x in xs { d.tracejado("ESQUEMA_DOBRA", x, base + dl, x, topo_p - 6.0); d.ln("ESQUEMA_DOBRA", x - 0.3 * u, topo_p - 6.0, x + 0.3 * u, topo_p - 6.0); }
                d.tx("CHAMADA", xs[1] + 0.5 * u, topo + 55.0 * 0.55, 0.20, format!("ARRANQUE Ø{}", bitola(n(a, "phi"))));
                d.tx("TEXTO", xs[1] + 0.5 * u, topo + 55.0 * 0.55 - 0.5 * u, 0.17, format!("lb triagem = {} cm", fmt(n(a, "lb"), 0)));
            } else { d.tw("TEXTO", x0, topo_p - 0.3 * u, la, 0.18, "Arranque do pilar: bitola não informada, não detalhado (pendente)."); }
            d.cota_h(x0, x0 + la, base - 5.0 - 0.9 * u, la); d.cota_v(base, topo, x0 + la + 1.15 * u, h); d.cota_v(base, base + h0, x0 - 1.15 * u, h0);
            y = base - 5.0 - 2.0 * u;
            if pb.num != pa.num { y -= d.esquema(pb, x0, y, la) + 0.35 * u; }
            if let Some(a) = arranque {
                // só o que o módulo sabe do arranque: bitola e ancoragem de triagem, fora da relação do aço
                d.tx("CHAMADA", x0, y, 0.22, format!("ARRANQUE Ø{} (sem posição: quantidade e C do projeto do pilar)", bitola(n(a, "phi"))));
                let disp = n(a, "disp"); let alt = jmin(disp, 90.0); let yt = y - 0.5 * u;
                d.ln("ESQUEMA_DOBRA", x0 + 1.2 * u, yt, x0 + 1.2 * u, yt - alt); d.ln("ESQUEMA_DOBRA", x0 + 0.9 * u, yt, x0 + 1.5 * u, yt);
                d.cota_v(yt - alt, yt, x0 + 2.0 * u, disp);
                d.tw("TEXTO", x0 + 3.0 * u, y - 0.7 * u, la - 3.0 * u, 0.17, &format!("Trecho esquemático na altura disponível h-d' = {} cm; lb integral de triagem = {} cm, sem gancho calculado. Não incluído na relação do aço nem no quantitativo.", fmt(disp, 0), fmt(n(a, "lb"), 1)));
                y -= 0.5 * u + alt + 0.8 * u;
            }
            d.tc("TEXTO", x0 + la / 2.0, y - 0.15 * u, 0.28, "CORTE A");
        }

        // relação e resumo do aço, com a diferença para a tela
        let (peso, perdas) = (n(r, "pesoAco"), n(r, "pesoAcoPerdas"));
        let mut y = d.tabela_aco(x_tab, yv, &elemento, &rel) - 0.8 * u;
        y -= d.tw("TEXTO", x_tab, y, tab_w, 0.18, &format!("{} Arranque fora da tabela.", reconciliacao(peso, perdas, &rel))) + 0.5 * u;
        y -= d.tw("TEXTO", x_tab, y, tab_w, 0.19, &format!("Aço total = {} kg, com perdas de 10% = {} kg, concreto = {} m³", fmt(peso, 2), fmt(perdas, 2), fmt(n(r, "volConc"), 3))) + 0.35 * u;
        d.tw("TEXTO", x_tab, y, tab_w, 0.18, &format!("σmáx = {} kPa, σmín = {} kPa, h0 = {} cm, lastro de 5 cm com folga de 5 cm por lado.", fmt(n(r, "sigMax"), 1), fmt(n(r, "sigMin"), 1), fmt(h0, 0)));
        d.celula(x_tab + tab_w);
        desenho
    };
    montar(&leiaute, &Opcoes { prancha, a0: false, escala: Some(25.0), titulo: "Fundações", conteudo: "ARMAÇÃO DA SAPATA", camadas: &[("PILAR", 3), ("ARM_A", 4), ("ARM_B", 4), ("SOLO", 8)], notas: vec![
        "Medidas em centímetro; cotas inteiras em cm, sem unidade.".into(),
        "Gancho reto de 8Ø em cada ponta da malha, sem desconto das dobras; C arredondado para cima ao cm inteiro; espaçamento da chamada arredondado ao cm.".into(),
        "Arranque do pilar conforme projeto do pilar: quantidade, comprimento e gancho não são deste módulo e não entram na relação do aço.".into(),
        nota_status(status),
    ] })
}
fn nota_status(status: &str) -> String { format!("Status da verificação no FCE: {status}. Conferir o detalhamento antes da execução.") }
fn reconciliacao(peso: f64, perdas: f64, rel: &Relacao) -> String {
    format!("Reconciliação: quantitativo da tela = {} kg ({} kg com 10% de perdas); tabela com C arredondado para cima ao cm = {} kg ({} kg com 10%); diferença de {} kg é só o arredondamento de corte. Peso por 7.850 kg/m³, mesmo fator da tela; perdas de 10% só na coluna PESO+10%.",
        fmt(peso, 2), fmt(perdas, 2), fmt(rel.peso, 2), fmt(rel.peso * 1.10, 2), fmt(rel.peso - peso, 2))
}

/// Tirante citado na descrição da barra ("Tirante T3 (E1–E4)").
fn tirante<'a>(r: &'a Value, desc: &str) -> Option<&'a Value> {
    let num = |t: &str| t.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<usize>().ok();
    let i = desc.match_indices('T').find_map(|(i, _)| num(&desc[i + 1..]))?;
    l(r, "tirantes").get(i.checked_sub(1)?)
}

/// `r`: resultado de `VigaBlocos.dimensionar(inp)`.
pub fn bloco(r: &Value, inp: &Value, prancha: bool) -> String {
    let aco = aco(n(inp, "fyk"));
    let (malha, cons) = (Some(&r["malha"]).filter(|m| m.is_object()), Some(&r["construtivas"]).filter(|m| m.is_object()));
    let (h, c, lx, ly, phi, dl, status) = (n(r, "h"), n(inp, "c"), n(r, "Lx"), n(r, "Ly"), n(inp, "phi"), n(inp, "dl"), s(r, "status"));
    let mal = |k: &str, i: &str| malha.map(|m| &m[k][m[i].as_u64().unwrap_or(0) as usize]);
    let (mx, my) = (mal("opcoesX", "sugX"), mal("opcoesY", "sugY"));
    let barras: Vec<Barra> = l(r, "barras").iter().map(|b| {
        let (desc, tipo, comp) = (s(b, "descricao"), s(b, "tipo"), n(b, "comp"));
        let (mut forma, mut esp) = (Forma::Reta(comp), None);
        match tipo {
            "tirante" => { let g = tirante(r, desc).map_or(f64::NAN, |t| n(&t["anc"], "gancho")); if g > 0.0 { forma = Forma::Gancho2(comp - 2.0 * g, g); } }
            "malha" => esp = if desc.contains("paralela a x") { mx } else { my }.and_then(|m| m["s"].as_f64()),
            "construtiva" => esp = cons.and_then(|k| k[if desc.contains("Superior paralela a x") { "supX" } else if desc.contains("Superior paralela a y") { "supY" } else { "latF" }]["s"].as_f64()),
            "suspensao" => { let f = n(r, "faixaLargura"); forma = Forma::Estribo(jmin(if f == 0.0 || f.is_nan() { 60.0 } else { f }, 60.0), h - 2.0 * c); }
            _ => {}
        }
        Barra { descricao: desc.into(), tipo: tipo.into(), phi: n(b, "phi"), n: n(b, "n"), comp, esp, forma }
    }).collect();
    let rel = posicoes(&barras, aco);
    let elemento = format!("BLOCO {}E", js(n(r, "n")));
    let no_corte_a = |p: &Posicao| {
        let d = p.descricoes.join(" ");
        if d.contains("paralela a y") || d.contains("normais a x") { return false; }
        if d.contains("paralela a x") || d.contains("normais a y") { return true; }
        tirante(r, &d).is_none_or(|t| n(t, "ux").abs() >= n(t, "uy").abs())
    };
    let (pos_a, pos_b): (Vec<&Posicao>, Vec<&Posicao>) = rel.lista.iter().partition(|p| no_corte_a(p));
    let gancho_max = l(r, "tirantes").iter().fold(0.0, |a, t| jmax(a, n(&t["anc"], "gancho")));
    let poly: Vec<[f64; 2]> = l(r, "poly").iter().map(|p| [0, 1].map(|i| p[i].as_f64().unwrap_or(f64::NAN))).collect();
    let estacas: Vec<[f64; 2]> = l(r, "estacas").iter().map(|e| [n(e, "x"), n(e, "y")]).collect();

    let leiaute = |escala: f64, rotulo: &str| {
        let mut desenho = Desenho::novo(escala); let d = &mut desenho; let u = escala;
        let (planta_w, corte_bw, tab_w) = (lx + 6.0 * u, ly + 6.0 * u, 13.5 * u);
        let xa = planta_w + 3.0 * u; let xb = xa + planta_w + 3.0 * u; let x_tab = xb + corte_bw + 3.0 * u;
        d.tx("TEXTO", 0.0, 0.0, 0.36, format!("{elemento}  {}x{}/{} (1x)", inteiro(lx), inteiro(ly), inteiro(h)));
        d.tx("TEXTO", 0.0, 0.0 - 0.55 * u, 0.22, format!("ESC. {rotulo}   Status: {status}   fck {} MPa, aço {aco}", fmt(n(inp, "fck"), 0)));
        let yv = 0.0 - 1.5 * u;

        // planta: estacas tracejadas, eixos e indicações de corte
        {
            let (cx, cy) = (3.0 * u + lx / 2.0, yv - 1.2 * u - ly / 2.0);
            let (ap, bp) = (n(inp, "ap"), n(inp, "bp"));
            d.eixo(cx - lx / 2.0 - 2.2 * u, cy, cx + lx / 2.0 + 2.2 * u, cy); d.eixo(cx, cy - ly / 2.0 - 2.2 * u, cx, cy + ly / 2.0 + 2.2 * u);
            d.poli("CONCRETO", &poly, cx, cy); d.ret("PILAR", cx - ap / 2.0, cy - bp / 2.0, ap, bp);
            d.tc("TEXTO", cx, cy + 0.12 * u, 0.20, &format!("{}/{}", inteiro(ap), inteiro(bp)));
            let rad = phi / 2.0;
            for (i, e) in estacas.iter().enumerate() {
                d.circ_tracejado("ESTACAS", cx + e[0], cy + e[1], rad);
                d.tx("TEXTO", cx + e[0] + rad * 0.3, cy + e[1] + rad * 0.3, 0.20, format!("E{} (Rk {} kN)", i + 1, fmt(r["Rk"][i].as_f64().unwrap_or(f64::NAN), 0)));
            }
            for t in l(r, "tirantes") {
                let (i, j) = (n(t, "i") as usize, n(t, "j") as usize);
                let (pa, pb, op, ux, uy) = (estacas[i], estacas[j], &t["opcoes"][n(t, "sug") as usize], n(t, "ux"), n(t, "uy"));
                let ext = [raio_ate_face(pa, -ux, -uy, &poly) - c, raio_ate_face(pb, ux, uy, &poly) - c];
                let nc = n(op, "nCamada");
                let larg = jmin(1.2 * phi, jmax(0.0, (nc - 1.0) * (n(op, "phi") / 10.0 + 2.28)));
                for k in 0..n(op, "n") as usize {
                    let pos = if nc == 1.0 { 0.0 } else { -larg / 2.0 + larg * (k as f64 % nc) / jmax(1.0, nc - 1.0) };
                    let (dx, dy) = (-uy * pos, ux * pos);
                    d.ln("TIRANTES", cx + pa[0] - ux * ext[0] + dx, cy + pa[1] - uy * ext[0] + dy, cx + pb[0] + ux * ext[1] + dx, cy + pb[1] + uy * ext[1] + dy);
                }
                let id = js(n(t, "id"));
                let p = rel.de(&format!("Tirante T{id} (E{}–E{}){}", i + 1, j + 1, if n(&t["anc"], "gancho") > 0.0 { " com gancho" } else { " reto" }));
                d.tc("CHAMADA", cx + (pa[0] + pb[0]) / 2.0, cy + (pa[1] + pb[1]) / 2.0 + 0.35 * u, 0.20,
                    &format!("{}T{id} {}Ø{} As={} cm²", p.map_or(String::new(), |p| format!("N{} ", p.num)), js(n(op, "n")), bitola(n(op, "phi")), fmt(n(t, "As"), 2)));
            }
            if let (Some(mx), Some(my)) = (mx, my) {
                let mut y = -ly / 2.0 + c;
                while y <= ly / 2.0 - c + 0.1 { if let Some(f) = faixa(&poly, false, y).filter(|f| f[1] - f[0] > 2.0 * c) { d.ln("MALHA", cx + f[0] + c, cy + y, cx + f[1] - c, cy + y); } y += n(mx, "s"); }
                let mut x = -lx / 2.0 + c;
                while x <= lx / 2.0 - c + 0.1 { if let Some(f) = faixa(&poly, true, x).filter(|f| f[1] - f[0] > 2.0 * c) { d.ln("MALHA", cx + x, cy + f[0] + c, cx + x, cy + f[1] - c); } x += n(my, "s"); }
            }
            if cons.is_some() { let k = 1.0 - c / jmax(lx, ly); d.poli("CONSTRUTIVA", &poly.iter().map(|p| [p[0] * k, p[1] * k]).collect::<Vec<_>>(), cx, cy); }
            d.indicacao(cx - lx / 2.0, cy, "A", -1.0, 0.0); d.indicacao(cx + lx / 2.0, cy, "A", 1.0, 0.0);
            d.indicacao(cx, cy + ly / 2.0, "B", 0.0, 1.0); d.indicacao(cx, cy - ly / 2.0, "B", 0.0, -1.0);
            d.cota_h(cx - lx / 2.0, cx + lx / 2.0, cy - ly / 2.0 - 1.1 * u, lx); d.cota_v(cy - ly / 2.0, cy + ly / 2.0, cx - lx / 2.0 - 1.1 * u, ly);
            let mut y = cy - ly / 2.0 - 2.3 * u;
            d.tc("TEXTO", cx, y, 0.28, "PLANTA"); y -= 0.75 * u;
            for b in barras.iter().filter(|b| b.tipo == "malha" || b.descricao.starts_with("Malha")) {
                let Some(p) = rel.de(&b.descricao) else { continue };
                d.tc("CHAMADA", cx, y, 0.22, &format!("{} (malha {})", p.chamada(Some((b.n, b.esp))), if b.descricao.contains("paralela a x") { "X" } else { "Y" })); y -= 0.55 * u;
            }
            d.tw("TEXTO", 0.0, y - 0.2 * u, planta_w, 0.18, "Planta com estacas tracejadas sob o bloco; tirantes em posição na faixa de 1,2Ø da estaca; malha inferior nas duas direções; lastro de concreto magro ≥ 5 cm sob o bloco.");
        }

        // cortes com esquemas acima e abaixo, alinhados à vista
        for (x_col, larg, pilar, eixo, titulo, vista, dir) in [(xa, lx, n(inp, "ap"), 0, "CORTE A", &pos_a, ["paralela a x", "normais a y"]), (xb, ly, n(inp, "bp"), 1, "CORTE B", &pos_b, ["paralela a y", "normais a x"])] {
            let x0 = x_col + 3.0 * u; let xm = x0 + larg / 2.0;
            let (acima, abaixo) = vista.split_at(vista.len().div_ceil(2));
            let mut y = yv;
            for p in acima { y -= d.esquema(p, x0, y, larg) + 0.35 * u; }
            let topo_p = y - 0.4 * u; let topo = topo_p - 45.0; let base = topo - h;
            d.ret("PILAR", xm - pilar / 2.0, topo, pilar, 45.0); d.cota_h(xm - pilar / 2.0, xm + pilar / 2.0, topo_p + 0.55 * u, pilar);
            d.ret("CONCRETO", x0, base, larg, h); d.ret("CONCRETO", x0 - 5.0, base - 5.0, larg + 10.0, 5.0);
            d.tx("TEXTO", x0 + larg + 8.0, base - 2.0, 0.18, "lastro ≥ 5 cm");
            for e in &estacas {
                let px = xm + e[eixo];
                d.ret("ESTACAS", px - phi / 2.0, base - 5.0 - 55.0 + 5.0, phi, 55.0);
                for x in [px - phi / 2.0 + 4.0, px + phi / 2.0 - 4.0] { d.tracejado("ESTACAS", x, base - 5.0, x, base + 18.0); }
            }
            d.tx("CHAMADA", xm - 2.2 * u, base - 0.55 * u, 0.20, "FERRAGEM DAS ESTACAS");
            d.tx("TEXTO", xm - 2.2 * u, base - 1.05 * u, 0.17, "(arranque não detalhado neste módulo)");
            let (ya, x1, x2) = (base + dl, x0 + c, x0 + larg - c);
            d.ln("TIRANTES", x1, ya, x2, ya);
            if gancho_max > 0.0 { d.ln("TIRANTES", x1, ya, x1, ya + gancho_max); d.ln("TIRANTES", x2, ya, x2, ya + gancho_max); }
            d.ln("MALHA", x1, ya + 3.0, x2, ya + 3.0);
            if let Some(f) = cons.map(|k| &k["latF"]).filter(|f| f.is_object()) {
                let q = n(f, "n");
                for i in 1..=q as usize { let z = base + h * i as f64 / (q + 1.0); d.ln("CONSTRUTIVA", x1, z, x2, z); }
                d.ln("CONSTRUTIVA", x1, topo - c, x2, topo - c);
            }
            let mut partes: Vec<String> = vec![];
            for b in &barras { if let Some(p) = rel.de(&b.descricao).filter(|_| dir.iter().any(|t| b.descricao.contains(t))) { let t = p.chamada(Some((b.n, b.esp))); if !partes.contains(&t) { partes.push(t); } } }
            partes.truncate(2);
            if !partes.is_empty() { d.tx("CHAMADA", x0, topo + 0.35 * u, 0.20, partes.join("   ")); }
            d.cota_h(x0, x0 + larg, base - 5.0 - 55.0 - 0.9 * u, larg); d.cota_v(base, topo, x0 + larg + 1.15 * u, h);
            y = base - 5.0 - 55.0 - 2.0 * u;
            for p in abaixo { y -= d.esquema(p, x0, y, larg) + 0.35 * u; }
            d.tc("TEXTO", xm, y - 0.15 * u, 0.28, titulo);
        }

        // relação e resumo do aço, com a diferença para a tela
        let q = Some(&r["quantitativo"]).filter(|q| q.is_object());
        let (peso, perdas) = q.map_or((0.0, 0.0), |q| (n(q, "massa"), n(q, "massaPerdas")));
        let mut y = d.tabela_aco(x_tab, yv, &elemento, &rel) - 0.8 * u;
        y -= d.tw("TEXTO", x_tab, y, tab_w, 0.18, &reconciliacao(peso, perdas, &rel)) + 0.5 * u;
        d.tx("TEXTO", x_tab, y, 0.22, "DETALHAMENTO E QUANTITATIVO (tela)"); y -= 0.55 * u;
        for b in l(r, "barras") { y -= d.tw("TEXTO", x_tab, y, tab_w, 0.17, &format!("{}: {} Ø{} × {} cm = {} kg", s(b, "descricao"), js(n(b, "n")), bitola(n(b, "phi")), fmt(n(b, "comp"), 0), fmt(n(b, "massa"), 1))) + 0.16 * u; }
        if q.is_some() { d.tw("TEXTO", x_tab, y, tab_w, 0.19, &format!("Total: {} kg; com 10% de perdas: {} kg", fmt(peso, 1), fmt(perdas, 1))); }
        d.celula(x_tab + tab_w);
        desenho
    };
    montar(&leiaute, &Opcoes { prancha, a0: true, escala: Some(25.0), titulo: "Fundações", conteudo: "ARMAÇÃO DO BLOCO DE FUNDAÇÃO", camadas: &[("ESTACAS", 5), ("PILAR", 3), ("TIRANTES", 4), ("MALHA", 4), ("CONSTRUTIVA", 4)], notas: vec![
        "Medidas em centímetro; cotas inteiras em cm, sem unidade.".into(),
        format!("Cobrimento da ferragem = {} cm; comprimento de corte C arredondado para cima ao cm inteiro; espaçamento da chamada arredondado ao cm.", fmt(c, 0)),
        "Ferragem das estacas (arranque) não é detalhada neste módulo: ver projeto das estacas.".into(),
        nota_status(status),
    ] })
}

/// `r`: resultado de `VigaEstacas.dimensionar(inp)`; `e`: avaliação da estaca (`estr`, `status`, `adotZ` e `maxPadm`).
pub fn estaca(r: &Value, inp: &Value, e: &Value, prancha: bool) -> String {
    let (estr, forma, pa, desp) = (Some(&e["estr"]).filter(|x| x.is_object()), s(inp, "forma"), n(inp, "Pa"), n(inp, "desp"));
    let (nk, circ, ret) = (pa > 0.0, forma == "circ", forma == "ret");
    let larg = n(inp, if circ { "d" } else if forma == "quad" { "lado" } else { "b" });
    let alt = if ret { n(inp, "h") } else { larg };
    let adot = e["adotZ"].as_f64();
    let z_ponta = adot.unwrap_or_else(|| l(r, "linhas").last().map_or(f64::NAN, |x| n(x, "z")));
    let comp = z_ponta - desp;
    let rel = posicoes(&[], "CA-50");
    let (desc, tipo, status, max) = (s(&r["geo"], "desc"), s(&r["tipo"], "nome"), s(e, "status"), n(e, "maxPadm"));
    let elemento = format!("ESTACA {}", if circ { format!("Ø{}", inteiro(n(inp, "d"))) } else { desc.into() });
    // armadura mínima da Tabela 4, quando o tipo pede
    let arm = estr.filter(|x| !b(x, "semArmadura"));

    let leiaute = |escala: f64, rotulo: &str| {
        const T: &str = "TEXTO"; const E: &str = "ESQUEMA_DOBRA";
        let mut desenho = Desenho::novo(escala); let d = &mut desenho; let u = escala;
        let (loc_w, corte_w, tab_w) = (jmax(larg, alt) + 7.0 * u, larg + 16.0 * u, 13.5 * u);
        let x_corte = loc_w + 3.0 * u; let x_tab = x_corte + corte_w + 3.0 * u;
        d.tx(T, 0.0, 0.0, 0.36, format!("{elemento} (1x) - {tipo}"));
        d.tx(T, 0.0, -0.55 * u, 0.22, format!("ESC. {rotulo}   Status: {status}{}", if nk { format!("   Nk = {} kN", fmt(pa, 1)) } else { String::new() }));
        let yv = -1.5 * u;

        // locação e seção
        {
            let (cx, cy) = (3.5 * u + larg / 2.0, yv - 1.4 * u - alt / 2.0);
            d.eixo(cx - larg / 2.0 - 2.4 * u, cy, cx + larg / 2.0 + 2.4 * u, cy); d.eixo(cx, cy - alt / 2.0 - 2.4 * u, cx, cy + alt / 2.0 + 2.4 * u);
            if circ { d.circ("CORTE", cx, cy, larg / 2.0) } else { d.ret("CORTE", cx - larg / 2.0, cy - alt / 2.0, larg, alt) }
            if arm.is_some() {
                let q = jmin(6.0, larg * 0.18);
                if circ { d.circ_tracejado(E, cx, cy, larg / 2.0 - q); } else {
                    let (x1, x2, y1, y2) = (cx - larg / 2.0 + q, cx + larg / 2.0 - q, cy - alt / 2.0 + q, cy + alt / 2.0 - q);
                    d.tracejado(E, x1, y1, x2, y1); d.tracejado(E, x2, y1, x2, y2); d.tracejado(E, x2, y2, x1, y2); d.tracejado(E, x1, y2, x1, y1);
                }
            }
            d.cota_h(cx - larg / 2.0, cx + larg / 2.0, cy - alt / 2.0 - 1.15 * u, larg);
            if ret { d.cota_v(cy - alt / 2.0, cy + alt / 2.0, cx - larg / 2.0 - 1.15 * u, alt); }
            let mut y = cy - alt / 2.0 - 2.5 * u;
            d.tc(T, cx, y, 0.28, "LOCAÇÃO / SEÇÃO"); y -= 0.8 * u;
            let (a, b) = match (arm, estr) {
                (Some(x), _) => (format!("ARMADURA MÍNIMA As = {} cm² ({}% de Ac), comprimento mínimo {}", fmt(n(x, "As"), 2), fmt(n(x, "arm"), 1), s(x, "comp")),
                    "Contorno tracejado esquemático: bitola, quantidade, espaçamento e estribos não são detalhados neste módulo, por isso não há posição N nem esquema de dobra da estaca.".to_string()),
                (None, Some(x)) => ("DISPENSA DE ARMADURA DO FUSTE ATENDIDA (exceto ligação com o bloco)".into(),
                    format!("σk = {} MPa contra limite de {} MPa da Tabela 4. Sem posição de aço neste módulo.", fmt(n(x, "sigK"), 2), fmt(n(x, "sigSem"), 1))),
                _ => ("ARMADURA NÃO VERIFICADA NESTE MÓDULO".into(), "Tipo sem linha da Tabela 4 da NBR 6122:2022 (pré-moldada segue a NBR 16258; injetada pede projeto específico). Sem posição de aço neste módulo.".into()),
            };
            y -= d.tw("CHAMADA", 0.0, y, loc_w, 0.21, &a) + 0.25 * u;
            y -= d.tw(T, 0.0, y, loc_w, 0.18, &b) + 0.25 * u;
            d.tw(T, 0.0, y, loc_w, 0.18, &format!("ESQUEMAS DE DOBRA: sem posição detalhada neste módulo. Seção {desc}; eixos de locação em traço e ponto pelo centro da estaca."));
        }

        // corte longitudinal com as camadas do primeiro furo
        {
            let cx = x_corte + 4.5 * u + larg / 2.0; let terreno = yv - 1.2 * u;
            let (topo, ponta, meia) = (terreno - desp * 100.0, terreno - z_ponta * 100.0, jmax(larg * 1.6, 4.5 * u));
            d.ret("CONCRETO", cx - larg / 2.0, ponta, larg, topo - ponta);
            d.ln("NIVEL", cx - meia, terreno, cx + meia, terreno); d.tx(T, cx - meia, terreno + 0.35 * u, 0.20, "Terreno (z = 0)");
            if desp > 0.0 { d.ln("COTAS", cx - meia, topo, cx + meia, topo); d.tx(T, cx + meia + 0.4 * u, topo + 0.15 * u, 0.19, format!("Arrasamento z = {} m", fmt(desp, 2))); }
            let furo = &inp["furos"][0]; let camadas = l(furo, "camadas");
            for c in camadas {
                let y = terreno - n(c, "z") * 100.0;
                d.ln("SOLO", cx - meia, y, cx + meia, y);
                let solo = c["solo"].as_f64().filter(|k| (1.0..=15.0).contains(k)).map_or("", |k| fce_core::estacas::soloPorCod(k as u32).nome);
                d.tx(T, cx + meia + 0.4 * u, y + 0.12 * u, 0.18, format!("z = {} m · N = {} · {solo}", fmt(n(c, "z"), 1), fmt(n(c, "N"), 0)));
            }
            d.ln("COTAS", cx - meia, ponta, cx + meia, ponta);
            d.cota_v(ponta, topo, cx - larg / 2.0 - 1.3 * u, comp * 100.0); d.cota_h(cx - larg / 2.0, cx + larg / 2.0, topo + 0.85 * u, larg);
            if let Some(x) = arm {
                let (t, tudo) = (s(x, "comp"), comp * 100.0);
                let v = t.replace(',', ".").chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>().parse::<f64>().unwrap_or(0.0) * 100.0;
                let min = if t == "integral" || v == 0.0 { tudo } else { jmin(tudo, v) };
                for px in [cx - larg / 2.0 + 5.0, cx + larg / 2.0 - 5.0] { d.tracejado(E, px, ponta + jmax(0.0, tudo - min), px, topo); }
                d.tx("CHAMADA", cx + larg / 2.0 + 0.5 * u, topo - 1.2 * u, 0.19, "ARMADURA MÍNIMA");
                d.tx(T, cx + larg / 2.0 + 0.5 * u, topo - 1.75 * u, 0.17, format!("As = {} cm² em {t} (esquemático)", fmt(n(x, "As"), 2)));
            }
            let mut y = terreno - jmax(z_ponta, camadas.last().map_or(f64::NAN, |c| n(c, "z"))) * 100.0 - 1.5 * u;
            d.tc(T, cx, y, 0.28, "CORTE LONGITUDINAL"); y -= 0.75 * u;
            d.tw(T, x_corte, y, corte_w, 0.18, &format!("Camadas e N do primeiro furo ({}), como no gráfico da tela. Cota da ponta z = {} m, L = {} m{}.", s(&r["furos"][0], "nome"), fmt(z_ponta, 1), fmt(comp, 1),
                if adot.is_none() { " (cota mínima para Nk não atingida na sondagem; ponta na última cota)" } else { "" }));
        }

        // tabela de estacas e a relação do aço, vazia
        let linha = adot.and_then(|z| l(r, "linhas").iter().rev().find(|x| (n(x, "z") - z).abs() < 1e-9));
        let y = d.tabela(x_tab, yv, "TABELA DE ESTACAS", &[("ESTACA", 2.2), ("SEÇÃO", 2.6), ("PONTA z m", 2.7), ("L m", 1.8), ("Padm kN", 2.2), ("Nk kN", 2.0)],
            &[vec!["E1".into(), desc.replacen("diâmetro ", "Ø", 1).replacen(" cm", "", 1), fmt(z_ponta, 1), fmt(comp, 1), linha.map_or("-".into(), |x| fmt(n(x, "adot"), 0)), if nk { fmt(pa, 0) } else { "-".into() }]],
            &format!("Tipo: {tipo}. Padm da cota adotada pelo menor dos métodos calculados; Padm máxima da sondagem = {} kN.", fmt(max, 1)));
        let mut y = d.tabela_aco(x_tab, y - 0.7 * u, &elemento, &rel) - 0.8 * u;
        y -= d.tw(T, x_tab, y, tab_w, 0.18, "Relação do aço vazia de propósito: este módulo não detalha nem quantifica armadura, logo não há posição N, esquema de dobra nem peso de aço para reconciliar com a tela. O total zerado da tabela não é peso de obra.") + 0.45 * u;
        y -= d.tw(T, x_tab, y, tab_w, 0.19, &format!("ESTACA {tipo} · {desc} · cota da ponta z = {} m · L = {} m", fmt(z_ponta, 1), fmt(comp, 1))) + 0.35 * u;
        d.tw(T, x_tab, y, tab_w, 0.18, &format!("{}Padm máxima adotada = {} kN · Status: {status} · FCE Estacas, unidades em cm", if nk { format!("Nk = {} kN · ", fmt(pa, 1)) } else { String::new() }, fmt(max, 1)));
        d.celula(x_tab + tab_w);
        desenho
    };
    montar(&leiaute, &Opcoes { prancha, a0: false, escala: None, titulo: "Fundações", conteudo: "LOCAÇÃO DE ESTACAS", camadas: &[("ESTACA", 3), ("SOLO", 8), ("NIVEL", 1)], notas: vec![
        "Medidas em centímetro e cotas de profundidade em metro, como indicado; cotas de desenho inteiras em cm.".into(),
        "Armadura da estaca não é detalhada neste módulo: vale a armadura mínima da Tabela 4 quando indicada, com detalhamento do projeto da estaca.".into(),
        format!("Status da verificação no FCE: {status}. Conferir locação e cota de ponta antes da execução."),
    ] })
}

/// Corte do muro com as medidas e, no muro em L calculado, as posições e a relação do aço do trecho. `r`: resultado de `VigaEmpuxo.analisar(inp)`.
pub fn muro(r: &Value, inp: &Value, prancha: bool) -> String {
    let (m, est, aco, status) = (&r["muro"], Some(&r["est"]).filter(|e| s(e, "tipo") == "L"), aco(n(inp, "fyk")), s(r, "status"));
    let (em_l, pe) = (s(m, "tipo") == "L", s(m, "face") == "pe");
    let cm = |k: &str| n(m, k) * 100.0;
    let (lb, h, bt, hb, p) = (cm("B"), cm("H"), cm("bTopo"), cm("hBase"), cm("ponta"));
    let lista = est.map_or(&[][..], |e| l(e, "posicoes"));
    let barras: Vec<Barra> = lista.iter().map(|q| Barra { descricao: s(q, "nome").into(), tipo: String::new(), phi: n(q, "phi"), n: n(q, "n"), comp: n(q, "comp"), esp: q["s"].as_f64(),
        forma: match n(q, "ganchos") as i32 { 2 => Forma::Gancho2(n(q, "reto"), n(q, "gancho")), 1 => Forma::Gancho1(n(q, "reto"), n(q, "gancho")), _ => Forma::Reta(0.0) } }).collect();
    let rel = posicoes(&barras, aco);
    let elemento = format!("MURO {} H={} B={}", if em_l { "EM L" } else { "DE GRAVIDADE" }, inteiro(h), inteiro(lb));
    let leiaute = |escala: f64, rotulo: &str| {
        let mut desenho = Desenho::novo(escala); let d = &mut desenho; let u = escala;
        let x_esq = lb + 9.0 * u + 60.0; let w = 13.5 * u;
        let x_tab = x_esq + if est.is_some() { rel.lista.iter().fold(f64::NEG_INFINITY, |a, q| jmax(a, d.metricas(q, 14.0 * u).largura)) + 3.0 * u } else { 0.0 };
        d.tx("TEXTO", 0.0, 0.0, 0.36, elemento.as_str());
        d.tx("TEXTO", 0.0, -0.55 * u, 0.22, format!("ESC. {rotulo}   Status: {status}{}", if est.is_some() { format!("   fck {} MPa, aço {aco}", fmt(n(inp, "fck"), 0)) } else { String::new() }));
        let yv = -1.5 * u; let (x0, y0) = (3.0 * u, yv - 1.8 * u - h);
        let (x, y) = (|v: f64| x0 + v, |v: f64| y0 + v);
        let pf: Vec<[f64; 2]> = match (em_l, p > 0.0, pe) {
            (true, true, _) => vec![[0.0, 0.0], [lb, 0.0], [lb, hb], [p + bt, hb], [p + bt, h], [p, h], [p, hb], [0.0, hb]],
            (true, ..) => vec![[0.0, 0.0], [lb, 0.0], [lb, hb], [bt, hb], [bt, h], [0.0, h]],
            (.., true) => vec![[0.0, 0.0], [lb, 0.0], [bt, h], [0.0, h]],
            _ => vec![[0.0, 0.0], [lb, 0.0], [lb, h], [lb - bt, h]],
        };
        d.poli("CONCRETO", &pf, x0, y0);
        let xs = if em_l { p + bt } else if pe { bt } else { lb }; let xf = lb + 55.0;
        let dz = (xf - xs) * (inp["beta"].as_f64().unwrap_or(0.0) * PI / 180.0).tan();
        d.ln("SOLO", x(xs), y(h), x(xf), y(h + dz)); let z = if em_l { hb } else { 0.0 }; d.ln("SOLO", x(-40.0), y(z), x(0.0), y(z));
        if b(&r["emp"], "temNA") { let z = y(h - n(&r["emp"], "zNA") * 100.0); d.tracejado("SOLO", x(xs), z, x(xf), z); d.tx("TEXTO", x(xf) + 0.2 * u, z + 0.1 * u, 0.18, "N.A."); }
        if em_l {
            let yc = y(0.0) - 0.9 * u;
            if p > 0.0 { d.cota_h(x(0.0), x(p), yc, p); }
            d.cota_h(x(p), x(p + bt), yc, bt);
            if lb - p - bt > 0.5 { d.cota_h(x(p + bt), x(lb), yc, lb - p - bt); }
            d.cota_v(y(0.0), y(hb), x(lb) + 0.9 * u, hb); d.cota_v(y(hb), y(h), x(0.0) - 1.9 * u, h - hb);
        } else { let a = if pe { 0.0 } else { lb - bt }; d.cota_h(x(a), x(a + bt), y(h) + 0.5 * u, bt); }
        d.cota_h(x(0.0), x(lb), y(0.0) - 1.9 * u, lb); d.cota_v(y(0.0), y(h), x(0.0) - 1.0 * u, h);
        let q = |k: &str| lista.iter().rev().find(|o| s(o, "pos") == k);
        if let (Some(n1), Some(n2)) = (q("N1"), q("N2")) {
            let (c, f, n3, n4) = (n(inp, "cob"), n(inp, "dia") / 20.0, q("N3"), q("N4"));
            let (xv, zs, zi, ra, lado) = (p + bt - c - f, hb - c - f, c + f, jmax(0.35, 0.05 * u), if p > 1.0 { -1.0 } else { 1.0 });
            d.ln("ARM_A", x(xv), y(h - c), x(xv), y(zi)); d.ln("ARM_A", x(xv), y(zi), x(xv + lado * n(n1, "gancho")), y(zi));
            d.ln("ARM_B", x(c), y(zs), x(lb - c), y(zs));
            for v in [c, lb - c] { d.ln("ARM_B", x(v), y(zs), x(v), y(zs - n(n2, "gancho"))); if let Some(o) = n3 { d.ln("ARM_B", x(v), y(zi), x(v), y(zi + n(o, "gancho"))); } }
            if n3.is_some() { d.ln("ARM_B", x(c), y(zi), x(lb - c), y(zi)); }
            if let Some(o) = n4 {
                let e = n(o, "s");
                let mut k = hb + 5.0; while k < h - c { d.circ("ARM_A", x(xv - f - ra), y(k), ra); k += e; }
                let mut k = c + 2.0; while k < lb - c { d.circ("ARM_B", x(k), y(zs - f - ra), ra); if n3.is_some() { d.circ("ARM_B", x(k), y(zi + f + ra), ra); } k += e; }
            }
            // o número da posição aqui junta barras iguais (N2 e N3 têm a mesma forma)
            let ch = |o: &Value| rel.de(s(o, "nome")).map_or(String::new(), |p| p.chamada(Some((n(o, "n"), o["s"].as_f64()))));
            let ym = y(hb + (h - hb) * 0.55);
            d.tx("CHAMADA", x(xv) + 0.3 * u, ym, 0.20, ch(n1)); d.tx("CHAMADA", x(p + bt) + 0.3 * u, y(hb) + 0.35 * u, 0.20, format!("{} (superior)", ch(n2)));
            if let Some(o) = n3 { d.tx("CHAMADA", x(0.0), y(0.0) - 2.7 * u, 0.20, format!("{} (inferior)", ch(o))); }
            if let Some(o) = n4 { d.tx("CHAMADA", x(xv) + 0.3 * u, ym - 0.4 * u, 0.20, format!("{} (distribuição)", ch(o))); }
        }
        d.tc("TEXTO", x(lb / 2.0), y(0.0) - 3.4 * u, 0.28, "CORTE");
        let mut ye = yv; for o in &rel.lista { ye -= d.esquema(o, x_esq, ye, 14.0 * u) + 0.4 * u; }
        let mut yt = yv;
        if let Some(e) = est {
            yt = d.tabela_aco(x_tab, yv, "MURO", &rel) - 0.8 * u;
            yt -= d.tw("TEXTO", x_tab, yt, w, 0.19, &format!("Trecho de {} m: aço {} kg, com 10 % de perdas {} kg; concreto {} m³.", fmt(n(inp, "trecho"), 2), fmt(n(e, "pesoAco"), 1), fmt(n(e, "pesoAcoPerdas"), 1), fmt(n(e, "volConc"), 2))) + 0.35 * u;
        }
        let adm = n(m, "sigAdm");
        d.tw("TEXTO", x_tab, yt, w, 0.18, &format!("Eh = {} kN/m a {} m da base; tombamento {}; deslizamento {}; σmáx = {} kPa{}.", fmt(n(m, "Eh"), 1), fmt(n(m, "yRes"), 2), fmt(n(m, "FStomb"), 2), fmt(n(m, "FSdesl"), 2), fmt(n(m, "sigMax"), 1),
            if adm.is_nan() || adm == 0.0 { String::new() } else { format!(" para σadm = {} kPa", fmt(adm, 1)) }));
        d.celula(x_tab + w);
        desenho
    };
    montar(&leiaute, &Opcoes { prancha, a0: false, escala: Some(25.0), titulo: "Contenções", conteudo: if est.is_some() { "ARMAÇÃO DO MURO" } else { "FORMA DO MURO" }, camadas: &[("ARM_A", 4), ("ARM_B", 4), ("SOLO", 8)], notas: vec![
        "Medidas em centímetro; cotas inteiras em cm, sem unidade.".into(),
        if est.is_some() { "Comprimentos por fora das dobras, sem desconto; armadura da face externa e de retração, juntas e drenagem não estão neste desenho." } else { "Só a forma: a armadura não foi calculada." }.into(),
        "Estabilidade global, capacidade de carga e recalque do solo não são verificados pelo FCE.".into(),
        nota_status(status),
    ] })
}
