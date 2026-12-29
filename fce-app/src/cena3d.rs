//! Vista 3D de Vigas, Lajes, Pilares, Sapatas, Blocos, Estacas e muros de contenção.
//! A cena vira uma lista de traços em 2D, de trás para a frente, que `pintar` desenha por software. `tests/cenas.rs` compara a lista com a referência.
use crate::unid;
use fce_core::js::n1;
use serde_json::{json, Value};
use std::f64::consts::PI;

type P3 = [f64; 3];
type P2 = [f64; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera { pub yaw: f64, pub pitch: f64, pub zoom: f64 }

impl Camera {
    /// `vista`: iso, planta, frente ou lado.
    pub fn vista(modulo: &str, vista: &str) -> Camera {
        let laje = modulo == "laj";
        let baixo = match modulo { "laj" => 0.05, "pil" => 0.03, _ => 0.04 };
        let zoom = if laje { 1.4 } else { 1.0 };
        match vista {
            "planta" => Camera { yaw: 0.0, pitch: if laje { 1.52 } else { 1.55 }, zoom: 1.0 },
            "frente" => Camera { yaw: 0.0, pitch: baixo, zoom },
            "lado" => Camera { yaw: PI / 2.0, pitch: baixo, zoom },
            _ if modulo == "viga" => Camera { yaw: 0.45, pitch: 0.36, zoom: 1.0 },
            _ => Camera { yaw: 0.68, pitch: if modulo == "pil" { 0.34 } else { 0.44 }, zoom: 1.0 },
        }
    }
    pub fn girar(&mut self, dx: f64, dy: f64) {
        self.yaw += dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-0.2, 1.55);
    }
    pub fn aproximar(&mut self, modulo: &str, mais: bool) {
        self.zoom = if mais { (self.zoom * 1.18).min(match modulo { "laj" => 2.6, "viga" => 8.0, _ => 4.0 }) } else { (self.zoom / 1.18).max(0.45) };
    }
}

/// Camadas que se ligam e desligam: (id, nome).
pub fn camadas(modulo: &str) -> &'static [(&'static str, &'static str)] {
    match modulo {
        "viga" => &[("conc", "Concreto"), ("apo", "Apoios"), ("car", "Cargas"), ("inf", "Barras de baixo"), ("sup", "Barras de cima"), ("est", "Estribos"), ("pel", "Pele e laterais"), ("rot", "Rótulos")],
        "laj" => &[("concreto", "Concreto"), ("apoios", "Apoios"), ("malhaInf", "Malha inferior"), ("malhaSup", "Negativas"), ("carga", "Carga"), ("rotulos", "Rótulos")],
        "pil" => &[("conc", "Concreto"), ("lon", "Longitudinais"), ("est", "Estribos"), ("gram", "Grampos"), ("arr", "Arranques"), ("cons", "Consolo"), ("grade", "Grade"), ("rot", "Rótulos")],
        "sap" => &[("conc", "Concreto"), ("solo", "Solo"), ("pil", "Pilar e arranque"), ("arm", "Armaduras"), ("rot", "Rótulos")],
        "blo" => &[("conc", "Concreto"), ("pil", "Pilar"), ("est", "Estacas"), ("bie", "Bielas"), ("tir", "Tirantes"), ("mal", "Malha"), ("con", "Construtivas"), ("rot", "Rótulos")],
        "est" => &[("solo", "Solo"), ("fus", "Estaca"), ("cap", "Capacidade"), ("rot", "Rótulos")],
        "emp" => &[("conc", "Concreto"), ("solo", "Solo"), ("emp", "Empuxo"), ("arm", "Armaduras"), ("rot", "Rótulos")],
        _ => &[],
    }
}

#[derive(Clone, Debug)]
pub enum Forma { Linhas { pts: Vec<P2>, fecha: bool }, Disco { c: P2, r: f64 }, Caixa { x: f64, y: f64, w: f64, h: f64, r: f64 }, Texto { x: f64, y: f64, t: String, tam: f64 } }

/// Um traço pronto: a forma em pixels, a cor de dentro e a da linha (as cores como no CSS).
#[derive(Clone, Debug)]
pub struct Traco { pub forma: Forma, pub enche: Option<String>, pub risca: Option<(String, f64)>, pub tracejado: Option<[f64; 2]> }

pub struct Desenho { pub tracos: Vec<Traco>, pub nota: String }

/// Tudo o que uma vista precisa saber além do cálculo.
pub struct Pedido<'a> {
    pub cam: Camera,
    pub larg: f64,
    pub alt: f64,
    pub kgf: bool,
    /// Camadas desligadas.
    pub sem: &'a [String],
    /// Mapa de cores das barras do pilar: "off", "M", "N" ou "L". Na viga, o vão mostrado: "off" (todos) ou "0" a "9".
    pub mapa: &'a str,
    /// Largura de um texto de 11 px.
    pub medir: &'a dyn Fn(&str) -> f64,
}
impl Pedido<'_> { fn tem(&self, c: &str) -> bool { !self.sem.iter().any(|s| s == c) } }

/// A vista do módulo. `r` é o resultado do motor e `ent` a entrada dele (em Estacas, com `adotZ`).
pub fn desenhar(modulo: &str, r: &Value, ent: &Value, p: &Pedido) -> Desenho {
    let vazio = |n: &str| Desenho { tracos: vec![], nota: n.into() };
    if r.is_null() || ent.is_null() { return vazio("Corrija os dados para ver o desenho."); }
    match modulo {
        "viga" => viga(r, ent, p),
        "laj" => laje(r, ent, p),
        "pil" => pilar(r, ent, p),
        "sap" => sapata(r, ent, p),
        "blo" => bloco(r, ent, p),
        "est" => estaca(r, ent, p),
        "emp" if r["muro"]["B"].is_number() => muro(r, ent, p),
        "emp" if b(ent, "muroOn") => vazio("Corrija os dados para ver o desenho."),
        "emp" => vazio("Ligue a verificação do muro para ver o desenho."),
        _ => vazio(""),
    }
}

// ---------- leitura do resultado ----------
fn n(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(f64::NAN) }
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn b(v: &Value, k: &str) -> bool { v[k].as_bool().unwrap_or(false) }
fn l<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map_or(&[], |a| a) }
fn pontos(v: &Value) -> Vec<P2> { v.as_array().map_or(vec![], |a| a.iter().map(|q| [q[0].as_f64().unwrap_or(0.0), q[1].as_f64().unwrap_or(0.0)]).collect()) }
fn f(v: f64, d: usize) -> String { if v.is_finite() { n1(v, d) } else { "—".into() } }
fn phi(v: f64) -> String { format!("Ø{}", f(v, 1).replacen(",0", "", 1)) }
fn em(q: P2, z: f64) -> P3 { [q[0], q[1], z] }

// ---------- cena ----------
struct Cena<'a> {
    ped: &'a Pedido<'a>,
    /// Ponto da cena para x e y na tela e profundidade.
    proj: Box<dyn Fn(P3) -> P3>,
    itens: Vec<(f64, Vec<Traco>)>,
}

/// Gira o ponto pela câmera e aplica a perspectiva fraca: x para a direita, y para cima, fator e profundidade.
fn girar(cam: Camera, zc: f64, vao: f64) -> impl Fn(P3) -> [f64; 4] {
    let (cy, sy, cp, sp, fov) = (cam.yaw.cos(), cam.yaw.sin(), cam.pitch.cos(), cam.pitch.sin(), vao * 3.8);
    move |p| {
        let z = p[2] - zc;
        let (rx, ry) = (p[0] * cy - p[1] * sy, p[0] * sy + p[1] * cy);
        let d = ry * cp - z * sp;
        [rx, ry * sp + z * cp, fov / (fov + d + vao * 0.8), d]
    }
}
/// (menor x, maior x, menor y, maior y)
fn limites(q: &[P2]) -> [f64; 4] { q.iter().fold([f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY], |a, p| [a[0].min(p[0]), a[1].max(p[0]), a[2].min(p[1]), a[3].max(p[1])]) }

/// Aparência do rótulo, que muda um pouco de um módulo para o outro.
struct Placa { fundo: &'static str, texto: Option<&'static str>, larg_borda: f64 }

impl<'a> Cena<'a> {
    fn nova(ped: &'a Pedido<'a>, proj: Box<dyn Fn(P3) -> P3>) -> Self { Cena { ped, proj, itens: vec![] } }
    fn p(&self, a: P3) -> P3 { (self.proj)(a) }
    fn poe(&mut self, d: f64, t: Traco) { self.itens.push((d, vec![t])); }
    fn poligono(&mut self, pts: &[P3], enche: Option<&str>, risca: Option<(&str, f64)>, vies: f64) {
        let ps: Vec<P3> = pts.iter().map(|q| self.p(*q)).collect();
        let d = ps.iter().fold(0.0, |a, q| a + q[2]) / ps.len() as f64 + vies;
        self.poe(d, Traco { forma: Forma::Linhas { pts: ps.iter().map(|q| [q[0], q[1]]).collect(), fecha: true }, enche: enche.map(Into::into), risca: risca.map(|x| (x.0.into(), x.1)), tracejado: None });
    }
    fn risco(&mut self, a: P3, c: P3, cor: &str, larg: f64, traco: Option<[f64; 2]>, vies: f64) {
        let (a, c) = (self.p(a), self.p(c));
        self.poe((a[2] + c[2]) / 2.0 + vies, Traco { forma: Forma::Linhas { pts: vec![[a[0], a[1]], [c[0], c[1]]], fecha: false }, enche: None, risca: Some((cor.into(), larg)), tracejado: traco });
    }
    fn disco(&mut self, a: P3, r: f64, cor: &str, borda: Option<(&str, f64)>, vies: f64) {
        let a = self.p(a);
        self.poe(a[2] + vies, Traco { forma: Forma::Disco { c: [a[0], a[1]], r }, enche: Some(cor.into()), risca: borda.map(|x| (x.0.into(), x.1)), tracejado: None });
    }
    /// Placa em (x, y) com as linhas do texto; `base` é a da primeira linha a partir do topo.
    fn placa(&mut self, d: f64, caixa: [f64; 4], linhas: &[String], base: f64, folga: f64, cor: &str, e: &Placa) {
        let [x, y, w, h] = caixa;
        let mut v = vec![Traco { forma: Forma::Caixa { x, y, w, h, r: 3.0 }, enche: Some(e.fundo.into()), risca: Some((cor.into(), e.larg_borda)), tracejado: None }];
        for (i, t) in linhas.iter().enumerate() { v.push(Traco { forma: Forma::Texto { x: x + folga, y: y + base + 14.0 * i as f64, t: t.clone(), tam: 11.0 }, enche: Some(e.texto.unwrap_or(cor).into()), risca: None, tracejado: None }); }
        self.itens.push((d, v));
    }
    fn acabar(mut self, nota: String) -> Desenho {
        self.itens.retain(|i| i.0.is_finite());
        self.itens.sort_by(|a, b| b.0.total_cmp(&a.0));
        Desenho { tracos: self.itens.into_iter().flat_map(|i| i.1).collect(), nota }
    }
}

// ---------- laje ----------
const MAX_LINHAS: usize = 24; // barras desenhadas por faixa; acima disso a nota avisa

fn laje(r: &Value, ent: &Value, ped: &Pedido) -> Desenho {
    // vãos livres, como no DXF
    let ap = n(&r["quantitativo"], "apoio");
    let (mut vx, mut vy) = (n(ent, "lx"), n(ent, "ly"));
    // por borda: a livre não tem apoio, e a barra para no cobrimento
    const NOMES: [&str; 4] = ["esq", "dir", "inf", "sup"];
    let livre = NOMES.map(|nome| s(&ent["bordas"], nome) == "L");
    let dv = livre.map(|x| if b(ent, "vaoEixos") && !x { ap / 2.0 } else { 0.0 });
    vx -= (dv[0] + dv[1]) / 100.0; vy -= (dv[2] + dv[3]) / 100.0;
    let (lx, ly, h, c) = (vx * 100.0, vy * 100.0, n(ent, "h"), n(ent, "c"));
    let apoio = ent["apoio"].as_f64().unwrap_or(20.0);
    let reto = livre.map(|x| if x { -c } else { (apoio - c).max(0.0) });
    let lap = livre.map(|x| if x { 0.0 } else { apoio });
    let (bx0, bx1, by0, by1) = (-lx / 2.0 - lap[0], lx / 2.0 + lap[1], -ly / 2.0 - lap[2], ly / 2.0 + lap[3]); // contorno da laje
    let (sx, sy) = (bx1 - bx0, by1 - by0);
    let ah = (3.0 * h).min(60.0).max(30.0);
    let vao = sx.max(sy);
    let esc = (ped.larg * 0.72).min(ped.alt * 0.94) / vao * ped.cam.zoom;
    let (cx, cy) = (ped.larg / 2.0, ped.alt / 2.0 - 12.0);
    let g = girar(ped.cam, h * 0.35, vao);
    let mut k = Cena::nova(ped, Box::new(move |p| { let q = g(p); [cx + q[0] * esc * q[2], cy - q[1] * esc * q[2], q[3]] }));

    let caixa = |k: &mut Cena, [x0, x1, y0, y1, z0, z1]: [f64; 6], topo: &str, baixo: &str, lado: &str, borda: (&str, f64), vies: f64| {
        let v = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]];
        for (i, cor) in [([0, 1, 2, 3], baixo), ([4, 5, 6, 7], topo), ([0, 1, 5, 4], lado), ([2, 3, 7, 6], lado), ([1, 2, 6, 5], lado), ([3, 0, 4, 7], lado)] { k.poligono(&i.map(|j| v[j]), Some(cor), Some(borda), vies); }
    };
    let placa = |k: &mut Cena, pt: P3, t: &str, cor: &str, vies: f64| {
        let t = unid::converter_texto(t, k.ped.kgf);
        let (q, w) = (k.p(pt), (k.ped.medir)(&t));
        k.placa(q[2] + vies, [q[0] - w / 2.0 - 4.0, q[1] - 8.0, w + 8.0, 15.0], &[t], 11.0, 4.0, cor, &Placa { fundo: "rgba(8,11,16,0.82)", texto: None, larg_borda: 0.8 });
    };
    let rot = ped.tem("rotulos");

    let meia = vao * 0.62;
    let passo = (((vao / 10.0 / 50.0) + 0.5).floor() * 50.0).max(50.0);
    let mut x = -meia;
    while x <= meia + 1.0 {
        k.risco([x, -meia, -ah], [x, meia, -ah], "rgba(56,189,248,0.08)", 1.0, None, 2000.0);
        k.risco([-meia, x, -ah], [meia, x, -ah], "rgba(56,189,248,0.08)", 1.0, None, 2000.0);
        x += passo;
    }
    let (o, le) = ([-meia * 1.02, meia * 0.42, -ah], (vao * 0.14).max(40.0));
    for (i, cor) in ["#f87171", "#4ade80", "#60a5fa"].iter().enumerate() { let mut q = o; q[i] += le; k.risco(o, q, cor, 2.0, None, 1800.0); }
    if rot { for (i, (t, cor)) in [("X", "#f87171"), ("Y", "#4ade80"), ("Z", "#60a5fa")].iter().enumerate() { let mut q = o; q[i] = q[i] + le + 10.0; placa(&mut k, q, t, cor, 1700.0); } }

    let eng = |nome: &str| s(&ent["bordas"], nome) == "E";
    if ped.tem("apoios") {
        for (j, nome) in NOMES.into_iter().enumerate() {
            if livre[j] { continue; }
            let q = match nome {
                "esq" => [-lx / 2.0 - apoio, -lx / 2.0, by0, by1],
                "dir" => [lx / 2.0, lx / 2.0 + apoio, by0, by1],
                "inf" => [-lx / 2.0, lx / 2.0, -ly / 2.0 - apoio, -ly / 2.0],
                _ => [-lx / 2.0, lx / 2.0, ly / 2.0, ly / 2.0 + apoio],
            };
            let e = eng(nome);
            let (topo, lado, borda) = if e { ("rgba(59,130,246,0.42)", "rgba(37,99,235,0.34)", "rgba(147,197,253,0.65)") } else { ("rgba(148,163,184,0.48)", "rgba(100,116,139,0.42)", "rgba(203,213,225,0.45)") };
            caixa(&mut k, [q[0], q[1], q[2], q[3], -ah, 0.0], topo, lado, lado, (borda, 1.0), 80.0);
            let (cor, lw) = if e { ("#3b82f6", 3.6) } else { ("#94a3b8", 2.2) };
            let (a, z) = match nome {
                "esq" => ([-lx / 2.0, -ly / 2.0, h], [-lx / 2.0, ly / 2.0, h]),
                "dir" => ([lx / 2.0, -ly / 2.0, h], [lx / 2.0, ly / 2.0, h]),
                "inf" => ([-lx / 2.0, -ly / 2.0, h], [lx / 2.0, -ly / 2.0, h]),
                _ => ([-lx / 2.0, ly / 2.0, h], [lx / 2.0, ly / 2.0, h]),
            };
            k.risco(a, z, cor, lw, None, -250.0);
        }
    }
    if ped.tem("concreto") { caixa(&mut k, [bx0, bx1, by0, by1, 0.0, h], "rgba(59,130,246,0.10)", "rgba(30,41,59,0.14)", "rgba(148,163,184,0.10)", ("rgba(148,163,184,0.55)", 1.1), 40.0); }
    // aberturas: contorno nas duas faces e as paredes; coordenadas da entrada levadas ao centro da laje
    let (mx, my) = (lx / 2.0 + dv[0], ly / 2.0 + dv[2]);
    let abs = l(r, "aberturas");
    let cxa = |a: &Value| -> [f64; 4] { [0, 1, 2, 3].map(|j| a["caixa"][j].as_f64().unwrap_or(0.0) - if j % 2 == 0 { mx } else { my }) };
    if ped.tem("concreto") { for a in abs {
        let q = cxa(a);
        let pts: Vec<P2> = if s(a, "tipo") == "C" {
            (0..16).map(|j| { let t = j as f64 * std::f64::consts::PI / 8.0; [(q[0] + q[2]) / 2.0 + n(a, "ax") / 2.0 * t.cos(), (q[1] + q[3]) / 2.0 + n(a, "ax") / 2.0 * t.sin()] }).collect()
        } else { vec![[q[0], q[1]], [q[2], q[1]], [q[2], q[3]], [q[0], q[3]]] };
        for (j, p) in pts.iter().enumerate() { let t = pts[(j + 1) % pts.len()]; k.poligono(&[[p[0], p[1], 0.0], [t[0], t[1], 0.0], [t[0], t[1], h], [p[0], p[1], h]], Some("rgba(8,11,16,0.35)"), None, -200.0); }
        for z in [0.0, h] { k.poligono(&pts.iter().map(|p| [p[0], p[1], z]).collect::<Vec<_>>(), None, Some((if b(a, "ok") { "rgba(203,213,225,0.95)" } else { "#f87171" }, 1.6)), -260.0); }
    } }
    // paredes e cargas concentradas: posição e largura reais, altura só ilustrativa
    if ped.tem("carga") { for (i, (a, e)) in l(r, "areas").iter().zip(l(&r["entrada"], "cargas")).enumerate() {
        let q = [0, 1, 2, 3].map(|j| a["caixa"][j].as_f64().unwrap_or(0.0) * 100.0 - if j < 2 { mx } else { my });
        let par = s(e, "tipo") == "P";
        let z1 = h + if par { 90.0 } else { 45.0 };
        let cor = "rgba(245,158,11,0.22)";
        caixa(&mut k, [q[0], q[1], q[2], q[3], h, z1], cor, cor, cor, ("rgba(245,158,11,0.9)", 1.2), -640.0);
        if rot { placa(&mut k, [(q[0] + q[1]) / 2.0, (q[2] + q[3]) / 2.0, z1 + 14.0], &format!("{} {}: {} {}", if par { "Parede" } else { "Carga" }, i + 1, f(n(e, "g") + n(e, "q"), 1), if par { "kN/m" } else { "kN" }), "#fbbf24", -1500.0); }
    } }
    // trechos de uma barra fora das aberturas
    let trechos = |dir_x: bool, pos: f64, a: f64, z: f64| -> Vec<[f64; 2]> {
        let mut v = vec![[a, z]];
        for x in abs {
            let q = cxa(x);
            let (d, p) = if dir_x { (0, 1) } else { (1, 0) };
            if !(pos > q[p] && pos < q[p + 2]) { continue; }
            let (u0, u1) = (q[d] - c, q[d + 2] + c);
            let mut m = vec![];
            for t in v {
                if t[1] <= u0 || t[0] >= u1 { m.push(t); continue; }
                if t[0] < u0 { m.push([t[0], u0]); }
                if t[1] > u1 { m.push([u1, t[1]]); }
            }
            v = m;
        }
        v
    };
    if ped.tem("carga") {
        for fx in [-0.3, 0.0, 0.3] { for fy in [-0.3, 0.0, 0.3] {
            let (ax, ay) = (fx * lx, fy * ly);
            k.risco([ax, ay, h + 56.0], [ax, ay, h + 10.0], "#f59e0b", 2.0, None, -600.0);
            k.disco([ax, ay, h + 8.0], 3.0, "#f59e0b", None, -620.0);
        } }
        if rot { placa(&mut k, [0.0, 0.0, h + 72.0], &format!("pd = {} kN/m²", f(n(r, "pd"), 2)), "#fbbf24", -1500.0); }
    }

    // barras: bitola, espaçamento, quantidade, comprimento e gancho do quantitativo
    let itens = l(&r["quantitativo"], "itens");
    let nome_faixa = fce_core::lajes::nome_faixa;
    let (mut limitadas, mut ganchos) = (vec![], vec![]);
    for fx in l(r, "listaFaixas") {
        let nome = s(fx, "nome");
        let (o, Some(it)) = (&fx["escolha"], itens.iter().rev().find(|i| s(i, "faixa") == nome)) else { continue };
        if o.is_null() || b(it, "semSolucao") { continue; }
        let (pos, borda) = (nome.starts_with("pos_"), nome.starts_with("negb_"));
        let dir_x = nome == "pos_x" || (!pos && (nome.ends_with("_esq") || nome.ends_with("_dir")));
        let (v, comp) = if dir_x { (lx, ly) } else { (ly, lx) };
        let nb = n(it, "n");
        let nd = nb.min(MAX_LINHAS as f64);
        let prim = -comp / 2.0 + c;
        let ult = prim + (nb - 1.0) * n(o, "s");
        let passo = if nd > 1.0 { (ult - prim) / (nd - 1.0) } else { 0.0 };
        if nb > nd { limitadas.push(format!("{} ({nd} de {nb} linhas; real Ø{} c/{} cm)", nome_faixa(nome), f(n(o, "phi"), 1), n(o, "s"))); }
        if !ped.tem(if pos { "malhaInf" } else { "malhaSup" }) { continue; }
        let gancho = if pos { it["gancho"].as_f64().unwrap_or(0.0) } else { 0.0 };
        let (mut a, mut z2) = if dir_x { (-v / 2.0 - reto[0], v / 2.0 + reto[1]) } else { (-v / 2.0 - reto[2], v / 2.0 + reto[3]) };
        let (z, cor, vies) = if pos { (n(o, "dl"), if nome == "pos_x" { "#22c55e" } else { "#10b981" }, -300.0) } else { (h - n(o, "dl"), if borda { "#fbbf24" } else { "#ef4444" }, -450.0) };
        if gancho > 0.0 && z + gancho > h + 0.5 { ganchos.push(nome_faixa(nome)); }
        if !pos { if nome.ends_with("_esq") || nome.ends_with("_inf") { z2 = a + n(it, "compUnit"); } else { a = z2 - n(it, "compUnit"); } }
        let lw = (1.2 + n(o, "phi") * 0.18).min(3.4).max(1.6);
        for i in 0..nd as usize {
            let q = if nd == 1.0 { prim } else { prim + i as f64 * passo };
            for t in trechos(dir_x, q, a, z2) {
                let (p, e) = if dir_x { ([t[0], q, z], [t[1], q, z]) } else { ([q, t[0], z], [q, t[1], z]) };
                k.risco(p, e, cor, lw, borda.then_some([7.0, 4.0]), vies);
                k.disco(p, 1.5, cor, None, vies - 10.0);
                k.disco(e, 1.5, cor, None, vies - 10.0);
                if gancho > 0.0 { for (q, ponta) in [(p, t[0] == a), (e, t[1] == z2)] { if ponta { k.risco(q, [q[0], q[1], z + gancho], cor, lw, None, vies); } } }
            }
        }
    }
    // reforço das aberturas
    for a in abs { for x in l(a, "reforcos") {
        let sup = b(x, "sup");
        if !b(x, "ok") || !ped.tem(if sup { "malhaSup" } else { "malhaInf" }) { continue; }
        let (dx, z, sg) = (s(x, "dir") == "x", if sup { h - n(x, "dl") } else { n(x, "dl") }, if sup { -1.0 } else { 1.0 });
        let lw = (1.2 + n(x, "phi") * 0.18).min(3.4).max(1.6);
        for t in fce_core::lajes::barras_reforco(a, x, c) {
            let q = t[0] - if dx { my } else { mx };
            let (p, e) = if dx { ([t[1] - mx, q, z], [t[2] - mx, q, z]) } else { ([q, t[1] - my, z], [q, t[2] - my, z]) };
            k.risco(p, e, "#e879f9", lw, None, -500.0);
            for (q, g) in [(p, n(x, "g0")), (e, n(x, "g1"))] { if g > 0.0 { k.risco(q, [q[0], q[1], z + sg * g], "#e879f9", lw, None, -500.0); } }
        }
    } }

    if rot {
        for a in abs { let q = cxa(a); placa(&mut k, [(q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0, h + 14.0], &format!("Abertura {}", n(a, "n")), if b(a, "ok") { "#e2e8f0" } else { "#fca5a5" }, -1450.0); }
        placa(&mut k, [-lx * 0.44, -(ly / 2.0 + apoio + 22.0), -ah - 16.0], &format!("Vão livre {} m", f(vx, 2)), "#e2e8f0", -1400.0);
        placa(&mut k, [lx / 2.0 + apoio + 24.0, -ly * 0.42, -ah - 16.0], &format!("Vão livre {} m", f(vy, 2)), "#e2e8f0", -1400.0);
        placa(&mut k, [-(lx / 2.0 + apoio + 36.0), -(ly / 2.0 + apoio) + 34.0, h / 2.0], &format!("h = {} cm", f(h, 1)), "#93c5fd", -1400.0);
        for nome in ["pos_x", "pos_y"] {
            let fx = &r["faixas"][nome];
            if fx.is_null() { continue; }
            let (e, x) = (&fx["escolha"], nome == "pos_x");
            let z = e["dl"].as_f64().unwrap_or(c) + 4.0;
            let pt = if x { [-lx * 0.04, -ly * 0.36, z] } else { [lx * 0.32, -ly * 0.18, z] };
            let t = format!("Inf. {}{}: {}", if x { "X" } else { "Y" }, if s(fx, "tipo") == "sec" { " (secundária)" } else { "" }, if e.is_null() { "sem solução".into() } else { format!("Ø{} c/{} cm", f(n(e, "phi"), 1), n(e, "s")) });
            placa(&mut k, pt, &t, if e.is_null() { "#fca5a5" } else if x { "#22c55e" } else { "#10b981" }, -1450.0);
        }
        for (nome, cap) in NOMES.iter().zip(["Esq", "Dir", "Inf", "Sup"]) {
            let (e, x) = (eng(nome), &r["faixas"][format!("{}{nome}", if eng(nome) { "neg_" } else { "negb_" })]["escolha"]);
            let pt = match *nome {
                "esq" => [-(lx / 2.0 + apoio + 24.0), ly * 0.04, h + 30.0],
                "dir" => [lx / 2.0 + apoio + 24.0, ly * 0.10, h + 30.0],
                "inf" => [lx * 0.28, -(ly / 2.0 + apoio + 22.0), -ah - 16.0],
                _ => [-lx * 0.28, ly / 2.0 + apoio + 20.0, h + 34.0],
            };
            if s(&ent["bordas"], nome) == "L" { placa(&mut k, pt, &format!("{cap} (livre)"), "#e2e8f0", -1450.0); continue; }
            let arm = if x.is_null() { "sem solução".into() } else { format!("{}{} c/{} cm", if e { "negativa Ø" } else { "borda Ø" }, f(n(x, "phi"), 1), n(x, "s")) };
            let rk = if r["reacoes"]["R"].is_object() { format!(" · Rk {} kN/m", f(n(&r["reacoes"]["R"], nome), 1)) } else { String::new() };
            placa(&mut k, pt, &format!("{cap} ({}) {arm}{rk}", s(&ent["bordas"], nome)), if e { "#fca5a5" } else { "#fcd34d" }, -1450.0);
        }
    }

    let mut notas = vec![format!("Barras com a bitola, o espaçamento e o comprimento do quantitativo. Laje desenhada sobre apoios de {} cm. A altura dos apoios é só ilustrativa.", f(apoio, 0))];
    if !limitadas.is_empty() { notas.push(format!("Passo mínimo de desenho (máximo de {MAX_LINHAS} linhas por faixa): {}.", limitadas.join("; "))); }
    let sem: Vec<String> = l(r, "semSolucao").iter().filter_map(|x| x.as_str()).map(nome_faixa).collect();
    if !sem.is_empty() { notas.push(format!("Faixas sem solução, não desenhadas: {}.", sem.join(", "))); }
    if !ganchos.is_empty() { notas.push(format!("Gancho de ancoragem desenhado com o comprimento do quantitativo e passando da face superior em: {} (revisar ancoragem).", ganchos.join(", "))); }
    if !l(r, "areas").is_empty() { notas.push("A altura das paredes e cargas é só ilustrativa.".into()); }
    if !abs.is_empty() { notas.push("Em lilás, o reforço das aberturas. As barras dos cantos não são desenhadas.".into()); }
    k.acabar(notas.join(" "))
}

// ---------- pilar ----------
fn termica(t: f64) -> String {
    const H: [u32; 9] = [220, 195, 165, 130, 85, 50, 32, 15, 0];
    format!("hsl({},85%,56%)", H[((if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) } * 8.0) + 0.5).floor() as usize])
}

fn pilar(r: &Value, ent: &Value, ped: &Pedido) -> Desenho {
    let lances = l(r, "lances");
    if lances.is_empty() { return Desenho { tracos: vec![], nota: String::new() }; }
    let lk = (ent["lanceConsolo"].as_f64().unwrap_or(0.0) as usize).min(lances.len() - 1);
    let mut notas: Vec<String> = vec![];
    let (rot, cob, grampos, arranque) = (ped.tem("rot"), n(ent, "cob"), b(ent, "grampos"), b(ent, "arranque"));
    const CARGA: &str = "#fbbf24";
    const ESTRIBO: &str = "#22c55e";

    let mut z = 0.0;
    let segs: Vec<(&Value, f64, f64)> = lances.iter().map(|x| { let z0 = z; z += n(&x["lc"], "L"); (x, z0, z) }).collect();
    let maior = |c: &str| segs.iter().map(|g| n(&g.0["sp"], c)).fold(f64::NEG_INFINITY, f64::max);
    let (hx, hy) = (maior("hx"), maior("hy"));
    let cons = Some(&r["consolo"]).filter(|c| c.is_object() && ped.tem("cons"));
    let circ = |x: &Value| s(&x["sp"], "tipo") == "C";
    let max_x = |x: &Value| if circ(x) { n(&x["sp"], "D") / 2.0 } else { n(&x["sp"], "hx") - n(&x["sp"], "cx") };
    let ponta = cons.map_or(0.0, |c| max_x(segs[lk].0) + n(c, "a"));
    let (zmax, zmin) = (z + 58.0, -12.0);
    let vao = (zmax - zmin).max(hx * 2.0).max(hy * 2.0).max(120.0);

    let g = girar(ped.cam, (zmax + zmin) / 2.0, vao);
    let bruto = |x: f64, y: f64, z: f64| { let q = g([x, y, z]); [q[0] * q[2], -q[1] * q[2]] };
    let mut q: Vec<P2> = vec![];
    for (x, z0, z1) in &segs {
        let sp = &x["sp"];
        let [x0, x1, y0, y1] = if circ(x) { let m = n(sp, "D") / 2.0; [-m, m, -m, m] } else { [-n(sp, "cx"), max_x(x), -n(sp, "cy"), n(sp, "hy") - n(sp, "cy")] };
        for (a, c) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] { q.push(bruto(a, c, *z0)); q.push(bruto(a, c, *z1)); }
    }
    if cons.is_some() { q.push(bruto(ponta + 42.0, 0.0, segs[lk].2)); q.push(bruto(ponta, 0.0, segs[lk].1)); }
    q.push(bruto(0.0, 0.0, zmax));
    let lim = limites(&q);
    let mut esc = ((ped.larg - 170.0) / (lim[1] - lim[0]).max(10.0)).min((ped.alt - 96.0) / (lim[3] - lim[2]).max(10.0)) * ped.cam.zoom;
    if !(esc.is_finite() && esc > 0.0) { esc = 1.0; }
    let (bx, by, cx, cy) = ((lim[1] + lim[0]) / 2.0, (lim[3] + lim[2]) / 2.0, ped.larg / 2.0 - if rot { 64.0 } else { 0.0 }, ped.alt / 2.0);
    let mut k = Cena::nova(ped, Box::new(move |p| { let q = g(p); [cx + (q[0] * q[2] - bx) * esc, cy + (-q[1] * q[2] - by) * esc, q[3]] }));

    let contorno = |k: &mut Cena, pts: &[P2], z: f64, cor: &str, lw: f64, vies: f64| k.poligono(&pts.iter().map(|q| em(*q, z)).collect::<Vec<_>>(), None, Some((cor, lw)), vies);
    let ponto = |k: &mut Cena, a: P3, r: f64, cor: &str, vies: f64| k.disco(a, r, cor, Some(("rgba(8,11,16,0.65)", 0.8)), vies);
    let placa = |k: &mut Cena, pt: P3, t: &str, cor: &str, vies: f64, dx: Option<f64>| {
        let t: Vec<String> = unid::converter_texto(t, k.ped.kgf).split('\n').map(Into::into).collect();
        let q = k.p(pt);
        let w = t.iter().map(|x| (k.ped.medir)(x)).fold(0.0, f64::max) + 10.0;
        let h = t.len() as f64 * 14.0 + 6.0;
        let x = dx.map_or(q[0] - w / 2.0, |d| q[0] + d).min((k.ped.larg - w - 4.0).max(4.0)).max(4.0);
        let y = (q[1] - h / 2.0).min((k.ped.alt - h - 4.0).max(4.0)).max(4.0);
        k.placa(q[2] + vies, [x, y, w, h], &t, 15.0, 5.0, cor, &Placa { fundo: "rgba(8,11,16,0.85)", texto: Some("#e2e8f0"), larg_borda: 0.9 });
    };
    let secao = |x: &Value, dentro: f64| -> Vec<P2> {
        let sp = &x["sp"];
        if circ(x) { let m = (n(sp, "D") / 2.0 - dentro).max(2.0); return (0..28).map(|i| { let a = i as f64 / 28.0 * PI * 2.0; [a.cos() * m, a.sin() * m] }).collect(); }
        let p = pontos(&sp["poly"]);
        if dentro > 0.0 { fce_core::pilares::contorno_interno(&p, dentro) } else { p }
    };
    let (cyw, syw, cpt, spt) = (ped.cam.yaw.cos(), ped.cam.yaw.sin(), ped.cam.pitch.cos(), ped.cam.pitch.sin());
    let visivel = |x: f64, y: f64, z: f64| (x * syw + y * cyw) * cpt - z * spt < 0.001;

    if ped.tem("grade") {
        let mut meia = hx.max(hy) * 0.95 + 42.0;
        if cons.is_some() { meia = meia.max(ponta + 30.0); }
        let passo = [10.0, 20.0, 25.0, 50.0, 100.0, 200.0].into_iter().find(|p| meia / p <= 5.0).unwrap_or(200.0);
        let mut x = -(meia / passo).floor() * passo;
        while x <= meia + 1.0 {
            k.risco([x, -meia, 0.0], [x, meia, 0.0], "rgba(56,189,248,0.09)", 1.0, None, 2000.0);
            k.risco([-meia, x, 0.0], [meia, x, 0.0], "rgba(56,189,248,0.09)", 1.0, None, 2000.0);
            x += passo;
        }
        let (o, le) = ([-(hx / 2.0 + 34.0), -(hy / 2.0 + 34.0), 0.0], (hx.max(hy) * 0.75).clamp(24.0, 60.0));
        let eixos = [("X", "#f87171"), ("Y", "#4ade80"), ("Z", "#60a5fa")];
        for (i, (_, cor)) in eixos.iter().enumerate() { let mut q = o; q[i] += le; k.risco(o, q, cor, 2.0, None, 1800.0); }
        if rot { for (i, (t, cor)) in eixos.iter().enumerate() { let mut q = o; q[i] = if i == 2 { le + 9.0 } else { q[i] + le + 9.0 }; placa(&mut k, q, t, cor, 1700.0, None); } }
    }

    for (i, (x, z0, z1)) in segs.iter().enumerate() {
        let (z0, z1, sol, lc) = (*z0, *z1, &x["sol"], &x["lc"]);
        let (eta, ativo) = (n(sol, "eta"), i == lk);
        let crit = !b(sol, "ok") || eta > 1.0;
        let nome = s(lc, "nome");
        if ped.tem("conc") {
            let pts = secao(x, 0.0);
            let topo = if crit { "rgba(239,68,68,0.20)" } else if ativo { "rgba(59,130,246,0.16)" } else { "rgba(59,130,246,0.11)" };
            let baixo = if crit { "rgba(239,68,68,0.14)" } else { "rgba(30,41,59,0.13)" };
            let lado = if crit { "rgba(239,68,68,0.13)" } else if circ(x) { "rgba(148,163,184,0.05)" } else { "rgba(148,163,184,0.08)" };
            let borda = if crit { "rgba(248,113,113,0.85)" } else if ativo { "rgba(56,189,248,0.9)" } else { "rgba(148,163,184,0.55)" };
            let lw = if ativo { 1.6 } else { 1.1 };
            let (bot, top): (Vec<P3>, Vec<P3>) = (pts.iter().map(|q| em(*q, z0)).collect(), pts.iter().map(|q| em(*q, z1)).collect());
            // só as faces viradas para a câmera, para a transparência não acumular e esconder a armadura
            if visivel(0.0, 0.0, -1.0) { k.poligono(&bot, Some(baixo), None, 40.0); }
            for a in 0..pts.len() {
                let c = (a + 1) % pts.len();
                let (ex, ey) = (pts[c][0] - pts[a][0], pts[c][1] - pts[a][1]);
                let el = ex.hypot(ey);
                let el = if el == 0.0 { 1.0 } else { el };
                if visivel(ey / el, -ex / el, 0.0) { k.poligono(&[bot[a], bot[c], top[c], top[a]], Some(lado), None, 40.0); }
            }
            if visivel(0.0, 0.0, 1.0) { k.poligono(&top, Some(topo), None, 40.0); }
            contorno(&mut k, &pts, z0, borda, lw, 35.0);
            contorno(&mut k, &pts, z1, borda, lw, 35.0);
            for q in pts.iter().step_by(if pts.len() > 12 { 4 } else { 1 }) { k.risco(em(*q, z0), em(*q, z1), borda, lw, None, 35.0); }
        }
        // estribos no passo real; acima de 60 no lance, o desenho pula e a nota avisa
        let (n_est, s_est) = (n(x, "nEst"), n(x, "sEst"));
        let mult = (n_est / 60.0).ceil().max(1.0);
        let passo = s_est * mult;
        let mut zs: Vec<f64> = vec![];
        let mut j = 0.0;
        while z0 + j * passo <= z1 + 1e-6 { zs.push(z1.min(z0 + j * passo)); j += 1.0; }
        if let Some(u) = zs.last_mut() { if z1 - *u > 0.5 { zs.push(z1); } else { *u = z1; } }
        if mult > 1.0 && (ped.tem("est") || ped.tem("gram")) { notas.push(format!("{nome}: estribos desenhados a cada {} cm (passo real c/{} cm, {n_est} un. no quantitativo)", f(passo, 1), f(s_est, 1))); }
        if ped.tem("est") {
            let (pts, lw) = (secao(x, cob), (0.7 + n(x, "phiEst") * 0.11).clamp(1.1, 1.9));
            for z in &zs { contorno(&mut k, &pts, *z, ESTRIBO, lw, -120.0); }
        }
        let (barras, gr) = (l(sol, "bars"), l(x, "grampos"));
        if ped.tem("gram") && grampos {
            for z in &zs { for g in gr { let q = &barras[g.as_f64().unwrap_or(0.0) as usize]; k.risco([n(q, "x"), n(q, "y"), *z], [0.0, 0.0, *z], "#22d3ee", 1.3, Some([5.0, 4.0]), -170.0); } }
        }
        let lw = (1.4 + n(sol, "phi") * 0.09).clamp(2.0, 4.4);
        let cor = match ped.mapa { "M" => termica(eta), "N" => termica(n(x, "nu")), "L" => termica(n(x, "lam") / 90.0), _ => "#3b82f6".into() };
        if ped.tem("lon") {
            for q in barras {
                let (a, c) = (n(q, "x"), n(q, "y"));
                k.risco([a, c, z0], [a, c, z1], &cor, lw, None, -300.0);
                ponto(&mut k, [a, c, z1], 2.3, &cor, -340.0);
                ponto(&mut k, [a, c, z0], 2.0, &cor, -340.0);
            }
        }
        if ped.tem("arr") && arranque {
            for q in barras {
                let (a, c, zt) = (n(q, "x") * 0.94, n(q, "y") * 0.94, z0 + n(x, "l0t"));
                k.risco([a, c, z0], [a, c, zt], "#f59e0b", (lw * 0.85).max(1.6), Some([6.0, 4.0]), -280.0);
                ponto(&mut k, [a, c, zt], 2.0, "#f59e0b", -330.0);
            }
        }
        if rot {
            let sp = &x["sp"];
            let (a, c) = (max_x(x) + 12.0, -if circ(x) { n(sp, "D") / 2.0 } else { n(sp, "cy") });
            if ped.cam.pitch < 1.2 { for (p, q) in [([a, c, z0], [a, c, z1]), ([a - 4.0, c, z0], [a + 4.0, c, z0]), ([a - 4.0, c, z1], [a + 4.0, c, z1])] { k.risco(p, q, "rgba(148,163,184,0.75)", 1.0, None, -600.0); } }
            let sec = match s(sp, "tipo") {
                "C" => format!("Ø{} cm", f(n(sp, "D"), 0)),
                t @ ("L" | "T") => format!("{t} {}×{} cm (t={})", f(n(sp, "hx"), 0), f(n(sp, "hy"), 0), f(n(sp, "t"), 0)),
                _ => format!("{}×{} cm", f(n(sp, "hx"), 0), f(n(sp, "hy"), 0)),
            };
            let nd = f(n(x, "Nd"), 0);
            let t = if segs.len() > 4 { format!("{nome} · {sec} · Nd={nd} kN") } else {
                format!("{nome} · {sec} · L={} cm\nNd={nd} kN · η={}\n{} Ø{} · estribo Ø{} c/{} cm{}{}", f(n(lc, "L"), 0), f(eta, 2), n(sol, "n"), f(n(sol, "phi"), 1), f(n(x, "phiEst"), 1), f(s_est, 1),
                    if !gr.is_empty() && grampos { format!(" · {} grampo(s)", gr.len()) } else { String::new() }, if arranque { format!(" · l0t={} cm", f(n(x, "l0t"), 0)) } else { String::new() })
            };
            let raio = secao(x, 0.0).iter().map(|q| q[0].hypot(q[1])).fold(f64::NEG_INFINITY, f64::max);
            let cor = if eta > 1.0 { "#ef4444" } else if eta >= 0.8 { "#f59e0b" } else { "#22c55e" };
            placa(&mut k, [cyw * (raio + 14.0), -syw * (raio + 14.0), z0 + (z1 - z0) * 0.62], &t, cor, -1400.0, Some(10.0));
        }
    }

    if let Some(c) = cons {
        let (x, z0, z1) = segs[lk];
        let (a, h, bc, face) = (n(c, "a"), n(c, "h"), n(c, "b"), max_x(x));
        let mut zt = z0 + (z1 - z0) * 0.82;
        if zt - h < z0 { zt = z1.min(z0 + h); }
        let (zb, y0, y1) = (zt - h, -bc / 2.0, bc / 2.0);
        let perfil = [[face - 2.0, zb], [ponta, zb + h * 0.35], [ponta, zt], [face - 2.0, zt]];
        let (ca, cb) = (perfil.map(|q| [q[0], y0, q[1]]), perfil.map(|q| [q[0], y1, q[1]]));
        let (cor, borda) = (Some("rgba(245,158,11,0.16)"), Some(("rgba(245,158,11,0.75)", 1.2)));
        k.poligono(&ca, cor, borda, 30.0);
        k.poligono(&cb, cor, borda, 30.0);
        for i in 0..4 { let j = (i + 1) % 4; k.poligono(&[ca[i], ca[j], cb[j], cb[i]], cor, borda, 30.0); }
        notas.push(format!("Consolo no lance {}, posição vertical esquemática (triagem)", s(&x["lc"], "nome")));
        let zi = zt - n(&x["sol"], "dl");
        let (xa, xb) = (ponta - (a + n(&x["sp"], "hx")), ponta - cob);
        let lw = (1.4 + n(c, "phi") * 0.09).clamp(2.0, 4.4);
        let nb = n(c, "n");
        for i in 0..nb as usize {
            let y = if nb == 1.0 { 0.0 } else { -(bc / 2.0 - cob) + (bc - 2.0 * cob) * i as f64 / (nb - 1.0) };
            k.risco([xa, y, zi], [xb, y, zi], "#a855f7", lw, None, -360.0);
            ponto(&mut k, [xb, y, zi], 2.3, "#a855f7", -390.0);
        }
        let nh = l(&r["quantitativo"], "itens").iter().find(|q| s(q, "tipo") == "consoloEstribo").map_or(0.0, |q| n(q, "q"));
        let nhd = nh.min(24.0);
        if nh > 24.0 { notas.push(format!("estribos horizontais do consolo desenhados: 24 de {nh} (quantitativo mantido)")); }
        for i in 0..nhd as usize {
            let z = zi - (i as f64 + 1.0) * (h * 0.55) / nhd.max(1.0);
            contorno(&mut k, &[[face, y0 + cob], [xb, y0 + cob], [xb, y1 - cob], [face, y1 - cob]], z, ESTRIBO, 1.2, -190.0);
        }
        let xc = ponta - 2.0;
        k.risco([xc, 0.0, zt + 44.0], [xc, 0.0, zt + 5.0], CARGA, 2.4, None, -520.0);
        ponto(&mut k, [xc, 0.0, zt + 5.0], 3.4, CARGA, -540.0);
        if n(c, "Hd") > 0.0 {
            k.risco([ponta + 6.0, 0.0, zi], [ponta + 40.0, 0.0, zi], CARGA, 2.2, None, -520.0);
            ponto(&mut k, [ponta + 40.0, 0.0, zi], 3.2, CARGA, -540.0);
        }
        if rot {
            let t = format!("Consolo (triagem): Vd={} kN · Hd={} kN\na={} cm · h={} cm · b={} cm · tirante {nb}Ø{}", f(n(c, "Vd"), 0), f(n(c, "Hd"), 0), f(a, 0), f(h, 0), f(bc, 0), f(n(c, "phi"), 1));
            placa(&mut k, [ponta, 0.0, zt + 54.0], &t, "#f59e0b", -1450.0, Some(10.0));
        }
    }

    // carga no topo; na tração a seta aponta para cima
    let nd = n(segs[segs.len() - 1].0, "Nd");
    let (alto, baixo) = (zmax - 6.0, zmax - 6.0 - 44.0);
    let (de, para) = if nd >= 0.0 { (alto, baixo) } else { (baixo, alto) };
    k.risco([0.0, 0.0, de], [0.0, 0.0, para], CARGA, 2.6, None, -520.0);
    ponto(&mut k, [0.0, 0.0, para], 3.6, CARGA, -540.0);
    if rot { placa(&mut k, [0.0, 0.0, zmax + 4.0], &format!("Nd={} kN (topo)", f(nd, 0)), CARGA, -1500.0, None); }

    let mut d = k.acabar(notas.join(". ") + if notas.is_empty() { "" } else { "." });
    if matches!(ped.mapa, "M" | "N" | "L") {
        let (x, y, h) = (ped.larg - 92.0, 40.0, 126.0);
        let texto = |x: f64, y: f64, t: &str, tam: f64, cor: &str| Traco { forma: Forma::Texto { x, y, t: t.into(), tam }, enche: Some(cor.into()), risca: None, tracejado: None };
        d.tracos.push(texto(x, y - 10.0, match ped.mapa { "N" => "Mapa: ν", "L" => "Mapa: λ/90", _ => "Mapa: η" }, 9.5, "#e6ebf5"));
        for i in 0..9 { d.tracos.push(Traco { forma: Forma::Caixa { x, y: y + i as f64 * (h / 9.0), w: 12.0, h: h / 9.0 - 1.0, r: 0.0 }, enche: Some(termica(1.0 - i as f64 / 8.0)), risca: None, tracejado: None }); }
        d.tracos.push(texto(x + 17.0, y + 8.0, "Máximo", 9.0, "#7c879e"));
        d.tracos.push(texto(x + 17.0, y + h - 2.0, "Mínimo", 9.0, "#7c879e"));
    }
    d
}

// ---------- fundações e contenções ----------
const VERDE: &str = "#22c55e";
const AMBAR: &str = "#f59e0b";
const VERM: &str = "#ef4444";
const AZUL: &str = "#3b82f6";
const AGUA: &str = "#14b8a6";
const CARGA: &str = "#fbbf24";
const CINZA: &str = "#cbd5e1";
const TRACO: Option<[f64; 2]> = Some([6.0, 4.0]);

fn semaforo(ok: bool, u: f64) -> &'static str { if !ok || u > 1.0 { VERM } else if u >= 0.8 { AMBAR } else { VERDE } }
fn ret(x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<P2> { vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]] }
fn circulo(x: f64, y: f64, r: f64, m: usize) -> Vec<P2> { (0..m).map(|i| { let a = 2.0 * PI * i as f64 / m as f64; [x + r * a.cos(), y + r * a.sin()] }).collect() }

/// Cena enquadrada pela caixa de meia largura x, meia profundidade y e alturas z0 a z1. Os vieses são frações do vão da caixa.
struct Fund<'a> { k: Cena<'a>, vao: f64 }
impl<'a> Fund<'a> {
    fn nova(ped: &'a Pedido<'a>, x: f64, y: f64, z0: f64, z1: f64) -> Self {
        let vao = (z1 - z0).max(2.0 * x).max(2.0 * y);
        let g = girar(ped.cam, (z0 + z1) / 2.0, vao);
        let mut q = vec![];
        for a in [-x, x] { for c in [-y, y] { for z in [z0, z1] { let p = g([a, c, z]); q.push([p[0] * p[2], -p[1] * p[2]]); } } }
        let m = limites(&q);
        let esc = ((ped.larg - 150.0) / (m[1] - m[0]).max(1e-6)).min((ped.alt - 60.0) / (m[3] - m[2]).max(1e-6)) * ped.cam.zoom;
        let (cx, cy, bx, by) = (ped.larg / 2.0, ped.alt / 2.0, (m[0] + m[1]) / 2.0, (m[2] + m[3]) / 2.0);
        Fund { k: Cena::nova(ped, Box::new(move |p| { let q = g(p); [cx + (q[0] * q[2] - bx) * esc, cy + (-q[1] * q[2] - by) * esc, q[3]] })), vao }
    }
    fn face(&mut self, pts: &[P3], cor: &str, borda: &str, vies: f64) { self.k.poligono(pts, Some(cor), Some((borda, 1.0)), vies * self.vao); }
    fn linha(&mut self, a: P3, c: P3, cor: &str, larg: f64, traco: bool, vies: f64) { self.k.risco(a, c, cor, larg, if traco { TRACO } else { None }, vies * self.vao); }
    fn ponto(&mut self, a: P3, r: f64, cor: &str, vies: f64) { self.k.disco(a, r, cor, None, vies * self.vao); }
    fn rotulo(&mut self, a: P3, t: &str, cor: &str, dx: f64, dy: f64) {
        let ped = self.k.ped;
        let t = unid::converter_texto(t, ped.kgf);
        let (p, w) = (self.k.p(a), (ped.medir)(&t) + 10.0);
        let (x, y) = ((p[0] + dx - w / 2.0).min(ped.larg - w - 4.0).max(4.0), (p[1] + dy - 8.0).min(ped.alt - 21.0).max(4.0));
        self.k.placa(-1e6, [x, y, w, 17.0], &[t], 12.5, 5.0, cor, &Placa { fundo: "rgba(8,11,16,0.86)", texto: Some("#e2e8f0"), larg_borda: 0.9 });
    }
    fn prisma(&mut self, poly: &[P2], za: f64, zb: f64, cor: &str, topo: &str, borda: &str, vies: f64) {
        let (a, t): (Vec<P3>, Vec<P3>) = (poly.iter().map(|q| em(*q, za)).collect(), poly.iter().map(|q| em(*q, zb)).collect());
        self.face(&a, cor, borda, vies);
        for i in 0..poly.len() { let j = (i + 1) % poly.len(); self.face(&[a[i], a[j], t[j], t[i]], cor, borda, vies); }
        self.face(&t, topo, borda, vies);
    }
    fn grade(&mut self, r: f64, z: f64) {
        for i in -4..=4 {
            let v = i as f64 * r / 4.0;
            self.linha([v, -r, z], [v, r, z], "rgba(56,189,248,0.10)", 1.0, false, 9.0);
            self.linha([-r, v, z], [r, v, z], "rgba(56,189,248,0.10)", 1.0, false, 9.0);
        }
    }
    fn eixos(&mut self, x: f64, y: f64, z: f64, le: f64) {
        self.linha([x, y, z], [x + le, y, z], "#f87171", 2.0, false, 0.0);
        self.linha([x, y, z], [x, y + le, z], "#4ade80", 2.0, false, 0.0);
        self.rotulo([x + le * 1.2, y, z], "x", "#f87171", 0.0, 0.0);
        self.rotulo([x, y + le * 1.2, z], "y", "#4ade80", 0.0, 0.0);
    }
    fn pilar(&mut self, nk: f64, ap: f64, bp: f64, z: f64, alt: f64) {
        self.prisma(&ret(-ap / 2.0, ap / 2.0, -bp / 2.0, bp / 2.0), z, z + alt, "rgba(100,116,139,0.40)", "rgba(148,163,184,0.55)", "rgba(203,213,225,0.55)", 0.02);
        self.linha([0.0, 0.0, z + alt + 40.0], [0.0, 0.0, z + alt + 5.0], CARGA, 2.4, false, -1.0);
        self.ponto([0.0, 0.0, z + alt + 5.0], 3.5, CARGA, -1.0);
        if self.k.ped.tem("rot") { self.rotulo([0.0, 0.0, z + alt + 46.0], &format!("Nk = {} kN", f(nk, 0)), CARGA, 0.0, 0.0); }
    }
}

fn sapata(r: &Value, ent: &Value, ped: &Pedido) -> Desenho {
    let (a, bb, h, h0, dl, ap, bp) = (n(r, "A"), n(r, "B"), n(r, "h"), n(r, "h0"), n(ent, "dl"), n(r, "ap"), n(r, "bp"));
    let alt = (0.35 * a.max(bb)).max(40.0);
    let (a2, b2, rot) = (a / 2.0, bb / 2.0, ped.tem("rot"));
    let mut c = Fund::nova(ped, a2 + 20.0, b2 + 20.0, -30.0, h + alt + 50.0);
    let cs = semaforo(b(r, "okSolo"), n(r, "sigMax") / n(r, "limSolo"));
    let (fundo, borda) = ("rgba(148,163,184,0.10)", "rgba(148,163,184,0.55)");
    c.grade(a.max(bb) * 0.8, -5.0);
    c.eixos(-a * 0.75, -bb * 0.75, -5.0, (0.16 * a).max(28.0));
    if ped.tem("solo") {
        let claro = format!("{cs}33");
        c.prisma(&ret(-a2 - 20.0, a2 + 20.0, -b2 - 20.0, b2 + 20.0), -9.0, -5.0, &claro, &claro, cs, 0.3);
        for q in [[-a / 3.0, -bb / 3.0], [a / 3.0, -bb / 3.0], [-a / 3.0, bb / 3.0], [a / 3.0, bb / 3.0], [0.0, 0.0]] { c.linha(em(q, -30.0), em(q, -10.0), cs, 2.0, false, 0.0); }
        if rot { c.rotulo([0.0, -b2 - 20.0, -20.0], &format!("σmáx {} kPa (limite {} kPa){}", f(n(r, "sigMax"), 0), f(n(r, "limSolo"), 0), if b(r, "semDescol") { "" } else { ", com descolamento" }), cs, 0.0, 12.0); }
    }
    if ped.tem("conc") {
        let magro = "rgba(100,116,139,0.28)";
        c.prisma(&ret(-a2 - 5.0, a2 + 5.0, -b2 - 5.0, b2 + 5.0), -5.0, 0.0, magro, magro, borda, 0.2);
        c.prisma(&ret(-a2, a2, -b2, b2), 0.0, h0, fundo, "rgba(59,130,246,0.06)", borda, 0.1);
        if h0 < h - 1e-9 {
            let (q, t) = (ret(-a2, a2, -b2, b2), ret(-ap / 2.0, ap / 2.0, -bp / 2.0, bp / 2.0));
            for i in 0..4 { let j = (i + 1) % 4; c.face(&[em(q[i], h0), em(q[j], h0), em(t[j], h), em(t[i], h)], fundo, borda, 0.1); }
        }
        if rot { c.rotulo([0.0, -b2, h0 / 2.0], &format!("Sapata {} × {} × {} cm (h0 {} cm)", f(a, 0), f(bb, 0), f(h, 0), f(h0, 0)), CINZA, 0.0, -8.0); }
    }
    if ped.tem("pil") {
        c.pilar(n(r, "Nk"), ap, bp, h, alt);
        let ar = Some(&r["arranque"]).filter(|x| x.is_object());
        let ca = if ar.is_some_and(|x| !b(x, "ok")) { VERM } else { AMBAR };
        let (ax, ay) = ((ap / 2.0 - 5.0).max(1.0), (bp / 2.0 - 5.0).max(1.0));
        for q in [[-ax, -ay], [ax, -ay], [-ax, ay], [ax, ay]] { c.linha(em(q, dl), em(q, h + 0.6 * alt), ca, 2.0, ar.is_none(), -1.0); }
        let t = ar.map_or("Arranque: bitola não informada".to_string(), |x| format!("Arranque {}: lb {} / {} cm", phi(n(x, "phi")), f(n(x, "lb"), 0), f(n(x, "disp"), 0)));
        if rot { c.rotulo([-ap / 2.0, 0.0, h + 0.3 * alt], &t, ca, -95.0, 0.0); }
    }
    if ped.tem("arm") {
        let (ea, eb) = (&r["escA"], &r["escB"]);
        let zb = dl + (n(ea, "phi") + n(eb, "phi")) / 20.0;
        for (e, q, em_a, z, cor) in [(ea, &r["quantA"], true, dl, AZUL), (eb, &r["quantB"], false, zb, AGUA)] {
            let cor = if b(e, "ok") { cor } else { VERM };
            let (le, w) = (if em_a { a } else { bb } / 2.0 - n(e, "cob"), if em_a { bb } else { a });
            for i in 0..n(e, "n") as usize {
                let p = -w / 2.0 + dl + i as f64 * n(e, "s");
                let pt = |x: f64, z: f64| if em_a { [x, p, z] } else { [p, x, z] };
                c.linha(pt(-le, z), pt(le, z), cor, 2.0, false, -1.0);
                for x in [-le, le] { c.linha(pt(x, z), pt(x, z + n(q, "gancho")), cor, 2.0, false, -1.0); }
            }
        }
        if rot {
            let t = |k: &str, e: &Value| format!("{k}: {} {} c/{}", n(e, "n"), phi(n(e, "phi")), f(n(e, "s"), 1));
            c.rotulo([a2, 0.0, dl], &t("A", ea), AZUL, 55.0, 0.0);
            c.rotulo([0.0, b2, zb], &t("B", eb), AGUA, -55.0, 0.0);
        }
    }
    c.k.acabar("A posição dos arranques é esquemática: a quantidade é do projeto do pilar.".into())
}

// ---------- viga ----------
/// Viga completa: concreto, apoios, cargas e todas as barras nos comprimentos do quadro de ferros. `mapa` diz o vão mostrado ("0" a "9") ou "off", a viga inteira.
fn viga(r: &Value, p: &Value, ped: &Pedido) -> Desenho {
    const ROXO: &str = "#a78bfa";
    let (vaos, ap, rv) = (l(p, "vaos"), l(p, "apoios"), l(r, "vaos"));
    let (nv, cob) = (vaos.len(), n(p, "cob"));
    if nv == 0 || rv.len() != nv || ap.len() != nv + 1 { return Desenho { tracos: vec![], nota: "Corrija os dados para ver o desenho.".into() }; }
    let so = ped.mapa.parse::<usize>().ok().filter(|i| *i < nv);
    let mut ini = vec![0.0];
    for v in vaos { ini.push(ini[ini.len() - 1] + n(v, "L") * 100.0); }
    let xk = |k: usize| ini[k];
    let tp = |i: usize| vaos[i]["topo"].as_f64().unwrap_or(0.0);
    let fd = |i: usize| tp(i) - n(&vaos[i], "h");
    let larg = |k: usize| n(&ap[k], "larg");
    let livre = |k: usize| s(&ap[k], "tipo") == "livre";
    let curto = |v: f64| f(v, 1).replacen(",0", "", 1);
    let gancho = |d: f64| { let q = if d < 20.0 { 2.5 } else { 4.0 }; (PI / 2.0 * (q + 0.5) - (q + 1.0) + 8.0) * d / 10.0 };
    let grossa = |d: f64| (1.0 + d * 0.1).min(3.6).max(1.4);
    let aba = |v: &Value| match s(v, "secao") { "R" => n(v, "bw") / 2.0, "T" => n(v, "bf") / 2.0, _ => n(v, "bf") - n(v, "bw") / 2.0 };
    let (i0, i1) = so.map_or((0, nv - 1), |i| (i, i));
    let (mut ym, mut zt, mut zb) = (0.0f64, -1e9f64, 1e9f64);
    for i in i0..=i1 { ym = ym.max(aba(&vaos[i])).max(if vaos[i]["alav"].is_object() { n(&vaos[i]["alav"], "B") / 2.0 } else { 0.0 }); zt = zt.max(tp(i)); zb = zb.min(fd(i)); }
    let (xa, xb) = (xk(i0) - larg(i0) / 2.0, xk(i1 + 1) + larg(i1 + 1) / 2.0);
    let xm = (xa + xb) / 2.0;
    let mut c = Fund::nova(ped, (xb - xa) / 2.0 + 10.0, ym + 5.0, zb - 45.0, zt + 55.0);
    let rot = ped.tem("rot");
    c.eixos(xa - xm - 25.0, -ym - 15.0, zb - 45.0, (0.04 * (xb - xa)).max(24.0));
    let contorno = |v: &Value, t: f64| -> Vec<P2> {
        let (b, e, z, m) = (n(v, "bw") / 2.0, aba(v), t - n(v, "h"), t - n(v, "hf"));
        let d = z + n(v, "hf");
        match s(v, "secao") {
            "T" => vec![[-b, z], [b, z], [b, m], [e, m], [e, t], [-e, t], [-e, m], [-b, m]],
            "L" => vec![[-b, z], [b, z], [b, m], [e, m], [e, t], [-b, t]],
            "LI" => vec![[-b, z], [e, z], [e, d], [b, d], [b, t], [-b, t]],
            _ => vec![[-b, z], [b, z], [b, t], [-b, t]],
        }
    };
    // barras de um arranjo: [y, distância da face], os cantos primeiro
    let fila = |a: &Value, bw: f64, phit: f64| -> Vec<P2> {
        let d = n(a, "phi") / 10.0;
        let (u, av) = (cob + phit / 10.0 + d / 2.0, d.max(0.5 * n(p, "dmax") / 10.0).max(2.0));
        let mut o = vec![];
        for (k, q) in l(a, "camadas").iter().enumerate() {
            let q = q.as_f64().unwrap_or(0.0) as usize;
            for z in 0..q {
                let j = if z % 2 == 1 { q - 1 - (z >> 1) } else { z >> 1 };
                o.push([if q == 1 { -bw / 2.0 + u } else { -bw / 2.0 + u + (bw - 2.0 * u) * j as f64 / (q - 1) as f64 }, u + k as f64 * (d + av)]);
            }
        }
        o
    };
    // até onde o concreto do vão i vai no apoio k, além do eixo
    let ponta = |i: usize, k: usize| -> f64 {
        if k == 0 || k == nv { return if livre(k) { 0.0 } else { larg(k) / 2.0 }; }
        let o = if k == i { i - 1 } else { i + 1 };
        if tp(i) > tp(o) + 0.1 { larg(k) / 2.0 } else if tp(i) < tp(o) - 0.1 { -larg(k) / 2.0 } else { 0.0 }
    };
    if ped.tem("conc") {
        let (cor, borda) = ("rgba(148,163,184,0.12)", "rgba(148,163,184,0.55)");
        for i in i0..=i1 {
            let q = contorno(&vaos[i], tp(i));
            let (a, b) = (xk(i) - ponta(i, i) - xm, xk(i + 1) + ponta(i, i + 1) - xm);
            for x in [a, b] { c.face(&q.iter().map(|q| [x, q[0], q[1]]).collect::<Vec<_>>(), cor, borda, 0.1); }
            for (j, e) in q.iter().enumerate() { let t = q[(j + 1) % q.len()]; c.face(&[[a, e[0], e[1]], [b, e[0], e[1]], [b, t[0], t[1]], [a, t[0], t[1]]], cor, borda, 0.1); }
        }
    }
    // furos: contorno nas duas faces da alma e a parede do furo; circular em 16 lados
    if ped.tem("conc") {
        for i in i0..=i1 {
            let v = &vaos[i];
            let (z0, x0, e) = (fd(i), xk(i) - xm, n(v, "bw") / 2.0);
            for (q, fu) in l(v, "furos").iter().enumerate() {
                let circ = s(fu, "tipo") == "circ";
                let (cx, cz, h2, l2) = (x0 + n(fu, "x") * 100.0, z0 + n(fu, "y"), n(fu, if circ { "b" } else { "h" }) / 2.0, n(fu, "b") / 2.0);
                let borda = if s(&rv[i]["furos"][q], "estado") == "falha" { VERM } else { "rgba(203,213,225,0.95)" };
                let q: Vec<P2> = if circ { (0..16).map(|j| [cx + l2 * (j as f64 * PI / 8.0).cos(), cz + l2 * (j as f64 * PI / 8.0).sin()]).collect() }
                    else { vec![[cx - l2, cz - h2], [cx + l2, cz - h2], [cx + l2, cz + h2], [cx - l2, cz + h2]] };
                for y in [-e, e] { c.face(&q.iter().map(|t| [t[0], y, t[1]]).collect::<Vec<_>>(), "rgba(15,23,42,0.35)", borda, -0.2); }
                for (j, t) in q.iter().enumerate() { let w = q[(j + 1) % q.len()]; c.face(&[[t[0], -e, t[1]], [w[0], -e, w[1]], [w[0], e, w[1]], [t[0], e, t[1]]], "rgba(148,163,184,0.18)", if circ { "rgba(148,163,184,0.15)" } else { borda }, 0.0); }
            }
        }
    }
    // viga alavanca: a sapata no lugar do apoio e o pilar da divisa em cima da ponta
    let sapata = |k: usize| -> Option<&Value> { (0..nv).rfind(|&i| vaos[i]["alav"].is_object() && (if livre(i) { i + 1 } else { i }) == k).map(|i| &vaos[i]["alav"]) };
    if ped.tem("apo") {
        for i in i0..=i1 {
            let a = &vaos[i]["alav"]; if !a.is_object() { continue; }
            let esq = livre(i); let x = (if esq { xk(i) } else { xk(i + 1) }) - xm; let x2 = x + if esq { n(a, "ap") } else { -n(a, "ap") };
            c.prisma(&ret(x.min(x2), x.max(x2), -n(a, "bp") / 2.0, n(a, "bp") / 2.0), tp(i), tp(i) + 45.0, "rgba(100,116,139,0.40)", "rgba(148,163,184,0.50)", "rgba(203,213,225,0.55)", 0.12);
        }
    }
    for k in i0..=i1 + 1 {
        if livre(k) { continue; }
        let viz = [k.wrapping_sub(1), k];
        let viz = viz.iter().copied().filter(|i| *i < nv);
        let (zf, w) = viz.fold((f64::INFINITY, 0.0f64), |a, i| (a.0.min(fd(i)), a.1.max(n(&vaos[i], "bw") / 2.0)));
        let (l2, w) = sapata(k).map_or((larg(k) / 2.0, w), |a| (n(a, "A") / 2.0, n(a, "B") / 2.0));
        if ped.tem("apo") {
            let (cor, topo) = if s(&ap[k], "tipo") == "engaste" { ("rgba(59,130,246,0.30)", "rgba(59,130,246,0.40)") } else { ("rgba(100,116,139,0.40)", "rgba(148,163,184,0.50)") };
            c.prisma(&ret(xk(k) - l2 - xm, xk(k) + l2 - xm, -w, w), zf - 40.0, zf, cor, topo, "rgba(203,213,225,0.55)", 0.12);
        }
        if rot { c.rotulo([xk(k) - xm, 0.0, zf - 40.0], &format!("P{}", k + 1), CINZA, 0.0, 10.0); }
    }
    if ped.tem("car") {
        for (i, v) in vaos.iter().enumerate().take(i1 + 1).skip(i0) {
            let (t, le, x0) = (tp(i), n(v, "L") * 100.0, xk(i) - xm);
            if n(v, "g") != 0.0 || n(v, "q") != 0.0 {
                let m = (le / 60.0 + 0.5).floor().max(2.0) as usize;
                for j in 0..=m {
                    let x = x0 + le * (0.02 + 0.96 * j as f64 / m as f64);
                    c.linha([x, 0.0, t + 34.0], [x, 0.0, t + 5.0], CARGA, 1.4, false, -1.0);
                    c.ponto([x, 0.0, t + 5.0], 2.4, CARGA, -1.0);
                }
                c.linha([x0 + 0.02 * le, 0.0, t + 34.0], [x0 + 0.98 * le, 0.0, t + 34.0], CARGA, 1.4, false, -1.0);
                if rot { c.rotulo([x0 + le / 2.0, 0.0, t + 34.0], &format!("g {} + q {} kN/m", curto(n(v, "g")), curto(n(v, "q"))), CARGA, 0.0, -12.0); }
            }
            for q in l(v, "ps") {
                let x = x0 + n(q, "x") * 100.0;
                c.linha([x, 0.0, t + 55.0], [x, 0.0, t + 5.0], VERM, 2.6, false, -1.0);
                c.ponto([x, 0.0, t + 5.0], 3.5, VERM, -1.0);
                if rot { c.rotulo([x, 0.0, t + 55.0], &format!("G {} + Q {} kN", curto(n(q, "g")), curto(n(q, "q"))), VERM, 0.0, -12.0); }
            }
            let a = &v["alav"];
            if a.is_object() {
                let x = (if livre(i) { xk(i) + n(a, "ap") / 2.0 } else { xk(i + 1) - n(a, "ap") / 2.0 }) - xm;
                c.linha([x, 0.0, t + 75.0], [x, 0.0, t + 47.0], VERM, 2.6, false, -1.0);
                c.ponto([x, 0.0, t + 47.0], 3.5, VERM, -1.0);
                if rot { c.rotulo([x, 0.0, t + 75.0], &format!("G {} + Q {} kN", curto(n(a, "g")), curto(n(a, "q"))), VERM, 0.0, -12.0); }
            }
        }
    }
    let (mut pulou, mut grampos) = (vec![], false);
    for i in i0..=i1 {
        let (v, x, t, z0) = (&vaos[i], &rv[i], tp(i), fd(i));
        let (ct, a, bw, x0, x1) = (&x["cort"], &x["inf"]["arr"], n(v, "bw"), xk(i) - xm, xk(i + 1) - xm);
        let (pt, corte) = (n(ct, "phi"), &x["corte"]);
        if l(corte, "ap").iter().any(|q| q["grampo"].is_object()) { grampos = true; }
        if ped.tem("inf") && a.is_object() {
            let (d, lw) = (n(a, "phi"), grossa(n(a, "phi")));
            let g = gancho(d);
            let e = [i, i + 1].map(|k| if livre(k) { -cob } else if k == 0 || k == nv { larg(k) / 2.0 - cob } else { d.max(larg(k) / 2.0) });
            for (j, q) in fila(a, bw, pt).iter().enumerate() {
                let corr = (j as f64) < n(corte, "corridas");
                let z = z0 + q[1];
                let (p0, p1) = if corr { (x0 - e[0], x1 + e[1]) } else { (x0 + n(corte, "x0") * 100.0, x0 + n(corte, "x1") * 100.0) };
                c.linha([p0, q[0], z], [p1, q[0], z], AZUL, lw, false, -1.0);
                if corr && i == 0 && !livre(0) { c.linha([p0, q[0], z], [p0, q[0], z + g], AZUL, lw, false, -1.0); }
                if corr && i == nv - 1 && !livre(nv) { c.linha([p1, q[0], z], [p1, q[0], z + g], AZUL, lw, false, -1.0); }
            }
            if rot { c.rotulo([(x0 + x1) / 2.0, 0.0, z0], &format!("{} {}", f(n(a, "n"), 0), phi(d)), AZUL, 0.0, 10.0); }
        }
        if ped.tem("sup") {
            let e = [i, i + 1].map(|k| if livre(k) { cob } else { 0.0 });
            for q in fila(&x["porta"], bw, pt) { c.linha([x0 + e[0], q[0], t - q[1]], [x1 - e[1], q[0], t - q[1]], CINZA, 1.2, false, -1.0); }
        }
        if ped.tem("pel") && x["pele"].is_object() {
            for k in 1..=n(&x["pele"], "n") as usize { for lado in [-1.0, 1.0] {
                let (y, z) = (lado * (bw / 2.0 - cob - pt / 10.0 - 0.3), z0 + n(a, "cg") + k as f64 * n(&x["pele"], "esp"));
                c.linha([x0, y, z], [x1, y, z], ROXO, 1.2, false, -1.0);
            } }
        }
        let co = &x["alav"]["cost"];
        if ped.tem("pel") && co.is_object() {   // costura do consolo
            for u in 1..=n(co, "n") as usize {
                let (yc, zq, xq) = (bw / 2.0 - cob - 0.3, t - cob - u as f64 * n(co, "s"), if livre(i) { x0 + cob } else { x1 - cob });
                let xr = if livre(i) { xq + n(co, "comp") } else { xq - n(co, "comp") };
                for (a, b) in [([xq, -yc, zq], [xr, -yc, zq]), ([xr, -yc, zq], [xr, yc, zq]), ([xr, yc, zq], [xq, yc, zq]), ([xq, yc, zq], [xq, -yc, zq])] { c.linha(a, b, ROXO, 1.6, false, -1.0); }
            }
        }
        if ped.tem("est") {
            let ph = pt / 10.0;
            let (y0, bi, za, zc) = (-bw / 2.0 + cob + ph / 2.0, bw - 2.0 * cob - ph, z0 + cob + ph / 2.0, t - cob - ph / 2.0);
            let zonas = l(ct, "zonas");
            let mut xs = vec![];
            for z in zonas { let m = n(z, "n"); for j in 0..m as usize { xs.push(x0 + (n(z, "x0") + (n(z, "x1") - n(z, "x0")) * j as f64 / m) * 100.0); } }
            xs.push(x1);
            let pulo = xs.len().div_ceil(if so.is_none() { 40 } else { 100 });
            if pulo > 1 { pulou.push(format!("V{} (1 em cada {pulo})", i + 1)); }
            let quadros = if n(ct, "ramos") == 4.0 { vec![[y0, y0 + bi * 0.67], [y0 + bi * 0.33, y0 + bi]] } else { vec![[y0, y0 + bi]] };
            for y in quadros { for x in xs.iter().step_by(pulo) { c.face(&[[*x, y[0], za], [*x, y[1], za], [*x, y[1], zc], [*x, y[0], zc]], "rgba(34,197,94,0.02)", "rgba(34,197,94,0.75)", -0.5); } }
            if rot && so.is_some() { c.rotulo([(x0 + x1) / 2.0, bw / 2.0, (z0 + t) / 2.0], &format!("Estribos {} c/{}", phi(pt), zonas.iter().map(|z| f(n(z, "s"), 0)).collect::<Vec<_>>().join(", ")), VERDE, 0.0, 0.0); }
        }
        if rot { c.rotulo([(x0 + x1) / 2.0, 0.0, zb - 45.0], &format!("V{}: {} × {} cm, {} m", i + 1, curto(bw), curto(n(v, "h")), f(n(v, "L"), 2)), CINZA, 0.0, 10.0); }
    }
    if ped.tem("sup") {
        for (o, q) in l(r, "cortesSup").iter().chain(l(r, "cortesDir")).enumerate() {
            let k = o % (nv + 1);
            if q.is_null() || k < i0 || k > i1 + 1 { continue; }
            let sp = &r[if o > nv { "supDir" } else { "sup" }][k];
            let (a, deg) = (&sp["arr"], n(q, "degrau"));
            let i = n(if deg > 0.0 { q } else { sp }, "vao") as usize;
            let (t, le, d) = (tp(i), larg(k) / 2.0 - cob, n(a, "phi"));
            let (g, lw) = (gancho(d) + deg, grossa(d));
            let (ge, gd) = (b(q, "gancho") && if deg > 0.0 { i == k } else { k == 0 }, b(q, "gancho") && if deg > 0.0 { i != k } else { k == nv });
            let de = b(q, "divisa") && livre(0) && k == 1; let dd = b(q, "divisa") && livre(nv) && k == nv - 1 && !de;
            for (j, w) in fila(a, n(&vaos[i], "bw"), n(&rv[i]["cort"], "phi")).iter().enumerate() {
                let lx = &q[if (j as f64) < n(q, "longas") { "L1" } else { "L2" }];
                let z = t - w[1];
                let p0 = xk(k) - n(lx, "esq") * 100.0 - if ge && deg == 0.0 { le } else { 0.0 };
                let p1 = xk(k) + n(lx, "dir") * 100.0 + if gd && deg == 0.0 { le } else { 0.0 };
                let (ca, cb) = (p0 < xa && so.is_some(), p1 > xb && so.is_some());
                let (p0, p1) = (if ca { xa } else { p0 } - xm, if cb { xb } else { p1 } - xm);
                c.linha([p0, w[0], z], [p1, w[0], z], AGUA, lw, false, -1.0);
                if ge && !ca { c.linha([p0, w[0], z], [p0, w[0], z - g], AGUA, lw, false, -1.0); }
                if de && !ca { c.linha([p0, w[0], z], if b(q, "alca") { [p0, -w[0], z] } else { [p0, w[0], z - gancho(d)] }, AGUA, lw, false, -1.0); }
                if dd && !cb { c.linha([p1, w[0], z], if b(q, "alca") { [p1, -w[0], z] } else { [p1, w[0], z - gancho(d)] }, AGUA, lw, false, -1.0); }
                if gd && !cb { c.linha([p1, w[0], z], [p1, w[0], z - g], AGUA, lw, false, -1.0); }
            }
            if rot { c.rotulo([xk(k) - xm, 0.0, t], &format!("{} {}", f(n(a, "n"), 0), phi(d)), AGUA, if deg > 0.0 { if i == k { 40.0 } else { -40.0 } } else { 0.0 }, -10.0); }
        }
    }
    let mut nota = "Barras com a quantidade, a bitola e o comprimento do quadro de ferros. A altura dos apoios é só ilustrativa.".to_string();
    if !pulou.is_empty() { nota += &format!(" Nem todos os estribos aparecem: {}. Escolha um vão para ver mais.", pulou.join(", ")); }
    if grampos { nota += " Os grampos de ancoragem não são desenhados."; }
    if rv.iter().any(|v| l(v, "furos").iter().any(|f| f["quadro"].is_object())) { nota += " O reforço dos furos está no quadro de ferros."; }
    c.k.acabar(nota)
}

/// Polígono convexo anti-horário recuado de `dist`.
fn recuar(poly: &[P2], dist: f64) -> Vec<P2> {
    let mut res = poly.to_vec();
    for (i, a) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let le = (q[0] - a[0]).hypot(q[1] - a[1]);
        if le < 1e-6 { continue; }
        let (nx, ny) = (-(q[1] - a[1]) / le, (q[0] - a[0]) / le);
        res = fce_core::blocos::clip(&res, &|p| (p[0] - a[0]) * nx + (p[1] - a[1]) * ny - dist);
    }
    if res.len() >= 3 { res } else { poly.to_vec() }
}
/// Trecho da reta x = v (ou y = v) dentro do polígono.
fn trecho(poly: &[P2], vertical: bool, v: f64) -> Option<P2> {
    let (k, o) = if vertical { (0, 1) } else { (1, 0) };
    let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
    for (i, a) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        if (a[k] - v) * (q[k] - v) > 0.0 || a[k] == q[k] { continue; }
        let x = a[o] + (q[o] - a[o]) * (v - a[k]) / (q[k] - a[k]);
        min = min.min(x); max = max.max(x);
    }
    (max > min).then_some([min, max])
}

fn bloco(r: &Value, ent: &Value, ped: &Pedido) -> Desenho {
    let (lx, ly, h, cob, diam) = (n(r, "Lx"), n(r, "Ly"), n(r, "h"), n(ent, "c"), n(ent, "phi"));
    let dl = r["dlEff"].as_f64().filter(|x| *x != 0.0).unwrap_or(n(ent, "dl"));
    let (eh, alt, rot) = ((0.8 * h).max(60.0), 40.0, ped.tem("rot"));
    let mut c = Fund::nova(ped, lx / 2.0, ly / 2.0, -eh, h + alt + 50.0);
    let poly = pontos(&r["poly"]);
    let dentro = recuar(&poly, cob);
    let est = l(r, "estacas");
    c.grade(lx.max(ly) * 0.8, 0.0);
    c.eixos(-lx * 0.75, -ly * 0.75, 0.0, (0.16 * lx).max(30.0));
    if ped.tem("est") {
        for (i, e) in est.iter().enumerate() {
            let tr = n(r, "Rmin") < 0.0 && r["R"][i].as_f64().unwrap_or(0.0) < 0.0;
            let q = if tr { "239,68,68" } else { "100,116,139" };
            c.prisma(&circulo(n(e, "x"), n(e, "y"), diam / 2.0, 18), -eh, 5.0, &format!("rgba({q},0.45)"), &format!("rgba({q},0.60)"), "rgba(203,213,225,0.25)", 0.05);
            if rot { c.rotulo([n(e, "x"), n(e, "y"), -0.6 * eh], &format!("E{}: {} kN", i + 1, f(r["Rk"][i].as_f64().unwrap_or(f64::NAN), 0)), if tr { VERM } else { CINZA }, 0.0, 0.0); }
        }
    }
    if ped.tem("pil") { c.pilar(n(r, "Nk"), n(ent, "ap"), n(ent, "bp"), h, alt); }
    if ped.tem("conc") { c.prisma(&poly, 0.0, h, "rgba(148,163,184,0.09)", "rgba(59,130,246,0.10)", "rgba(148,163,184,0.55)", 0.1); }
    let ma = &r["malha"];
    if ped.tem("mal") && ma.is_object() {
        let z = (dl - 1.5).max(cob + 1.0);
        for (ops, sug, le, vert) in [("opcoesX", "sugX", ly, false), ("opcoesY", "sugY", lx, true)] {
            let passo = n(&ma[ops][ma[sug].as_f64().unwrap_or(0.0) as usize], "s");
            let mut v = -le / 2.0 + cob;
            while v <= le / 2.0 - cob + 0.1 {
                if let Some([p, q]) = trecho(&dentro, vert, v) { let (p, q) = if vert { ([v, p, z], [v, q, z]) } else { ([p, v, z], [q, v, z]) }; c.linha(p, q, "rgba(148,163,184,0.45)", 1.1, false, 0.0); }
                v += passo;
            }
        }
    }
    let con = &r["construtivas"];
    if ped.tem("con") && con.is_object() {
        let m = con["latF"]["n"].as_f64().unwrap_or(0.0) as usize;
        for (i, a) in dentro.iter().enumerate() {
            let q = dentro[(i + 1) % dentro.len()];
            c.linha(em(*a, h - cob), em(q, h - cob), "rgba(251,191,36,0.75)", 1.5, true, 0.0);
            for j in 1..=m { let z = h * j as f64 / (m + 1) as f64; c.linha(em(*a, z), em(q, z), "rgba(251,191,36,0.40)", 1.0, false, 0.0); }
        }
    }
    if ped.tem("bie") {
        for (i, q) in l(r, "bielas").iter().enumerate() {
            if !b(q, "ativa") { continue; }
            let (e, x, y) = (&est[i], n(q, "qx"), n(q, "qy"));
            let u = (n(q, "sigE") / n(q, "limE")).max(n(q, "sigP") / n(r, "fcd1"));
            let cor = semaforo(b(q, "okE") && b(q, "okP") && b(q, "okAng"), u);
            c.linha([x, y, h], [n(e, "x"), n(e, "y"), dl], cor, (2.5 + 4.0 * u).min(8.0).max(3.0), false, -1.0);
            if rot { c.rotulo([(x + n(e, "x")) / 2.0, (y + n(e, "y")) / 2.0, (h + dl) / 2.0], &format!("θ = {}°", f(n(q, "theta"), 0)), cor, 0.0, 0.0); }
        }
    }
    if ped.tem("tir") {
        for t in l(r, "tirantes") {
            let (i, j) = (t["i"].as_f64().unwrap_or(0.0) as usize, t["j"].as_f64().unwrap_or(0.0) as usize);
            let (pa, pb) = ([n(&est[i], "x"), n(&est[i], "y")], [n(&est[j], "x"), n(&est[j], "y")]);
            let (o, anc, ux, uy) = (&t["opcoes"][t["sug"].as_f64().unwrap_or(0.0) as usize], &t["anc"], n(t, "ux"), n(t, "uy"));
            let (ea, eb) = (fce_core::blocos::raio_ate_face(pa, -ux, -uy, &poly) - cob, fce_core::blocos::raio_ate_face(pb, ux, uy, &poly) - cob);
            let (nb, nc, d) = (n(o, "n"), n(o, "nCamada"), n(o, "phi") / 10.0);
            let w = ((nc - 1.0) * (d + 2.3)).max(0.0).min(1.2 * diam);
            let cor = if b(anc, "ok") { AZUL } else { VERM };
            let m = nc.min(nb);
            for q in 0..nb as usize {
                let q = q as f64;
                let y = if m <= 1.0 { 0.0 } else { -w / 2.0 + w * (q % m) / (m - 1.0) };
                let z = dl + (q / m).floor() * (d + 2.0);
                let p = |e: P2, x: f64, z: f64| [e[0] + ux * x - uy * y, e[1] + uy * x + ux * y, z];
                let g = n(anc, "gancho");
                c.linha(p(pa, -ea, z), p(pb, eb, z), cor, 2.2, false, -1.0);
                if g > 0.0 { c.linha(p(pa, -ea, z), p(pa, -ea, z + g), cor, 2.2, false, -1.0); c.linha(p(pb, eb, z), p(pb, eb, z + g), cor, 2.2, false, -1.0); }
            }
            if rot { c.rotulo([(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0, dl], &format!("{}–{}: {nb} {}, T = {} kN", i + 1, j + 1, phi(n(o, "phi")), f(n(t, "T"), 0)), cor, 0.0, 14.0); }
        }
    }
    c.k.acabar("Bielas: verde até 80 % da tensão limite, âmbar até 100 %, vermelho acima ou fora do ângulo.".into())
}

/// Em metros; o terreno é z = 0 e a sondagem mostrada é a primeira.
fn estaca(r: &Value, ent: &Value, ped: &Pedido) -> Desenho {
    let (furo, ln) = (&ent["furos"][0], l(r, "linhas"));
    let cam = l(furo, "camadas");
    let (Some(fim), Some(prim), Some(ult)) = (cam.last(), ln.first(), ln.last()) else { return Desenho { tracos: vec![], nota: String::new() } };
    let adot = ent["adotZ"].as_f64();
    let pa = r["Pa"].as_f64();
    let com_pa = pa.is_some_and(|p| p != 0.0);
    let desp = ent["desp"].as_f64().unwrap_or(0.0);
    let zu = adot.unwrap_or(n(ult, "z"));
    let prof = n(fim, "z").max(zu);
    let mm = (0.12 * prof).max(0.9);
    let maxp = ln.iter().map(|x| n(x, "adot")).fold(1.0, f64::max);
    let rot = ped.tem("rot");
    let mut c = Fund::nova(ped, mm, mm, -prof - 0.4, 1.6);
    c.grade(1.3 * mm, 0.0);
    if ped.tem("solo") {
        let mut za = 0.0;
        for q in cam {
            let solo = json!(fce_core::estacas::soloPorCod(q["solo"].as_f64().unwrap_or(1.0) as u32));
            let (z, sp) = (n(q, "z"), n(q, "N"));
            let k = match s(&solo, "cls") { "areia" => "234,179,8", "argila" => "160,90,60", _ => "180,130,80" };
            let cor = format!("rgba({k},{})", fce_core::js::to_fixed(0.10 + 0.16 * sp.min(40.0) / 40.0, 3));
            c.prisma(&ret(-mm, mm, -mm, mm), -z, -za, &cor, &cor, &format!("rgba({k},0.5)"), 0.3);
            if rot { c.rotulo([-mm, -mm, -(za + z) / 2.0], &format!("{} m · N {} · {}", f(z, 1), f(sp, 0), s(&solo, "nome")), "#d6d3d1", -80.0, 0.0); }
            za = z;
        }
    }
    let sem = adot.is_none() && com_pa;
    if ped.tem("fus") {
        let forma = s(ent, "forma");
        let lado = match forma { "circ" => n(ent, "d"), "quad" => n(ent, "lado"), _ => n(ent, "b") } / 100.0;
        let hh = if forma == "ret" { n(ent, "h") } else { 100.0 * lado } / 100.0;
        let k = if sem { "239,68,68" } else { "100,116,139" };
        let sec = if forma == "circ" { circulo(0.0, 0.0, lado / 2.0, 20) } else { ret(-lado / 2.0, lado / 2.0, -hh / 2.0, hh / 2.0) };
        c.prisma(&sec, -zu, -desp, &format!("rgba({k},0.55)"), &format!("rgba({k},0.75)"), "rgba(203,213,225,0.35)", -0.05);
        c.linha([0.0, 0.0, -desp + 1.0], [0.0, 0.0, -desp + 0.1], CARGA, 2.4, false, -1.0);
        if rot { c.rotulo([0.0, 0.0, -desp + 1.2], &if com_pa { format!("Nk = {} kN", f(pa.unwrap_or(0.0), 0)) } else { s(&r["geo"], "desc").to_string() }, CARGA, 0.0, 0.0); }
    }
    if ped.tem("cap") {
        let x = |v: f64| mm * (v / maxp).min(1.0).max(0.0);
        if let Some(p) = pa.filter(|p| *p != 0.0) { c.linha([x(p), -mm, -n(prim, "z")], [x(p), -mm, -n(ult, "z")], VERM, 1.5, true, -1.0); }
        for (i, q) in ln.iter().enumerate() {
            let (v, z) = (n(q, "adot"), n(q, "z"));
            let cor = if pa.is_none_or(|p| v >= p - 1e-6) { VERDE } else { AMBAR };
            if i > 0 { let a = &ln[i - 1]; c.linha([x(n(a, "adot")), -mm, -n(a, "z")], [x(v), -mm, -z], AZUL, 2.4, false, -1.0); }
            c.ponto([x(v), -mm, -z], 3.2, cor, -1.1);
            if rot { c.rotulo([mm, -mm, -z], &format!("{} kN", f(v, 0)), cor, 40.0, 0.0); }
        }
    }
    if rot && ped.tem("fus") { c.rotulo([0.0, -mm, -zu], &format!("{}{} m · L = {} m", if sem { "Nenhuma cota atinge a carga; ponta em " } else { "Ponta em " }, f(zu, 1), f(zu - desp, 1)), if sem { VERM } else { VERDE }, 0.0, 14.0); }
    c.k.acabar(format!("Camadas da sondagem{}{}. A curva azul é a carga admissível adotada em cada profundidade.", if s(furo, "nome").is_empty() { "" } else { " " }, s(furo, "nome")))
}

/// Muro: x do pé para o calcanhar, y ao longo do trecho, z para cima (cm).
fn muro(r: &Value, ent: &Value, ped: &Pedido) -> Desenho {
    let (m, e, emp) = (&r["muro"], &r["est"], &r["emp"]);
    let (bb, h, bt, hb, p) = (n(m, "B") * 100.0, n(m, "H") * 100.0, n(m, "bTopo") * 100.0, n(m, "hBase") * 100.0, n(m, "ponta") * 100.0);
    let t = ent["trecho"].as_f64().filter(|x| *x > 0.0).unwrap_or(3.0) * 100.0;
    let (em_l, no_pe, rot) = (s(m, "tipo") == "L", s(m, "face") == "pe", ped.tem("rot"));
    let atras = (0.35 * bb).max(60.0);
    let dh = (ent["beta"].as_f64().unwrap_or(0.0) * PI / 180.0).tan();
    let mut c = Fund::nova(ped, bb / 2.0 + atras, t / 2.0 + 10.0, -30.0, h + ((bb + atras) * dh.max(0.0)).max(20.0));
    let x = |v: f64| v - bb / 2.0;
    let t2 = t / 2.0;
    let cs = match m["capOk"].as_bool() { None => AMBAR, Some(true) if b(m, "tercoOk") => semaforo(true, n(m, "sigMax") / n(m, "sigAdm")), _ => VERM };
    let pf: Vec<P2> = if em_l { vec![[0.0, 0.0], [bb, 0.0], [bb, hb], [p + bt, hb], [p + bt, h], [p, h], [p, hb], [0.0, hb]] }
        else if no_pe { vec![[0.0, 0.0], [bb, 0.0], [bt, h], [0.0, h]] } else { vec![[0.0, 0.0], [bb, 0.0], [bb, h], [bb - bt, h]] };
    let extrudar = |c: &mut Fund, pts: &[P2], cor: &str, borda: &str, vies: f64| {
        for y in [-t2, t2] { c.face(&pts.iter().map(|q| [x(q[0]), y, q[1]]).collect::<Vec<_>>(), cor, borda, vies); }
        for (i, q) in pts.iter().enumerate() { let s = pts[(i + 1) % pts.len()]; c.face(&[[x(q[0]), -t2, q[1]], [x(s[0]), -t2, s[1]], [x(s[0]), t2, s[1]], [x(q[0]), t2, q[1]]], cor, borda, vies); }
    };
    c.grade(bb.max(t) * 0.8, -5.0);
    c.eixos(x(0.0) - atras * 0.6, -t2, -5.0, (0.12 * bb).max(28.0));
    if ped.tem("solo") {
        let xs = if em_l { p + bt } else { bb };
        let xf = bb + atras;
        let zt = h + ((xf - xs) * dh).max(-h * 0.6);
        let sl: Vec<P2> = if em_l { vec![[xs, hb], [bb, hb], [bb, 0.0], [xf, 0.0], [xf, zt], [xs, h]] } else { vec![[bb, 0.0], [xf, 0.0], [xf, zt], [if no_pe { bt } else { bb }, h]] };
        extrudar(&mut c, &sl, "rgba(180,120,60,0.10)", "rgba(180,120,60,0.45)", 0.2);
        if b(emp, "temNA") {
            let zn = h - n(emp, "zNA") * 100.0;
            c.face(&[[x(xs), -t2, zn], [x(xf), -t2, zn], [x(xf), t2, zn], [x(xs), t2, zn]], "rgba(59,130,246,0.25)", AZUL, 0.05);
            if rot { c.rotulo([x(xf), -t2, zn], &format!("N.A. a {} m", f(n(emp, "zNA"), 2)), AZUL, 0.0, -8.0); }
        }
        let adm = n(m, "sigAdm");
        // no empuxo passivo a estabilidade fica pendente: não há resultante nem tensão para mostrar
        if rot && n(m, "sigMax").is_finite() { c.rotulo([x(0.0), -t2, -12.0], &format!("σmáx {} kPa{}{}", f(n(m, "sigMax"), 0), if adm.is_finite() && adm != 0.0 { format!(" (limite {} kPa)", f(adm, 0)) } else { String::new() }, if b(m, "tercoOk") { "" } else { ", com descolamento" }), cs, 0.0, 12.0); }
    }
    if ped.tem("conc") {
        extrudar(&mut c, &pf, "rgba(148,163,184,0.12)", "rgba(148,163,184,0.6)", 0.1);
        if rot { c.rotulo([x(if em_l { p } else if no_pe { 0.0 } else { bb - bt }), -t2, h], &format!("B {} m, H {} m", f(n(m, "B"), 2), f(n(m, "H"), 2)), CINZA, 0.0, -12.0); }
    }
    if ped.tem("emp") && n(m, "yRes").is_finite() {
        let z = n(m, "yRes") * 100.0;
        c.linha([x(bb + atras), 0.0, z], [x(bb), 0.0, z], VERM, 3.0, false, -1.0);
        c.ponto([x(bb), 0.0, z], 4.0, VERM, -1.1);
        if rot { c.rotulo([x(bb + atras), 0.0, z], &format!("Eh {} kN/m", f(n(m, "Eh"), 1)), VERM, 0.0, 0.0); }
    }
    let armado = s(e, "tipo") == "L";
    let q = |pos: &str| l(e, "posicoes").iter().find(|o| s(o, "pos") == pos);
    let pula = q("N1").map_or(1.0, |o| (n(o, "n") / 40.0).ceil().max(1.0));
    if let (true, true, Some(n1), Some(n2)) = (ped.tem("arm"), armado, q("N1"), q("N2")) {
        let (n3, n4) = (q("N3"), q("N4"));
        let (cb, fi, passo) = (n(ent, "cob"), n(ent, "dia") / 20.0, n(ent, "esp"));
        let ok = |t: &str| !l(e, "verifs").iter().any(|v| s(v, "nome").contains(t) && !b(v, "ok") && !b(v, "pendente"));
        let (c1, c2, c3) = (if ok("N1") { AZUL } else { VERM }, if ok("N2") { AGUA } else { VERM }, if ok("N3") { AMBAR } else { VERM });
        let (xv, zs, zi, sentido) = (p + bt - cb - fi, hb - cb - fi, cb + fi, if p > 1.0 { -1.0 } else { 1.0 });
        let mut i = 0.0;
        while i < n(n1, "n") {
            let y = -t2 + (cb + i * passo).min(t - cb);
            c.linha([x(xv), y, h - cb], [x(xv), y, zi], c1, 2.0, false, -1.0);
            c.linha([x(xv), y, zi], [x(xv + sentido * n(n1, "gancho")), y, zi], c1, 2.0, false, -1.0);
            for (o, z, sinal, cor) in [(Some(n2), zs, -1.0, c2), (n3, zi, 1.0, c3)] {
                let Some(o) = o else { continue };
                c.linha([x(cb), y, z], [x(bb - cb), y, z], cor, 1.8, false, -1.0);
                for v in [cb, bb - cb] { c.linha([x(v), y, z], [x(v), y, z + sinal * n(o, "gancho")], cor, 1.8, false, -1.0); }
            }
            i += pula;
        }
        if let Some(o) = n4 {
            let passo = n(o, "s");
            let lg = |c: &mut Fund, v: f64, z: f64| { c.ponto([x(v), -t2 + cb, z], 1.8, CINZA, -1.0); c.linha([x(v), -t2 + cb, z], [x(v), t2 - cb, z], "rgba(203,213,225,0.55)", 1.1, false, -1.0); };
            let mut v = hb + 5.0;
            while v < h - cb { lg(&mut c, xv - fi - 0.4, v); v += passo; }
            v = cb + 2.0;
            while v < bb - cb { lg(&mut c, v, zs - fi - 0.4); if n3.is_some() { lg(&mut c, v, zi + fi + 0.4); } v += passo; }
        }
        if rot {
            let tx = |o: &Value| format!("{}: {} {} c/{}", s(o, "pos"), n(o, "n"), phi(n(o, "phi")), f(n(o, "s"), 0));
            c.rotulo([x(xv), t2, (h + hb) / 2.0], &tx(n1), c1, 60.0, 0.0);
            c.rotulo([x(bb - cb), t2, zs], &tx(n2), c2, 50.0, 0.0);
            if let Some(o) = n3 { c.rotulo([x(cb), t2, zi], &tx(o), c3, -50.0, 0.0); }
        }
    }
    let aviso = if !armado { " Sem armadura calculada." } else if ped.tem("arm") && pula > 1.0 { " Só parte das barras aparece, para o desenho continuar legível." } else { "" };
    c.k.acabar(format!("Trecho de {} m.{aviso}", f(t / 100.0, 2)))
}

// ---------- pintura ----------
/// Cor do CSS (#rgb, #rrggbb, #rrggbbaa, rgba() e hsl()) em RGBA.
fn cor(t: &str) -> [u8; 4] {
    if let Some(h) = t.strip_prefix('#') {
        let v = u32::from_str_radix(h, 16).unwrap_or(0);
        return if h.len() == 8 { v.to_be_bytes() } else { [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255] };
    }
    let v: Vec<f64> = t.split_once('(').map_or("", |x| x.1).trim_end_matches(')').split(',').map(|x| x.trim_end_matches('%').parse().unwrap_or(0.0)).collect();
    if v.len() < 3 { return [0, 0, 0, 255]; }
    if t.starts_with("hsl") {
        let (h, s, l) = (v[0] / 60.0, v[1] / 100.0, v[2] / 100.0);
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - (h % 2.0 - 1.0).abs());
        let q = match h as u32 { 0 => [c, x, 0.0], 1 => [x, c, 0.0], 2 => [0.0, c, x], 3 => [0.0, x, c], 4 => [x, 0.0, c], _ => [c, 0.0, x] };
        let k = q.map(|q| ((q + l - c / 2.0) * 255.0).round() as u8);
        return [k[0], k[1], k[2], 255];
    }
    [v[0] as u8, v[1] as u8, v[2] as u8, (v.get(3).copied().unwrap_or(1.0) * 255.0).round() as u8]
}

/// Fundo do quadro, o mesmo nos dois temas.
pub const FUNDO: u32 = 0x0f172a;

/// Pinta os traços num quadro de `larg` × `alt` pixels da janela, na escala da tela, com os cantos em `atras` (0xRRGGBB).
pub fn pintar(d: &Desenho, larg: f64, alt: f64, escala: f32, atras: u32) -> Option<crate::render::Imagem> {
    use tiny_skia::*;
    let (w, h) = ((larg as f32 * escala).round().max(1.0) as u32, (alt as f32 * escala).round().max(1.0) as u32);
    let mut pm = Pixmap::new(w, h)?;
    let solida = |c: [u8; 4]| { let mut p = Paint { anti_alias: true, ..Default::default() }; p.set_color_rgba8(c[0], c[1], c[2], c[3]); p };
    let rgb = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
    let a = rgb(atras);
    pm.fill(Color::from_rgba8(a[0], a[1], a[2], 255));
    let t = Transform::from_scale(escala, escala);
    pm.fill_path(&caixa(0.0, 0.0, larg as f32, alt as f32, 6.0)?, &solida(rgb(FUNDO)), FillRule::Winding, t, None);
    for q in &d.tracos {
        let caminho = match &q.forma {
            Forma::Linhas { pts, fecha } => {
                let mut c = PathBuilder::new();
                for (i, p) in pts.iter().enumerate() { if i == 0 { c.move_to(p[0] as f32, p[1] as f32) } else { c.line_to(p[0] as f32, p[1] as f32) } }
                if *fecha { c.close(); }
                c.finish()
            }
            Forma::Disco { c, r } => PathBuilder::from_circle(c[0] as f32, c[1] as f32, *r as f32),
            Forma::Caixa { x, y, w, h, r } => caixa(*x as f32, *y as f32, *w as f32, *h as f32, *r as f32),
            Forma::Texto { x, y, t, tam } => crate::fontes::contorno(t, *tam as f32, *x as f32, *y as f32),
        };
        let Some(caminho) = caminho else { continue };
        if let Some(c) = &q.enche { pm.fill_path(&caminho, &solida(cor(c)), FillRule::Winding, t, None); }
        if let Some((c, lw)) = &q.risca {
            let st = Stroke { width: *lw as f32, line_cap: LineCap::Round, dash: q.tracejado.and_then(|d| StrokeDash::new(vec![d[0] as f32, d[1] as f32], 0.0)), ..Default::default() };
            pm.stroke_path(&caminho, &solida(cor(c)), &st, t, None);
        }
    }
    Some(crate::render::Imagem { larg: w, alt: h, rgba: pm.take() })
}

fn caixa(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let mut c = tiny_skia::PathBuilder::new();
    if r <= 0.0 { return Some(tiny_skia::PathBuilder::from_rect(tiny_skia::Rect::from_xywh(x, y, w, h)?)); }
    let k = r * 0.447_715;
    c.move_to(x + r, y); c.line_to(x + w - r, y); c.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    c.line_to(x + w, y + h - r); c.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    c.line_to(x + r, y + h); c.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    c.line_to(x, y + r); c.cubic_to(x, y + k, x + k, y, x + r, y); c.close();
    c.finish()
}

#[test]
fn cores_do_css() {
    assert_eq!(cor("#22c55e33"), [0x22, 0xc5, 0x5e, 0x33]);
    assert_eq!(cor("#fbbf24"), [0xfb, 0xbf, 0x24, 255]);
    assert_eq!(cor("rgba(8,11,16,0.5)"), [8, 11, 16, 128]);
    assert_eq!(cor("hsl(0,85%,56%)"), [238, 47, 47, 255]);
}
