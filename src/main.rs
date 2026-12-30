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
fn main() {
    std::process::exit(app::iniciar());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Só para Windows.");
}
