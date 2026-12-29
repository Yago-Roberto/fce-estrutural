//! Os números dos exemplos de `docs/MANUAL.md` são os que o programa dá hoje. Cada um tem de aparecer no manual e no resultado do caso.
//! Se o cálculo mudar de propósito, corrija o manual e a lista daqui.
use fce_app::doc::Bloco;
use fce_app::formulario::Valores;

/// Todo o texto do resultado, com o número e a unidade de cada cartão juntos, e a memória.
fn texto(b: &[Bloco], o: &mut String) {
    for b in b {
        match b {
            Bloco::Status { chips, texto } => { *o += &format!("{texto}\n"); for c in chips { *o += &format!("{}\n", c.texto); } }
            Bloco::Kpis(k) => for k in k { *o += &format!("{} = {} {} ({})\n", k.rotulo, k.valor, k.unid.clone().unwrap_or_default(), k.sub); },
            Bloco::Checks(c) => for c in c { *o += &format!("{}\n", c.texto); },
            Bloco::Titulo(t) | Bloco::Nota(t) => *o += &format!("{t}\n"),
            Bloco::Tabela(t) => for l in &t.linhas { *o += &format!("{}\n", l.join(" | ")); },
            Bloco::Colunas(a, b) => { texto(a, o); texto(b, o); }
            _ => {}
        }
    }
}

/// Calcula o módulo com os campos trocados e confere cada par (como está no manual, como sai no programa).
fn exemplo(id: &str, campos: &[(&str, &str)], esperado: &[(&str, &str)]) {
    let manual = include_str!("../../docs/MANUAL.md");
    let m = fce_app::modulos::por_id(id).unwrap();
    let f = m.formulario(false);
    let mut v = Valores::novo(&f, false);
    for (k, x) in campos {
        assert!(f.secoes.iter().flat_map(|s| s.campos.iter()).any(|c| c.id == *k), "{id}: não há o campo {k}");
        v.definir(k, x);
    }
    let r = fce_app::modulos::calcular(m.as_ref(), &v);
    let mut t = r.memoria_em(false) + "\n";
    texto(&r.blocos, &mut t);
    let falta: Vec<String> = esperado.iter().flat_map(|(a, b)| [(!manual.contains(a)).then(|| format!("manual: {a}")), (!t.contains(b)).then(|| format!("programa: {b}"))]).flatten().collect();
    assert!(falta.is_empty(), "{id} {campos:?}: não achei\n  {}\n\n{t}", falta.join("\n  "));
}

#[test]
fn viga() {
    exemplo("viga", &[], &[("Momento de 82,0 kN·m no segundo vão", "82,0 kN·m"), ("−106,5 kN·m em P2", "−106,5 kN·m"), ("flecha total de 0,4 cm para o limite de 2,2 cm", "0,4 de 2,2 cm")]);
}

#[test]
fn lajes() {
    let caso = |lx, ly, borda: [&'static str; 4], g, q, metodo| vec![("lx", lx), ("ly", ly), ("sup", borda[0]), ("dir", borda[1]), ("esq", borda[2]), ("inf", borda[3]), ("g", g), ("q", q), ("metodo", metodo)];
    exemplo("laj", &caso("4", "5", ["A"; 4], "1", "1,5", "marcus"), &[("| Marcus | 6,79 e 4,35 | 4,43 mm |", "6,79"), ("6,79 e 4,35", "4,35"), ("4,43 mm", "4,43")]);
    exemplo("laj", &caso("4", "5", ["A"; 4], "1", "1,5", "czerny"), &[("7,75 e 5,50", "7,75"), ("7,75 e 5,50", "5,50"), ("4,43 mm", "4,43")]);
    exemplo("laj", &caso("5", "5", ["E"; 4], "1", "2,5", "czerny"), &[("4,81 e 4,81; bordas 11,73", "4,81"), ("bordas 11,73", "11,73"), ("2,41 mm", "2,41")]);
    let mut r = caso("4", "4", ["A", "A", "E", "E"], "1,2", "3", "ruptura"); r.push(("r", "1,5"));
    exemplo("laj", &r, &[("4,03 e 4,03; bordas 6,05", "4,03"), ("bordas 6,05", "6,05"), ("1,76 mm", "1,76")]);
}

#[test]
fn puncao() {
    exemplo("pun", &[], &[("τSd = 1,02 MPa contra 0,69 MPa", "1,02"), ("0,69 MPa", "0,69"), ("3 contornos de 12 conectores Ø10", "12")]);
}

#[test]
fn pilares() {
    exemplo("pil", &[], &[("Nd de 848,4 kN", "848,4 kN"), ("λ de 26,0 e 52,0", "λ = 26,0"), ("26,0 e 52,0", "λ = 52,0"), ("Md de 22,9 e 36,9 kN·m", "22,91 kN·m"), ("22,9 e 36,9", "36,91 kN·m"),
        ("6ø10, com 95 % da resistência", "6 Ø10"), ("95 % da resistência", "Md/MRd = 0,95"), ("estribo ø5 c/10", "Ø5 c/10"), ("emenda de 57,3 cm", "57,3 cm")]);
}

#[test]
fn sapatas() {
    exemplo("sap", &[("ap", "30"), ("bp", "30"), ("Ngk", "600"), ("Nqk", "0"), ("sigAdm", "250"), ("fck", "25")],
        &[("sapata de 160×160×45 cm", "A × B = 160 × 160 cm; h = 45 cm"), ("tensão de 246,1 kPa", "246,1 kPa"), ("14ø10 c/11,5", "14 Ø10 c/11,5"), ("Sem a bitola do arranque, fica Pendente", "Pendente")]);
}

#[test]
fn blocos() {
    exemplo("blo", &[("modo", "4"), ("phi", "40"), ("e", "120"), ("ap", "60"), ("bp", "60"), ("h", "110"), ("fck", "30"), ("Ngk", "1200"), ("Nqk", "0"), ("Mxg", "15"), ("Myg", "30"), ("Mxq", "0"), ("Myq", "0"), ("eexec", "0")],
        &[("bloco de 190×190×110 cm", "190 × 190 × 110 cm"), ("reações de 306,1 a 343,6 kN", "306,1 kN"), ("a 343,6 kN", "343,6 kN"), ("tirantes de até 193,3 kN", "193,3 kN"), ("4ø12,5", "4 Ø12,5")]);
}

#[test]
fn estacas() {
    exemplo("est", &[], &[("818,6 kN por Aoki-Velloso", "818,6 kN"), ("712,5 kN por Décourt-Quaresma", "712,5 kN"), ("962,6 kN por Teixeira", "962,6 kN")]);
}

#[test]
fn empuxo() {
    let caso = |teoria| vec![("teoria", teoria), ("H", "3,5"), ("gamma", "18"), ("phi", "30"), ("q", "10"), ("delta", "20"), ("deltaB", "20"), ("muroOn", "1"), ("tipoMuro", "L"), ("B", "2,2"), ("bTopo", "0,3"), ("hBase", "0,35")];
    exemplo("emp", &caso("rankine"), &[("| 48,42 | 40,58 |", "48,42"), ("| 2,52 | 3,62 |", "2,52"), ("| 1,13 | 1,48 |", "1,13"), ("| 160,0 | 133,7 |", "160,0")]);
    exemplo("emp", &caso("coulomb"), &[("| 48,42 | 40,58 |", "40,58"), ("| 2,52 | 3,62 |", "3,62"), ("| 1,13 | 1,48 |", "1,48"), ("| 160,0 | 133,7 |", "133,7")]);
}

#[test]
fn dicionario() {
    let d: serde_json::Value = serde_json::from_str(include_str!("../dicionario.json")).unwrap();
    assert!(include_str!("../../docs/MANUAL.md").contains(&format!("O Dicionário tem {} verbetes", d["termos"].as_array().unwrap().len())));
}
