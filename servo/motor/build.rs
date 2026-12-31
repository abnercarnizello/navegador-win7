//! As páginas rodam em processos fechados, onde o Windows não carrega nada de janelas. Estas bibliotecas só são carregadas quando usadas.
//! A lista é a do Sanderling.

const SO_NA_JANELA: [&str; 31] = [
    "api-ms-win-core-winrt-error-l1-1-0",
    "api-ms-win-core-winrt-l1-1-0",
    "combase",
    "comctl32",
    "comdlg32",
    "d2d1",
    "d3d11",
    "d3d12",
    "d3d9",
    "d3dcompiler_47",
    "dcomp",
    "dwmapi",
    "dwrite",
    "dxgi",
    "gdi32",
    "hid",
    "imm32",
    "mf",
    "mfplat",
    "mfreadwrite",
    "ole32",
    "oleaut32",
    "opengl32",
    "propsys",
    "setupapi",
    "shell32",
    "shlwapi",
    "user32",
    "uxtheme",
    "winmm",
    "winspool.drv",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins=/SUBSYSTEM:WINDOWS,6.01");
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        for dll in SO_NA_JANELA {
            let fim = if dll.contains('.') { "" } else { ".dll" };
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}{fim}");
        }
        println!("cargo:rustc-link-arg-bins=/IGNORE:4199"); // nem todas entram no programa
    }
}
