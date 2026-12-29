//! DXF de Pilares: elevação com os lances empilhados, um corte por lance, esquemas de dobra, relação do aço e notas.
//! O primeiro lance fica na base, como na tela.
use super::{b, c3, camada, curto, inteiro, js, l, n, num, s, Arquivo, Camada, Escrita};
use fce_core::js::{jmax, jmin, jround};
use serde_json::Value;

type P2 = [f64; 2];
const MOLDURA: &str = "EIXO_MOLDURA";
const NOTA: &str = "ANOTACAO";

/// Entidades com o texto na altura `u`.
struct Folha { o: Escrita, u: f64 }
impl Folha {
    fn ln(&mut self, c: &str, x1: f64, y1: f64, x2: f64, y2: f64) { self.o.linha(c, x1, y1, x2, y2) }
    fn tx(&mut self, x: f64, y: f64, h: f64, t: &str, al: i32) { self.o.texto(NOTA, x, y, h, t, al) }
    fn ret(&mut self, c: &str, x1: f64, y1: f64, x2: f64, y2: f64) { self.ln(c, x1, y1, x2, y1); self.ln(c, x2, y1, x2, y2); self.ln(c, x2, y2, x1, y2); self.ln(c, x1, y2, x1, y1); }
    fn pol(&mut self, c: &str, p: &[P2]) { for (i, a) in p.iter().enumerate() { let q = p[(i + 1) % p.len()]; self.ln(c, a[0], a[1], q[0], q[1]); } }
    /// Traço e ponto, desenhado traço a traço.
    fn eixo(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let (dx, dy) = (x2 - x1, y2 - y1); let comp = dx.hypot(dy);
        if comp < 1e-9 { return; }
        let (ux, uy, mut t, mut k) = (dx / comp, dy / comp, 0.0, 0);
        while t < comp {
            let t2 = jmin(comp, t + if k % 2 == 0 { 6.0 } else { 1.2 } * self.u);
            self.ln(MOLDURA, x1 + ux * t, y1 + uy * t, x1 + ux * t2, y1 + uy * t2);
            t = t2 + 1.8 * self.u; k += 1;
        }
    }
    fn marca(&mut self, x: f64, y: f64) { let t = 0.55 * self.u; self.ln(NOTA, x - t, y - t, x + t, y + t); }
    fn cota_h(&mut self, x1: f64, x2: f64, y: f64, t: &str) { self.ln(NOTA, x1, y, x2, y); self.marca(x1, y); self.marca(x2, y); self.tx((x1 + x2) / 2.0, y + 1.7 * self.u, 0.85 * self.u, t, 2); }
    fn cota_v(&mut self, y1: f64, y2: f64, x: f64, t: &str) { self.ln(NOTA, x, y1, x, y2); self.marca(x, y1); self.marca(x, y2); self.tx(x - 0.8 * self.u, (y1 + y2) / 2.0 + 0.5 * self.u, 0.85 * self.u, t, 3); }
    fn seta(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) { self.ln(NOTA, x1, y1, x2, y2); self.o.circulo(NOTA, x1, y1, 0.16 * self.u); }
}

fn chamada(q: f64, pos: &str, phi: f64, comp: f64) -> String { format!("{} {pos} Ø{} C={}", js(q), fi(phi), js(comp)) }
/// Bitola em mm com vírgula decimal, por exemplo Ø12,5.
fn fi(phi: f64) -> String { curto(jround(phi * 10.0) / 10.0) }
fn secao(sp: &Value) -> String {
    match s(sp, "tipo") { "C" => format!("Ø{}", inteiro(n(sp, "D"))), t => format!("{}{}/{}", if t == "R" { String::new() } else { format!("{t} ") }, inteiro(n(sp, "hx")), inteiro(n(sp, "hy"))) }
}

/// Posição dos grupos na folha.
#[derive(Default)]
struct Lugar { caixa: [f64; 4], tit: P2, eixo: f64, base: f64, sec: P2, esq: P2, cols: usize, cel: f64, tab: P2, notas: P2 }

pub fn gerar(r: &Value, inp: &Value, prancha: bool) -> String {
    let (lances, q0, cob, fyk) = (l(r, "lances"), &r["quantitativo"], n(inp, "cob"), n(inp, "fyk"));
    let (itens, posicoes) = (l(q0, "itens"), l(q0, "posicoes"));
    let lk = (inp["lanceConsolo"].as_f64().unwrap_or(0.0).max(0.0) as usize).min(lances.len().saturating_sub(1));
    let nada = Value::Null;
    let de = |lance: &str, tipo: &str| itens.iter().find(|x| s(x, "lance") == lance && s(x, "tipo") == tipo).unwrap_or(&nada);
    let por_pos = |pos: &str| posicoes.iter().find(|p| s(p, "pos") == pos).unwrap_or(&nada);
    let aco = if fyk >= 600.0 { "CA-60" } else if fyk >= 400.0 { "CA-50" } else { "CA-25" };

    // seção maior que a elevação; o denominador sobe se não couber na A1
    let total = lances.iter().fold(0.0, |a, lr| a + n(&lr["lc"], "L"));
    let hx_max = lances.iter().fold(f64::NEG_INFINITY, |a, lr| jmax(a, n(&lr["sp"], "hx")));
    let sec_max = lances.iter().fold(f64::NEG_INFINITY, |a, lr| jmax(a, jmax(n(&lr["sp"], "hx"), n(&lr["sp"], "hy"))));
    let (mut de_elev, mut de_sec) = (1.0, 1.0);
    if prancha {
        de_elev = [35.0, 50.0, 75.0, 100.0, 150.0, 200.0, 300.0].into_iter().find(|d| total / d <= 38.0 && hx_max / d <= 7.0).unwrap_or(300.0);
        de_sec = [20.0, 25.0, 15.0, 10.0, 35.0, 50.0, 75.0, 100.0].into_iter().find(|d| *d < de_elev && sec_max / d <= 6.5).unwrap_or(jmax(5.0, jround(de_elev / 2.0)));
    }
    let (es, ss, u) = (1.0 / de_elev, 1.0 / de_sec, if prancha { 0.2 } else { 5.0 });       // u: altura do texto comum
    let (th, ths, sub) = (u, 0.85 * u, 1.3 * u);
    let mut d = Folha { o: Escrita::default(), u };

    // ---- arranjo: elevação e seção juntas, esquemas ao lado, relação do aço
    let elev = total * es;
    let g = if prancha {
        let linhas = (posicoes.len().max(1) as f64 / 2.0).ceil();
        let alt = jmax(19.0 * u, jmin(25.0 * u, 170.0 * u / linhas));
        let secoes = lances.iter().fold(0.0, |a, lr| a + 14.5 * u + n(&lr["sp"], "hy") * ss);
        let fundo = jmin(jmin(50.0 - elev, 50.0 - linhas * alt), 50.0 - secoes);
        Lugar { caixa: [1.8, jmax(8.5, fundo - 9.0 * u), 57.0, 53.0], tit: [2.6, 56.8], eixo: 11.5, base: 50.0 - elev, sec: [24.5, 50.0], esq: [31.5, 50.0], cols: 2, cel: 12.2, tab: [59.0, 54.5], notas: [59.0, 11.0] }
    } else {
        let (eixo, base) = (16.0 * u, 18.0 * u);
        let xs = eixo + hx_max * es / 2.0 + 52.0 * u + sec_max * ss / 2.0;
        let xe = xs + sec_max * ss / 2.0 + 34.0 * u;
        let maior = posicoes.iter().fold(60.0, |a, p| jmax(a, n(p, "comp")));
        let cel = jmin(maior, 420.0) * es + 26.0 * u;
        let xt = xe + cel + 14.0 * u;
        Lugar { caixa: [2.0 * u, base - 10.0 * u, xe + cel + 4.0 * u, base + elev + 9.0 * u], tit: [0.0, base + elev + 19.0 * u], eixo, base, sec: [xs, base + elev], esq: [xe, base + elev], cols: 1, cel, tab: [xt, base + elev + 8.0 * u], notas: [xt, base - 6.0 * u] }
    };
    let topo = g.base + elev;
    if prancha { d.ret(MOLDURA, 0.0, 0.0, 84.1, 59.4); d.ret(MOLDURA, 1.0, 1.0, 84.1 - 1.0, 59.4 - 1.0); }
    d.ret(NOTA, g.caixa[0], g.caixa[1], g.caixa[2], g.caixa[3]);
    let nomes = lances.iter().map(|lr| s(&lr["lc"], "nome")).collect::<Vec<_>>().join(" + ");
    d.tx(g.tit[0], g.tit[1], 1.8 * u, &format!("DETALHAMENTO DE PILAR {nomes}"), 1);
    d.tx(g.tit[0], g.tit[1] - 3.4 * u, sub, if prancha { "Prancha A1 84,1 x 59,4 cm, coordenadas em cm de papel" } else { "Desenho solto em cm real, geometria 1:1, sem prancha" }, 1);
    d.tx(g.caixa[0] + 4.0 * u, g.caixa[3] - 2.0 * u, sub, &format!("PILAR {nomes}  {}", lances.iter().map(|lr| secao(&lr["sp"])).collect::<Vec<_>>().join(" / ")), 1);

    // ---- elevação: lances empilhados na ordem da lista
    d.tx(g.eixo - hx_max * es / 2.0 - 6.0 * u, topo + 6.0 * u, sub, &if prancha { format!("ELEVAÇÃO 1:{}", js(de_elev)) } else { "ELEVAÇÃO (cm real)".into() }, 1);
    d.eixo(g.eixo, g.base - 2.0 * u, g.eixo, topo + 3.0 * u);
    let nivel = |d: &mut Folha, y: f64, t: &str| {
        let (x1, x2) = (g.eixo - hx_max * es / 2.0 - 11.0 * u, g.eixo + hx_max * es / 2.0 + 30.0 * u);
        d.eixo(x1, y, x2, y);
        d.ln(MOLDURA, x2, y, x2 + 2.2 * u, y - 1.6 * u); d.ln(MOLDURA, x2 + 2.2 * u, y - 1.6 * u, x2 + 4.4 * u, y);
        d.tx(x2 + 5.4 * u, y + 1.4 * u, ths, t, 1);
    };
    nivel(&mut d, g.base, "FUNDAÇÃO");
    let mut y = g.base;
    for (i, lr) in lances.iter().enumerate() {
        let (sp, sol, lc) = (&lr["sp"], &lr["sol"], &lr["lc"]);
        let (nome, comp, hx) = (s(lc, "nome"), n(lc, "L"), n(sp, "hx"));
        let (h, w, arr) = (comp * es, hx * es, n(lr, "arranque"));
        let (x1, x2) = (g.eixo - w / 2.0, g.eixo + w / 2.0);
        d.ret("CONCRETO", x1, y, x2, y + h);
        d.o.texto("CONCRETO", x2 + 1.6 * u, y + h - 0.6 * u, ths, &secao(sp), 1);
        // longitudinais projetadas e arranque ao lado, da base do lance para cima, onde a emenda acontece
        let mut vistos: Vec<String> = vec![];
        for q in l(sol, "bars") {
            let bx = g.eixo + (n(q, "x") + n(sp, "cx") - hx / 2.0) * es;
            let k = c3(bx);
            if !vistos.contains(&k) { vistos.push(k); d.ln("ARMADURA", bx, y, bx, y + h); }
            if arr > 0.0 {
                let ax = bx + jmax(2.0 * es, 0.9 * u); let k = format!("a{}", c3(ax));
                if !vistos.contains(&k) { vistos.push(k); d.ln("ARMADURA", ax, y, ax, y + arr * es); }
            }
        }
        let (xe1, xe2, ne) = (g.eixo - (hx / 2.0 - cob) * es, g.eixo + (hx / 2.0 - cob) * es, n(lr, "nEst"));
        for e in 0..ne as usize { let ye = if ne == 1.0 { y } else { y + h * e as f64 / (ne - 1.0) }; d.ln("ARMADURA", xe1, ye, xe2, ye); }
        // consolo do lance escolhido, com a altura esquemática
        let mut xc = x2 + 9.0 * u;
        if r["consolo"].is_object() && i == lk {
            let co = &r["consolo"]; let (ca, ch) = (n(co, "a"), n(co, "h"));
            let mut yt = y + h * 0.82;
            if yt - ch * es < y { yt = jmin(y + h, y + ch * es); }
            let (yb, xp) = (yt - ch * es, x2 + ca * es);
            d.pol("CONCRETO", &[[x2, yb], [xp, yb + ch * es * 0.35], [xp, yt], [x2, yt]]);
            let yr = yt - n(sol, "dl") * es;
            d.ln("ARMADURA", xp - (ca + hx) * es, yr, xp - cob * es, yr);
            let hor = itens.iter().find(|q| s(q, "tipo") == "consoloEstribo").unwrap_or(&nada);
            let nh = hor["q"].as_f64().unwrap_or(0.0);
            for k in 0..nh as usize { let yh = yr - (k as f64 + 1.0) * (ch * es * 0.55) / jmax(1.0, nh); d.ln("ARMADURA", x2, yh, xp - cob * es, yh); }
            let (pt, ph) = (s(de(nome, "tirante"), "pos"), s(hor, "pos"));
            d.tx(xp + 2.0 * u, yt + 1.0 * u, ths, &format!("Consolo (triagem)\n{}\n{}", chamada(n(co, "n"), pt, n(co, "phi"), n(por_pos(pt), "comp")), chamada(nh, ph, n(lr, "phiEst"), n(por_pos(ph), "comp"))), 1);
            xc = jmax(xc, xp + 17.0 * u);
        }
        // chamadas do lance ao lado da elevação
        let (nb, phi) = (n(sol, "n"), n(sol, "phi"));
        let mut t = format!("{nome}\n{}\n{} {} Ø{} C/{}", chamada(nb, s(de(nome, "longitudinal"), "pos"), phi, jround(comp)), js(ne), s(de(nome, "estribo"), "pos"), fi(n(lr, "phiEst")), fi(n(lr, "sEst")));
        if arr > 0.0 { t += &format!("\n{} (arranque)", chamada(nb, s(de(nome, "arranque"), "pos"), phi, arr)); }
        let pg = s(de(nome, "grampo"), "pos");
        if !pg.is_empty() { let p = por_pos(pg); t += &format!("\n{} (grampos)", chamada(n(p, "q"), s(p, "pos"), n(p, "phi"), n(p, "comp"))); }
        d.tx(xc, y + h - 1.0 * u, ths, &t, 1);
        d.seta(x2, y + h - 4.0 * u, xc - 1.2 * u, y + h - 2.2 * u);
        d.cota_v(y, y + h, g.eixo - hx_max * es / 2.0 - 7.0 * u, &inteiro(comp));
        y += h;
        nivel(&mut d, y, &lances.get(i + 1).map_or("PAVIMENTO".into(), |p| format!("PAVIMENTO ({})", s(&p["lc"], "nome"))));
    }

    // ---- seção por lance
    let mut ys = g.sec[1];
    for (i, lr) in lances.iter().enumerate() {
        let (sp, sol, nome) = (&lr["sp"], &lr["sol"], s(&lr["lc"], "nome"));
        let (hx, hy, phi) = (n(sp, "hx"), n(sp, "hy"), n(sol, "phi"));
        let (w, h) = (hx * ss, hy * ss);
        d.tx(g.sec[0] - w / 2.0 - 5.0 * u, ys, sub, &format!("CORTE {} - {nome}{}", char::from_u32(65 + i as u32).unwrap_or('?'), if prancha { format!(" 1:{}", js(de_sec)) } else { " (cm real)".into() }), 1);
        let (cy, cx) = (ys - 4.5 * u - h / 2.0, g.sec[0]);
        let (gx, gy) = (cx + (n(sp, "cx") - hx / 2.0) * ss, cy + (n(sp, "cy") - hy / 2.0) * ss);    // centroide: barras e contorno são medidos dele
        if s(sp, "tipo") == "C" {
            d.o.circulo("CORTE", cx, cy, n(sp, "D") * ss / 2.0); d.o.circulo("CORTE", cx, cy, (n(sp, "D") / 2.0 - cob) * ss);
        } else {
            let fora = pontos(&sp["poly"]);
            for p in [&fora, &fce_core::pilares::contorno_interno(&fora, cob)] { d.pol("CORTE", &p.iter().map(|q| [gx + q[0] * ss, gy + q[1] * ss]).collect::<Vec<_>>()); }
        }
        let bars = l(sol, "bars");
        let raio = jmax(phi / 20.0 * ss, 0.34 * u);
        for q in bars { d.o.circulo("CORTE", gx + n(q, "x") * ss, gy + n(q, "y") * ss, raio); }
        if b(inp, "grampos") { for k in l(lr, "grampos") { if let Some(q) = k.as_u64().and_then(|k| bars.get(k as usize)) { d.ln("CORTE", gx + n(q, "x") * ss, gy + n(q, "y") * ss, gx, gy); } } }
        d.cota_h(cx - w / 2.0, cx + w / 2.0, cy - h / 2.0 - 3.2 * u, &inteiro(hx));
        d.cota_v(cy - h / 2.0, cy + h / 2.0, cx - w / 2.0 - 3.2 * u, &inteiro(hy));
        let xt = cx + w / 2.0 + 4.0 * u;
        if let Some(q) = bars.iter().reduce(|a, q| if n(q, "x") + n(q, "y") > n(a, "x") + n(a, "y") { q } else { a }) { d.seta(gx + n(q, "x") * ss, gy + n(q, "y") * ss, xt - 1.0 * u, cy + h / 2.0); }
        d.tx(xt, cy + h / 2.0 + 2.6 * u, ths, &format!("{} {} Ø{}\nC={}\nEstribo {} Ø{} C/{}", js(n(sol, "n")), s(de(nome, "longitudinal"), "pos"), fi(phi), inteiro(n(&lr["lc"], "L")), s(de(nome, "estribo"), "pos"), fi(n(lr, "phiEst")), fi(n(lr, "sEst"))), 1);
        ys = cy - h / 2.0 - 10.0 * u;
    }

    // ---- esquemas de dobra cotados por posição
    d.tx(g.esq[0], g.esq[1] + 4.5 * u, sub, &if prancha { format!("ESQUEMAS DE DOBRA 1:{}", js(de_elev)) } else { "ESQUEMAS DE DOBRA (cm real)".into() }, 1);
    let alt = { let linhas = jmax((posicoes.len() as f64 / g.cols as f64).ceil(), 1.0); jmax(19.0 * u, jmin(25.0 * u, 170.0 * u / linhas)) };
    let mut yc = g.esq[1];
    for (i, p) in posicoes.iter().enumerate() {
        if prancha { esquema(&mut d, p, g.esq[0] + (i % g.cols) as f64 * g.cel, g.esq[1] - (i / g.cols) as f64 * alt, g.cel, alt, es); }
        else {
            let alt = if s(&p["dobra"], "tipo") == "estribo" { n(&p["dobra"], "h") * es } else { 8.0 * u } + 20.0 * u;
            esquema(&mut d, p, g.esq[0], yc, g.cel, alt, es); yc -= alt;
        }
    }

    // ---- relação do aço por lance e resumo por bitola
    let mut t = Tabela { x: g.tab[0], y: g.tab[1], w: 0.0, u };
    let cols = [16.0, 11.0, 13.0, 9.0, 21.0, 22.0].map(|v| v * u);
    t.w = cols.iter().fold(0.0, |a, c| a + c);
    t.titulo(&mut d, "RELAÇÃO DO AÇO");
    t.linha(&mut d, &["AÇO", "POS", "Ø mm", "Q", "C unitário (cm)", "C total (cm)"], &cols, th, false);
    let mut atual = None;
    for it in itens {
        let nome = s(it, "lance");
        if atual != Some(nome) {
            atual = Some(nome);
            let sec = lances.iter().find(|q| s(&q["lc"], "nome") == nome).map_or(String::new(), |q| format!("  {}", secao(&q["sp"])));
            let w = t.w; t.linha(&mut d, &[&format!("{nome}{sec}")], &[w], th, true);
        }
        let (q, c) = (n(it, "q"), n(it, "comp"));
        t.linha(&mut d, &[aco, s(it, "pos"), &fi(n(it, "phi")), &js(q), &js(c), &js(q * c)], &cols, ths, false);
    }
    t.y -= 2.4 * u;
    t.titulo(&mut d, "RESUMO DO AÇO");
    let cols = [16.0, 13.0, 30.0, 33.0].map(|v| v * u);
    t.linha(&mut d, &["AÇO", "Ø mm", "C total (m)", "PESO (kg)"], &cols, th, false);
    let mut por: Vec<[f64; 3]> = vec![];
    for it in itens {
        let phi = n(it, "phi");
        let k = por.iter().position(|x| x[0] == phi).unwrap_or_else(|| { por.push([phi, 0.0, 0.0]); por.len() - 1 });
        por[k][1] += n(it, "q") * n(it, "comp"); por[k][2] += n(it, "kg");
    }
    por.sort_by(|a, b| a[0].total_cmp(&b[0]));
    for x in &por { t.linha(&mut d, &[aco, &fi(x[0]), &num(x[1] / 100.0, 2), &num(x[2], 2)], &cols, ths, false); }
    let (kg, perdas) = (n(q0, "kg"), n(q0, "kgPerdas"));
    t.linha(&mut d, &["PESO TOTAL", "", "", &num(kg, 2)], &cols, th, true);
    t.linha(&mut d, &["PESO TOTAL + 10%", "", "", &num(perdas, 2)], &cols, th, true);

    // ---- notas e carimbo com campos vazios
    let at = &lances[lk];
    let mut notas = vec![
        "NOTAS:".to_string(),
        format!("1- Estado da verificação: {}. Aço total {} kg, com 10% de perdas {} kg.", s(r, "status"), num(kg, 1), num(perdas, 1)),
        "2- Unidades em cm. Cotas inteiras em cm, sem unidade. Bitola em mm com vírgula decimal nas chamadas e na relação do aço, Ø maiúsculo sempre.".into(),
        "3- Posições N agrupam barras iguais em bitola, comprimento e dobra. Relação do aço reconciliada com o quantitativo da tela.".into(),
        "4- Arranque com C igual ao transpasse l0t do quantitativo, desenhado da base de cada lance para cima.".into(),
        "   O trecho dentro da fundação não está modelado nem quantificado.".into(),
        format!("5- Estribo pelo perímetro interno no cobrimento de {} cm, ganchos de 10Øt. Perdas e cortes de 10% declarados.", num(cob, 1)),
        format!("6- Lance {}: As={} cm², Nd={} kN, fck={} MPa, aço {aco}.", s(&at["lc"], "nome"), num(n(&at["sol"], "As"), 2), num(n(at, "Nd"), 0), num(n(inp, "fck"), 0)),
    ];
    if r["consolo"].is_object() { notas.push("7- Consolo em triagem declarada, posição vertical esquemática na elevação, sem ancoragem do tirante nem aparelho de apoio.".into()); }
    let notas = notas.join("\n");
    if prancha {
        d.tx(g.notas[0], g.notas[1], ths, &notas, 1);
        let (x, y, w, h) = (59.0, 1.0, 83.1 - 59.0, 5.4);
        d.ret(MOLDURA, x, y, x + w, y + h);
        for (i, t) in ["OBRA:", "ELEMENTO:", "EMISSÃO:", "FOLHA:", "DATA:", "ESCALA: INDICADA"].iter().enumerate() {
            let yf = y + h - (i as f64 + 1.0) * (h / 6.0);
            if i < 5 { d.ln(MOLDURA, x, yf, x + w, yf); }
            d.tx(x + 0.4, yf + h / 6.0 - 0.18, ths, t, 1);
        }
    } else { d.tx(g.notas[0], jmin(g.notas[1], t.y - 4.0 * u), ths, &notas, 1); }

    let camadas: Vec<Camada> = [(NOTA, 2), ("CONCRETO", 3), ("CORTE", 5), ("ESQUEMA", 6), (MOLDURA, 1), ("ARMADURA", 1)].iter().map(|c| camada(c.0, c.1, "")).collect();
    super::montar(&Arquivo { camadas: &camadas, ents: &d.o.0, ..Default::default() })
}

fn pontos(v: &Value) -> Vec<P2> { v.as_array().map_or(vec![], |a| a.iter().map(|q| [q[0].as_f64().unwrap_or(f64::NAN), q[1].as_f64().unwrap_or(f64::NAN)]).collect()) }

struct Tabela { x: f64, y: f64, w: f64, u: f64 }
impl Tabela {
    fn titulo(&mut self, d: &mut Folha, t: &str) { d.tx(self.x, self.y + 1.2 * self.u, 1.3 * self.u, t, 1); self.y -= 1.2 * self.u; }
    /// `esq`: a primeira célula alinhada à esquerda.
    fn linha(&mut self, d: &mut Folha, cel: &[&str], cols: &[f64], alt: f64, esq: bool) {
        let (u, rh, mut cx) = (self.u, 3.1 * self.u, self.x);
        d.ret(NOTA, self.x, self.y - rh, self.x + self.w, self.y);
        for (i, t) in cel.iter().enumerate() {
            if i > 0 { d.ln(NOTA, cx, self.y - rh, cx, self.y); }
            let a_esq = esq && i == 0;
            d.tx(if a_esq { cx + 1.2 * u } else { cx + cols[i] / 2.0 }, self.y - 0.75 * u, alt, t, if a_esq { 1 } else { 2 });
            cx += cols[i];
        }
        self.y -= rh;
    }
}

/// Uma posição com a dobra cotada, dentro da célula de largura `cw` e altura `ch`.
fn esquema(d: &mut Folha, p: &Value, x: f64, topo: f64, cw: f64, ch: f64, es: f64) {
    let (u, ths, dob, comp) = (d.u, 0.85 * d.u, &p["dobra"], n(p, "comp"));
    const E: &str = "ESQUEMA";
    d.tx(x, topo, ths, &format!("{} - {} ({})", s(p, "pos"), s(p, "desc"), l(p, "lances").iter().filter_map(|t| t.as_str()).collect::<Vec<_>>().join(" + ")), 1);
    let (lw, lh) = (cw - 6.0 * u, ch - 16.0 * u);
    let (cx, cy) = (x + cw / 2.0, topo - 6.0 * u - lh / 2.0);
    let gancho = dob["gancho"].as_f64().unwrap_or(0.0);
    let caber = |w: f64, h: f64| jmin(jmin(es, lw / jmax(1.0, w)), lh / jmax(1.0, h));
    match s(dob, "tipo") {
        "estribo" => {
            let (eb, eh) = (n(dob, "b"), n(dob, "h")); let f = caber(eb, eh);
            let (w, h) = (eb * f, eh * f);
            let (x1, y1) = (cx - w / 2.0, cy - h / 2.0); let (x2, y2) = (x1 + w, y1 + h);
            let poly = pontos(&dob["poly"]);
            if s(dob, "secao") == "C" {
                d.o.circulo(E, cx, cy, eb * f / 2.0);
                d.ln(E, cx + eb * f / 2.0, cy, cx + eb * f / 2.0 - gancho * f * 0.7, cy + gancho * f * 0.7);
                d.cota_h(cx - eb * f / 2.0, cx + eb * f / 2.0, cy - eb * f / 2.0 - 3.0 * u, &inteiro(eb));
            } else {
                if !poly.is_empty() && s(dob, "secao") != "R" {
                    let lim = |k: usize| (poly.iter().fold(f64::INFINITY, |a, q| jmin(a, q[k])) + poly.iter().fold(f64::NEG_INFINITY, |a, q| jmax(a, q[k]))) / 2.0;
                    let m = [lim(0), lim(1)];
                    d.pol(E, &poly.iter().map(|q| [cx + (q[0] - m[0]) * f, cy + (q[1] - m[1]) * f]).collect::<Vec<_>>());
                } else { d.ret(E, x1, y1, x2, y2); }
                d.cota_h(x1, x2, y1 - 3.0 * u, &inteiro(eb)); d.cota_v(y1, y2, x2 + 3.0 * u, &inteiro(eh));
            }
            // ganchos no canto superior direito
            let gl = gancho * f;
            d.ln(E, x2, y2, x2 - gl * 0.72, y2 - gl * 0.72); d.ln(E, x2 - 0.7 * u, y2, x2 - 0.7 * u - gl * 0.72, y2 - gl * 0.72);
            d.tx(x2 + 1.2 * u, y2 + 1.6 * u, ths, &inteiro(gancho), 1);
        }
        "grampo" | "consoloEstribo" => {
            let meio = comp - 2.0 * jround(gancho); let f = caber(meio, gancho + 6.0);
            let (w, g) = (meio * f, gancho * f);
            let (x1, y) = (cx - w / 2.0, cy + g / 2.0); let x2 = x1 + w;
            d.ln(E, x1, y - g, x1, y); d.ln(E, x1, y, x2, y); d.ln(E, x2, y, x2, y - g);
            d.cota_h(x1, x2, y + 3.4 * u, &js(meio)); d.cota_v(y - g, y, x2 + 3.0 * u, &inteiro(gancho));
        }
        t => {
            // barra reta: longitudinal, arranque e tirante do consolo
            let f = caber(comp, 6.0); let w = comp * f;
            let x1 = cx - w / 2.0; let x2 = x1 + w;
            d.ln(E, x1, cy, x2, cy); d.ln(E, x1, cy - 1.1 * u, x1, cy + 1.1 * u); d.ln(E, x2, cy - 1.1 * u, x2, cy + 1.1 * u);
            if f < es * 0.999 {
                let m = (x1 + x2) / 2.0;
                d.ln(E, m - 1.2 * u, cy - 1.4 * u, m - 0.2 * u, cy + 1.4 * u); d.ln(E, m + 0.2 * u, cy - 1.4 * u, m + 1.2 * u, cy + 1.4 * u);
                d.tx(m, cy - 2.2 * u, ths, "(quebra)", 2);
            }
            if t == "tirante" {
                let a = jround(n(dob, "a")); let xj = x1 + w * a / comp;
                d.ln(E, xj, cy - 1.1 * u, xj, cy + 1.1 * u);
                d.cota_h(x1, xj, cy + 3.4 * u, &js(a)); d.cota_h(xj, x2, cy + 3.4 * u, &js(comp - a));
            } else { d.cota_h(x1, x2, cy + 3.4 * u, &js(comp)); }
        }
    }
    d.tx(cx, topo - ch + 5.4 * u, u, &format!("{} {} Ø{}\nC={}", js(n(p, "q")), s(p, "pos"), fi(n(p, "phi")), js(comp)), 2);
}
