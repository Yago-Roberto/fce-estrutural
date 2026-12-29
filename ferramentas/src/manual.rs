//! O manual em PDF, a partir de docs/MANUAL.md. Entende só o Markdown usado ali.
use crate::{gravar, ler_texto, raiz, Res};
use fce_app::doc::{col, Bloco, Parte, Tabela};
use std::path::Path;

enum Peca { Secao(String), Bloco(Vec<Bloco>), Texto(String, String) }

/// Tira o que a folha não mostra: o código vira texto e o link fica só com o nome (com o endereço, se for de fora).
fn limpar(t: &str) -> String {
    let (mut o, mut r) = (String::new(), t);
    while let Some(i) = r.find('[') {
        let Some((nome, fim, url)) = r[i..].find("](").and_then(|m| { let u = &r[i + m + 2..]; let f = u.find(')')?; Some((&r[i + 1..i + m], i + m + 2 + f + 1, &u[..f])) }) else { break };
        o += &r[..i]; o += nome;
        if url.starts_with("http") && url != nome { o += &format!(" ({url})"); }
        r = &r[fim..];
    }
    // o asterisco sozinho é itálico, que a folha não tem; o duplo é negrito e fica para quem desenha
    (o + r).replace('`', "").split("**").map(|t| t.replace('*', "")).collect::<Vec<_>>().join("**")
}

fn pecas(md: &str) -> Res<(String, Vec<Peca>)> {
    let l: Vec<&str> = md.lines().collect();
    let (mut o, mut titulo, mut i) = (vec![], String::new(), 0);
    let comeca = |t: &str| t.starts_with('#') || t.starts_with('|') || t.starts_with("> ") || t.starts_with("- ") || numero(t).is_some();
    while i < l.len() {
        let t = l[i];
        i += 1;
        if t.trim().is_empty() { continue; }
        if let Some(r) = t.strip_prefix("### ") { o.push(Peca::Bloco(vec![Bloco::Titulo(limpar(r))])); }
        else if let Some(r) = t.strip_prefix("## ") { o.push(Peca::Secao(limpar(r))); }
        else if let Some(r) = t.strip_prefix("# ") { titulo = limpar(r); }
        else if t.starts_with('|') {
            let mut linhas = vec![t];
            while i < l.len() && l[i].starts_with('|') { linhas.push(l[i]); i += 1; }
            let cels = |t: &str| t.trim().trim_matches('|').split('|').map(|c| limpar(c.trim()).replace("**", "")).collect::<Vec<_>>();
            if linhas.len() < 3 { return Err(format!("tabela incompleta: {t}")); }
            let cab = cels(linhas[0]).iter().zip(linhas[1].trim_matches('|').split('|')).map(|(c, a)| col(c, None, a.trim().ends_with(':'))).collect();
            o.push(Peca::Bloco(vec![Bloco::Tabela(Tabela { cab, linhas: linhas[2..].iter().map(|t| cels(t)).collect() })]));
        } else {
            let (marca, texto) = if let Some(r) = t.strip_prefix("- ") { ("•".to_string(), r) } else if let Some(k) = numero(t) { (t[..k].to_string(), t[k..].trim_start()) } else { (String::new(), t.trim_start_matches("> ")) };
            let mut texto = texto.to_string();
            while i < l.len() && !l[i].trim().is_empty() && !comeca(l[i]) { texto += " "; texto += l[i].trim(); i += 1; }
            o.push(Peca::Texto(marca, limpar(&texto)));
        }
    }
    Ok((titulo, o))
}
/// Tamanho da marca "1." no começo da linha.
fn numero(t: &str) -> Option<usize> { let k = t.find(". ")?; (k > 0 && t[..k].bytes().all(|b| b.is_ascii_digit())).then_some(k + 1) }

pub fn gerar(saida: &Path) -> Res<()> {
    let md = ler_texto(&raiz().join("docs/MANUAL.md"))?.replace("{{VERSAO}}", fce_app::VERSAO);
    let (titulo, l) = pecas(&md)?;
    let partes: Vec<Parte> = l.iter().map(|p| match p {
        Peca::Secao(t) => Parte::Secao(t.clone()),
        Peca::Bloco(b) => Parte::Blocos(b, false),
        Peca::Texto(marca, texto) => Parte::Texto { marca, texto },
    }).collect();
    gravar(saida, fce_app::impresso::documento(&titulo, &partes)?)?;
    println!("manual em {}", saida.display());
    Ok(())
}

#[test]
fn markdown_do_manual() {
    assert_eq!(limpar("Ver [o texto](PARIDADE.md) e `12,5`, *assim:* **e** em [casa](https://a.b)"), "Ver o texto e 12,5, assim: **e** em casa (https://a.b)");
    let (t, l) = pecas("# Manual\n\n## 1. Um\n\ntexto\nseguido\n\n| a | b |\n| --- | ---: |\n| **x** | 1 |\n\n1. primeiro\n- ponto\n").unwrap();
    assert!(t == "Manual" && l.len() == 5);
    assert!(matches!(&l[1], Peca::Texto(m, t) if m.is_empty() && t == "texto seguido"));
    assert!(matches!(&l[2], Peca::Bloco(b) if matches!(&b[0], Bloco::Tabela(t) if t.cab[1].direita && t.linhas == [["x", "1"]])));
    assert!(matches!(&l[3], Peca::Texto(m, _) if m == "1.") && matches!(&l[4], Peca::Texto(m, _) if m == "•"));
}
