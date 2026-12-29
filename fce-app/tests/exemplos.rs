//! Os exemplos da janela e da linha de comando: cada um roda, não é recusado e passa pelo formulário sem mudar.
use fce_app::*;
use serde_json::Value;

#[test]
fn todo_exemplo_calcula_sem_recusa() {
    let fs = funcoes_principais();
    assert!(fs.len() >= 17, "faltam exemplos: {}", fs.len());
    for f in fs {
        let args = exemplo(f.nome).unwrap();
        let r = chamar(f.nome, &args).unwrap_or_else(|e| panic!("{}: {e}", f.nome));
        assert!(!r.is_null(), "{}: sem resultado", f.nome);
        assert_ne!(r.get("ok"), Some(&Value::Bool(false)), "{}: recusado: {r}", f.nome);
        assert!(r.get("erro").is_none(), "{}: erro: {r}", f.nome);
        let t = executar(f.nome, &args).unwrap();
        assert!(!t.starts_with("ENTRADA RECUSADA") && t.len() > 20, "{}: relatório vazio", f.nome);
    }
}

#[test]
fn formulario_ida_e_volta() {
    for f in funcoes_principais() {
        let args = exemplo(f.nome).unwrap();
        let campos = campos(&args);
        assert!(!campos.is_empty());
        let volta = montar(&campos).unwrap_or_else(|e| panic!("{}: {e}", f.nome));
        // Mesmo resultado do motor com os argumentos reconstruídos pelo formulário.
        assert_eq!(chamar(f.nome, &args).unwrap(), chamar(f.nome, &volta).unwrap(), "{}", f.nome);
    }
}

#[test]
fn editar_campo_muda_o_resultado() {
    let mut args = exemplo("VigaSapatas.dimensionar").unwrap();
    let antes = chamar("VigaSapatas.dimensionar", &args).unwrap();
    let mut cs = campos(&args);
    cs.iter_mut().find(|c| c.nome == "Ng").unwrap().valor = "1500,5".into(); // vírgula decimal
    args = montar(&cs).unwrap();
    assert_eq!(args[0]["Ng"], serde_json::json!(1500.5));
    assert_ne!(antes, chamar("VigaSapatas.dimensionar", &args).unwrap());
}

#[test]
fn erros_de_digitacao_sao_acumulados() {
    let mut cs = campos(&exemplo("VigaSapatas.dimensionar").unwrap());
    for c in cs.iter_mut().filter(|c| c.nome == "Ng" || c.nome == "fck") { c.valor = "abc".into(); }
    let e = montar(&cs).unwrap_err();
    assert!(e.contains("Ng") && e.contains("fck"), "{e}");
}

#[test]
fn campo_nulo_aceita_numero() {
    let mut cs = campos(&exemplo("VigaEmpuxo.calcular").unwrap());
    cs.iter_mut().find(|c| c.nome == "zNA").unwrap().valor = "2".into();
    let a = montar(&cs).unwrap();
    assert_eq!(a[0]["zNA"], serde_json::json!(2));
    let r = chamar("VigaEmpuxo.calcular", &a).unwrap();
    assert!(r.get("erro").is_none(), "{r}");
}

#[test]
fn arquivo_de_caso() {
    let args = exemplo("VigaFlexao.dimensionar").unwrap();
    let txt = escrever_caso("VigaFlexao.dimensionar", &args);
    assert_eq!(ler_caso(&txt, "x").unwrap(), ("VigaFlexao.dimensionar".to_string(), args.clone()));
    // só o objeto, ou só a lista de argumentos
    assert_eq!(ler_caso(&serde_json::to_string(&args[0]).unwrap(), "VigaFlexao.dimensionar").unwrap().1, args);
    assert_eq!(ler_caso(&serde_json::to_string(&args).unwrap(), "VigaFlexao.dimensionar").unwrap().1, args);
    assert!(ler_caso("3", "x").is_err() && ler_caso("{", "x").is_err());
}

#[test]
fn ordem_dos_campos_e_a_do_exemplo() {
    let cs = campos(&exemplo("VigaFlexao.dimensionar").unwrap());
    assert_eq!(cs[0].nome, "fck");
    assert_eq!(cs[1].nome, "fyk");
}

#[test]
fn funcao_fora_do_formulario_pode_ser_chamada() {
    // funções auxiliares: só pela linha de comando / API
    assert!(chamar("VigaEstacas.parseSPT", &[serde_json::json!("12")]).is_ok());
    assert!(chamar("VigaEmpuxo.coefs", &[serde_json::json!(30), serde_json::json!(0)]).is_ok());
}
