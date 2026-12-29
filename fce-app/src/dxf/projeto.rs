//! DXF do conjunto: junta num desenho só os desenhos soltos (em cm real) de cada módulo, um ao lado do outro, uma fileira por tipo de
//! elemento, com o nome por cima. Não redesenha nada: copia linhas, círculos e textos com outra origem.
use super::{c3, camada, tam, unicode, Arquivo, Caixa, Camada, Escrita, Par};
use fce_core::js::{jmax, jmin};

type Reg = Vec<Par>;
struct Ent { tipo: String, d: Reg }
#[derive(Default)]
struct Lido { camadas: Vec<Reg>, tipos: Vec<Reg>, ents: Vec<Ent> }

fn ler(txt: &str) -> Lido {
    let linhas: Vec<&str> = txt.split('\n').map(|x| x.strip_suffix('\r').unwrap_or(x)).collect();
    let p: Vec<(&str, &str)> = linhas.chunks_exact(2).map(|x| (x[0].trim(), x[1])).collect();
    let (mut sec, mut tab, mut d) = ("", "", Lido::default());
    // onde caem os pares do registro aberto: 1 camada, 2 tipo de linha, 3 entidade
    let mut alvo = 0;
    for (i, &(c, v)) in p.iter().enumerate() {
        if c == "0" {
            alvo = 0;
            let prox = p.get(i + 1).map_or("", |x| x.1);
            match v {
                "SECTION" => { sec = prox; continue; }
                "ENDSEC" => { sec = ""; continue; }
                _ => {}
            }
            if sec == "TABLES" {
                if v == "TABLE" { tab = prox; }
                else if v == "LAYER" && tab == "LAYER" { d.camadas.push(vec![]); alvo = 1; }
                else if v == "LTYPE" && tab == "LTYPE" { d.tipos.push(vec![]); alvo = 2; }
            }
            if sec == "ENTITIES" { d.ents.push(Ent { tipo: v.into(), d: vec![] }); alvo = 3; }
            continue;
        }
        let q = (c.to_string(), v.to_string());
        match alvo { 1 => d.camadas.last_mut().unwrap().push(q), 2 => d.tipos.last_mut().unwrap().push(q), 3 => d.ents.last_mut().unwrap().d.push(q), _ => {} }
    }
    d
}
fn de<'a>(r: &'a [Par], c: &str) -> Option<&'a str> { r.iter().find(|x| x.0 == c).map(|x| x.1.as_str()) }
fn num(r: &[Par], c: &str) -> f64 { de(r, c).and_then(|x| x.trim().parse().ok()).unwrap_or(f64::NAN) }
fn ou0(v: f64) -> f64 { if v.is_nan() { 0.0 } else { v } }

fn caixa(ents: &[Ent]) -> Caixa {
    let mut q = Caixa::vazia();
    for e in ents {
        let mut p = |x: f64, y: f64| if x.is_finite() && y.is_finite() { q.ponto(x, y) };
        let (x, y, h) = (num(&e.d, "10"), num(&e.d, "20"), ou0(num(&e.d, "40")));
        if e.tipo == "CIRCLE" { p(x - h, y - h); p(x + h, y + h); continue; }
        p(x, y);
        if e.tipo == "LINE" { p(num(&e.d, "11"), num(&e.d, "21")); }
        if e.tipo == "MTEXT" {
            let w41 = ou0(num(&e.d, "41"));
            let w = if w41 != 0.0 { w41 } else { tam(de(&e.d, "1").unwrap_or("")) * 0.6 * h };
            if ou0(num(&e.d, "50")).abs() > 45.0 { p(x, y + w) } else { p(x + w, y - h) }
        }
    }
    q
}

struct Desenho { grupo: String, nome: String, ents: Vec<Ent>, b: Caixa, dx: f64, dy: f64, tx: f64, ty: f64, ht: f64 }

/// `itens`: grupo, nome e o DXF solto de cada elemento. As camadas de todos entram; vale a primeira que define a cor de uma camada.
pub fn juntar(itens: &[(String, String, String)]) -> String {
    let mut camadas: Vec<Camada> = vec![camada("TITULO", 7, "Continuous")];
    let (mut tipos, mut desenhos): (Vec<Reg>, Vec<Desenho>) = (vec![], vec![]);
    for (grupo, nome, txt) in itens {
        let d = ler(txt); let q = caixa(&d.ents);
        if !q.x0.is_finite() { continue; }
        for t in d.tipos {
            let k = de(&t, "2").unwrap_or("").to_uppercase();
            if ["BYLAYER", "BYBLOCK", "CONTINUOUS"].contains(&k.as_str()) || tipos.iter().any(|x| de(x, "2").unwrap_or("").to_uppercase() == k) { continue; }
            tipos.push(t);
        }
        for c in &d.camadas {
            let nome = de(c, "2").unwrap_or("");
            if nome == "0" || camadas.iter().any(|x| x[0] == nome) { continue; }
            camadas.push([nome.into(), de(c, "62").unwrap_or("7").into(), de(c, "6").unwrap_or("Continuous").into()]);
        }
        desenhos.push(Desenho { grupo: grupo.clone(), nome: nome.clone(), ents: d.ents, b: q, dx: 0.0, dy: 0.0, tx: 0.0, ty: 0.0, ht: 0.0 });
    }
    // uma fileira por grupo, na ordem em que os grupos aparecem; o topo dos desenhos da fileira fica alinhado
    let mut grupos: Vec<String> = vec![];
    for d in &desenhos { if !grupos.contains(&d.grupo) { grupos.push(d.grupo.clone()); } }
    let mut y = 0.0;
    for g in &grupos {
        let alt = desenhos.iter().filter(|d| d.grupo == *g).fold(0.0, |a, d| jmax(a, d.b.y1 - d.b.y0));
        let ht = jmax(12.0, jmin(40.0, alt * 0.03));
        let mut x = 0.0;
        for d in desenhos.iter_mut().filter(|d| d.grupo == *g) {
            d.dx = x - d.b.x0; d.dy = y - d.b.y1; d.tx = x; d.ty = y + 2.2 * ht; d.ht = ht;
            x += jmax(d.b.x1 - d.b.x0, tam(&d.nome) * 0.7 * ht) + jmax(100.0, 5.0 * ht);
        }
        y -= alt + jmax(200.0, 8.0 * ht);
    }
    let mut ext = Caixa { x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 };
    for d in &desenhos { ext.x1 = jmax(ext.x1, d.b.x1 + d.dx); ext.y0 = jmin(ext.y0, d.b.y0 + d.dy); ext.y1 = jmax(ext.y1, d.ty); }

    let mut o = Escrita::default();
    for d in &desenhos {
        o.ent("MTEXT", "TITULO", "AcDbMText");
        o.par(10, c3(d.tx)); o.par(20, c3(d.ty)); o.par(30, "0.0"); o.par(40, c3(d.ht)); o.par(41, "0.0"); o.par(71, "1"); o.par(72, "1");
        o.par(1, unicode(&d.nome.replace(['\\', '{', '}', ';', '\r', '\n'], " "))); o.par(7, "Standard");
        for e in &d.ents {
            o.par(0, e.tipo.as_str());
            for (c, v) in &e.d {
                let v = match c.as_str() { "10" | "11" => c3(v.parse().unwrap_or(f64::NAN) + d.dx), "20" | "21" => c3(v.parse().unwrap_or(f64::NAN) + d.dy), _ => v.clone() };
                o.0.push((c.clone(), v));
            }
        }
    }
    super::montar(&Arquivo { camadas: &camadas, ents: &o.0, ext: Some(ext), tipos: &tipos, ..Default::default() })
}
