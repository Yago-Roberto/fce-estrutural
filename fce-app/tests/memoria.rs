//! As contas escritas nas memórias e nos resultados têm de fechar em kN e em kgf. A conversão troca só o número que tem unidade ao lado:
//! em "1,40 × 800,0 = 1.120,0 kN" o 800,0 ficaria como está. Aqui cada módulo é calculado com o caso inicial e trocando uma opção por vez,
//! e cada conta do texto é refeita nos dois sistemas.
use fce_app::doc::Bloco;
use fce_app::formulario::{Tipo, Valores};
use fce_app::unid::{converter_texto, fat, lbl, parse_br};
use std::collections::BTreeSet;

const FORCA: [&str; 9] = ["kN·m²", "kN·m/m", "kN·m", "kN/m³", "kN/m²", "kN/m", "kN", "MPa", "kPa"];
const OUTRAS: [&str; 20] = ["cm²/m", "cm⁴", "cm³", "cm²", "cm⁻¹", "cm", "mm", "m²", "m³", "m", "kg", "%", "‰", "°", "GPa", "vezes", "barras", "ramos", "meses", "kgf"];

#[derive(Debug, Clone, PartialEq)]
enum T { /// valor, unidade e se foi escrito com casas decimais
    Num(f64, Option<String>, bool), Op(char), Igual, Abre, Fecha, Nome(String), Sep }

/// Quebra a linha em números (com a unidade que vier colada), operações, nomes e separadores.
fn pecas(s: &str) -> Vec<T> {
    let c: Vec<char> = s.chars().collect();
    let mut o: Vec<T> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let x = c[i];
        if x.is_whitespace() { i += 1; continue; }
        if x.is_ascii_digit() {
            let ini = i;
            while i < c.len() && (c[i].is_ascii_digit() || (matches!(c[i], '.' | ',') && i + 1 < c.len() && c[i + 1].is_ascii_digit())) { i += 1; }
            let txt: String = c[ini..i].iter().collect();
            let v = parse_br(&txt);
            let mut j = i;
            while j < c.len() && c[j].is_whitespace() { j += 1; }
            let resto: String = c[j..c.len().min(j + 8)].iter().collect();
            let u = FORCA.iter().chain(FORCA.iter().map(|u| lbl(u)).collect::<Vec<_>>().iter()).chain(OUTRAS.iter())
                .filter(|u| resto.starts_with(**u) && !resto[u.len()..].starts_with(|k: char| k.is_alphanumeric() || k == '/' || k == '²' || k == '·' && !resto[u.len()..].starts_with("· ")))
                .max_by_key(|u| u.len()).map(|u| u.to_string());
            if let Some(u) = &u { i = j + u.chars().count(); }
            o.push(T::Num(v, u, txt.contains(',')));
            continue;
        }
        i += 1;
        o.push(match x {
            '=' => T::Igual, '(' => T::Abre, ')' => T::Fecha,
            '+' | '−' | '×' | '/' | '÷' => T::Op(x),
            '·' if c.get(i).is_some_and(|k| !k.is_whitespace()) => T::Op('×'),
            '-' if c.get(i).is_some_and(|k| k.is_ascii_digit()) => T::Op('−'),
            ';' | ',' | '·' | ':' | '|' | '→' | '≤' | '≥' | '<' | '>' | '.' => T::Sep,
            _ => {
                let ini = i - 1;
                while i < c.len() && !c[i].is_whitespace() && !"=()+−×/÷·;:|→≤≥".contains(c[i]) && !(c[i] == ',' && c.get(i + 1).is_none_or(|k| k.is_whitespace())) { i += 1; }
                T::Nome(c[ini..i].iter().collect())
            }
        });
    }
    o
}

/// Valor de uma expressão só de números, ou nada. `p` anda até o fim dela.
fn soma(t: &[T], p: &mut usize) -> Option<f64> {
    let mut v = produto(t, p)?;
    while let Some(T::Op(o @ ('+' | '−'))) = t.get(*p) { *p += 1; let w = produto(t, p)?; if *o == '+' { v += w } else { v -= w } }
    Some(v)
}
fn produto(t: &[T], p: &mut usize) -> Option<f64> {
    let mut v = fator(t, p)?;
    while let Some(T::Op(o @ ('×' | '/' | '÷'))) = t.get(*p) { *p += 1; let w = fator(t, p)?; if *o == '×' { v *= w } else { v /= w } }
    Some(v)
}
fn fator(t: &[T], p: &mut usize) -> Option<f64> {
    match t.get(*p)? {
        T::Num(v, ..) => { *p += 1; Some(*v) }
        T::Op('−') => { *p += 1; fator(t, p).map(|v| -v) }
        T::Abre => { *p += 1; let v = soma(t, p)?; if t.get(*p) == Some(&T::Fecha) { *p += 1; Some(v) } else { None } }
        _ => None,
    }
}

/// Contas "a + b × c = d" da linha: (valor da esquerda, valor da direita).
fn contas(s: &str) -> Vec<(f64, f64)> {
    let t = pecas(s);
    let mut o = Vec::new();
    for i in (0..t.len()).filter(|&i| i == 0 || matches!(t[i - 1], T::Igual | T::Sep)) {
        let mut p = i;
        let Some(a) = soma(&t, &mut p) else { continue };
        if p - i < 3 || t.get(p) != Some(&T::Igual) { continue; }
        p += 1;
        if let Some(b) = fator(&t, &mut p) { o.push((a, b)); }
    }
    o
}
/// Vale o arredondamento do que está escrito. O que daria negativo e sai como zero também fecha ("não menor que zero").
fn fecha((a, b): (f64, f64)) -> bool { a < 0.0 && b == 0.0 || (a - b).abs() <= 0.05 * a.abs().max(b.abs()) + 0.06 }

/// Grandezas sem dimensão, que podem vir sem unidade antes de um valor com unidade.
fn sem_dimensao(n: &str) -> bool {
    n.starts_with(['α', 'η', 'λ', 'ψ', 'ν', 'κ', 'ρ', 'ξ', 'δ', 'β', 'θ', 'φ', 'ε', 'μ', 'Δ']) || n.starts_with("γ") || n.starts_with("FS") || n.contains("As") || n.starts_with('K') || n.starts_with('k')
        || ["n", "Np", "N", "caso", "x/d", "d", "tipo", "F1", "F2", "C", "I", "c", "a/d", "mín", "0"].contains(&n) || n.contains("/d")
}
/// Número com vírgula e sem unidade (inteiro é índice ou contagem) seguido de outro com unidade de força na mesma lista: "MA = 10,0, MB = 5,0 kN·m", "de 3,0 a 8,0 kN".
fn listas(s: &str) -> Vec<String> {
    let t = pecas(s);
    let mut o = Vec::new();
    for i in 0..t.len() {
        let T::Num(v, None, true) = &t[i] else { continue };
        let nome = t[..i].iter().rev().find_map(|x| match x { T::Nome(n) if n != "máx" => Some(n.clone()), T::Sep | T::Fecha => Some(String::new()), _ => None }).unwrap_or_default();
        if sem_dimensao(&nome) || i > 0 && matches!(t[i - 1], T::Op(_)) && !matches!(t[i - 1], T::Op('−')) { continue; }
        let mut j = i + 1;
        let mut nomes = 0;
        while let Some(x) = t.get(j) {
            match x { T::Sep | T::Igual | T::Op('−') => {} T::Nome(_) if nomes < 2 => nomes += 1, _ => break }
            j += 1;
        }
        if j == i + 1 { continue; }
        if let Some(T::Num(w, Some(u), _)) = t.get(j) { if fat(u).is_some() { o.push(format!("{v} … {w} {u}")); } }
    }
    o
}

fn textos(b: &[Bloco], o: &mut Vec<String>) {
    for x in b {
        match x {
            Bloco::Status { chips, texto } => { o.push(texto.clone()); o.extend(chips.iter().map(|c| c.texto.clone())); }
            Bloco::Kpis(k) => o.extend(k.iter().flat_map(|k| [k.sub.clone(), if k.unid.is_none() { k.valor.clone() } else { String::new() }])),
            Bloco::Checks(c) => o.extend(c.iter().map(|c| c.texto.clone())),
            Bloco::Figura(f) => o.push(f.legenda.clone()),
            Bloco::Titulo(t) | Bloco::Nota(t) => o.push(t.clone()),
            Bloco::Tabela(t) => {
                for (k, c) in t.cab.iter().enumerate() {
                    if c.unid.is_none() && FORCA.iter().any(|u| c.titulo.contains(&format!("({u})"))) { o.push(format!("COLUNA SEM CONVERSÃO: {}", c.titulo)); }
                    if c.unid.is_none() { o.extend(t.linhas.iter().filter_map(|l| l.get(k).cloned())); }
                }
            }
            Bloco::Colunas(a, b) => { textos(a, o); textos(b, o); }
        }
    }
}

/// Tabelas que começam vazias, preenchidas: linhas separadas por barra e colunas por espaço.
fn tabelas(id: &str) -> &'static [&'static [(&'static str, &'static str)]] {
    match id {
        "viga" => &[
            &[("Fu", "1 circ 2,2 12 12 25/2 ret 2,7 60 16 25"), ("P", "1 2 20 10"), ("Mo", "2 2 5 3")],
            &[("TN", "1 3 2 40 20/2 2 1 -60 -10")],
            &[("vaos", "0,7 R 30 70 60 10 5 0 0/5 R 30 70 60 10 20 8 0"), ("ap", "livre 20 /simples 40 /simples 20 "), ("Al", "1 250 100 30 30 140 200 250")],
            &[("vaos", "1,5 R 30 70 60 10 5 0 0/5 R 30 70 60 10 20 8 0"), ("ap", "livre 20 /simples 40 /simples 20 "), ("Al", "1 250 100 30 30 300 200 250")],
        ],
        "laj" => &[&[("Cg", "PX 3 15 2 2,5 5 0/C 20 20 2 1,5 10 5")], &[("Ab", "R 60 60 2 2/C 30 30 1 3,5")], &[("Cg", "C 20 20 2 1,5 30 10"), ("Ab", "R 40 40 2,5 1,5")]],
        "pun" => &[&[("Ab", "R 20 20 50 0/C 15 15 0 -60")]],
        _ => &[],
    }
}

/// Problemas nos textos do módulo, com o caso inicial e uma opção trocada por vez. Devolve também quantas contas foram refeitas.
fn conferir(id: &str) -> (BTreeSet<String>, usize) {
    let (mut erros, mut feitas) = (BTreeSet::new(), 0);
    let m = fce_app::modulos::por_id(id).unwrap();
    let form = m.formulario(false);
    let ini = Valores::novo(&form, false);
    let mut variacoes = vec![ini.clone()];
    for c in form.campos() {
        let ops: Vec<String> = match &c.tipo {
            Tipo::Lista(l) | Tipo::Alterna(l) | Tipo::Escolha(l) => l.iter().map(|o| o.valor.clone()).collect(),
            Tipo::Marca => vec!["0".into(), "1".into()],
            Tipo::Num { unid: Some(u), .. } if fat(u).is_some() && ["0", ""].contains(&ini.txt(&c.id)) => vec!["12,5".into()],
            _ => continue,
        };
        for o in ops.iter().filter(|o| *o != ini.txt(&c.id)).take(8) { let mut v = ini.clone(); v.definir(&c.id, o); variacoes.push(v); }
    }
    for l in tabelas(id) {
        let mut v = ini.clone();
        for (g, t) in *l { v.def_grade(g, t.split('/').map(|l| l.split(' ').map(String::from).collect()).collect()); }
        variacoes.push(v);
    }
    let mut vistos = BTreeSet::new();
    for v in &variacoes {
        let r = m.calcular(v);
        let mut t = Vec::new();
        textos(&r.blocos, &mut t);
        t.extend(r.memoria.lines().map(String::from));
        let em_kgf = r.memoria_em(true);
        if ["kN", "MPa", "kPa"].iter().any(|u| em_kgf.contains(u)) { erros.insert(format!("{id}: memória em kgf com unidade em kN")); }
        for s in t.iter().filter(|s| !s.is_empty()) {
            if !vistos.insert(s.clone()) { continue; }
            if s.starts_with("COLUNA") { erros.insert(format!("{id}: {s}")); }
            let em_kgf = converter_texto(s, true);
            // a tabela de Estacas tem a versão em kgf à parte
            if !s.starts_with(" prof ") && ["kN", "MPa", "kPa"].iter().any(|u| em_kgf.contains(u)) { erros.insert(format!("{id}: não converte: {s}")); }
            for l in listas(s) { erros.insert(format!("{id}: falta unidade em {l}: {s}")); }
            let (a, b) = (contas(s), contas(&em_kgf));
            feitas += a.len();
            for (k, x) in a.iter().enumerate() {
                if !fecha(*x) { erros.insert(format!("{id}: não fecha em kN ({} e {}): {s}", x.0, x.1)); }
                else if !b.get(k).is_some_and(|y| fecha(*y)) { erros.insert(format!("{id}: não fecha em kgf: {s}")); }
            }
        }
    }
    println!("{id}: {feitas} contas em {} casos", variacoes.len());
    (erros, feitas)
}

macro_rules! modulos { ($($t:ident $id:literal $min:literal),* $(,)?) => {
    $(#[test] fn $t() {
        let (erros, feitas) = conferir($id);
        assert!(erros.is_empty(), "{} textos com problema:\n{}", erros.len(), erros.iter().map(|e| e.chars().take(330).collect::<String>()).collect::<Vec<_>>().join("\n"));
        assert!(feitas + 1 > $min, "poucas contas lidas: {feitas}");
    })*
    #[test] fn todos_os_modulos() {
        let l = [$($id),*];
        for m in fce_app::modulos::todos() { assert!(["proj", "dic"].contains(&m.id()) || l.contains(&m.id()), "falta {}", m.id()); }
    }
} }
modulos! {
    viga "viga" 0, flexao "flex" 0, composta "fc" 8, continua "cont" 0, flecha "fl" 20, cisalhamento "cis" 5, lajes "laj" 80, flecha_laje "lfl" 12,
    puncao "pun" 8, pilares "pil" 12, sapatas "sap" 1, blocos "blo" 0, estacas "est" 0, empuxo "emp" 0,
}

#[test]
fn o_leitor_pega_a_unidade_que_falta() {
    let fecha_kgf = |s: &str| contas(&converter_texto(s, true)).iter().all(|c| fecha(*c));
    assert!(!fecha_kgf("Nd = 1,40 × 800,0 = 1.120,0 kN") && fecha_kgf("Nd = 1,40 × 800,0 kN = 1.120,0 kN"));
    assert!(!fecha_kgf("Nk = 450,0 + 200,0 = 650,0 kN") && !fecha_kgf("Nk = 450,0 + 200,0 kN = 650,0 kN"));
    assert_eq!(listas("MA = 10,00 e MB = 5,00 kN·m").len(), 1);
    assert!(listas("MA = 10,00 kN·m e MB = 5,00 kN·m").is_empty());
    assert_eq!(listas("N de 3,0 a 8,0 kN").len(), 1);
}
