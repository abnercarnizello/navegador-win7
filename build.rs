//! Ícone, manifesto e versão do exe, pelo windres do MinGW.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=recursos");
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("recursos.o");
    let ok = Command::new("i686-w64-mingw32-windres")
        .args(["-I", "recursos", "recursos/navegador.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "windres falhou: instale gcc-mingw-w64-i686");
    println!("cargo:rustc-link-arg-bins={}", obj.display());
}
