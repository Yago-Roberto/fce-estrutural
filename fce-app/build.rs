//! Liga o ícone do programa (`icone.res`, gerado por `cargo run -p ferramentas -- icone`) aos executáveis do Windows.
//! O ligador da Microsoft lê o arquivo de recursos direto: não é preciso outra dependência nem o compilador de recursos.
fn main() {
    println!("cargo:rerun-if-changed=icone.res");
    let alvo = |v: &str| std::env::var(v).unwrap_or_default();
    if alvo("CARGO_CFG_TARGET_OS") == "windows" && alvo("CARGO_CFG_TARGET_ENV") == "msvc" {
        println!("cargo:rustc-link-arg-bins={}\\icone.res", alvo("CARGO_MANIFEST_DIR"));
    }
}
