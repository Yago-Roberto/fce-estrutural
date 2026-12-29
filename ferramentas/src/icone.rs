//! `fce-app/icone.res`, o recurso que o ligador do Windows põe nos .exe (ver fce-app/build.rs). Parte de `logo.png` e, abaixo de 32
//! pontos, de `logo-pequeno.png`, sem as barras. Tamanhos de 16 a 64 em bitmap e 128 em PNG.
use crate::{ler, raiz, Res};

struct Imagem { n: usize, px: Vec<[f64; 4]> }

fn abrir(png: &[u8]) -> Res<Imagem> {
    let p = tiny_skia::Pixmap::decode_png(png).map_err(|e| e.to_string())?;
    if p.width() != p.height() { return Err("o logo deve ser quadrado".into()); }
    Ok(Imagem { n: p.width() as usize, px: p.pixels().iter().map(|c| [c.red(), c.green(), c.blue(), c.alpha()].map(f64::from)).collect() })
}

/// Redução por média de área; as cores vêm multiplicadas pela opacidade e saem sem ela.
fn reduzir(o: &Imagem, n: usize) -> Vec<[u8; 4]> {
    let k = o.n as f64 / n as f64;
    let faixa = |i: usize| { let (a, b) = (i as f64 * k, (i + 1) as f64 * k); (a.floor() as usize..b.ceil() as usize).map(move |u| (u, b.min(u as f64 + 1.0) - a.max(u as f64))) };
    let mut px = Vec::with_capacity(n * n);
    for y in 0..n { for x in 0..n {
        let mut s = [0.0; 4];
        for (v, pv) in faixa(y) { for (u, pu) in faixa(x) { for c in 0..4 { s[c] += o.px[v * o.n + u][c] * pu * pv; } } }
        let cor = |c: usize| if s[3] > 0.0 { (s[c] / s[3] * 255.0).round().min(255.0) as u8 } else { 0 };
        px.push([cor(0), cor(1), cor(2), (s[3] / (k * k)).round() as u8]);
    } }
    px
}

/// BITMAPINFOHEADER com o dobro da altura, cores BGRA de baixo para cima e máscara de 1 bit.
fn bitmap(px: &[[u8; 4]], n: usize) -> Vec<u8> {
    let lm = n.div_ceil(32) * 4;
    let mut b = Vec::new();
    for v in [40, n as u32, 2 * n as u32, 1 | 32 << 16, 0, (n * n * 4 + lm * n) as u32, 0, 0, 0, 0] { b.extend(v.to_le_bytes()); }
    let linhas = || px.chunks_exact(n).rev();
    for p in linhas().flatten() { b.extend([p[2], p[1], p[0], p[3]]); }
    for l in linhas() {
        let mut m = vec![0u8; lm];
        for (x, p) in l.iter().enumerate() { if p[3] == 0 { m[x / 8] |= 128 >> (x % 8); } }
        b.extend(m);
    }
    b
}

fn item(tipo: u16, nome: u16, marcas: u16, dados: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [dados.len() as u32, 32] { b.extend(v.to_le_bytes()); }
    for v in [0xFFFF, tipo, 0xFFFF, nome, 0, 0, marcas, 0, 0, 0, 0, 0] { b.extend(v.to_le_bytes()); }
    b.extend(dados);
    b.resize(b.len().next_multiple_of(4), 0);
    b
}

pub fn recurso() -> Res<Vec<u8>> {
    let pasta = raiz().join("fce-app/logo");
    let png = ler(&pasta.join("logo.png"))?;
    let (logo, menor) = (abrir(&png)?, abrir(&ler(&pasta.join("logo-pequeno.png"))?)?);
    let mut imgs: Vec<(usize, Vec<u8>)> = [16, 24, 32, 48, 64].iter().map(|&n| (n, bitmap(&reduzir(if n < 32 { &menor } else { &logo }, n), n))).collect();
    imgs.push((logo.n, png));
    let mut grupo: Vec<u8> = [0u16, 1, imgs.len() as u16].iter().flat_map(|v| v.to_le_bytes()).collect();
    for (k, (n, d)) in imgs.iter().enumerate() {
        grupo.extend([*n as u8, *n as u8, 0, 0, 1, 0, 32, 0]);
        grupo.extend((d.len() as u32).to_le_bytes());
        grupo.extend((k as u16 + 1).to_le_bytes());
    }
    let mut r = item(0, 0, 0, &[]);
    for (k, (_, d)) in imgs.iter().enumerate() { r.extend(item(3, k as u16 + 1, 0x1010, d)); }
    r.extend(item(14, 1, 0x1030, &grupo));
    Ok(r)
}
