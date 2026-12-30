//! Ícone, manifesto e versão do exe, pelo windres do MinGW, também quando quem liga é o da Microsoft.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=recursos");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let montagem = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    println!("cargo:rustc-env=MONTAGEM={montagem}");
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let msvc = montagem == "msvc";
    let (formato, nome) = if msvc { ("res", "recursos.res") } else { ("coff", "recursos.o") };
    let saida = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(nome);
    let ok = Command::new(env::var("WINDRES").unwrap_or("i686-w64-mingw32-windres".into()))
        .args(["-F", "pe-i386", "-I", "recursos", "recursos/navegador.rc", "-O", formato, "-o"])
        .arg(&saida)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "windres falhou: instale gcc-mingw-w64-i686");
    println!("cargo:rustc-link-arg-bins={}", saida.display());
    if msvc {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    }
}
