//! Desenhos de escolha dos formulários, a disposição das estacas e os casos de vinculação
//! da laje.
use crate::formulario::Valores;

#[derive(Clone, Copy, Debug)]
pub enum Desenho {
    /// Número de estacas (0 = coordenadas livres) e formato.
    Estacas(u32, &'static str),
    /// Bordas engastadas: esquerda, direita, inferior e superior.
    Bordas([bool; 4]),
}

#[derive(Clone, Debug)]
pub struct Figura {
    pub rotulo: String,
    pub dica: String,
    pub desenho: Desenho,
    /// Campos do formulário que a escolha preenche.
    pub define: Vec<(&'static str, String)>,
}

pub struct Figuras {
    pub itens: Vec<Figura>,
    /// Os desenhos ficam no lugar do campo; senão, acima dele.
    pub substitui: bool,
}

/// Número de estacas (0 = livre), formato, nome curto e dica.
const ESTACAS: [(u32, &str, &str, &str); 11] = [
    (1, "", "1 estaca", "1 estaca"), (2, "", "2 estacas", "2 estacas"), (3, "tri", "3 triângulo", "3 estacas em triângulo"), (3, "linha", "3 em linha", "3 estacas em linha"),
    (4, "", "4 estacas", "4 estacas"), (5, "", "5 estacas", "5 estacas"), (6, "ret", "6 (2×3)", "6 estacas em 2 × 3"), (6, "hex", "6 hexágono", "6 estacas em hexágono"),
    (7, "", "7 estacas", "7 estacas"), (8, "", "8 estacas", "8 estacas"), (0, "", "Livre", "Coordenadas livres"),
];

const CASOS: [([bool; 4], &str); 6] = [
    ([false, false, false, false], "quatro bordas apoiadas"),
    ([false, true, false, false], "uma borda engastada"),
    ([false, true, false, true], "duas bordas adjacentes engastadas"),
    ([true, true, false, false], "duas bordas opostas engastadas"),
    ([true, true, false, true], "três bordas engastadas"),
    ([true, true, true, true], "quatro bordas engastadas"),
];
/// Os da flecha têm outro caso 3: só a borda de cima engastada.
const CASOS_FLECHA: [([bool; 4], &str); 6] = [
    CASOS[0], ([false, true, false, false], "engastada à direita"), ([false, false, false, true], "engastada em cima"),
    ([true, true, false, false], "engastada à esquerda e à direita"), ([true, true, false, true], "engastada à esquerda, à direita e em cima"), CASOS[5],
];

/// Os desenhos que acompanham um campo, se houver.
pub fn do_campo(modulo: &str, campo: &str) -> Option<Figuras> {
    match (modulo, campo) {
        ("blo", "modo") => Some(Figuras { substitui: true, itens: ESTACAS.iter().map(|(n, forma, rotulo, dica)| {
            let mut define = vec![("modo", if *n == 0 { "livre".into() } else { n.to_string() })];
            if !forma.is_empty() { define.push((if *n == 3 { "forma3" } else { "forma6" }, forma.to_string())); }
            Figura { rotulo: rotulo.to_string(), dica: dica.to_string(), desenho: Desenho::Estacas(*n, forma), define }
        }).collect() }),
        // já escolhidos no desenho
        ("blo", "forma3" | "forma6") => Some(Figuras { substitui: true, itens: vec![] }),
        ("laj", "sup") | ("lfl", "caso") => Some(Figuras { substitui: campo == "caso", itens: if campo == "caso" { &CASOS_FLECHA } else { &CASOS }.iter().enumerate().map(|(i, (b, t))| Figura {
            rotulo: format!("Caso {}", i + 1),
            dica: format!("Caso {}: {t}", i + 1),
            desenho: Desenho::Bordas(*b),
            define: if campo == "caso" { vec![("caso", (i + 1).to_string())] } else { crate::modulos::lajes::NOMES.iter().zip(b).map(|(n, e)| (*n, if *e { "E" } else { "A" }.to_string())).collect() },
        }).collect() }),
        _ => None,
    }
}

impl Figura {
    pub fn escolhida(&self, v: &Valores) -> bool { self.define.iter().all(|(id, x)| v.txt(id) == x) }

    /// SVG de 44 × 32, nas cores do tema claro.
    pub fn svg(&self) -> String {
        const T: &str = "#171c21";
        let mut s = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"44\" height=\"32\" viewBox=\"0 0 44 32\">");
        let mut circulo = |x: f64, y: f64, r: f64| s += &format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.1}\" fill=\"none\" stroke=\"{T}\" stroke-width=\"1.2\"/>");
        match self.desenho {
            Desenho::Estacas(0, _) => for (x, y) in [(12.0, 10.0), (31.0, 13.0), (19.0, 24.0)] { circulo(x, y, 4.0) },
            Desenho::Estacas(n, forma) => {
                let p = fce_core::blocos::gerarEstacas(n as f64, 1.0, 0.0, Some(forma).filter(|f| !f.is_empty()));
                let vao = |c: fn(&fce_core::blocos::Estaca) -> f64| p.iter().map(c).fold(f64::MIN, f64::max) - p.iter().map(c).fold(f64::MAX, f64::min);
                let k = if n == 1 { 1.0 } else { (30.0 / (vao(|q| q.x) + 0.55)).min(20.0 / (vao(|q| q.y) + 0.55)) };
                for q in &p { circulo(22.0 + q.x * k, 16.0 - q.y * k, if n == 1 { 6.0 } else { 0.27 * k }); }
                s += "<rect x=\"19\" y=\"13\" width=\"6\" height=\"6\" fill=\"#d5f0e6\" stroke=\"#059669\"/>";
            }
            Desenho::Bordas(b) => {
                s += "<rect x=\"9\" y=\"7\" width=\"26\" height=\"18\" fill=\"#d5f0e6\"/>";
                for (e, l) in b.iter().zip(["9 7V25", "35 7V25", "9 25H35", "9 7H35"]) { s += &format!("<path d=\"M{l}\" stroke=\"{T}\" stroke-width=\"{}\"/>", if *e { "4" } else { "1.2" }); }
            }
        }
        s + "</svg>"
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Cada desenho é um SVG válido, e escolher um deles preenche valores que o formulário aceita.
    #[test]
    fn desenhos_dos_formularios() {
        let mut vistos = 0;
        for m in crate::modulos::todos() {
            let form = m.formulario(false);
            for c in form.campos() {
                let Some(f) = do_campo(m.id(), &c.id) else { continue };
                vistos += 1;
                for x in &f.itens {
                    let mut v = Valores::novo(&form, false);
                    for (id, val) in &x.define {
                        let alvo = form.campos().find(|c| c.id == *id).expect("campo do desenho");
                        let crate::formulario::Tipo::Lista(ops) = &alvo.tipo else { panic!("{id} não é lista") };
                        assert!(ops.iter().any(|o| o.valor == *val), "{id} = {val}");
                        v.definir(id, val);
                    }
                    assert_eq!(f.itens.iter().filter(|y| y.escolhida(&v)).count(), 1);
                    crate::render::svg_para_imagem(&x.svg(), 1.0).unwrap();
                    assert!(!m.calcular(&v).recusado, "{} {}", m.id(), x.rotulo);
                }
            }
        }
        assert_eq!(vistos, 5);
    }
}
