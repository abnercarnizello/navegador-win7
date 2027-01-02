/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! O que é do Windows: área de transferência, menus, caixas e instância única.

use std::path::{Path, PathBuf};
use winit::window::{Window, WindowAttributes};

pub struct Item {
    /// Sem id, é um separador.
    pub id: Option<usize>,
    pub texto: String,
    pub ativo: bool,
    pub marcado: bool,
}

/// Formato "HTML Format" do Windows: um cabeçalho com as posições em bytes e o trecho entre comentários.
#[cfg_attr(not(windows), allow(dead_code))]
fn cf_html(html: &str) -> String {
    const ANTES: &str = "<html><body>\r\n<!--StartFragment-->";
    const DEPOIS: &str = "<!--EndFragment-->\r\n</body></html>";
    let cab = |a: usize, b: usize, c: usize, d: usize| {
        format!("Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\nEndFragment:{d:010}\r\n")
    };
    let n = cab(0, 0, 0, 0).len();
    let (ini, fim) = (n + ANTES.len(), n + ANTES.len() + html.len());
    format!("{}{ANTES}{html}{DEPOIS}", cab(n, fim + DEPOIS.len(), ini, fim))
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::*;
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::Storage::FileSystem::*;
    use windows_sys::Win32::System::DataExchange::*;
    use windows_sys::Win32::System::Memory::*;
    use windows_sys::Win32::System::Pipes::*;
    use windows_sys::Win32::System::ProcessStatus::*;
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    use windows_sys::Win32::UI::Shell::{ShellExecuteW, FOLDERID_Downloads, SHGetKnownFolderPath};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use winit::platform::windows::WindowAttributesExtWindows;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    const CF_UNICODETEXT: u32 = 13;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().filter(|&c| c != 0).chain(Some(0)).collect()
    }

    fn hwnd(j: &Window) -> HWND {
        match j.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND,
            _ => null_mut(),
        }
    }

    /// Do processo: o que é só dele na RAM (a coluna do Gerenciador de Tarefas) e o que o Windows reservou, em MB, e os segundos de processador.
    pub fn uso(pid: u32) -> Option<(usize, usize, f64)> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let mut m: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
            let mut t: [FILETIME; 4] = std::mem::zeroed();
            let [a, b, c, d] = &mut t;
            // A coluna do Gerenciador de Tarefas só existe nos Windows 10 mais novos; nos outros sai zero.
            let ok = [size_of_val(&m), size_of::<PROCESS_MEMORY_COUNTERS_EX>()].iter().any(|&n| K32GetProcessMemoryInfo(h, (&raw mut m).cast(), n as u32) != 0)
                && GetProcessTimes(h, a, b, c, d) != 0;
            CloseHandle(h);
            let s = |t: &FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e7;
            ok.then(|| (m.PrivateWorkingSetSize >> 20, m.PrivateUsage >> 20, s(&t[2]) + s(&t[3])))
        }
    }

    /// Se nenhum ponto de uma grade de 12 por 12 na janela é dela na tela.
    pub fn coberta(j: &Window) -> bool {
        let h = hwnd(j);
        let mut r: RECT = unsafe { std::mem::zeroed() };
        let mut o = POINT { x: 0, y: 0 };
        if unsafe { IsWindowVisible(h) == 0 || GetClientRect(h, &mut r) == 0 || ClientToScreen(h, &mut o) == 0 } || r.right < 8 || r.bottom < 8 {
            return false;
        }
        let em = |i: i32, tamanho: i32| 2 + (tamanho - 5) * i / 11;
        (0..144).all(|i| unsafe {
            let p = POINT { x: o.x + em(i % 12, r.right), y: o.y + em(i / 12, r.bottom) };
            GetAncestor(WindowFromPoint(p), GA_ROOT) != h
        })
    }

    pub fn atributos() -> WindowAttributes {
        // A classe é a que a barra procura nas janelas do motor.
        Window::default_attributes().with_title("Navegador").with_visible(false).with_maximized(true).with_class_name("Chrome_WidgetWin_1")
    }

    struct Area;
    impl Area {
        fn abrir(j: &Window) -> Option<Area> {
            // Outro programa pode estar com ela por instantes.
            (0..20).any(|i| {
                if i > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
                unsafe { OpenClipboard(hwnd(j)) != 0 }
            }).then_some(Area)
        }
        unsafe fn por(&self, formato: u32, dados: &[u8]) {
            unsafe {
                let h = GlobalAlloc(GMEM_MOVEABLE, dados.len());
                let p = GlobalLock(h);
                if p.is_null() {
                    return;
                }
                std::ptr::copy_nonoverlapping(dados.as_ptr(), p.cast(), dados.len());
                GlobalUnlock(h);
                if SetClipboardData(formato, h).is_null() {
                    GlobalFree(h);
                }
            }
        }
    }
    impl Drop for Area {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    /// Troca a área pelo texto e, se houver, pelo HTML. Texto vazio sem HTML esvazia.
    pub fn copiar(j: &Window, html: Option<&str>, texto: &str) {
        let Some(area) = Area::abrir(j) else { return };
        unsafe {
            EmptyClipboard();
            if !texto.is_empty() {
                let t = w(&texto.replace("\r\n", "\n").replace('\n', "\r\n"));
                area.por(CF_UNICODETEXT, std::slice::from_raw_parts(t.as_ptr().cast(), t.len() * 2));
            }
            if let Some(h) = html {
                let mut d = cf_html(h).into_bytes();
                d.push(0);
                area.por(RegisterClipboardFormatW(w("HTML Format").as_ptr()), &d);
            }
        }
    }

    pub fn colar(j: &Window) -> Option<String> {
        let _area = Area::abrir(j)?;
        unsafe {
            let h = GetClipboardData(CF_UNICODETEXT);
            if h.is_null() {
                return None;
            }
            let p: *const u16 = GlobalLock(h).cast();
            if p.is_null() {
                return None;
            }
            // O tamanho vem do bloco: não confia no zero final de outro programa.
            let max = GlobalSize(h) / 2;
            let n = (0..max).take_while(|&i| *p.add(i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)).replace("\r\n", "\n");
            GlobalUnlock(h);
            Some(s)
        }
    }

    /// Menu do Windows na posição da página. Devolve o id escolhido.
    pub fn menu(j: &Window, x: i32, y: i32, itens: &[Item]) -> Option<usize> {
        unsafe {
            let h = hwnd(j);
            let m = CreatePopupMenu();
            for (n, i) in itens.iter().enumerate() {
                if i.id.is_none() {
                    AppendMenuW(m, MF_SEPARATOR, 0, null());
                    continue;
                }
                let estado = if i.ativo { 0 } else { MF_GRAYED } | if i.marcado { MF_CHECKED } else { 0 };
                AppendMenuW(m, MF_STRING | estado, n + 1, w(&i.texto.replace('&', "&&")).as_ptr());
            }
            let mut p = POINT { x, y };
            ClientToScreen(h, &mut p);
            SetForegroundWindow(h);
            let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, 0, h, null());
            DestroyMenu(m);
            itens.get((n as usize).checked_sub(1)?)?.id
        }
    }

    /// Aviso ou pergunta da página. O título deixa claro que quem fala é ela.
    pub fn caixa(j: &Window, texto: &str, pergunta: bool) -> bool {
        let tipo = if pergunta { MB_OKCANCEL | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
        unsafe { MessageBoxW(hwnd(j), w(texto).as_ptr(), w("A página diz").as_ptr(), tipo) == IDOK }
    }

    pub fn erro(texto: &str) {
        unsafe { MessageBoxW(null_mut(), w(texto).as_ptr(), w("Navegador").as_ptr(), MB_OK | MB_ICONERROR) };
    }

    fn ate_o_zero(v: &[u16]) -> PathBuf {
        use std::os::windows::ffi::OsStringExt;
        std::ffi::OsString::from_wide(&v[..v.iter().position(|&c| c == 0).unwrap_or(v.len())]).into()
    }

    pub fn downloads() -> PathBuf {
        unsafe {
            let mut p = null_mut();
            if SHGetKnownFolderPath(&FOLDERID_Downloads, 0, null_mut(), &mut p) < 0 || p.is_null() {
                return std::env::temp_dir();
            }
            let n = (0..32_768).take_while(|&i| *p.add(i) != 0).count();
            ate_o_zero(std::slice::from_raw_parts(p, n)) // o Windows quer o texto de volta; são 100 bytes por arquivo baixado
        }
    }

    /// Abre no programa que o Windows usa para este tipo de arquivo.
    pub fn abrir(p: &Path) -> bool {
        let p = w(&p.to_string_lossy());
        unsafe { ShellExecuteW(null_mut(), null(), p.as_ptr(), null(), null(), SW_SHOWNORMAL) as usize > 32 }
    }

    /// Janela "Abrir" do Windows. `tipos` são extensões sem ponto.
    pub fn escolher(j: &Window, tipos: &[String]) -> Option<PathBuf> {
        let mut nome = [0u16; 4096];
        let mut filtro = Vec::new();
        if !tipos.is_empty() {
            filtro.extend(w("Arquivos aceitos"));
            filtro.extend(w(&tipos.iter().map(|t| format!("*.{t}")).collect::<Vec<_>>().join(";")));
        }
        filtro.extend(w("Todos"));
        filtro.extend(w("*.*"));
        filtro.push(0);
        let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        o.hwndOwner = hwnd(j);
        o.lpstrFilter = filtro.as_ptr();
        o.lpstrFile = nome.as_mut_ptr();
        o.nMaxFile = nome.len() as u32;
        o.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
        (unsafe { GetOpenFileNameW(&mut o) } != 0).then(|| ate_o_zero(&nome))
    }

    /// Verdadeiro se este é o primeiro motor com este perfil; ele passa a receber os endereços dos próximos.
    /// Senão, entrega o endereço ao primeiro.
    pub fn primeiro(perfil: &Path, endereco: &str, abrir: impl Fn(String) + Send + 'static) -> bool {
        let mut sessao = 0;
        unsafe { ProcessIdToSessionId(std::process::id(), &mut sessao) };
        let mut h = DefaultHasher::new();
        perfil.to_string_lossy().to_lowercase().hash(&mut h);
        let nome = w(&format!(r"\\.\pipe\navegador-motor-rust-{sessao}-{:x}", h.finish()));
        for _ in 0..50 {
            let cano = unsafe {
                CreateNamedPipeW(nome.as_ptr(), PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 0, 8192, 0, null())
            };
            if cano != INVALID_HANDLE_VALUE {
                let cano = cano as usize; // HANDLE não passa entre linhas; o número, sim
                std::thread::spawn(move || servir(cano as HANDLE, abrir));
                return true;
            }
            unsafe {
                AllowSetForegroundWindow(ASFW_ANY);
                let c = CreateFileW(nome.as_ptr(), GENERIC_WRITE, 0, null(), OPEN_EXISTING, 0, null_mut());
                if c != INVALID_HANDLE_VALUE {
                    let mut n = 0;
                    WriteFile(c, endereco.as_ptr(), endereco.len() as u32, &mut n, null_mut());
                    CloseHandle(c);
                    return false;
                }
            }
            // Ocupado com outro pedido, ou o primeiro acabou de sair.
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        erro("O motor já está aberto e não respondeu. Feche as janelas e tente de novo.");
        false
    }

    fn servir(cano: HANDLE, abrir: impl Fn(String)) {
        loop {
            unsafe {
                if ConnectNamedPipe(cano, null_mut()) == 0 && GetLastError() != ERROR_PIPE_CONNECTED {
                    DisconnectNamedPipe(cano);
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    continue;
                }
                let (mut tudo, mut buf) = (Vec::new(), [0u8; 4096]);
                let mut n = 0;
                while tudo.len() < 65536 && ReadFile(cano, buf.as_mut_ptr(), 4096, &mut n, null_mut()) != 0 && n > 0 {
                    tudo.extend_from_slice(&buf[..n as usize]);
                }
                DisconnectNamedPipe(cano);
                if let Ok(s) = String::from_utf8(tudo) {
                    abrir(s);
                }
            }
        }
    }
}

#[cfg(not(windows))]
pub use outro::*;

/// O mínimo para o código comum rodar num Linux de desenvolvimento.
#[cfg(not(windows))]
mod outro {
    use super::*;

    pub fn coberta(_: &Window) -> bool {
        false
    }
    pub fn uso(pid: u32) -> Option<(usize, usize, f64)> {
        let m = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
        let kb = |n: &str| m.lines().find(|l| l.starts_with(n))?.split_whitespace().nth(1)?.parse::<usize>().ok();
        let t = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let t: Vec<f64> = t.rsplit(')').next()?.split_whitespace().skip(11).take(2).filter_map(|x| x.parse().ok()).collect();
        Some((kb("Rss:")? >> 10, kb("Private_Dirty:")? >> 10, t.iter().sum::<f64>() / 100.))
    }
    pub fn atributos() -> WindowAttributes {
        Window::default_attributes().with_title("Navegador").with_visible(false)
    }
    pub fn copiar(_: &Window, html: Option<&str>, texto: &str) {
        eprintln!("AREA html={html:?} texto={texto:?}");
    }
    pub fn colar(_: &Window) -> Option<String> {
        None
    }
    pub fn menu(_: &Window, x: i32, y: i32, itens: &[Item]) -> Option<usize> {
        eprintln!("MENU {x},{y}: {:?}", itens.iter().map(|i| (&i.texto, i.ativo, i.marcado)).collect::<Vec<_>>());
        itens.iter().filter(|i| i.ativo).next_back()?.id
    }
    pub fn caixa(_: &Window, texto: &str, pergunta: bool) -> bool {
        eprintln!("CAIXA pergunta={pergunta} {texto}");
        true
    }
    pub fn downloads() -> PathBuf {
        std::env::temp_dir()
    }
    pub fn abrir(p: &Path) -> bool {
        eprintln!("ABRIR {}", p.display());
        true
    }
    pub fn escolher(_: &Window, tipos: &[String]) -> Option<PathBuf> {
        eprintln!("ESCOLHER {tipos:?}");
        std::env::var_os("ARQUIVO").map(Into::into)
    }
    pub fn erro(texto: &str) {
        eprintln!("{texto}");
    }
    pub fn primeiro(_: &Path, _: &str, _: impl Fn(String) + Send + 'static) -> bool {
        true
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn html_do_windows() {
        let s = super::cf_html("<b>ação</b>");
        let campo = |n: &str| s.split(&format!("{n}:")).nth(1).unwrap()[..10].parse::<usize>().unwrap();
        assert_eq!(&s[campo("StartFragment")..campo("EndFragment")], "<b>ação</b>");
        assert!(s[campo("StartHTML")..].starts_with("<html>"));
        assert_eq!(campo("EndHTML"), s.len());
    }
}
