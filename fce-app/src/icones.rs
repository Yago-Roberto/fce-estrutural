//! Ícones da janela, em SVG (`rust/fce-app/icones`). Os dos módulos são deste projeto; os outros vêm do Fluent System Icons
//! da Microsoft, sob licença MIT (ver THIRD_PARTY_NOTICES.md).

macro_rules! icones { ($($nome:literal),*) => { const TODOS: &[(&str, &str)] = &[$(($nome, include_str!(concat!("../icones/", $nome, ".svg")))),*]; } }
icones!("vigas", "lajes", "pilares", "fundacoes", "empuxo", "projeto", "dicionario", "arquivo", "exportar", "calculadora", "ajustes", "mais", "apagar", "colar", "ajuda", "abaixo", "adiante", "ok", "atencao", "nao");

/// O ícone do grupo de módulos.
pub fn do_grupo(grupo: &str) -> &'static str {
    match grupo { "Vigas" => "vigas", "Lajes" => "lajes", "Pilares" => "pilares", "Fundações" => "fundacoes", "Empuxo" => "empuxo", "Projeto" => "projeto", "Dicionário" => "dicionario", _ => "ajustes" }
}

/// O ícone como parte de outro SVG, no quadrado de lado `t` com canto em (x, y). `cor` vale para os de uma cor só.
pub fn em(nome: &str, x: f64, y: f64, t: f64, cor: &str) -> String {
    let Some((_, s)) = TODOS.iter().find(|i| i.0 == nome) else { return String::new() };
    s.trim_end().replacen("<svg xmlns=\"http://www.w3.org/2000/svg\"", &format!("<svg x=\"{x:.1}\" y=\"{y:.1}\" width=\"{t}\" height=\"{t}\" fill=\"{cor}\""), 1)
}

/// O ícone sozinho, com fundo transparente.
pub fn solto(nome: &str, t: f64, cor: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{t}\" height=\"{t}\" viewBox=\"0 0 {t} {t}\">{}</svg>", em(nome, 0.0, 0.0, t, cor))
}

#[test]
fn icones_desenham() {
    for (nome, _) in TODOS {
        let i = crate::render::svg_para_imagem(&solto(nome, 48.0, "#000000"), 1.0).unwrap();
        let cheios = i.rgba.chunks_exact(4).filter(|p| p[3] > 128).count();
        assert!((60..48 * 48).contains(&cheios), "{nome}: {cheios}");
    }
}
