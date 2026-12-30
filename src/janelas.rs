//! Processos e janelas do motor web.

use std::ffi::OsString;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::path::Path;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Handle do kernel, fechado ao sair de escopo.
struct Alca(HANDLE);

impl Alca {
    fn processo(pid: u32) -> Option<Alca> {
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!h.is_null()).then_some(Alca(h))
    }
}

impl Drop for Alca {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Minúsculas, só `\`, sem o prefixo `\\?\`.
fn normal(p: &str) -> String {
    let p = p.replace('/', "\\");
    let p = match p.strip_prefix(r"\\?\UNC\") {
        Some(resto) => format!(r"\\{resto}"),
        None => p.strip_prefix(r"\\?\").unwrap_or(&p).to_string(),
    };
    p.to_lowercase()
}

/// Pasta terminada em um `\`, para `C:\motor` não casar com `C:\motor2`.
fn prefixo(pasta: &Path) -> String {
    let p = normal(&pasta.to_string_lossy());
    format!("{}\\", p.trim_end_matches('\\'))
}

fn caminho(pid: u32) -> Option<String> {
    let h = Alca::processo(pid)?;
    let mut buf = [0u16; 2048];
    let mut n = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n) };
    (ok != 0).then(|| normal(&OsString::from_wide(&buf[..n as usize]).to_string_lossy()))
}

/// Processos cujo executável está dentro da pasta (ou de subpasta dela).
pub fn processos_em(pasta: &Path) -> Vec<u32> {
    // O Windows informa o caminho real; a pasta pode vir relativa, em nome curto (8.3) ou por junção.
    let mut prefixos = Vec::new();
    for p in [std::path::absolute(pasta), std::fs::canonicalize(pasta)].into_iter().flatten() {
        let p = prefixo(&p);
        if !prefixos.contains(&p) {
            prefixos.push(p);
        }
    }

    processos().into_iter().filter(|&p| caminho(p).is_some_and(|c| prefixos.iter().any(|p| c.starts_with(p)))).collect()
}

/// Fecha à força as outras cópias deste mesmo exe nesta sessão do Windows.
pub fn encerrar_copias() {
    let eu = std::process::id();
    let sessao = |pid: u32| unsafe {
        let mut s = 0;
        (ProcessIdToSessionId(pid, &mut s) != 0).then_some(s)
    };
    let Some(exe) = caminho(eu) else { return };
    for pid in processos() {
        if pid != eu && sessao(pid) == sessao(eu) && caminho(pid).as_ref() == Some(&exe) {
            unsafe {
                let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if !h.is_null() {
                    let h = Alca(h);
                    let ok = TerminateProcess(h.0, 1) != 0;
                    crate::registro::anotar(&format!("cópia presa encerrada: {ok}"));
                }
            }
        }
    }
}

fn processos() -> Vec<u32> {
    let mut pids = Vec::new();
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if foto == INVALID_HANDLE_VALUE {
            return pids;
        }
        let foto = Alca(foto);
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut tem = Process32FirstW(foto.0, &mut e) != 0;
        while tem {
            let pid = e.th32ProcessID;
            if pid != 0 {
                pids.push(pid);
            }
            tem = Process32NextW(foto.0, &mut e) != 0;
        }
    }
    pids
}

struct Busca<'a> {
    pids: &'a [u32],
    achadas: Vec<HWND>,
}

unsafe extern "system" fn cada_janela(h: HWND, l: LPARAM) -> i32 {
    unsafe {
        let b = &mut *(l as *mut Busca);
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if b.pids.contains(&pid) && IsWindowVisible(h) != 0 && GetWindow(h, GW_OWNER).is_null() {
            let mut nome = [0u16; 64];
            let n = GetClassNameW(h, nome.as_mut_ptr(), nome.len() as i32).max(0) as usize;
            let nome = String::from_utf16_lossy(&nome[..n]);
            if nome == "Chrome_WidgetWin_1" || nome == "MozillaWindowClass" {
                b.achadas.push(h);
            }
        }
    }
    1
}

/// Janelas de topo do motor, da mais à frente para a mais atrás.
pub fn janelas_de(pids: &[u32]) -> Vec<HWND> {
    let mut b = Busca { pids, achadas: Vec::new() };
    if !pids.is_empty() {
        unsafe { EnumWindows(Some(cada_janela), &mut b as *mut Busca as LPARAM) };
    }
    b.achadas
}

// ShowWindowAsync: se o motor estiver travado, a barra não trava junto.

pub fn trazer(h: HWND) {
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindowAsync(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}

pub fn maximizar(h: HWND) {
    unsafe { ShowWindowAsync(h, SW_MAXIMIZE) };
}

pub fn fechar(h: HWND) {
    unsafe { PostMessageW(h, WM_CLOSE, 0, 0) };
}

pub fn viva(h: HWND) -> bool {
    unsafe { IsWindow(h) != 0 }
}

pub fn ativa() -> HWND {
    unsafe { GetForegroundWindow() }
}

/// Este programa é de 32 bits: num Windows de 64, roda sob o WOW64.
pub fn windows64() -> bool {
    let mut sim = 0;
    unsafe { IsWow64Process(GetCurrentProcess(), &mut sim) != 0 && sim != 0 }
}

/// (livre, total) em bytes.
pub fn memoria_fisica() -> (u64, u64) {
    unsafe {
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 {
            return (0, 0);
        }
        (m.ullAvailPhys, m.ullTotalPhys)
    }
}
