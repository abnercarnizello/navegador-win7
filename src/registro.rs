//! Registro em texto do que o programa fez ao abrir, e aviso na tela quando algo o derruba.
//!
//! O arquivo só leva etapas, versões e códigos de erro: nada de endereço, título ou nome de arquivo.

use crate::barra;
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, OSVERSIONINFOW};
use windows_sys::Win32::System::Threading::ExitProcess;

const VERSAO: &str = env!("CARGO_PKG_VERSION");
const NOME: &str = "registro.txt";
/// Quanto a barra pode levar para aparecer, num disco lento, antes de o programa se dar por travado.
const LIMITE: Duration = Duration::from_secs(25);

// Códigos de saída, lidos pelo SE-NAO-ABRIR.bat.
pub const SAIDA_ERRO: i32 = 1;
pub const SAIDA_TRAVOU: u32 = 3;
const SAIDA_PANICO: u32 = 101;

struct Estado {
    arquivo: Option<File>,
    onde: PathBuf,
    inicio: Instant,
    etapa: String,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
/// No teste, tudo vai só para o arquivo: uma caixa de mensagem prenderia o .bat.
static CALADO: AtomicBool = AtomicBool::new(false);
static VISIVEL: AtomicBool = AtomicBool::new(false);

/// Primeira coisa que o programa faz.
pub fn iniciar(teste: bool) {
    CALADO.store(teste, Ordering::Relaxed);
    let aqui = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let (arquivo, onde) = [aqui, Some(std::env::temp_dir())]
        .into_iter()
        .flatten()
        .map(|p| p.join(NOME))
        .find_map(|p| {
            // Passou de 64 KB: começa de novo.
            let grande = p.metadata().is_ok_and(|m| m.len() > 64 << 10);
            let f = OpenOptions::new().create(true).write(true).append(!grande).truncate(grande).open(&p);
            f.ok().map(|f| (Some(f), p))
        })
        .unwrap_or_default();
    *trava() = Some(Estado { arquivo, onde, inicio: Instant::now(), etapa: String::new() });

    let (data, sistema) = unsafe {
        let mut t: SYSTEMTIME = zeroed();
        GetLocalTime(&mut t);
        let mut v: OSVERSIONINFOW = zeroed();
        v.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
        RtlGetVersion(&mut v);
        let sp = String::from_utf16_lossy(&v.szCSDVersion).trim_end_matches('\0').to_string();
        (
            format!("{:02}/{:02}/{} {:02}:{:02}:{:02}", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond),
            format!("Windows {}.{}.{} {sp}", v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber),
        )
    };
    let modo = if teste { ", teste" } else { "" };
    escrever(&format!("\r\n== Navegador {VERSAO} {}{modo}, {data}, {}", env!("MONTAGEM"), sistema.trim_end()));

    std::panic::set_hook(Box::new(|p| {
        let onde = p.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let que = p.payload().downcast_ref::<&str>().map(|s| s.to_string());
        let que = que.or_else(|| p.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        cair(&format!("Erro interno em {onde}: {que}"), SAIDA_PANICO);
    }));
    unsafe { SetUnhandledExceptionFilter(Some(queda)) };
}

fn trava() -> std::sync::MutexGuard<'static, Option<Estado>> {
    ESTADO.lock().unwrap_or_else(|e| e.into_inner())
}

fn escrever(linha: &str) {
    // Pode ser chamado no meio de uma queda: se a trava estiver presa, desiste em vez de travar.
    let Ok(mut e) = ESTADO.try_lock() else { return };
    if let Some(f) = e.as_mut().and_then(|e| e.arquivo.as_mut()) {
        let _ = f.write_all(format!("{linha}\r\n").as_bytes()).and_then(|_| f.flush());
    }
}

/// Uma linha com o tempo desde o início.
pub fn anotar(texto: &str) {
    let ms = trava().as_ref().map_or(0, |e| e.inicio.elapsed().as_millis());
    escrever(&format!("{ms:>6} ms  {texto}"));
}

/// Etapa da abertura: se o programa parar, é ela que aparece no aviso.
pub fn etapa(nome: &str) {
    if let Some(e) = trava().as_mut() {
        e.etapa = nome.into();
    }
    anotar(nome);
}

/// A barra está na tela: o vigia pode ir embora.
pub fn visivel() {
    VISIVEL.store(true, Ordering::Release);
    etapa("barra na tela");
}

/// Erro que impede de continuar: registra e mostra.
pub fn erro(texto: &str) {
    anotar(&format!("ERRO: {}", texto.replace('\n', " ")));
    if !CALADO.load(Ordering::Relaxed) {
        barra::erro("Navegador", texto);
    }
}

fn cair(texto: &str, codigo: u32) -> ! {
    let (etapa, onde) = match ESTADO.try_lock() {
        Ok(e) => e.as_ref().map(|e| (e.etapa.clone(), e.onde.display().to_string())).unwrap_or_default(),
        Err(_) => Default::default(),
    };
    escrever(&format!("CAIU: {texto} (depois de: {etapa})"));
    if !CALADO.load(Ordering::Relaxed) {
        barra::erro(
            "Navegador",
            &format!("O navegador caiu.\n\n{texto}\nDepois de: {etapa}\n\nTire uma foto desta tela. O registro está em {onde}."),
        );
    }
    unsafe { ExitProcess(codigo) }
}

unsafe extern "system" fn queda(p: *const EXCEPTION_POINTERS) -> i32 {
    unsafe {
        let r = &*(*p).ExceptionRecord;
        let (codigo, endereco) = (r.ExceptionCode as u32, r.ExceptionAddress as usize);
        cair(&format!("Código 0x{codigo:08X} em {}", modulo(endereco)), codigo)
    }
}

/// `arquivo.dll+0x1234` do endereço, para achar a linha a partir do exe.
unsafe fn modulo(endereco: usize) -> String {
    unsafe {
        let mut m: MEMORY_BASIC_INFORMATION = zeroed();
        VirtualQuery(endereco as *const c_void, &mut m, size_of::<MEMORY_BASIC_INFORMATION>());
        let base = m.AllocationBase as usize;
        let mut nome = [0u16; 260];
        let n = if base == 0 { 0 } else { GetModuleFileNameW(base as _, nome.as_mut_ptr(), 260) } as usize;
        if n == 0 {
            return format!("0x{endereco:08X}");
        }
        let nome = String::from_utf16_lossy(&nome[..n]);
        let curto = nome.rsplit('\\').next().unwrap_or(&nome).to_string();
        format!("{curto}+0x{:X}", endereco - base)
    }
}

/// Se a barra não aparecer a tempo, diz em que etapa parou e sai, em vez de ficar presa sem janela.
pub fn vigiar() {
    let _ = std::thread::Builder::new().stack_size(128 << 10).spawn(|| {
        let inicio = Instant::now();
        while !VISIVEL.load(Ordering::Acquire) {
            if inicio.elapsed() > LIMITE && !barra::mostrando_erro() {
                cair(&format!("A barra não apareceu em {} segundos", LIMITE.as_secs()), SAIDA_TRAVOU);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

/// Falhas de propósito, para o teste automático (`--teste=queda` e afins).
pub fn provocar(como: &str) {
    match como {
        "queda" => unsafe { null::<u32>().cast_mut().write_volatile(1) },
        "panico" => panic!("de propósito"),
        "trava" => std::thread::sleep(LIMITE * 2),
        // Segura o lugar da cópia única sem nunca mostrar a barra.
        "presa" => {
            barra::ja_aberta();
            std::thread::sleep(LIMITE * 2);
        }
        _ => {}
    }
}
