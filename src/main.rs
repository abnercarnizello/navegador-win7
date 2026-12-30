#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod config;
mod motor;
mod rtf;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod area;
#[cfg(windows)]
mod barra;
#[cfg(windows)]
mod janelas;
#[cfg(windows)]
mod registro;

#[cfg(windows)]
fn main() {
    // --teste: abre só a barra por dois segundos e sai com 0; é o que o SE-NAO-ABRIR.bat chama.
    let teste = std::env::args().nth(1).filter(|a| a.starts_with("--teste"));
    registro::iniciar(teste.is_some());
    let codigo = app::iniciar(teste.as_deref());
    registro::anotar(&format!("fim, código {codigo}"));
    std::process::exit(codigo);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Só para Windows.");
}
