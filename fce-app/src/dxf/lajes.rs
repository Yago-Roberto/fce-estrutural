//! DXF de Lajes: plantas positiva e negativa, seção A-A, relação do aço, resumo e notas.
use super::{b, c3, camada, js, l, n, num, s, tam, Arquivo, Caixa, Camada, Escrita};
use fce_core::js::{jmax, jmin, jround};
use serde_json::Value;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

const NOMES: [&str; 4] = ["esq", "dir", "inf", "sup"];
const NOTA: &str = "ANOTACAO";
const MOLDURA: &str = "MOLDURA";

/// Entrada com os vãos livres (o cálculo pode ter recebido os vãos entre eixos).
fn vaos_livres(ent: &Value, apoio: f64) -> [f64; 2] {
    let eixos = b(ent, "vaoEixos");
    let livre = |k: &str, a: &str, z: &str| {
        let lados = [a, z].iter().filter(|x| s(&ent["bordas"], x) != "L").count() as f64;
        if eixos { (n(ent, k) * 100.0 - apoio / 2.0 * lados) / 100.0 } else { n(ent, k) }
    };
    [livre("lx", "esq", "dir"), livre("ly", "inf", "sup")]
}

/// Ponta da laje em cada borda (cm): `ap`, a laje além do vão livre; `reto`, a barra além do vão livre (negativo na borda livre); `dv`, da origem da entrada à face do apoio.
#[derive(Clone, Copy)]
struct Ponta { ap: f64, reto: f64, dv: f64 }

/// Barras iguais em bitola, aço, comprimento, dobra e espaçamento. A positiva e a negativa são numeradas em separado.
struct Posicao { pos: usize, positiva: bool, faixas: Vec<String>, phi: f64, fyk: f64, s: f64, qtd: f64, c: f64, gancho_neg: f64, dobra: &'static str, reforco: bool, cotas: Vec<f64> }
impl Posicao {
    fn chamada(&self) -> String { format!("{}N{} Ø{}{}-{}", js(self.qtd), self.pos, fi(self.phi), if self.reforco { String::new() } else { format!(" C/{}", js(self.s)) }, js(self.c)) }
}
struct Resumo { aco: String, phi: f64, cm: f64, m: f64, kg_perdas: f64 }
struct Modelo { posicoes: Vec<Posicao>, resumo: Vec<Resumo>, sem: Vec<String>, kg: f64, kg_ganchos: f64 }
impl Modelo {
    fn de(&self, faixa: &str) -> Option<&Posicao> { self.posicoes.iter().rev().find(|p| p.faixas.iter().any(|f| f == faixa)) }
}

fn fi(phi: f64) -> String { num(jround(phi * 10.0) / 10.0, 1) }
fn aco(fyk: f64) -> &'static str { if fyk >= 600.0 { "60A" } else if fyk >= 500.0 { "50A" } else { "25A" } }
fn area(phi: f64) -> f64 { PI * (phi / 10.0) * (phi / 10.0) / 4.0 }

/// Cotas dos trechos em cm inteiro, somando o comprimento da barra: o resto vai para os trechos de maior fração.
fn inteirar(trechos: &[f64], c: f64) -> Vec<f64> {
    let mut o: Vec<f64> = trechos.iter().map(|t| (t + 1e-9).floor()).collect();
    let resto = c - o.iter().sum::<f64>();
    let mut ordem: Vec<(usize, f64)> = trechos.iter().enumerate().map(|(i, t)| (i, t - (t + 1e-9).floor())).collect();
    ordem.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (k, q) in ordem.iter().enumerate() { if (k as f64) < resto { o[q.0] += 1.0; } }
    o
}

fn posicoes(r: &Value, c: f64) -> Modelo {
    let q = &r["quantitativo"];
    let reto = jmax(n(q, "apoio") - c, 0.0);
    let (mut l_pos, mut sem): (Vec<Posicao>, Vec<String>) = (vec![], vec![]);
    let mut conta = [0usize; 2];
    let mut por = |nova: Posicao| {
        let igual = |p: &&mut Posicao| p.positiva == nova.positiva && p.phi == nova.phi && p.fyk == nova.fyk && p.c == nova.c && p.dobra == nova.dobra && p.s == nova.s;
        if let Some(p) = l_pos.iter_mut().find(igual) { p.qtd += nova.qtd; p.faixas.extend(nova.faixas); return; }
        let k = &mut conta[nova.positiva as usize]; *k += 1;
        l_pos.push(Posicao { pos: *k, ..nova });
    };
    for f in l(r, "listaFaixas") {
        let nome = s(f, "nome");
        let (o, it) = (&f["escolha"], l(q, "itens").iter().rev().find(|i| s(i, "faixa") == nome).filter(|i| !b(i, "semSolucao")));
        let Some(it) = it.filter(|_| o.is_object()) else { sem.push(nome.into()); continue };
        let positiva = nome.starts_with("pos_");
        let (comp, gp, gn) = (n(it, "compUnit"), if positiva { it["gancho"].as_f64().unwrap_or(0.0) } else { 0.0 }, if positiva { 0.0 } else { 10.0 });
        let cc = (comp - 1e-6).ceil() + 2.0 * gn;
        let trechos = if positiva && gp > 0.0 { vec![gp, comp - 2.0 * gp, gp] } else if positiva { vec![comp] } else { vec![10.0, reto, comp - reto, 10.0] };
        por(Posicao { pos: 0, positiva, faixas: vec![nome.into()], phi: n(o, "phi"), fyk: n(o, "fyk"), s: n(o, "s"), qtd: n(it, "n"), c: cc, gancho_neg: gn,
            dobra: if !positiva { "reta com gancho de 10 cm nas extremidades" } else if gp > 0.0 { "reta com gancho de ancoragem" } else { "reta" }, reforco: false, cotas: inteirar(&trechos, cc) });
    }
    // reforço das aberturas: barras retas, com gancho só onde falta ancoragem
    for a in l(r, "aberturas") { for x in l(a, "reforcos") {
        if !b(x, "ok") { sem.push(format!("reforço da abertura {}", js(n(a, "n")))); continue; }
        let cc = (n(x, "comp") - 1e-6).ceil();
        let gancho = n(x, "g0") > 0.0 || n(x, "g1") > 0.0;
        por(Posicao { pos: 0, positiva: !b(x, "sup"), faixas: vec![format!("ref{}_{}", js(n(a, "n")), s(x, "faixa"))], phi: n(x, "phi"), fyk: n(x, "fyk"), s: 0.0, qtd: n(x, "n0") + n(x, "n1"), c: cc, gancho_neg: 0.0,
            dobra: if gancho { "reforço com gancho" } else { "reforço reto" }, reforco: true, cotas: vec![cc] });
    } }
    let mut resumo: Vec<Resumo> = vec![];
    for p in &l_pos {
        let nome = format!("CA{}", aco(p.fyk));
        let k = resumo.iter().position(|g| g.aco == nome && g.phi == p.phi).unwrap_or_else(|| { resumo.push(Resumo { aco: nome, phi: p.phi, cm: 0.0, m: 0.0, kg_perdas: 0.0 }); resumo.len() - 1 });
        resumo[k].cm += p.qtd * p.c;
    }
    let mut kg = 0.0;
    for g in &mut resumo { g.m = g.cm / 100.0; let x = g.m * area(g.phi) * 0.785; g.kg_perdas = x * 1.10; kg += x; }
    let kg_ganchos = l_pos.iter().filter(|p| !p.positiva).fold(0.0, |a, p| a + p.qtd * (2.0 * p.gancho_neg / 100.0) * area(p.phi) * 0.785);
    Modelo { posicoes: l_pos, resumo, sem, kg, kg_ganchos }
}

/// Entidades com o texto na altura `u`.
struct Folha { o: Escrita, u: f64 }
impl Folha {
    /// `tipo`: tipo de linha próprio da entidade; vazio segue a camada.
    fn lt(&mut self, c: &str, x1: f64, y1: f64, x2: f64, y2: f64, tipo: &str) {
        let k = self.o.0.len();
        self.o.linha(c, x1, y1, x2, y2);
        if !tipo.is_empty() { self.o.0.insert(k + 5, ("6".into(), tipo.into())); }        // depois da camada
    }
    fn ln(&mut self, c: &str, x1: f64, y1: f64, x2: f64, y2: f64) { self.lt(c, x1, y1, x2, y2, "") }
    fn ret(&mut self, c: &str, x: f64, y: f64, w: f64, h: f64, tipo: &str) { self.lt(c, x, y, x + w, y, tipo); self.lt(c, x + w, y, x + w, y + h, tipo); self.lt(c, x + w, y + h, x, y + h, tipo); self.lt(c, x, y + h, x, y, tipo); }
    /// `al`: 1 topo à esquerda, 2 topo no centro, 3 topo à direita, 7 base à esquerda, 8 base no centro.
    fn tc(&mut self, c: &str, x: f64, y: f64, h: f64, t: &str, al: i32, rot: bool) {
        let o = &mut self.o;
        o.ent("MTEXT", c, "AcDbMText");
        o.par(10, c3(x)); o.par(20, c3(y)); o.par(30, "0.0"); o.par(40, c3(h)); o.par(41, "0.0"); o.par(71, al.to_string()); o.par(72, "1");
        if rot { o.par(50, "90"); }
        let t: Vec<char> = super::unicode(&t.replace('²', "\u{1}")).replace("\\U+0001", "\\S2^;").chars().collect();
        let mut t = &t[..];
        while t.len() > 250 { o.par(3, t[..250].iter().collect::<String>()); t = &t[250..]; }
        o.par(1, t.iter().collect::<String>()); o.par(7, "Standard");
    }
    fn tx(&mut self, x: f64, y: f64, h: f64, t: &str, al: i32) { self.tc(NOTA, x, y, h, t, al, false) }
    fn tv(&mut self, x: f64, y: f64, h: f64, t: &str, al: i32) { self.tc(NOTA, x, y, h, t, al, true) }
    fn marca(&mut self, x: f64, y: f64) { let d = 0.35 * self.u; self.ln(NOTA, x - d, y - d, x + d, y + d); }
    fn cota_h(&mut self, x1: f64, x2: f64, y: f64, t: &str) { self.ln(NOTA, x1, y, x2, y); self.marca(x1, y); self.marca(x2, y); self.tx((x1 + x2) / 2.0, y + 1.35 * self.u, self.u * 0.95, t, 8); }
    fn cota_v(&mut self, y1: f64, y2: f64, x: f64, t: &str) { self.ln(NOTA, x, y1, x, y2); self.marca(x, y1); self.marca(x, y2); self.tv(x - 0.6 * self.u, (y1 + y2) / 2.0, self.u * 0.95, t, 8); }
    /// Linha de tabela: as células, sem texto nas vazias.
    fn celulas(&mut self, x0: f64, y: f64, cel: &[&str], cols: &[f64], alt: f64, h: f64) {
        self.ret(NOTA, x0, y - h, cols.iter().fold(0.0, |a, c| a + c), h, "");
        let mut x = x0;
        for (i, t) in cel.iter().enumerate() {
            if i > 0 { self.ln(NOTA, x, y - h, x, y); }
            if !t.is_empty() { self.tx(x + cols[i] / 2.0, y - 0.62 * self.u, alt, t, 2); }
            x += cols[i];
        }
    }
}

fn quebrar(t: &str, larg: f64, alt: f64) -> Vec<String> {
    let max = jmax(18.0, (larg / (0.58 * alt)).floor());
    let (mut o, mut a) = (vec![], String::new());
    for p in t.split(' ') {
        if !a.is_empty() && tam(&a) + 1.0 + tam(p) > max { o.push(std::mem::replace(&mut a, p.into())); }
        else if a.is_empty() { a = p.into(); } else { a.push(' '); a.push_str(p); }
    }
    if !a.is_empty() { o.push(a); }
    o
}

/// `r`: resultado de `VigaLajes.dimensionar(ent)`.
pub fn gerar(r: &Value, ent: &Value, prancha: bool) -> String {
    let quant = &r["quantitativo"];
    let (apoio, c, alt_laje, bordas) = (n(quant, "apoio"), n(ent, "c"), n(ent, "h"), &ent["bordas"]);
    let mo = posicoes(r, c);
    let reto = jmax(apoio - c, 0.0);
    let item = |f: &str| l(quant, "itens").iter().rev().find(|i| s(i, "faixa") == f).filter(|i| !b(i, "semSolucao"));
    let faixa = |f: &str| Some(&r["faixas"][f]["escolha"]).filter(|e| e.is_object());
    let v = vaos_livres(ent, apoio);
    let (lx, ly) = (v[0] * 100.0, v[1] * 100.0);
    let pt = NOMES.map(|x| {
        let livre = s(bordas, x) == "L";
        Ponta { ap: if livre { 0.0 } else { apoio }, reto: if livre { -c } else { reto }, dv: if !livre && b(ent, "vaoEixos") { apoio / 2.0 } else { 0.0 } }
    });
    let [esq, dir, inf, sup] = pt;
    let (sw, sh) = (lx + esq.ap + dir.ap, ly + inf.ap + sup.ap);
    let u = if prancha { 0.24 } else { jmax(5.0, jmin(9.0, lx / 55.0)) };      // altura base de texto
    let rt = 2.6 * u;

    // ---- arranjo da folha
    let (fw, fh, den, bw, bh, b1, b2, topo, tab_x, tab_w, notas_x, notas_w, notas_y, corte_y, leg_x);
    if prancha {
        (fw, fh, bw, bh, b1, b2, topo, tab_x, tab_w, notas_x, notas_w, notas_y, corte_y, leg_x) = (118.9, 84.1, 45.0, 56.0, 3.5, 50.5, 82.6, 97.0, 20.4, 80.9, 36.5, 20.6, 21.2, 52.0);
        den = [10.0, 15.0, 20.0, 25.0, 33.0, 50.0, 75.0, 100.0, 125.0, 200.0, 250.0, 500.0].into_iter().find(|d| sw / d <= bw - 0.8 && sh / d <= bh - 1.6).unwrap_or(500.0);
    } else {
        den = 1.0; bw = sw + 12.0 * u; bh = sh + 10.0 * u; tab_w = 36.0 * u;
        fw = 3.0 * u + bw + 4.0 * u + bw + 4.0 * u + tab_w + 3.0 * u;
        let ht = (2 + mo.posicoes.len() + 2 + mo.resumo.len() + 2) as f64 * rt + 18.0 * u;
        fh = jmax(bh + 22.0 * u, ht + 34.0 * u) + 6.0 * u;
        b1 = 3.0 * u; b2 = b1 + bw + 4.0 * u; topo = fh - 3.0 * u;
        tab_x = b2 + bw + 4.0 * u; notas_x = tab_x; notas_w = tab_w; notas_y = topo - ht - 3.0 * u;
        corte_y = topo - bh - 8.5 * u; leg_x = b2;
    }
    let k = 1.0 / den;
    let (pw, ph) = (sw * k, sh * k);
    let escala = if prancha { format!("ESC.-1:{}", js(den)) } else { "ESC.-1:1 (cm real)".into() };
    let alt_real = alt_laje * k;
    let ca = if prancha { jmin(jmax(alt_real, 1.6), 3.2) } else { alt_real };
    let exagerado = (ca - alt_real).abs() > 1e-9;
    let mut d = Folha { o: Escrita::default(), u };
    if prancha { carimbo(&mut d, fw, fh); }

    // ---- plantas positiva e negativa
    let h_txt = if (alt_laje - jround(alt_laje)).abs() < 1e-9 { js(jround(alt_laje)) } else { num(alt_laje, 1) };
    let painel = |d: &mut Folha, bx: f64, titulo: &str| -> [f64; 2] {
        let px = bx + (bw - pw) / 2.0; let yt = topo - (bh - ph) / 2.0; let py = yt - ph;
        d.ret("CONCRETO", px, py, pw, ph, ""); d.ret("CONCRETO", px + esq.ap * k, py + inf.ap * k, lx * k, ly * k, "DASHED");
        let (xe, xd, yi, ys) = (px + (apoio / 2.0) * k, px + (sw - apoio / 2.0) * k, py + (apoio / 2.0) * k, py + (sh - apoio / 2.0) * k);
        let f = 2.6 * u;
        for (p, q) in [(esq, [xe, py - f, xe, yt + f]), (dir, [xd, py - f, xd, yt + f]), (inf, [px - f, yi, px + pw + f, yi]), (sup, [px - f, ys, px + pw + f, ys])] { if p.ap != 0.0 { d.lt("EIXOS", q[0], q[1], q[2], q[3], "CENTER"); } }
        let rot = |i: usize, t: &str| if pt[i].ap != 0.0 { format!("APOIO {t} ({})", s(bordas, NOMES[i])) } else { "BORDA LIVRE".into() };
        d.tv(px + 1.2 * u, yt - 5.0 * u, u * 0.9, &rot(0, "ESQ"), 8); d.tv(px + pw - 1.2 * u, py + 5.0 * u, u * 0.9, &rot(1, "DIR"), 8);
        d.tx(px + 6.0 * u, py + 1.7 * u, u * 0.9, &rot(2, "INF"), 8); d.tx(px + pw - 6.0 * u, yt - 0.6 * u, u * 0.9, &rot(3, "SUP"), 8);
        d.tx(px + pw / 2.0, py + ph / 2.0 + 1.7 * u, u * 1.15, "LAJE", 8); d.tx(px + pw / 2.0, py + ph / 2.0 - 0.4 * u, u * 1.15, &format!("h={h_txt}"), 8);
        let y = py - 6.4 * u;
        d.tx(px, y, u * 1.3, titulo, 1); d.tx(px, y - 2.1 * u, u * 1.05, &escala, 1);
        [px, py]
    };
    let gp = painel(&mut d, b1, "ARMAÇÃO LAJE POSITIVO");
    let gn = painel(&mut d, b2, "ARMAÇÃO LAJE NEGATIVO");

    // aberturas e o reforço de cada uma: embaixo na planta positiva, em cima na negativa
    let (ox, oy) = (esq.ap - esq.dv, inf.ap - inf.dv);
    let med = |v: f64| num(v, if v % 1.0 != 0.0 { 1 } else { 0 });
    for a in l(r, "aberturas") {
        for (g, em_cima, cam) in [(gp, false, "ARM_POS"), (gn, true, "ARM_NEG")] {
            let (px, py) = (|v: f64| g[0] + (v + ox) * k, |v: f64| g[1] + (v + oy) * k);
            let q: Vec<f64> = l(a, "caixa").iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect();
            let (cx, cy, ax, ay, circ) = ((q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0, n(a, "ax"), n(a, "ay"), s(a, "tipo") == "C");
            let m = if circ { FRAC_1_SQRT_2 } else { 1.0 };
            if circ { d.o.circulo("CONCRETO", px(cx), py(cy), ax / 2.0 * k) } else { d.ret("CONCRETO", px(q[0]), py(q[1]), ax * k, ay * k, "") }
            for z in [1.0, -1.0] { d.ln("CONCRETO", px(cx - m * ax / 2.0), py(cy - z * m * ay / 2.0), px(cx + m * ax / 2.0), py(cy + z * m * ay / 2.0)); }
            d.tx(px(q[2]) + 0.4 * u, py(q[3]) + 0.3 * u, u * 0.85, &format!("AB{} {}", js(n(a, "n")), if circ { format!("Ø{}", med(ax)) } else { format!("{}x{}", med(ax), med(ay)) }), 7);
            for x in l(a, "reforcos") {
                if b(x, "sup") != em_cima || !b(x, "ok") { continue; }
                let bs = fce_core::lajes::barras_reforco(a, x, c);
                let Some(p) = mo.de(&format!("ref{}_{}", js(n(a, "n")), s(x, "faixa"))) else { continue };
                if bs.is_empty() { continue; }
                let em_x = s(x, "dir") == "x";
                for t in &bs { if em_x { d.ln(cam, px(t[1]), py(t[0]), px(t[2]), py(t[0])) } else { d.ln(cam, px(t[0]), py(t[1]), px(t[0]), py(t[2])) } }
                // chamada na ponta da barra mais afastada da abertura
                let n0 = n(x, "n0") as usize;
                let (e, z) = if n0 > 0 { (bs[n0 - 1], -1.0) } else { (bs[bs.len() - 1], 1.0) };
                let t = format!("{}N{} Ø{}-{}", bs.len(), p.pos, fi(p.phi), js(p.c));
                if em_x { d.tx(px(e[1]), py(e[0]) + z * 0.35 * u, u * 0.85, &t, if z < 0.0 { 1 } else { 7 }) } else { d.tv(px(e[0]) + z * 0.35 * u, py(e[1]), u * 0.85, &t, if z < 0.0 { 7 } else { 1 }) }
            }
        }
    }
    // paredes e cargas concentradas, na planta positiva
    for (i, a) in l(r, "areas").iter().enumerate() {
        let q: Vec<f64> = l(a, "caixa").iter().enumerate().map(|(j, x)| (x.as_f64().unwrap_or(f64::NAN) * 100.0 + if j < 2 { ox } else { oy }) * k).collect();
        let e = &r["entrada"]["cargas"][i];
        d.ret(NOTA, gp[0] + q[0], gp[1] + q[2], q[1] - q[0], q[3] - q[2], "");
        d.tx(gp[0] + q[1] + 0.4 * u, gp[1] + q[3] + 0.3 * u, u * 0.85, &format!("CG{} {} {}", i + 1, num(n(e, "g") + n(e, "q"), 1), if s(e, "tipo") == "P" { "kN/m" } else { "kN" }), 7);
    }

    // positiva contínua, com a chamada sobre a barra
    for nome in ["pos_x", "pos_y"] {
        let (Some(_), Some(it), Some(p)) = (faixa(nome), item(nome), mo.de(nome)) else { continue };
        let em_x = nome == "pos_x";
        let gancho = it["gancho"].as_f64().unwrap_or(0.0);
        let p0 = if em_x { esq } else { inf };
        let ini = p0.ap - p0.reto; let fim = ini + (n(it, "compUnit") - 2.0 * gancho);
        let alt = jmax(gancho * k, 1.2 * u);
        if em_x {
            let (y, x1, x2) = (gp[1] + ph * 0.32, gp[0] + ini * k, gp[0] + fim * k);
            d.ln("ARM_POS", x1, y, x2, y);
            if gancho > 0.0 { d.ln("ARM_POS", x1, y, x1, y + alt); d.ln("ARM_POS", x2, y, x2, y + alt); }
            d.tx(gp[0] + pw / 2.0, y + 1.6 * u, u * 1.05, &p.chamada(), 8);
        } else {
            let (x, y1, y2) = (gp[0] + pw * 0.68, gp[1] + ini * k, gp[1] + fim * k);
            d.ln("ARM_POS", x, y1, x, y2);
            if gancho > 0.0 { d.ln("ARM_POS", x, y1, x + alt, y1); d.ln("ARM_POS", x, y2, x + alt, y2); }
            d.tv(x - 0.9 * u, gp[1] + ph * 0.74, u * 1.05, &p.chamada(), 8);
            if s(&r["faixas"][nome], "tipo") == "sec" { d.tv(x + 2.0 * u, gp[1] + ph * 0.74, u * 0.85, "(DISTRIBUIÇÃO)", 8); }
        }
    }
    // indicação da seção A-A e cotas dos vãos livres
    let ya = gp[1] + ph * 0.58;
    d.lt("CORTE", gp[0] - 2.2 * u, ya, gp[0] + pw + 2.2 * u, ya, "DASHED");
    d.tc("CORTE", gp[0] - 2.5 * u, ya + 1.7 * u, u * 1.1, "A", 3, false); d.tc("CORTE", gp[0] + pw + 2.5 * u, ya + 1.7 * u, u * 1.1, "A", 1, false);
    let (x1, x2, y1, y2) = (gp[0] + esq.ap * k, gp[0] + (esq.ap + lx) * k, gp[1] + inf.ap * k, gp[1] + (inf.ap + ly) * k);
    for x in [x1, x2] { d.ln(NOTA, x, gp[1] - 0.8 * u, x, gp[1] - 4.4 * u); }
    d.cota_h(x1, x2, gp[1] - 4.0 * u, &js(jround(lx)));
    for y in [y1, y2] { d.ln(NOTA, gp[0] - 0.8 * u, y, gp[0] - 4.4 * u, y); }
    d.cota_v(y1, y2, gp[0] - 4.0 * u, &js(jround(ly)));

    // negativa tracejada sobre o apoio, gancho nas extremidades e cotas de trecho
    let nome_neg = |borda: &str| format!("{}{borda}", if s(bordas, borda) == "E" { "neg_" } else { "negb_" });
    for (i, borda) in NOMES.into_iter().enumerate() {
        let nome = nome_neg(borda);
        let (Some(_), Some(it), Some(p)) = (faixa(&nome), item(&nome), mo.de(&nome)) else { continue };
        let (comp, horiz) = (n(it, "compUnit"), i < 2);
        let (cota_ap, cota_vao, alt) = (js(p.cotas[1]), js(p.cotas[2]), jmax(10.0 * k, 1.2 * u));
        let (ini, fim, face) = if i % 2 == 0 { let a = apoio - reto; (a, a + comp, apoio) } else { let t = if horiz { sw } else { sh }; let z = t - apoio + reto; (z - comp, z, t - apoio) };
        if horiz {
            let y = gn[1] + ph * if i == 0 { 0.30 } else { 0.70 };
            let (x1, x2, xf) = (gn[0] + ini * k, gn[0] + fim * k, gn[0] + face * k);
            d.ln("ARM_NEG", x1, y, x2, y); d.lt("ARM_NEG", x1, y, x1, y + alt, "Continuous"); d.lt("ARM_NEG", x2, y, x2, y + alt, "Continuous");
            d.ln(NOTA, xf, y - 0.8 * u, xf, y + 0.8 * u);
            d.tx(x1 - 0.5 * u, y + alt + 1.3 * u, u * 0.85, "10", 8); d.tx(x2 + 0.5 * u, y + alt + 1.3 * u, u * 0.85, "10", 8);
            d.tx((x1 + x2) / 2.0, y + 2.9 * u, u * 1.05, &p.chamada(), 8);
            let (xa, xv, yc) = (if i == 0 { x1 } else { x2 }, if i == 0 { x2 } else { x1 }, y - 2.6 * u);
            d.cota_h(jmin(xa, xf), jmax(xa, xf), yc, &cota_ap); d.cota_h(jmin(xf, xv), jmax(xf, xv), yc, &cota_vao);
        } else {
            let x = gn[0] + pw * if i == 2 { 0.70 } else { 0.30 };
            let (y1, y2, yf) = (gn[1] + ini * k, gn[1] + fim * k, gn[1] + face * k);
            d.ln("ARM_NEG", x, y1, x, y2); d.lt("ARM_NEG", x, y1, x + alt, y1, "Continuous"); d.lt("ARM_NEG", x, y2, x + alt, y2, "Continuous");
            d.ln(NOTA, x - 0.8 * u, yf, x + 0.8 * u, yf);
            d.tv(x + alt + 1.3 * u, y1 - 0.5 * u, u * 0.85, "10", 8); d.tv(x + alt + 1.3 * u, y2 + 0.5 * u, u * 0.85, "10", 8);
            d.tv(x - 1.1 * u, (y1 + y2) / 2.0, u * 1.05, &p.chamada(), 8);
            let (ya, yv, xc) = (if i == 2 { y1 } else { y2 }, if i == 2 { y2 } else { y1 }, x + 3.4 * u);
            d.cota_v(jmin(ya, yf), jmax(ya, yf), xc, &cota_ap); d.cota_v(jmin(yf, yv), jmax(yf, yv), xc, &cota_vao);
        }
    }

    // ---- seção A-A esquemática
    let cx0 = gp[0]; let ct = corte_y - 3.2 * u; let cb = ct - ca;
    d.ret("CORTE", cx0, cb, pw, ca, "");
    if esq.ap != 0.0 { d.lt("CORTE", cx0 + esq.ap * k, cb, cx0 + esq.ap * k, ct, "DASHED"); }
    if dir.ap != 0.0 { d.lt("CORTE", cx0 + (esq.ap + lx) * k, cb, cx0 + (esq.ap + lx) * k, ct, "DASHED"); }
    if let (Some(e), Some(it)) = (faixa("pos_x"), item("pos_x")) {
        let (y, gancho) = (cb + ca * n(e, "dl") / alt_laje, it["gancho"].as_f64().unwrap_or(0.0));
        let x1 = cx0 + (esq.ap - esq.reto) * k; let x2 = x1 + (n(it, "compUnit") - 2.0 * gancho) * k;
        d.ln("CORTE", x1, y, x2, y);
        if gancho > 0.0 { let g = jmin(ca * gancho / alt_laje, ca * 0.92); d.ln("CORTE", x1, y, x1, y + g); d.ln("CORTE", x2, y, x2, y + g); }
        if let Some(p) = mo.de("pos_x") { d.tx(cx0 + pw * 0.5, cb - 0.7 * u, u, &p.chamada(), 2); }
    }
    if let (Some(e), Some(it)) = (faixa("pos_y"), item("pos_y")) {
        let (y, raio, nb) = (cb + ca * n(e, "dl") / alt_laje, jmax(0.14 * u, n(e, "phi") / 20.0 * k), n(it, "n"));
        for j in (0..nb as usize).step_by(jmax(1.0, (nb / 60.0).ceil()) as usize) { d.o.circulo("CORTE", cx0 + (esq.ap + c + j as f64 * n(e, "s")) * k, y, raio); }
    }
    for borda in ["esq", "dir"] {
        let nome = nome_neg(borda);
        let (Some(e), Some(it)) = (faixa(&nome), item(&nome)) else { continue };
        let (y, comp) = (ct - ca * n(e, "dl") / alt_laje, n(it, "compUnit") * k);
        let (xa, xb) = if borda == "esq" { let a = cx0 + (apoio - reto) * k; (a, a + comp) } else { let z = cx0 + (sw - apoio + reto) * k; (z - comp, z) };
        d.ln("ARM_NEG", xa, y, xb, y);
        let g = jmin(ca * 10.0 / alt_laje, ca * 0.8);
        d.lt("ARM_NEG", xa, y, xa, y - g, "Continuous"); d.lt("ARM_NEG", xb, y, xb, y - g, "Continuous");
        if let Some(p) = mo.de(&nome) { d.tx((xa + xb) / 2.0, ct + 1.8 * u, u, &format!("N{} Ø{} C/{}", p.pos, fi(p.phi), js(p.s)), 8); }
    }
    d.cota_v(cb, ct, cx0 + pw + 3.2 * u, &js(jround(alt_laje)));
    d.tx(b1, cb - 0.7 * u, u * 1.25, &format!("SEÇÃO A-A ESQUEMÁTICA {escala}{}", if exagerado { " (altura exagerada)" } else { "" }), 1);

    // ---- legenda
    d.tx(leg_x, corte_y, u * 1.25, "LEGENDA:", 1);
    let mut y = corte_y - 2.6 * u;
    for (cam, t) in [("ARM_POS", "Armadura positiva (contínua)"), ("ARM_NEG", "Armadura negativa (tracejada, gancho de 10 cm)")] {
        d.ln(cam, leg_x, y - 0.4 * u, leg_x + 6.0 * u, y - 0.4 * u); d.tx(leg_x + 7.0 * u, y, u * 0.95, t, 1); y -= 2.0 * u;
    }
    d.tx(leg_x, y, u * 0.95, "A = borda apoiada; E = borda engastada; h = espessura da laje (cm)", 1); y -= 2.0 * u;
    d.tx(leg_x, y, u * 0.95, "Chamada: quantidade, posição, bitola, espaçamento e comprimento (cm)", 1);

    // ---- relação do aço, resumo e peso total
    let mut y = topo;
    let colunas = |p: &[f64]| -> Vec<f64> { let t: f64 = p.iter().sum(); p.iter().map(|w| tab_w * w / t).collect() };
    let cr = colunas(&[17.0, 7.0, 6.0, 9.0, 7.0, 11.0, 12.0]);
    d.celulas(tab_x, y, &["RELAÇÃO DO AÇO"], &[tab_w], u * 1.05, rt); y -= rt;
    d.celulas(tab_x, y, &["ARMAÇÃO", "Aço", "Posição", "Diâmetro", "Quantidade", "Comprimento unitário (cm)", "Comprimento total (cm)"], &cr, u * 0.88, rt); y -= rt;
    for (rot, positiva) in [("POSITIVA", true), ("NEGATIVA", false)] {
        let lista: Vec<&Posicao> = mo.posicoes.iter().filter(|p| p.positiva == positiva).collect();
        let linhas = lista.len().max(1) as f64;
        d.ret(NOTA, tab_x, y - linhas * rt, cr[0], linhas * rt, "");
        d.tx(tab_x + cr[0] / 2.0, y - linhas * rt / 2.0 - 0.48 * u, u * 0.95, rot, 8);
        if lista.is_empty() { d.celulas(tab_x + cr[0], y, &["-"; 6], &cr[1..], u * 0.95, rt); y -= rt; }
        for p in lista { d.celulas(tab_x + cr[0], y, &[aco(p.fyk), &p.pos.to_string(), &fi(p.phi), &js(p.qtd), &js(p.c), &js(p.qtd * p.c)], &cr[1..], u * 0.95, rt); y -= rt; }
    }
    y -= 1.4 * u;
    d.celulas(tab_x, y, &["RESUMO DO AÇO"], &[tab_w], u * 1.05, rt); y -= rt;
    let cs = colunas(&[13.0, 15.0, 20.0, 20.0, 17.0]);
    d.celulas(tab_x, y, &["AÇO", "Diâmetro", "Comprimento (cm)", "Comprimento (m)", "PESO+10% (Kg)"], &cs, u * 0.82, rt); y -= rt;
    for g in &mo.resumo { d.celulas(tab_x, y, &[&g.aco, &fi(g.phi), &js(g.cm), &num(g.m, 2), &num(g.kg_perdas, 2)], &cs, u * 0.95, rt); y -= rt; }
    y -= 1.4 * u;
    let wp = tab_w * 0.66; let xp = tab_x + tab_w - wp;
    d.celulas(xp, y, &["PESO TOTAL"], &[wp], u * 0.95, rt); y -= rt;
    let mut por: Vec<(&str, f64)> = vec![];
    for g in &mo.resumo { match por.iter_mut().find(|x| x.0 == g.aco) { Some(x) => x.1 += g.kg_perdas, None => por.push((&g.aco, g.kg_perdas)) } }
    if por.len() > 1 { por.push(("TOTAL", mo.kg * 1.10)); }
    for (t, kg) in &por { d.celulas(xp, y, &[t, &num(*kg, 2)], &[wp * 0.4, wp * 0.6], u * 0.95, rt); y -= rt; }
    y -= 1.6 * u;
    let tela = n(quant, "totalKg");
    for t in [format!("Total de aço da tabela sem perdas: {} kg; quantitativo da tela: {} kg.", num(mo.kg, 2), num(tela, 2)),
        format!("Diferença declarada: ganchos da negativa {} kg e comprimento de corte em centímetro inteiro, teto do calculado, {} kg.", num(mo.kg_ganchos, 2), num(mo.kg - tela - mo.kg_ganchos, 2)),
        "Peso do resumo já com 10% de perdas; fator 0,785 kg/(m·cm²) x área da bitola, o mesmo da tela.".into()] {
        for l in quebrar(&t, tab_w, u * 0.9) { d.tx(tab_x, y, u * 0.9, &l, 1); y -= 1.5 * u; }
    }

    // ---- notas
    let mut notas = vec![
        format!("Cobrimento mínimo da ferragem: e={}cm.", num(c, 1)),
        "Qualquer alteração do projeto na execução da obra, consultar o engenheiro calculista.".into(),
        format!("Painel isolado do módulo de lajes: vigas e pilares não modelados; o contorno indica o apoio, a largura de apoio de {} cm e a condição de cada borda.", num(apoio, 0)),
        "Barra representativa por faixa nas plantas; quantidade, espaçamento e comprimento estão na chamada sobre a barra e na relação do aço.".into(),
        "Comprimento em cm inteiro (teto do calculado); a negativa inclui gancho de 10 cm em cada extremidade e a positiva inclui a ancoragem calculada.".into(),
        "Relação do aço reconciliada com o quantitativo da tela (mesmas faixas, bitolas e quantidades); emendas, transpasse e interferências conferir no projeto.".into(),
    ];
    if !mo.sem.is_empty() { notas.push(format!("Faixa sem solução, fora das posições e da relação do aço: {} (quantitativo incompleto).", mo.sem.iter().map(|n| crate::modulos::lajes::nome_faixa(n)).collect::<Vec<_>>().join("; "))); }
    if !l(r, "aberturas").is_empty() {
        notas.push("Aberturas (AB): interromper as barras na abertura e pôr o reforço dos dois lados. As aberturas não aparecem na seção A-A.".into());
        notas.push("As barras inclinadas dos cantos das aberturas não estão no desenho nem na relação do aço (NBR 6118, 21.3.1).".into());
    }
    if r["areas"].is_array() { notas.push("CG: parede ou carga concentrada considerada no cálculo, com o valor característico (G + Q).".into()); }
    if NOMES.iter().any(|x| s(bordas, x) == "L") { notas.push("Armadura de contorno da borda livre e barras de distribuição da negativa: não estão no desenho nem na relação do aço.".into()); }
    if !prancha { notas.push("Desenho solto em cm real (1:1), sem folha.".into()); }
    d.tx(notas_x, notas_y, u * 1.25, "NOTAS:", 1);
    let mut y = notas_y - 2.6 * u;
    for (i, t) in notas.iter().enumerate() {
        for l in quebrar(&format!("{}- {t}", i + 1), notas_w, u * 0.92) { d.tx(notas_x, y, u * 0.92, &l, 1); y -= 1.5 * u; }
        y -= 0.35 * u;
    }

    let camadas: Vec<Camada> = [(MOLDURA, 1, ""), ("EIXOS", 1, "CENTER"), (NOTA, 2, ""), ("CONCRETO", 3, ""), ("CORTE", 5, ""), ("ARM_POS", 2, ""), ("ARM_NEG", 6, "DASHED")].iter().map(|c| camada(c.0, c.1, c.2)).collect();
    let lts = if prancha { "0.3".into() } else { fce_core::js::to_fixed(1.2 * u, 2) };
    super::montar(&Arquivo { camadas: &camadas, ents: &d.o.0, ext: Some(Caixa { x0: 0.0, y0: 0.0, x1: fw, y1: fh }), ltscale: Some(&lts), ..Default::default() })
}

/// Moldura da folha A0 e carimbo com campos vazios.
fn carimbo(d: &mut Folha, fw: f64, fh: f64) {
    const M: &str = MOLDURA;
    let h = d.u * 0.85;
    d.ret(M, 0.0, 0.0, fw, fh, ""); d.ret(M, 2.5, 1.0, fw - 3.5, fh - 2.0, "");
    let (x, y, w, a) = (fw - 1.0 - 36.0, 1.0, 36.0, 9.6);
    d.ret(M, x, y, w, a, "");
    let mut e = y + a;
    for _ in 0..2 { e -= 1.1; d.ln(M, x, e, x + w, e); }
    for q in [2.5, 11.0, 26.5, 30.0, 33.0] { d.ln(M, x + q, y + a - 2.2, x + q, y + a); }
    d.tx(x + 6.7, y + a - 0.25, h, "EMISSÃO", 2);
    for (q, t) in [(1.25, "No."), (18.7, "DISCRIMINAÇÃO"), (28.2, "FEITO"), (31.5, "VISTO"), (34.5, "DATA")] { d.tx(x + q, y + a - 1.35, h, t, 2); }
    let m = y + a - 2.2;
    d.ln(M, x, m - 1.7, x + 25.0, m - 1.7); d.ln(M, x, m - 3.4, x + w, m - 3.4); d.ln(M, x + 25.0, m - 3.4, x + 25.0, m);
    d.tx(x + 0.3, m - 0.25, h, "CLIENTE:", 1); d.tx(x + 25.3, m - 0.25, h, "PROJETO:", 1); d.tx(x + 0.3, m - 1.95, h, "OBRA:", 1);
    let z = m - 3.4;
    for q in [19.0, 24.5, 30.0] { d.ln(M, x + q, y, x + q, z); }
    d.ln(M, x + 19.0, y + 2.0, x + 30.0, y + 2.0); d.ln(M, x + 19.0, y + 1.0, x + w, y + 1.0);
    for (q, v, t) in [(0.3, z - 0.25, "CONTÉM:"), (19.3, z - 0.25, "CÁLCULO:"), (24.8, z - 0.25, "DESENHO:"), (30.3, z - 0.25, "FOLHA:"), (19.3, y + 1.75, "VERIF.:"), (24.8, y + 1.75, "CORR.:"),
        (19.3, y + 0.78, "APROV.:"), (24.8, y + 0.78, "ESC.: INDICADA"), (30.3, y + 0.78, "PROJETO, NÚMERO DO ARQUIVO:")] { d.tx(x + q, v, h, t, 1); }
    d.tx(2.9, 2.2, d.u * 0.9, "FOLHA A0 (118,9 x 84,1 cm) - UNIDADES EM cm", 1);
}
