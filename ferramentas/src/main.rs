//! Tarefas do repositório. Uso: cargo run -p ferramentas -- <tarefa>
//!   docs [--check]                      docs/CONFERENCIA.md e docs/REFERENCIAS.md, a partir dos textos do programa
//!   icone [--check]                     fce-app/icone.res, a partir de fce-app/logo/
//!   manual <saida.pdf>                  o manual, a partir de docs/MANUAL.md
//!   licencas <saida.txt> [alvo]         textos de licença das bibliotecas dos executáveis
//!   pacote <executaveis> <saida> [alvo] pasta do pacote portátil
//!   mudancas <versao>                   as mudanças da versão no CHANGELOG.md, para o texto da release
//!   versao                              a versão do programa
mod docs;
mod icone;
mod licencas;
mod manual;
mod pacote;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

type Res<T> = Result<T, String>;

fn raiz() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf() }
fn ler(p: &Path) -> Res<Vec<u8>> { std::fs::read(p).map_err(|e| format!("não consegui ler {}: {e}", p.display())) }
fn ler_texto(p: &Path) -> Res<String> { String::from_utf8(ler(p)?).map(|t| t.replace("\r\n", "\n")).map_err(|e| format!("{}: {e}", p.display())) }
fn gravar(p: &Path, b: impl AsRef<[u8]>) -> Res<()> { std::fs::write(p, b).map_err(|e| format!("não consegui gravar {}: {e}", p.display())) }

/// Grava os arquivos gerados ou, com `--check`, só confere se estão em dia.
fn gerados(l: Vec<(&str, Vec<u8>)>, tarefa: &str, conferir: bool) -> Res<()> {
    for (nome, novo) in l {
        let p = raiz().join(nome);
        if !conferir { gravar(&p, &novo)?; println!("gerado {nome}"); }
        else if ler(&p).ok().map(sem_cr) != Some(sem_cr(novo)) { return Err(format!("{nome} está desatualizado: rode cargo run -p ferramentas -- {tarefa}")); }
        else { println!("{nome} em dia"); }
    }
    Ok(())
}
/// O Git do Windows pode trocar o fim de linha dos textos; num binário a troca é a mesma dos dois lados da comparação.
fn sem_cr(b: Vec<u8>) -> Vec<u8> { let mut o = Vec::with_capacity(b.len()); for (i, c) in b.iter().enumerate() { if !(*c == b'\r' && b.get(i + 1) == Some(&b'\n')) { o.push(*c); } } o }

/// A seção da versão no histórico, sem o título, com o aviso de uso no fim.
fn mudancas(historico: &str, versao: &str) -> Res<String> {
    let (_, resto) = historico.split_once(&format!("\n## [{versao}]")).ok_or_else(|| format!("CHANGELOG.md não tem a versão {versao}"))?;
    let corpo = resto.split_once('\n').map_or("", |x| x.1);
    let corpo = corpo.split("\n## [").next().unwrap_or("").trim();
    if corpo.is_empty() { return Err(format!("CHANGELOG.md não diz o que mudou na versão {versao}")); }
    Ok(format!("{corpo}\n\n---\nO FCE é uma ferramenta de conferência: o resultado deve ser verificado pelo engenheiro responsável."))
}

fn rodar(args: &[String]) -> Res<()> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let conferir = a.get(1) == Some(&"--check");
    match a[..] {
        ["docs", ..] => gerados(docs::todos(), "docs", conferir),
        ["icone", ..] => gerados(vec![("fce-app/icone.res", icone::recurso()?)], "icone", conferir),
        ["manual", saida] => manual::gerar(Path::new(saida)),
        ["licencas", saida] => licencas::gerar(Path::new(saida), None),
        ["licencas", saida, alvo] => licencas::gerar(Path::new(saida), Some(alvo)),
        ["pacote", exes, saida] => pacote::montar(Path::new(exes), Path::new(saida), None),
        ["pacote", exes, saida, alvo] => pacote::montar(Path::new(exes), Path::new(saida), Some(alvo)),
        ["mudancas", v] => { println!("{}", mudancas(&ler_texto(&raiz().join("CHANGELOG.md"))?, v)?); Ok(()) }
        ["versao"] => { println!("{}", fce_app::VERSAO); Ok(()) }
        _ => Err("uso: cargo run -p ferramentas -- docs|icone [--check] | manual <saida.pdf> | licencas <saida.txt> [alvo] | pacote <executaveis> <saida> [alvo] | mudancas <versao> | versao".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match rodar(&args) { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("{e}"); ExitCode::from(1) } }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn documentos_e_icone_em_dia() {
        gerados(docs::todos(), "docs", true).unwrap();
        gerados(vec![("fce-app/icone.res", icone::recurso().unwrap())], "icone", true).unwrap();
    }

    #[test]
    fn mudancas_da_versao() {
        let h = "# H\n\n## [1.10.0] - x\n\nb\n\n## [1.1.0] - y\n\na\n\n### Mudado\n- c\n";
        assert!(mudancas(h, "1.10.0").unwrap().starts_with("b\n\n---"));
        assert!(mudancas(h, "1.1.0").unwrap().starts_with("a\n\n### Mudado\n- c\n\n---"));
        assert!(mudancas(h, "1.1").is_err());
        // o GitHub recusa texto de release com mais de 125.000 caracteres
        assert!(mudancas(&ler_texto(&raiz().join("CHANGELOG.md")).unwrap(), fce_app::VERSAO).unwrap().chars().count() < 125_000);
    }

    /// A versão aparece em três arquivos escritos à mão.
    #[test]
    fn versao_unica() {
        let v = fce_app::VERSAO;
        assert!(ler_texto(&raiz().join("CITATION.cff")).unwrap().contains(&format!("\nversion: {v}\n")), "CITATION.cff");
        assert!(ler_texto(&raiz().join("CHANGELOG.md")).unwrap().contains(&format!("\n## [{v}]")), "CHANGELOG.md");
    }
}
