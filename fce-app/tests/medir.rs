//! A medição percorre todos os módulos e lê a memória do sistema.
#[test]
fn mede_todos_os_modulos() {
    let l = fce_app::medir::modulos(1).unwrap();
    assert_eq!(l.len(), fce_app::modulos::todos().len());
    assert!(l.iter().all(|t| t.calculo >= 0.0 && t.desenho > 0.0 && t.pior >= t.desenho));
}

#[test]
fn memoria_do_processo() {
    let (agora, pico) = fce_app::medir::memoria().expect("memória do processo");
    assert!(agora > 1.0 && pico >= agora * 0.9 && pico < 4096.0, "{agora} {pico}");
}
