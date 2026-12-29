//! FCE em linha de comando: roda qualquer motor com um caso em JSON.
//!   fce-cli listar                         lista as funções
//!   fce-cli exemplo <funcao>               mostra um caso de exemplo (JSON)
//!   fce-cli calcular <funcao> [caso.json]  calcula (sem arquivo, lê da entrada padrão); --json devolve o JSON bruto
//!   fce-cli projeto <projeto.json>        resumo, ligações e comparação com outro programa de um projeto
//!   fce-cli medir [arquivo.txt]            mede a abertura da janela, o cálculo de cada módulo e a memória
//!   fce-cli desenhar <modulo> <saida.png>  desenha o resultado de um módulo da janela (PNG ou SVG), sem abrir janela
use std::io::Read;
use std::process::ExitCode;

fn uso() {
    eprintln!("FCE {} — linha de comando\n\nUso:\n  fce-cli listar [--todas]\n  fce-cli exemplo <funcao>\n  fce-cli calcular <funcao> [caso.json] [--json]\n  fce-cli projeto <projeto.json> [--atualizar] [--gravar] [--memoria]\n  fce-cli desenhar <modulo> <saida.png|.svg|.pdf> [campo=valor ...] [--kgf] [--largura N] [--aba memoria|base]\n  fce-cli medir [arquivo.txt]\n  fce-cli --versao\n\nO caso é um objeto JSON (primeiro argumento da função) ou uma lista de argumentos; o arquivo salvo pela janela também serve.\nMódulos de desenhar: {}. Com --kgf, os valores dados são lidos em kgf; --aba memoria escreve a memória de cálculo na saída padrão.", fce_app::VERSAO, fce_app::modulos::todos().iter().map(|m| m.id()).collect::<Vec<_>>().join(" "));
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let pos: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    match pos.first().map(|s| s.as_str()) {
        Some("listar") => {
            for f in fce_app::APIS.iter().filter(|f| flag("--todas") || f.principal) {
                println!("{:<34} {}", f.nome, f.resumo);
            }
            ExitCode::SUCCESS
        }
        Some("exemplo") => match pos.get(1).and_then(|f| fce_app::exemplo(f)) {
            Some(a) => { print!("{}", fce_app::escrever_caso(pos[1], &a)); ExitCode::SUCCESS }
            None => { eprintln!("Sem exemplo para essa função. Use: fce-cli listar"); ExitCode::from(2) }
        },
        Some("calcular") => {
            let Some(funcao) = pos.get(1) else { uso(); return ExitCode::from(2) };
            let mut txt = String::new();
            let lido = match pos.get(2) {
                Some(arq) => std::fs::read_to_string(arq).map(|t| txt = t).map_err(|e| format!("não consegui ler {arq}: {e}")),
                None => std::io::stdin().read_to_string(&mut txt).map(|_| ()).map_err(|e| e.to_string()),
            };
            if let Err(e) = lido { eprintln!("{e}"); return ExitCode::from(2); }
            let (f, a) = match fce_app::ler_caso(&txt, funcao) {
                Ok(x) => x,
                Err(e) => { eprintln!("{e}"); return ExitCode::from(2); }
            };
            match fce_app::chamar(&f, &a) {
                Ok(r) => {
                    if flag("--json") { println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default()); }
                    else { print!("{}{}", fce_app::cabecalho(&f), fce_app::relatorio::texto(&r)); }
                    let recusado = r.get("ok") == Some(&serde_json::Value::Bool(false)) || r.get("erro").is_some();
                    if recusado { ExitCode::from(1) } else { ExitCode::SUCCESS }
                }
                Err(e) => { eprintln!("{e}"); ExitCode::from(2) }
            }
        }
        Some("projeto") => {
            // resumo de um projeto salvo na janela; --atualizar recalcula as ligações e --gravar guarda no mesmo arquivo
            let Some(arq) = pos.get(1) else { eprintln!("uso: fce-cli projeto <projeto.json> [--atualizar] [--gravar] [--memoria] [--kgf]"); return ExitCode::from(2) };
            let lido = std::fs::read_to_string(arq.as_str()).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())).and_then(|j| fce_app::projeto::importar(&j));
            let mut p = match lido { Ok((p, notas)) => { for n in &notas { eprintln!("nota: {n}"); } p } Err(e) => { eprintln!("não consegui ler {arq}: {e}"); return ExitCode::from(2) } };
            let mut falhou = false;
            if flag("--atualizar") {
                let (mudou, erros) = fce_app::projeto::atualizar(&mut p);
                for m in &mudou { println!("atualizada: {m}"); }
                for e in &erros { eprintln!("não atualizada: {e}"); falhou = true; }
            }
            if flag("--gravar") { if let Err(e) = std::fs::write(arq.as_str(), serde_json::to_string_pretty(&p).unwrap_or_default()) { eprintln!("{e}"); return ExitCode::from(2) } }
            let r = fce_app::modulos::projeto::relatorio(&p, flag("--kgf"));
            print!("{}", fce_app::doc::texto_simples(&r.blocos, false));
            if flag("--memoria") { print!("\n{}", r.memoria); }
            if falhou { ExitCode::from(1) } else { ExitCode::SUCCESS }
        }
        Some("desenhar") => {
            // desenvolvimento: gera o PNG do resultado de um módulo com os valores padrão (ou de um caso: campo=valor ...)
            let (Some(id), Some(saida)) = (pos.get(1), pos.get(2)) else { eprintln!("uso: fce-cli desenhar <modulo> <saida.png> [campo=valor ...] [--kgf] [--largura N] [--aba memoria|base]"); return ExitCode::from(2) };
            let Some(m) = fce_app::modulos::por_id(id) else { eprintln!("módulo sem interface própria: {id}"); return ExitCode::from(2) };
            let kgf = flag("--kgf");
            let form = m.formulario(kgf);
            let mut v = fce_app::formulario::Valores::novo(&form, kgf);
            for a in pos.iter().skip(3) {
                if let Some((k, val)) = a.split_once('=') {
                    // tabelas de entrada: campo=c1,c2;c1,c2 (uma linha por ";"; vazio = sem linhas)
                    if form.secoes.iter().flat_map(|s| s.campos.iter()).any(|c| c.id == k && matches!(c.tipo, fce_app::formulario::Tipo::Grade(_))) {
                        let linhas = val.split(';').filter(|l| !l.is_empty()).map(|l| l.split(',').map(|x| x.trim().to_string()).collect()).collect();
                        v.def_grade(k, linhas);
                    } else { v.definir(k, val); }
                }
            }
            let r = fce_app::modulos::calcular(m.as_ref(), &v);
            let larg: f64 = args.iter().position(|a| a == "--largura").and_then(|i| args.get(i + 1)).and_then(|x| x.parse().ok()).unwrap_or(820.0);
            let aba = args.iter().position(|a| a == "--aba").and_then(|i| args.get(i + 1)).map(|s| s.as_str()).unwrap_or("resultado");
            if aba == "memoria" { println!("{}", r.memoria_em(kgf)); return ExitCode::SUCCESS; }
            if saida.ends_with(".pdf") {
                return match fce_app::impresso::gerar(&*m, &v, &r, &Default::default()).and_then(|p| std::fs::write(saida.as_str(), p).map_err(|e| e.to_string())) { Ok(()) => { println!("pdf -> {saida}"); ExitCode::SUCCESS } Err(e) => { eprintln!("{e}"); ExitCode::from(2) } };
            }
            let blocos = if aba == "base" { &r.base } else { &r.blocos };
            let (svg, _alt) = fce_app::doc::montar(blocos, larg, kgf && m.converte());
            if saida.ends_with(".svg") { let _ = std::fs::write(saida.as_str(), &svg); println!("svg -> {saida}"); return ExitCode::SUCCESS; }
            match fce_app::render::svg_para_imagem(&svg, 1.0) {
                Ok(img) => { if let Err(e) = img.png().and_then(|p| std::fs::write(saida.as_str(), p).map_err(|e| e.to_string())) { eprintln!("{e}"); return ExitCode::from(2); } println!("{}x{} -> {}", img.larg, img.alt, saida); ExitCode::SUCCESS }
                Err(e) => { eprintln!("{e}"); ExitCode::from(2) }
            }
        }
        Some("medir") => {
            let (txt, ok) = fce_app::medir::relatorio(5);
            print!("{txt}");
            if let Some(arq) = pos.get(1) { if let Err(e) = std::fs::write(arq.as_str(), format!("\u{feff}{}", txt.replace('\n', "\r\n"))) { eprintln!("não consegui gravar {arq}: {e}"); return ExitCode::from(2) } }
            if ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
        }
        Some("--versao") | Some("versao") => { println!("FCE {}", fce_app::VERSAO); ExitCode::SUCCESS }
        _ => { uso(); ExitCode::from(2) }
    }
}
