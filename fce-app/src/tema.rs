//! Aparência da janela: as cores claras e escuras, as preferências
//! e o que se pede ao Windows (tema do sistema, barra de título, Mica). Nada aqui depende da biblioteca da janela.
use std::cell::Cell;

/// Cores em 0xRRGGBB, já opacas.
#[derive(Clone, Copy)]
pub struct Paleta {
    pub fundo: u32, pub cartao: u32, pub controle: u32, pub sobre: u32, pub apertado: u32,
    pub tinta: u32, pub mudo: u32, pub linha: u32, pub linha_forte: u32,
    pub acento: u32, pub acento_forte: u32, pub acento_tinta: u32, pub acento_fundo: u32,
}

pub const CLARO: Paleta = Paleta {
    fundo: 0xf3f5f7, cartao: 0xffffff, controle: 0xffffff, sobre: 0xf4f7fa, apertado: 0xe8edf3,
    tinta: 0x171c21, mudo: 0x5e6265, linha: 0xdde1e6, linha_forte: 0x9aa2ab,
    acento: 0x059669, acento_forte: 0x047857, acento_tinta: 0xffffff, acento_fundo: 0xdcf1e9,
};
pub const ESCURO: Paleta = Paleta {
    fundo: 0x1b1e22, cartao: 0x141619, controle: 0x141619, sobre: 0x24282e, apertado: 0x2b3038,
    tinta: 0xeef1f4, mudo: 0xb1b4b8, linha: 0x3c424a, linha_forte: 0x747b84,
    acento: 0x10b981, acento_forte: 0x34d399, acento_tinta: 0x042419, acento_fundo: 0x1c3f38,
};

thread_local! { static ATUAL: Cell<(bool, Option<[u32; 7]>)> = const { Cell::new((false, None)) }; }
pub fn escuro() -> bool { ATUAL.get().0 }
/// `tons`: os da cor do Windows; sem eles, o verde do FCE.
pub fn definir(escuro: bool, tons: Option<[u32; 7]>) { ATUAL.set((escuro, tons)); }
pub fn tons() -> Option<[u32; 7]> { ATUAL.get().1 }
pub fn paleta() -> Paleta {
    let (escuro, tons) = ATUAL.get();
    let p = if escuro { ESCURO } else { CLARO };
    match tons { Some(t) => com_destaque(p, t, escuro), None => p }
}

fn luminancia(c: u32) -> f64 {
    let l = |v: u32| { let x = (v & 255) as f64 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
    0.2126 * l(c >> 16) + 0.7152 * l(c >> 8) + 0.0722 * l(c)
}
fn contraste(a: u32, b: u32) -> f64 { let (a, b) = (luminancia(a), luminancia(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
/// `k` de `a` e o resto de `b`.
fn mistura(a: u32, b: u32, k: f64) -> u32 { [16, 8, 0].iter().fold(0, |s, d| s << 8 | ((a >> d & 255) as f64 * k + (b >> d & 255) as f64 * (1.0 - k)).round() as u32) }

/// Troca o destaque da paleta pelos tons do Windows, como o Fluent: no claro, um tom abaixo da cor escolhida; no escuro, dois acima.
fn com_destaque(p: Paleta, t: [u32; 7], escuro: bool) -> Paleta {
    let (alvo, ponta) = if escuro { (t[1], 0xffffff) } else { (t[4], 0) };
    let fundo = |c: u32| mistura(c, p.cartao, if escuro { 0.22 } else { 0.14 });
    // cor clara demais (ou escura demais) para ler: aproxima da tinta até o contraste de texto
    let forte = (0..=10).map(|i| mistura(ponta, alvo, i as f64 / 10.0)).find(|c| contraste(*c, fundo(*c)) >= 4.5).unwrap_or(p.tinta);
    Paleta { acento: mistura(forte, p.cartao, 0.88), acento_forte: forte, acento_tinta: if contraste(forte, 0xffffff) >= contraste(forte, 0) { 0xffffff } else { 0 }, acento_fundo: fundo(forte), ..p }
}

/// Dá transparência ao fundo da janela para o Mica aparecer (BGRA). Dentro dos cartões tudo é opaco; fora, cada cor vira a de
/// maior transparência que, sobre `fundo`, daria a mesma cor: texto e botões ficam como estavam e o fundo some.
/// O desenho pode ser parcial: o que já passou por aqui fora dos cartões tem alfa de 1 a 254, e o que acabou de ser pintado, 0 ou 255.
pub fn vidro(px: &mut [u8], larg: i32, cartoes: &[[i32; 4]], raio: f32, fundo: u32) {
    let b = [fundo & 255, fundo >> 8 & 255, fundo >> 16 & 255].map(|v| v as f32);
    let cru = [b[0] as u8, b[1] as u8, b[2] as u8];
    let r = raio.ceil() as i32;
    let grava = |p: &mut [u8], a: f32| {
        let alfa = (a * 255.0).round().clamp(1.0, 254.0);
        for i in 0..3 { p[i] = (p[i] as f32 - (1.0 - a) * b[i]).round().clamp(0.0, alfa) as u8; }
        p[3] = alfa as u8;
    };
    for (y, linha) in px.chunks_exact_mut(larg as usize * 4).enumerate() {
        let y = y as i32;
        let mut x = 0;
        while x < larg {
            let p = &mut linha[x as usize * 4..];
            if let Some([cx, cy, cw, ch]) = cartoes.iter().find(|c| x >= c[0] && x < c[0] + c[2] && y >= c[1] && y < c[1] + c[3]) {
                let (dx, dy) = ((x - cx).min(cx + cw - 1 - x), (y - cy).min(cy + ch - 1 - y));
                if dx >= r || dy >= r {
                    // miolo do cartão: até a borda direita, ou até o canto dela
                    let fim = if dy >= r { cx + cw } else { cx + cw - r }.clamp(x + 1, larg);
                    for q in p[..(fim - x) as usize * 4].chunks_exact_mut(4) { q[3] = 255; }
                    x = fim;
                    continue;
                }
                // canto: a parte coberta pelo arco
                let d = ((raio - dx as f32 - 0.5).powi(2) + (raio - dy as f32 - 0.5).powi(2)).sqrt();
                if p[3] == 0 || p[3] == 255 { grava(p, (raio + 0.5 - d).clamp(0.0, 1.0)); }
            } else if p[3] == 0 || p[3] == 255 {
                if p[..3] == cru { p[..4].copy_from_slice(&[0, 0, 0, 1]); } else {
                    let a = (0..3).map(|i| { let c = p[i] as f32; if c > b[i] { (c - b[i]) / (255.0 - b[i]) } else if c < b[i] { (b[i] - c) / b[i] } else { 0.0 } }).fold(0.0, f32::max);
                    grava(p, a);
                }
            }
            x += 1;
        }
    }
}

/// Cores do resultado (sempre composto no claro, que é o que se salva em arquivo) e as do tema escuro.
const TROCAS: &[(u32, u32)] = &[
    (0xffffff, 0x141619), (0xe8edf3, 0x23272d), (0xf3f5f7, 0x1b1e22), (0xe2e7ec, 0x2b3038), (0xc77700, 0xf5b942), (0x171c21, 0xeef1f4), (0x5e6265, 0xb1b4b8), (0xdfe1e3, 0x363b42), (0xc9ced3, 0x4a5059),
    (0x059669, 0x10b981), (0x047857, 0x34d399), (0xd5f0e6, 0x1c3f38), (0xdcf1e9, 0x1c3f38), (0x0d7a5f, 0x34d399),
    (0xfbeacb, 0x443a26), (0x94560a, 0xf5b942), (0xfde7e9, 0x463036), (0xc42b1c, 0xff99a4), (0xdce8f5, 0x24384e), (0x1a5c9c, 0x7db8f0),
];

/// Cor para o fundo escuro: a da tabela ou, nas outras, o mesmo matiz com a claridade invertida.
fn cor_escura(c: u32) -> u32 {
    if let Some(t) = TROCAS.iter().find(|t| t.0 == c) { return t.1; }
    let v = [(c >> 16) & 255, (c >> 8) & 255, c & 255].map(|x| x as f64 / 255.0);
    let (mx, mn) = (v[0].max(v[1]).max(v[2]), v[0].min(v[1]).min(v[2]));
    let l = (mx + mn) / 2.0;
    let novo = 0.95 - 0.82 * l;
    // desloca e comprime em torno da nova claridade, sem sair da faixa
    let folga = |l: f64| if l < 0.5 { 2.0 * l } else { 2.0 - 2.0 * l };
    let k = if folga(l) > 1e-6 { folga(novo) / folga(l) } else { 0.0 };
    v.iter().fold(0, |a, x| (a << 8) | ((novo + (x - l) * k).clamp(0.0, 1.0) * 255.0).round() as u32)
}

/// O SVG do resultado com as cores do tema escuro: troca toda cor escrita como `#rrggbb` ou `#rgb`.
pub fn escurecer(svg: &str) -> String {
    let mut s = String::with_capacity(svg.len());
    let mut resto = svg;
    while let Some(i) = resto.find('#') {
        s.push_str(&resto[..i]);
        let d = &resto[i + 1..];
        let n = d.bytes().take_while(|b| b.is_ascii_hexdigit()).count();
        // "&#123;" é um caractere e "url(#abc)" uma referência: só vale cor depois de aspas ou de dois-pontos
        let antes = resto[..i].bytes().last();
        let c = match (antes, n) {
            (Some(b'"' | b'\'' | b':'), 6) => u32::from_str_radix(&d[..6], 16).ok(),
            (Some(b'"' | b'\'' | b':'), 3) => u32::from_str_radix(&d[..3], 16).ok().map(|x| ((x >> 8) * 17) << 16 | ((x >> 4 & 15) * 17) << 8 | (x & 15) * 17),
            _ => None,
        };
        match c {
            Some(c) => { s.push_str(&format!("#{:06x}", cor_escura(c))); resto = &d[n..]; }
            None => { s.push('#'); resto = d; }
        }
    }
    s + resto
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tema { Sistema, Claro, Escuro }

/// Preferências da aparência, num arquivo ao lado do programa (o pacote não grava nada em outro lugar do computador).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Preferencias {
    pub tema: Tema,
    /// `None`: ninguém escolheu; vale o padrão do computador.
    pub mica: Option<bool>,
    /// Destaque verde do FCE em vez da cor do Windows.
    pub verde: bool,
}

fn arquivo() -> Option<std::path::PathBuf> { std::env::current_exe().ok().map(|p| p.with_file_name("fce-janela.json")) }

impl Preferencias {
    pub fn de_json(t: &str) -> Preferencias {
        let j: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
        Preferencias { tema: match j["tema"].as_str() { Some("claro") => Tema::Claro, Some("escuro") => Tema::Escuro, _ => Tema::Sistema }, mica: j["mica"].as_bool(), verde: j["destaque"].as_str() == Some("verde") }
    }
    pub fn para_json(self) -> String {
        serde_json::json!({ "tema": match self.tema { Tema::Claro => "claro", Tema::Escuro => "escuro", Tema::Sistema => "sistema" }, "mica": self.mica, "destaque": if self.verde { "verde" } else { "windows" } }).to_string()
    }
    pub fn ler() -> Preferencias { Preferencias::de_json(&arquivo().and_then(|a| std::fs::read_to_string(a).ok()).unwrap_or_default()) }
    /// Numa pasta sem permissão de escrita, a escolha vale só até fechar.
    pub fn gravar(self) -> bool { arquivo().is_some_and(|a| std::fs::write(a, self.para_json()).is_ok()) }
    pub fn escuro(self) -> bool { match self.tema { Tema::Claro => false, Tema::Escuro => true, Tema::Sistema => sistema_escuro() } }
    pub fn tons(self) -> Option<[u32; 7]> { if self.verde { None } else { tons_do_sistema() } }
    /// Sem escolha, o Mica fica desligado em computador com até 6 GB ou 2 núcleos.
    pub fn quer_mica(self) -> bool {
        self.mica.unwrap_or_else(|| crate::medir::memoria_total().is_none_or(|m| m > 6200.0) && std::thread::available_parallelism().map_or(1, |n| n.get()) > 2)
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(h: isize, sub: *const u16, nome: *const u16, flags: u32, tipo: *mut u32, dado: *mut c_void, tam: *mut u32) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(h: *mut c_void, atributo: u32, valor: *const c_void, tam: u32) -> i32;
        fn DwmExtendFrameIntoClientArea(h: *mut c_void, m: *const [i32; 4]) -> i32;
    }
    /// BITMAPINFO com uma cor na tabela (não usada em 32 bits).
    #[repr(C)]
    struct Cabecalho { tam: u32, larg: i32, alt: i32, planos: u16, bits: u16, compr: u32, bytes: u32, ppx: i32, ppy: i32, usadas: u32, import: u32, cores: [u32; 1] }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(h: *mut c_void) -> *mut c_void;
        fn CreateDIBSection(h: *mut c_void, b: *const Cabecalho, uso: u32, bits: *mut *mut c_void, sec: *mut c_void, desl: u32) -> *mut c_void;
        fn SelectObject(h: *mut c_void, o: *mut c_void) -> *mut c_void;
        fn BitBlt(d: *mut c_void, x: i32, y: i32, w: i32, h: i32, o: *mut c_void, ox: i32, oy: i32, op: u32) -> i32;
        fn GdiFlush() -> i32;
        fn DeleteDC(h: *mut c_void) -> i32;
        fn DeleteObject(h: *mut c_void) -> i32;
    }

    /// O usuário escolheu o modo escuro para os aplicativos do Windows?
    pub fn sistema_escuro() -> bool {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (sub, nome) = (w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w("AppsUseLightTheme"));
        let (mut v, mut tam) = (1u32, 4u32);
        // SAFETY: textos terminados em zero; o destino tem os 4 bytes pedidos (só REG_DWORD). A chave é HKEY_CURRENT_USER.
        let r = unsafe { RegGetValueW(0x8000_0001u32 as i32 as isize, sub.as_ptr(), nome.as_ptr(), 0x10, std::ptr::null_mut(), &mut v as *mut u32 as *mut c_void, &mut tam) };
        r == 0 && v == 0
    }

    fn atributo(h: *mut c_void, a: u32, v: u32) -> bool {
        // SAFETY: `h` é a janela do programa; os atributos usados aqui têm 4 bytes, e os que o Windows não conhece só devolvem erro.
        unsafe { DwmSetWindowAttribute(h, a, &v as *const u32 as *const c_void, 4) >= 0 }
    }

    /// Barra de título no tema e, se pedido e possível, Mica na janela inteira. Devolve se o Mica ficou ligado.
    pub fn vestir(h: *mut c_void, escuro: bool, mica: bool, fundo: u32) -> bool {
        // 20: barra escura (nas primeiras versões do Windows 10 era 19)
        if !atributo(h, 20, escuro as u32) { atributo(h, 19, escuro as u32); }
        // 38: material de fundo (Windows 11 22H2 em diante): 2 = Mica, 1 = nenhum
        let ligou = atributo(h, 38, if mica { 2 } else { 1 }) && mica;
        // 35: cor da barra de título: nenhuma (deixa o Mica aparecer) ou a do fundo da janela
        atributo(h, 35, if ligou { 0xffff_fffe } else { (fundo & 0xff) << 16 | (fundo & 0xff00) | fundo >> 16 });
        // margens negativas: a janela toda; onde houver cor opaca (os cartões) o Mica não aparece
        let m = [if ligou { -1 } else { 0 }; 4];
        // SAFETY: a estrutura MARGINS são quatro inteiros.
        let estendeu = unsafe { DwmExtendFrameIntoClientArea(h, &m) } >= 0;
        ligou && estendeu
    }

    /// Passa o que a janela acabou de desenhar (sem transparência: o GDI não a grava) para a forma que deixa o Mica aparecer.
    pub fn passar_vidro(dc: *mut c_void, w: i32, h: i32, cartoes: &[[i32; 4]], raio: f32, fundo: u32) {
        if w <= 0 || h <= 0 { return; }
        let b = Cabecalho { tam: 40, larg: w, alt: -h, planos: 1, bits: 32, compr: 0, bytes: 0, ppx: 0, ppy: 0, usadas: 0, import: 0, cores: [0] };
        let mut bits: *mut c_void = std::ptr::null_mut();
        // SAFETY: a seção criada tem w × h × 4 bytes e só se mexe dentro disso; os objetos são desfeitos no fim.
        unsafe {
            let mem = CreateCompatibleDC(dc);
            if mem.is_null() { return; }
            let bmp = CreateDIBSection(dc, &b, 0, &mut bits, std::ptr::null_mut(), 0);
            if !bmp.is_null() && !bits.is_null() {
                let velho = SelectObject(mem, bmp);
                if BitBlt(mem, 0, 0, w, h, dc, 0, 0, 0x00cc_0020) != 0 {
                    GdiFlush();
                    super::vidro(std::slice::from_raw_parts_mut(bits as *mut u8, w as usize * h as usize * 4), w, cartoes, raio, fundo);
                    BitBlt(dc, 0, 0, w, h, mem, 0, 0, 0x00cc_0020);
                }
                SelectObject(mem, velho);
                DeleteObject(bmp);
            }
            DeleteDC(mem);
        }
    }

    /// Tons da cor de destaque do Windows, do mais claro ao mais escuro (o 4º é a cor escolhida em Personalização > Cores).
    pub fn tons_do_sistema() -> Option<[u32; 7]> {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (sub, nome) = (w("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent"), w("AccentPalette"));
        let (mut v, mut tam) = ([0u8; 32], 32u32);
        // SAFETY: textos terminados em zero; o destino tem os 32 bytes informados (só REG_BINARY).
        let r = unsafe { RegGetValueW(0x8000_0001u32 as i32 as isize, sub.as_ptr(), nome.as_ptr(), 0x8, std::ptr::null_mut(), v.as_mut_ptr() as *mut c_void, &mut tam) };
        (r == 0 && tam >= 28).then(|| std::array::from_fn(|i| (v[4 * i] as u32) << 16 | (v[4 * i + 1] as u32) << 8 | v[4 * i + 2] as u32))
    }
}
#[cfg(windows)]
pub use win::{passar_vidro, sistema_escuro, tons_do_sistema, vestir};
#[cfg(not(windows))]
pub fn sistema_escuro() -> bool { false }
#[cfg(not(windows))]
pub fn tons_do_sistema() -> Option<[u32; 7]> { None }

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cores_do_escuro() {
        assert_eq!(escurecer("<a fill=\"#ffffff\" stroke=\"#fff\"/><b style=\"fill:#171c21\"/>"), "<a fill=\"#141619\" stroke=\"#141619\"/><b style=\"fill:#eef1f4\"/>");
        // entidade, referência e texto comum ficam como estão
        assert_eq!(escurecer("&#8804; url(#abcdef) P#123"), "&#8804; url(#abcdef) P#123");
        // cor fora da tabela: a escura vira clara e o contrário, no mesmo matiz
        let c = cor_escura(0x203040);
        assert!((c & 255) > 180 && (c & 255) >= (c >> 16));
        assert!((cor_escura(0xf0f0ff) >> 16) < 80);
    }

    #[test]
    fn preferencias_vao_e_voltam() {
        for p in [Preferencias { tema: Tema::Escuro, mica: Some(false), verde: true }, Preferencias { tema: Tema::Sistema, mica: None, verde: false }] { assert_eq!(Preferencias::de_json(&p.para_json()), p); }
        assert_eq!(Preferencias::de_json("estragado"), Preferencias { tema: Tema::Sistema, mica: None, verde: false });
    }

    #[test]
    fn destaque_do_windows_da_para_ler() {
        // azul de fábrica, amarelo (claro demais) e preto (escuro demais)
        for t in [[0x99ebff, 0x4cc2ff, 0x0091f8, 0x0078d4, 0x0067c0, 0x003e92, 0x001a68], [0xfff2a0, 0xffe94d, 0xffdf10, 0xffb900, 0xe0a200, 0xa87900, 0x6b4d00], [0x606060, 0x404040, 0x202020, 0, 0, 0, 0]] {
            for escuro in [false, true] {
                let p = com_destaque(if escuro { ESCURO } else { CLARO }, t, escuro);
                assert!(contraste(p.acento_forte, p.acento_fundo) >= 4.5 && contraste(p.acento_forte, p.cartao) >= 4.5 && contraste(p.acento_tinta, p.acento_forte) >= 4.5, "{:06x}", p.acento_forte);
            }
        }
    }

    /// Sobre a cor de fundo, o resultado é o desenho original; passar de novo não muda nada.
    #[test]
    fn vidro_conserva_o_desenho() {
        for p in [CLARO, ESCURO] {
            let (w, h) = (40i32, 30i32);
            let cor = |x: i32, y: i32| if (10..30).contains(&x) && (8..26).contains(&y) { p.cartao } else { [p.fundo, p.tinta, p.acento, p.controle][(x + 3 * y) as usize % 4] };
            let mut px: Vec<u8> = (0..w * h).flat_map(|i| { let c = cor(i % w, i / w); [c as u8, (c >> 8) as u8, (c >> 16) as u8, 0] }).collect();
            vidro(&mut px, w, &[[10, 8, 20, 18]], 5.0, p.fundo);
            for (i, q) in px.chunks_exact(4).enumerate() {
                let (x, y) = (i as i32 % w, i as i32 / w);
                let volta = (0..3).fold(0, |s, k| s << 8 | (q[2 - k] as f64 + (255 - q[3]) as f64 / 255.0 * (p.fundo >> (16 - 8 * k) & 255) as f64).round() as u32);
                let canto = (10..15).contains(&x.min(39 - x)) && (y < 13 || y > 20) && (8..26).contains(&y);
                if !canto { for d in [16, 8, 0] { assert!((volta >> d & 255).abs_diff(cor(x, y) >> d & 255) <= 2, "{x},{y}: {volta:06x} {:06x}", cor(x, y)); } }
                if (15..25).contains(&x) && (8..26).contains(&y) { assert_eq!(q[3], 255); }
                if cor(x, y) == p.fundo { assert_eq!(q, [0, 0, 0, 1]); }
            }
            let antes = px.clone();
            vidro(&mut px, w, &[[10, 8, 20, 18]], 5.0, p.fundo);
            assert!(antes == px);
        }
    }
}
