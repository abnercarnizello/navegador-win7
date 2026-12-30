//! Área de transferência: dá formato RTF ao laudo copiado, para editores que não leem HTML.

use crate::rtf;
use std::path::{Path, PathBuf};
use std::ptr::copy_nonoverlapping;
use std::time::SystemTime;
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

const CF_UNICODETEXT: u32 = 13;

pub enum Feito {
    /// Nada a fazer: já tem RTF, não é HTML ou não dá para converter.
    Nada,
    /// Outro programa está com a área aberta: tente de novo daqui a pouco.
    Ocupada,
    Pronto,
}

fn formato(nome: &str) -> u32 {
    let n: Vec<u16> = nome.encode_utf16().chain(Some(0)).collect();
    unsafe { RegisterClipboardFormatW(n.as_ptr()) }
}

/// Fecha a área ao sair de escopo.
struct Aberta;

impl Aberta {
    fn abrir(dono: HWND) -> Option<Aberta> {
        (unsafe { OpenClipboard(dono) } != 0).then_some(Aberta)
    }

    fn ler(&self, f: u32) -> Option<Vec<u8>> {
        unsafe {
            let h = GetClipboardData(f);
            if h.is_null() {
                return None;
            }
            let p = GlobalLock(h) as *const u8;
            if p.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec();
            GlobalUnlock(h);
            Some(v)
        }
    }

    fn por(&self, f: u32, dados: &[u8]) -> bool {
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, dados.len());
            if h.is_null() {
                return false;
            }
            let p = GlobalLock(h) as *mut u8;
            if p.is_null() {
                GlobalFree(h);
                return false;
            }
            copy_nonoverlapping(dados.as_ptr(), p, dados.len());
            GlobalUnlock(h);
            // Aceito, o bloco passa a ser do sistema.
            if SetClipboardData(f, h).is_null() {
                GlobalFree(h);
                return false;
            }
            true
        }
    }
}

impl Drop for Aberta {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

/// Número que muda a cada escrita na área.
pub fn numero() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Processo que escreveu por último.
pub fn dono() -> u32 {
    let mut pid = 0;
    unsafe {
        let h = GetClipboardOwner();
        if !h.is_null() {
            GetWindowThreadProcessId(h, &mut pid);
        }
    }
    pid
}

/// Se há HTML sem RTF, acrescenta o RTF sem mexer nos outros formatos.
pub fn acrescentar_rtf(barra: HWND) -> Feito {
    let (html, rtf_f) = (formato("HTML Format"), formato("Rich Text Format"));
    unsafe {
        if IsClipboardFormatAvailable(html) == 0 || IsClipboardFormatAvailable(rtf_f) != 0 {
            return Feito::Nada;
        }
    }
    let Some(a) = Aberta::abrir(barra) else { return Feito::Ocupada };
    let Some(r) = a.ler(html).and_then(|b| rtf::recorte_cf_html(&b)).and_then(|h| rtf::html_para_rtf(&h)) else {
        return Feito::Nada;
    };
    if a.por(rtf_f, &com_nul(&r)) { Feito::Pronto } else { Feito::Nada }
}

fn com_nul(r: &str) -> Vec<u8> {
    r.bytes().chain(Some(0)).collect()
}

/// Troca o conteúdo da área pelo laudo: RTF e texto simples.
fn por_rtf(barra: HWND, r: &str) -> Feito {
    let texto: Vec<u8> = rtf::rtf_para_texto(r).encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect();
    let Some(a) = Aberta::abrir(barra) else { return Feito::Ocupada };
    if unsafe { EmptyClipboard() } == 0 {
        return Feito::Nada;
    }
    if a.por(formato("Rich Text Format"), &com_nul(r)) & a.por(CF_UNICODETEXT, &texto) { Feito::Pronto } else { Feito::Nada }
}

/// Laudos em RTF baixados pelo botão "Copiar p/ Micromed" do gerador depois de `inicio`, com a data.
pub fn laudos_baixados(pasta: &Path, inicio: SystemTime) -> Vec<(PathBuf, SystemTime)> {
    std::fs::read_dir(pasta)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.starts_with("laudomicromed_") && n.ends_with(".rtf")
        })
        .filter_map(|e| {
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            let quando = m.modified().ok().filter(|q| *q >= inicio)?;
            Some((e.path(), quando))
        })
        .collect()
}

pub fn esvaziar(barra: HWND) {
    if let Some(_a) = Aberta::abrir(barra) {
        unsafe { EmptyClipboard() };
    }
}

/// Leva um laudo baixado para a área e apaga o arquivo. `Ocupada` se ainda está sendo gravado.
pub fn laudo_para_area(barra: HWND, arquivo: &Path) -> Feito {
    let Ok(b) = std::fs::read(arquivo) else { return Feito::Ocupada };
    if b.len() > 8 << 20 || !b.starts_with(b"{\\rtf") || !b.is_ascii() || b.trim_ascii_end().last() != Some(&b'}') {
        return Feito::Ocupada;
    }
    let f = por_rtf(barra, &String::from_utf8_lossy(&b));
    if matches!(f, Feito::Pronto) {
        let _ = std::fs::remove_file(arquivo);
    }
    f
}
