//! SVG para imagem (CPU, sem placa de vídeo): é o que a janela mostra e o que "salvar imagem" grava.
use crate::fontes::fontes;
use std::sync::OnceLock;

pub struct Imagem {
    pub larg: u32,
    pub alt: u32,
    /// RGBA, 8 bits por canal, linha a linha. O fundo do documento é opaco, então não há alfa a pré-multiplicar.
    pub rgba: Vec<u8>,
}

impl Imagem {
    /// O arquivo PNG. Só é feito ao salvar: compactar a cada tecla digitada atrasaria a janela.
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let tam = tiny_skia::IntSize::from_wh(self.larg, self.alt).ok_or("imagem vazia")?;
        tiny_skia::Pixmap::from_vec(self.rgba.clone(), tam).ok_or("imagem inválida")?.encode_png().map_err(|e| e.to_string())
    }
}

fn resolvedor() -> &'static usvg::FontdbResolver {
    static R: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    R.get_or_init(|| { let db = fontes().db.clone(); usvg::FontdbResolver::new(move || db) })
}

/// Desenha o SVG na escala dada (1.0 = tamanho do SVG).
pub fn svg_para_imagem(svg: &str, escala: f32) -> Result<Imagem, String> {
    let opt = usvg::Options::default();
    let res = resolvedor();
    let resolvers = usvg::Resolvers { font: res, ..Default::default() };
    let arvore = usvg::Tree::from_str(svg, &opt, &resolvers).map_err(|e| format!("SVG inválido: {e}"))?;
    let tam = arvore.size();
    let (w, h) = ((tam.width() * escala).ceil().max(1.0) as u32, (tam.height() * escala).ceil().max(1.0) as u32);
    let mut pm = tiny_skia::Pixmap::new(w, h).ok_or("imagem grande demais")?;
    resvg::render(&arvore, tiny_skia::Transform::from_scale(escala, escala), &mut pm.as_mut());
    Ok(Imagem { larg: w, alt: h, rgba: pm.take() })
}
