//! Pasta do pacote portátil: executáveis, manual, LEIA-ME, medição e licenças. Sem instalador.
use crate::{gravar, ler, ler_texto, licencas, manual, raiz, Res};
use std::path::Path;

pub fn montar(exes: &Path, saida: &Path, alvo: Option<&str>) -> Res<()> {
    let win = alvo.is_none_or(|a| a.contains("windows"));
    let bits = if alvo.is_some_and(|a| a.starts_with("i686")) { 32 } else { 64 };
    let dir = saida.join(format!("FCE-{}-{}-{bits}bits", fce_app::VERSAO, if win { "windows" } else { "linux" }));
    if dir.exists() { return Err(format!("a pasta já existe: {}", dir.display())); }
    std::fs::create_dir_all(dir.join("licencas")).map_err(|e| e.to_string())?;
    let copiar = |de: &Path, para: &str| gravar(&dir.join(para), ler(de)?);
    // o BOM faz o Bloco de Notas de Windows antigos ler os acentos
    let texto = |t: &str| format!("\u{feff}{}", t.replace('\n', "\r\n"));
    let r = raiz();
    for e in ["fce", "fce-cli"] { let nome = format!("{e}{}", if win { ".exe" } else { "" }); copiar(&exes.join(&nome), &nome)?; }
    manual::gerar(&dir.join("manual.pdf"))?;
    copiar(&r.join("LICENSE"), "LICENSE.txt")?;
    gravar(&dir.join("LEIA-ME.txt"), texto(&ler_texto(&r.join("scripts/pacote/LEIA-ME.txt"))?.replace("{{VERSAO}}", fce_app::VERSAO)))?;
    if win { copiar(&r.join("scripts/pacote/medir-desempenho.bat"), "medir-desempenho.bat")?; }
    gravar(&dir.join("licencas/terceiros.txt"), texto(&ler_texto(&r.join("THIRD_PARTY_NOTICES.md"))?))?;
    licencas::gerar(&dir.join("licencas/executaveis.txt"), alvo)?;
    for p in [dir.clone(), dir.join("licencas")] {
        for f in std::fs::read_dir(p).map_err(|e| e.to_string())?.flatten().filter(|f| f.path().is_file()) {
            println!("{:7.2} MB  {}", f.metadata().map_or(0.0, |m| m.len() as f64 / 1048576.0), f.file_name().to_string_lossy());
        }
    }
    println!("pacote em {}", dir.display());
    Ok(())
}
