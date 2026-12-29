//! Junta num arquivo só os textos de licença das bibliotecas ligadas aos executáveis, as da janela inclusive.
//! Precisa do cargo com as dependências baixadas.
use crate::{gravar, ler_texto, raiz, Res};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

fn e_licenca(nome: &str) -> bool { let n = nome.to_lowercase(); ["licence", "license", "copying", "copyright", "notice", "unlicense"].iter().any(|p| n.starts_with(p)) }

pub fn gerar(saida: &Path, alvo: Option<&str>) -> Res<()> {
    let manifesto = raiz().join("Cargo.toml");
    let mut c = std::process::Command::new(std::env::var("CARGO").unwrap_or("cargo".into()));
    c.args(["metadata", "--locked", "--format-version", "1", "--features", "fce-app/gui", "--manifest-path"]).arg(&manifesto);
    if let Some(a) = alvo { c.args(["--filter-platform", a]); }
    let r = c.output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !r.status.success() { return Err(String::from_utf8_lossy(&r.stderr).into_owned()); }
    let meta: Value = serde_json::from_slice(&r.stdout).map_err(|e| e.to_string())?;
    let vazia = vec![];
    let lista = |v: &'_ Value| -> Vec<Value> { v.as_array().unwrap_or(&vazia).clone() };
    let (pacotes, nos) = (lista(&meta["packages"]), lista(&meta["resolve"]["nodes"]));
    // só o que entra no executável: dependências normais, sem as de compilação e de teste
    let nos: HashMap<&str, &Value> = nos.iter().filter_map(|n| Some((n["id"].as_str()?, n))).collect();
    let mut usados: BTreeSet<&str> = BTreeSet::new();
    let mut fila: Vec<&str> = pacotes.iter().filter(|p| p["name"] == "fce-app").filter_map(|p| p["id"].as_str()).collect();
    while let Some(id) = fila.pop() {
        if !usados.insert(id) { continue; }
        for d in nos.get(id).and_then(|n| n["deps"].as_array()).into_iter().flatten() {
            if d["dep_kinds"].as_array().is_some_and(|k| k.iter().any(|k| k["kind"].is_null())) { fila.extend(d["pkg"].as_str()); }
        }
    }
    let mut pacs: Vec<&Value> = pacotes.iter().filter(|p| !p["source"].is_null() && p["id"].as_str().is_some_and(|i| usados.contains(i))).collect();
    let s = |p: &Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    pacs.sort_by_key(|p| (s(p, "name"), s(p, "version")));
    if !pacs.iter().any(|p| p["name"] == "fltk-sys") { return Err("a lista de bibliotecas saiu sem o FLTK".into()); }
    let mut textos: Vec<(String, Vec<String>)> = vec![];
    let mut sem_texto = vec![];
    for p in &pacs {
        let manifesto = s(p, "manifest_path");
        let dir = Path::new(&manifesto).parent().ok_or("pacote sem pasta")?;
        let mut arqs: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().filter(|f| f.path().is_file())
            .map(|f| (f.file_name().to_string_lossy().into_owned(), f.path())).filter(|f| e_licenca(&f.0)).collect();
        arqs.sort();
        // a biblioteca FLTK em C++ vai compilada junto
        if p["name"] == "fltk-sys" { arqs.push(("FLTK COPYING".into(), dir.join("cfltk/fltk/COPYING"))); }
        if arqs.is_empty() { sem_texto.push(*p); }
        for (nome, arq) in arqs {
            let quem = format!("{} {} ({nome})", s(p, "name"), s(p, "version"));
            let t = ler_texto(&arq)?.trim().to_string();
            match textos.iter_mut().find(|x| x.0 == t) { Some(x) => x.1.push(quem), None => textos.push((t, vec![quem])) }
        }
    }
    let mut o = "Licenças das bibliotecas usadas pelos executáveis do FCE\n\n".to_string();
    for p in &pacs {
        let (l, r) = (s(p, "license"), s(p, "repository"));
        o += &format!("{} {}: {}{}\n", s(p, "name"), s(p, "version"), if l.is_empty() { "ver o texto" } else { &l }, if r.is_empty() { String::new() } else { format!(" - {r}") });
    }
    if !sem_texto.is_empty() {
        let l: Vec<String> = sem_texto.iter().map(|p| {
            let a: Vec<&str> = p["authors"].as_array().into_iter().flatten().filter_map(|a| a.as_str()?.split('<').next().map(str::trim)).collect();
            if a.is_empty() { s(p, "name") } else { format!("{}, de {}", s(p, "name"), a.join(", ")) }
        }).collect();
        o += &format!("\nSem arquivo de licença no pacote publicado (vale a licença da lista acima): {}\n", l.join("; "));
    }
    let traco = |c: &str| c.repeat(78);
    for (t, quem) in &textos { o += &format!("\n{}\n{}\n{}\n{t}\n", traco("="), quem.join("\n"), traco("-")); }
    // os ícones de comando da janela não vêm de biblioteca: estão no repositório
    o += &format!("\n{}\n{}\n", traco("="), ler_texto(&raiz().join("fce-app/icones/LICENCA.txt"))?.trim());
    gravar(saida, o.replace('\n', "\r\n"))?;
    println!("{} bibliotecas, {} textos de licença, {} sem texto próprio -> {}", pacs.len(), textos.len(), sem_texto.len(), saida.display());
    Ok(())
}
