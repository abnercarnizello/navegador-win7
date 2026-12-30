//! Junta tudo: botões, janelas do motor, laudo copiado e limpeza ao sair.

use crate::area::{self, Feito};
use crate::barra::{self, App, Aviso, Botao, Estado, Nivel};
use crate::config::{self, Config, Destino};
use crate::janelas;
use crate::motor::{self, Motor};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};

const TITULO: &str = "Navegador";
/// Abaixo disso o PC começa a trocar memória com o disco.
const RAM_BAIXA: u64 = 200 << 20;

struct Janela {
    destino: Destino,
    h: HWND,
    /// Pedida e ainda não apareceu.
    pedida: Option<Instant>,
}

struct Navegador {
    cfg: Config,
    motor: Motor,
    perfil: PathBuf,
    downloads: PathBuf,
    itens: Vec<Janela>,
    /// Janelas já vistas: as que surgem depois são do pedido em curso ou abertas pelo próprio site.
    vistas: HashSet<usize>,
    pids: Vec<u32>,
    tiques: u32,
    aviso: Option<(Aviso, Instant)>,
    ram: u64,
    area_vista: u32,
    area_pendente: u8,
    laudo_tentativas: u8,
    saindo: Option<Instant>,
}

pub fn iniciar() -> i32 {
    if barra::ja_aberta() {
        return 0;
    }
    match montar() {
        Ok(n) => barra::rodar(Box::new(n)),
        Err(e) => {
            barra::erro(TITULO, &e);
            1
        }
    }
}

fn montar() -> Result<Navegador, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Não achei a pasta do programa: {e}"))?;
    let base = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
    let ini = base.join("navegador.ini");
    let texto = match fs::read(&ini) {
        Ok(b) => String::from_utf8(b).map_err(|_| "O navegador.ini não está em UTF-8. Salve de novo como UTF-8.".to_string())?,
        Err(_) => {
            let _ = fs::write(&ini, config::PADRAO);
            config::PADRAO.to_string()
        }
    };
    let cfg = config::ler(&texto);
    let pasta_motor = base.join(&cfg.motor);
    let motor = motor::achar(&pasta_motor).ok_or_else(|| {
        format!("Falta o motor em {}.\n\nExtraia ali o pacote do motor, como diz o LEIA-ME, e abra de novo.", pasta_motor.display())
    })?;

    let laudos = base.join(&cfg.laudos);
    let _ = fs::create_dir_all(&laudos);
    let mut destinos = cfg.destinos.clone();
    destinos.extend(geradores(&laudos));
    if destinos.is_empty() {
        return Err("Nenhum destino: preencha o navegador.ini ou ponha um gerador .html na pasta laudos.".into());
    }

    let perfil = base.join("perfil");
    let downloads = pasta_downloads().unwrap_or_else(|| base.join("downloads"));
    let pids = janelas::processos_em(motor.pasta());
    if pids.is_empty() {
        motor.preparar(&perfil, &downloads, &cfg).map_err(|e| {
            format!("Não consegui gravar em {}: {e}.\n\nPonha o programa numa pasta sua, como C:\\Navegador.", perfil.display())
        })?;
    }
    // Laudo antigo esquecido em Downloads não deve ir para a área de transferência.
    for a in area::laudos_baixados(&downloads) {
        let _ = fs::remove_file(a);
    }

    let vistas = janelas::janelas_de(&pids).into_iter().map(|h| h as usize).collect();
    let itens = destinos.into_iter().map(|destino| Janela { destino, h: null_mut(), pedida: None }).collect();
    let mut n = Navegador {
        cfg, motor, perfil, downloads, itens, vistas, pids,
        tiques: 0, aviso: None, ram: janelas::memoria_fisica().0, area_vista: area::numero(), area_pendente: 0,
        laudo_tentativas: 0, saindo: None,
    };
    n.clicar(0);
    Ok(n)
}

/// Cada .html da pasta vira um destino, em ordem alfabética.
fn geradores(pasta: &Path) -> Vec<Destino> {
    let mut v: Vec<Destino> = fs::read_dir(pasta)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nome = e.file_name().to_string_lossy().into_owned();
            let n = nome.to_lowercase();
            (n.ends_with(".html") || n.ends_with(".htm")).then(|| Destino {
                nome: config::rotulo(&nome),
                url: config::arquivo_para_url(&e.path().to_string_lossy()),
            })
        })
        .collect();
    v.sort_by(|a, b| a.nome.cmp(&b.nome));
    v
}

fn pasta_downloads() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    unsafe {
        let mut p = null_mut();
        let ok = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, null_mut(), &mut p) >= 0 && !p.is_null();
        let s = ok.then(|| {
            let n = (0..32_768).take_while(|&i| *p.add(i) != 0).count();
            PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n)))
        });
        CoTaskMemFree(p.cast());
        s
    }
}

fn barra_hwnd() -> HWND {
    let c: Vec<u16> = "NavegadorWin7Barra".encode_utf16().chain(Some(0)).collect();
    unsafe { FindWindowW(c.as_ptr(), std::ptr::null()) }
}

impl Navegador {
    fn avisar(&mut self, texto: &str, nivel: Nivel, segundos: u64) {
        self.aviso = Some((Aviso { texto: texto.into(), nivel }, Instant::now() + Duration::from_secs(segundos)));
    }

    fn atual(&self) -> Option<usize> {
        let a = janelas::ativa();
        self.itens.iter().position(|j| !j.h.is_null() && j.h == a)
    }

    /// Liga a janela que acabou de surgir ao destino pedido.
    fn procurar_janelas(&mut self) {
        self.pids = janelas::processos_em(self.motor.pasta());
        for h in janelas::janelas_de(&self.pids).into_iter().rev() {
            if !self.vistas.insert(h as usize) {
                continue;
            }
            if let Some(j) = self.itens.iter_mut().filter(|j| j.pedida.is_some()).min_by_key(|j| j.pedida) {
                j.h = h;
                j.pedida = None;
                janelas::maximizar(h);
            }
        }
    }

    fn laudos(&mut self) {
        let Some(a) = area::laudos_baixados(&self.downloads).pop() else {
            self.laudo_tentativas = 0;
            return;
        };
        match area::laudo_para_area(barra_hwnd(), &a) {
            Feito::Pronto => {
                self.laudo_tentativas = 0;
                self.area_vista = area::numero();
                self.avisar("Laudo formatado: cole com Ctrl+V", Nivel::Bom, 12);
            }
            _ if self.laudo_tentativas < 20 => self.laudo_tentativas += 1,
            _ => {
                let _ = fs::remove_file(&a);
                self.laudo_tentativas = 0;
                self.avisar("Não consegui ler o laudo: copie de novo", Nivel::Alerta, 12);
            }
        }
    }

    fn conferir_area(&mut self, barra: HWND) {
        let n = area::numero();
        if n == self.area_vista {
            return;
        }
        // Só o que o próprio navegador copiou: a área dos outros programas não é da nossa conta.
        let dono = area::dono();
        if dono == 0 || !(self.pids.contains(&dono) || janelas::processos_em(self.motor.pasta()).contains(&dono)) {
            self.area_vista = n;
            return;
        }
        match area::acrescentar_rtf(barra) {
            Feito::Ocupada if self.area_pendente < 10 => self.area_pendente += 1,
            f => {
                self.area_pendente = 0;
                self.area_vista = area::numero();
                if matches!(f, Feito::Pronto) {
                    self.avisar("Copiado com formatação: cole com Ctrl+V", Nivel::Bom, 8);
                }
            }
        }
    }

    fn limpar(&self) {
        if self.cfg.apagar_tudo_ao_sair {
            let _ = fs::remove_dir_all(&self.perfil);
        } else {
            for c in self.motor.caches() {
                let _ = fs::remove_dir_all(self.perfil.join(c));
            }
        }
        for a in area::laudos_baixados(&self.downloads) {
            let _ = fs::remove_file(a);
        }
    }
}

impl App for Navegador {
    fn botoes(&self) -> Vec<Botao> {
        let atual = self.atual();
        self.itens
            .iter()
            .enumerate()
            .map(|(i, j)| Botao {
                rotulo: if j.pedida.is_some() { format!("{}…", j.destino.nome) } else { j.destino.nome.clone() },
                estado: match () {
                    _ if atual == Some(i) => Estado::Ativo,
                    _ if !j.h.is_null() => Estado::Aberto,
                    _ => Estado::Fechado,
                },
            })
            .collect()
    }

    fn clicar(&mut self, i: usize) {
        if self.saindo.is_some() {
            return;
        }
        let Some(j) = self.itens.get_mut(i) else { return };
        if !j.h.is_null() && janelas::viva(j.h) {
            janelas::trazer(j.h);
            return;
        }
        j.h = null_mut();
        if j.pedida.is_some() {
            return;
        }
        let url = j.destino.url.clone();
        match self.motor.abrir(&self.perfil, &self.cfg, &url) {
            Ok(()) => self.itens[i].pedida = Some(Instant::now()),
            Err(e) => self.avisar(&format!("O motor não abriu: {e}"), Nivel::Alerta, 30),
        }
    }

    fn recarregar(&mut self) {
        let Some(i) = self.atual() else {
            self.avisar("Escolha antes uma janela", Nivel::Normal, 5);
            return;
        };
        janelas::trazer(self.itens[i].h);
        let tecla = |solta: u32| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_F5, wScan: 0, dwFlags: solta, time: 0, dwExtraInfo: 0 } },
        };
        let t = [tecla(0), tecla(KEYEVENTF_KEYUP)];
        unsafe { SendInput(2, t.as_ptr(), size_of::<INPUT>() as i32) };
    }

    fn sair(&mut self) -> bool {
        self.pids = janelas::processos_em(self.motor.pasta());
        let abertas = janelas::janelas_de(&self.pids);
        if abertas.is_empty() {
            // Sem janelas, o motor fecha sozinho; espera um pouco para soltar os arquivos do perfil.
            for _ in 0..30 {
                if janelas::processos_em(self.motor.pasta()).is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            self.limpar();
            return true;
        }
        // O site pode perguntar se quer mesmo sair (laudo não copiado); a resposta é de quem usa.
        for h in abertas {
            janelas::fechar(h);
        }
        self.saindo = Some(Instant::now());
        false
    }

    fn tique(&mut self) {
        self.tiques = self.tiques.wrapping_add(1);
        for j in &mut self.itens {
            if !j.h.is_null() && !janelas::viva(j.h) {
                self.vistas.remove(&(j.h as usize));
                j.h = null_mut();
            }
        }
        if let Some(t) = self.saindo {
            if self.itens.iter().all(|j| j.h.is_null()) && janelas::janelas_de(&janelas::processos_em(self.motor.pasta())).is_empty() {
                unsafe { PostMessageW(barra_hwnd(), WM_CLOSE, 0, 0) };
            } else if t.elapsed() > Duration::from_secs(15) {
                self.saindo = None;
                self.avisar("Uma janela ficou aberta: responda a ela e clique em Sair", Nivel::Alerta, 15);
            }
            return;
        }
        let pedida = self.itens.iter().filter_map(|j| j.pedida).min();
        if pedida.is_some() || self.tiques % 10 == 0 {
            self.procurar_janelas();
        }
        if pedida.is_some_and(|t| t.elapsed() > Duration::from_secs(90)) {
            for j in &mut self.itens {
                j.pedida = None;
            }
            self.avisar("O motor não abriu a janela: clique de novo", Nivel::Alerta, 20);
        }
        if self.tiques % 4 == 0 {
            self.ram = janelas::memoria_fisica().0;
        }
        if self.area_pendente > 0 {
            self.conferir_area(barra_hwnd());
        }
        self.laudos();
        if self.aviso.as_ref().is_some_and(|(_, ate)| Instant::now() > *ate) {
            self.aviso = None;
        }
    }

    fn area_mudou(&mut self, barra: HWND) {
        self.conferir_area(barra);
    }

    fn aviso(&self) -> Option<Aviso> {
        self.aviso.as_ref().map(|(a, _)| a.clone())
    }

    fn memoria(&self) -> Option<Aviso> {
        // Arredonda para não redesenhar a cada tique.
        let mb = (self.ram >> 20) / 10 * 10;
        let nivel = if self.ram < RAM_BAIXA { Nivel::Alerta } else { Nivel::Normal };
        Some(Aviso { texto: format!("RAM livre: {mb} MB"), nivel })
    }
}
