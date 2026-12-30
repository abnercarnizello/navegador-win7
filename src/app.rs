//! Junta tudo: botões, janelas do motor, laudo copiado e limpeza ao sair.

use crate::area::{self, Feito};
use crate::barra::{self, App, Aviso, Botao, Estado, Nivel};
use crate::config::{self, Config, Destino};
use crate::janelas;
use crate::motor::{self, Motor};
use crate::registro;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::ptr::null_mut;
use std::time::{Duration, Instant, SystemTime};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};

// windows-sys pega CoTaskMemFree da combase.dll, que o Windows 7 não tem.
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(p: *const std::ffi::c_void);
}

/// Abaixo disso o PC começa a trocar memória com o disco.
const RAM_BAIXA: u64 = 200 << 20;

struct Janela {
    destino: Destino,
    h: HWND,
}

struct Navegador {
    cfg: Config,
    motor: Motor,
    perfil: PathBuf,
    downloads: PathBuf,
    itens: Vec<Janela>,
    /// Um pedido por vez ao motor: dois processos subindo no mesmo perfil brigam.
    fila: Vec<usize>,
    abrindo: Option<(usize, Instant)>,
    /// Último processo do motor que abrimos, para saber com que código saiu.
    filho: Option<Child>,
    /// O primeiro destino abre depois que a barra já está na tela.
    comecou: bool,
    /// Janela que apareceu e logo sumiu: o motor pode trocá-la por outra ao iniciar.
    trocando: Option<(usize, Instant)>,
    ligada: Instant,
    /// Janelas que já existiam antes do pedido em curso.
    vistas: HashSet<usize>,
    /// Última janela nossa que esteve ativa.
    ultima: HWND,
    inicio: SystemTime,
    tiques: u32,
    aviso: Option<(Aviso, Instant)>,
    ram: u64,
    area_vista: u32,
    area_pendente: u8,
    /// Número da área logo depois da última cópia vinda daqui.
    area_nossa: Option<u32>,
    laudos_feitos: HashSet<(PathBuf, SystemTime)>,
    laudo_tentativas: u8,
    /// Laudos já na área, a apagar daqui a pouco: na hora, o motor acusaria erro no download.
    apagar: Vec<(PathBuf, Instant)>,
    saindo: Option<Instant>,
    fim: bool,
}

pub fn iniciar(teste: Option<&str>) -> i32 {
    registro::etapa("procurando outra cópia aberta");
    if teste.is_none() && barra::ja_aberta() {
        registro::anotar("já havia uma barra na tela: veio para a frente");
        return 0;
    }
    registro::vigiar();
    if let Some(como) = teste.and_then(|t| t.strip_prefix("--teste=")) {
        registro::provocar(como);
    }
    match montar(teste.is_some()) {
        Ok(n) => barra::rodar(Box::new(n), teste.is_some()),
        Err(e) => {
            registro::erro(&e);
            registro::SAIDA_ERRO
        }
    }
}

fn montar(teste: bool) -> Result<Navegador, String> {
    registro::etapa("lendo navegador.ini");
    let exe = std::env::current_exe().map_err(|e| format!("Não achei a pasta do programa: {e}"))?;
    let base = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
    let ini = base.join("navegador.ini");
    let texto = match fs::read(&ini) {
        Ok(b) => String::from_utf8(b).map_err(|_| "O navegador.ini não está em UTF-8. Salve de novo como UTF-8.".to_string())?,
        Err(_) => {
            let _ = fs::write(&ini, config::PADRAO.replace("\r\n", "\n").replace('\n', "\r\n"));
            config::PADRAO.to_string()
        }
    };
    let cfg = config::ler(&texto);
    registro::etapa("procurando o motor");
    let pasta_motor = base.join(&cfg.motor);
    let motor = motor::achar(&[base.join("motor64"), pasta_motor.clone()], janelas::windows64()).ok_or_else(|| {
        let falta = if janelas::windows64() { base.join("motor64") } else { pasta_motor };
        format!("Falta o motor em {}.\n\nExtraia ali o pacote do motor, como diz o LEIA-ME, e abra de novo.", falta.display())
    })?;

    registro::anotar(&format!("motor: {:?} de {} bits", motor.tipo, motor.bits));
    registro::etapa("lendo a pasta dos laudos");
    let laudos = base.join(&cfg.laudos);
    let _ = fs::create_dir_all(&laudos);
    let mut destinos = cfg.destinos.clone();
    destinos.extend(geradores(&laudos));
    if destinos.is_empty() {
        return Err("Nenhum destino: preencha o navegador.ini ou ponha um gerador .html na pasta laudos.".into());
    }

    registro::anotar(&format!("botões: {}", destinos.len()));
    registro::etapa("preparando o perfil");
    let perfil = base.join("perfil");
    let downloads = pasta_downloads().unwrap_or_else(|| base.join("downloads"));
    if janelas::processos_em(motor.pasta()).is_empty() {
        if cfg.apagar_tudo_ao_sair {
            // O Windows pode ter sido desligado sem passar pelo Sair.
            let _ = fs::remove_dir_all(&perfil);
        }
        motor.preparar(&perfil, &downloads, &cfg).map_err(|e| {
            format!("Não consegui gravar em {}: {e}.\n\nPonha o programa numa pasta sua, como C:\\Navegador.", perfil.display())
        })?;
    }

    let itens = destinos.into_iter().map(|destino| Janela { destino, h: null_mut() }).collect();
    let dica = (janelas::windows64() && motor.tipo == motor::Tipo::Chromium && motor.bits == 32).then(|| {
        let texto = "Motor de 32 bits: o de 64 gasta bem menos memória (veja o LEIA-ME)".into();
        (Aviso { texto, nivel: Nivel::Alerta }, Instant::now() + Duration::from_secs(60))
    });
    registro::etapa("criando a barra");
    Ok(Navegador {
        cfg, motor, perfil, downloads, itens,
        fila: Vec::new(), abrindo: None, filho: None, comecou: teste, trocando: None, ligada: Instant::now(),
        vistas: HashSet::new(), ultima: null_mut(), inicio: SystemTime::now(),
        tiques: 0, aviso: dica, ram: janelas::memoria_fisica().0,
        area_vista: area::numero(), area_pendente: 0, area_nossa: None,
        laudos_feitos: HashSet::new(), laudo_tentativas: 0, apagar: Vec::new(), saindo: None, fim: false,
    })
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
        // Sem conferir a pasta: num PC de rede, ela pode apontar para um servidor lento.
        let mut p = null_mut();
        let ok = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut p) >= 0 && !p.is_null();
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
        self.itens.iter().position(|j| !j.h.is_null() && j.h == self.ultima)
    }

    fn janelas_do_motor(&self) -> Vec<HWND> {
        janelas::janelas_de(&janelas::processos_em(self.motor.pasta()))
    }

    /// Passa ao motor o próximo pedido da fila.
    fn proxima(&mut self) {
        if self.abrindo.is_some() || self.fila.is_empty() {
            return;
        }
        let i = self.fila.remove(0);
        // O que já está aberto (popup do site, sessão que caiu) não é a janela deste pedido.
        self.vistas = self.janelas_do_motor().into_iter().map(|h| h as usize).collect();
        match self.motor.abrir(&self.perfil, &self.itens[i].destino.url) {
            Ok(filho) => {
                registro::anotar(&format!("pedido ao motor: botão {}", i + 1));
                self.filho = Some(filho);
                self.abrindo = Some((i, Instant::now()));
            }
            Err(e) => {
                registro::anotar(&format!("ERRO: o motor não abriu: {e}"));
                self.avisar(&format!("O motor não abriu: {e}"), Nivel::Alerta, 30);
            }
        }
    }

    /// Liga a janela que acabou de surgir ao destino pedido.
    fn esperar_janela(&mut self) {
        let trocando = self.trocando.take_if(|_| self.abrindo.is_none()).filter(|(_, t)| t.elapsed() < Duration::from_secs(5));
        let Some((i, desde)) = self.abrindo.or(trocando) else { return };
        let pids = janelas::processos_em(self.motor.pasta());
        if let Some(h) = janelas::janelas_de(&pids).into_iter().rfind(|h| !self.vistas.contains(&(*h as usize))) {
            registro::anotar(&format!("janela do botão {} aberta", i + 1));
            self.itens[i].h = h;
            self.abrindo = None;
            self.ligada = Instant::now();
            janelas::maximizar(h);
            janelas::trazer(h);
            self.ultima = h;
        } else if self.abrindo.is_none() {
            self.trocando = trocando;
        } else if pids.is_empty() && desde.elapsed() > Duration::from_secs(10) {
            self.abrindo = None;
            let codigo = self.filho.as_mut().and_then(|f| f.try_wait().ok().flatten()).and_then(|s| s.code());
            let codigo = codigo.map_or(String::new(), |c| format!(" (código 0x{c:08X})"));
            registro::anotar(&format!("ERRO: o motor fechou sozinho{codigo}"));
            self.avisar(&format!("O motor fechou sozinho{codigo}: clique de novo"), Nivel::Alerta, 30);
        } else if desde.elapsed() > Duration::from_secs(120) {
            self.abrindo = None;
            registro::anotar("ERRO: o motor não abriu a janela em 2 minutos");
            self.avisar("O motor não abriu a janela: clique de novo", Nivel::Alerta, 30);
        }
    }

    /// Laudo em RTF baixado agora pelo gerador vai para a área de transferência.
    fn laudos(&mut self) {
        let novos = area::laudos_baixados(&self.downloads, self.inicio);
        // Com mais de um, vale o mais recente.
        let Some((a, quando)) = novos.into_iter().filter(|l| !self.laudos_feitos.contains(l)).max_by_key(|l| l.1) else {
            self.laudo_tentativas = 0;
            return;
        };
        let feito = area::laudo_para_area(barra_hwnd(), &a);
        if !matches!(feito, Feito::Pronto) && self.laudo_tentativas < 20 {
            self.laudo_tentativas += 1;
            return;
        }
        self.laudo_tentativas = 0;
        if matches!(feito, Feito::Pronto) {
            self.area_vista = area::numero();
            self.area_nossa = Some(self.area_vista);
            self.avisar("Laudo formatado: cole com Ctrl+V", Nivel::Bom, 12);
            self.apagar.push((a.clone(), Instant::now()));
        } else {
            self.avisar("Não consegui ler o laudo: copie de novo", Nivel::Alerta, 12);
        }
        // Lembrado: não volta por cima do que você copiar depois.
        self.laudos_feitos.insert((a, quando));
    }

    fn conferir_area(&mut self, barra: HWND) {
        let n = area::numero();
        if n == self.area_vista {
            return;
        }
        // Só o que o próprio navegador copiou: a área dos outros programas não é da nossa conta.
        let dono = area::dono();
        if dono == 0 || !janelas::processos_em(self.motor.pasta()).contains(&dono) {
            self.area_vista = n;
            self.area_pendente = 0;
            return;
        }
        match area::acrescentar_rtf(barra) {
            Feito::Ocupada if self.area_pendente < 10 => self.area_pendente += 1,
            f => {
                self.area_pendente = 0;
                self.area_vista = area::numero();
                self.area_nossa = Some(self.area_vista);
                if matches!(f, Feito::Pronto) {
                    self.avisar("Copiado com formatação: cole com Ctrl+V", Nivel::Bom, 8);
                }
            }
        }
    }

    fn limpar(&self) {
        for (a, _) in &self.apagar {
            let _ = fs::remove_file(a);
        }
        if self.cfg.apagar_tudo_ao_sair {
            let _ = fs::remove_dir_all(&self.perfil);
            if self.area_nossa == Some(area::numero()) {
                area::esvaziar(barra_hwnd());
            }
        } else {
            for c in self.motor.caches() {
                let p = self.perfil.join(c);
                let _ = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
            }
        }
    }

    fn continuar_saida(&mut self, desde: Instant) {
        let pids = janelas::processos_em(self.motor.pasta());
        let abertas = janelas::janelas_de(&pids);
        if abertas.is_empty() {
            // Sem janelas o motor fecha sozinho; a limpeza espera ele soltar o perfil.
            if pids.is_empty() || desde.elapsed() > Duration::from_secs(40) {
                self.limpar();
                self.fim = true;
                unsafe { PostMessageW(barra_hwnd(), WM_CLOSE, 0, 0) };
            }
            return;
        }
        if self.abrindo.take().is_some() {
            // Janela pedida antes do Sair e que só apareceu agora.
            abertas.into_iter().for_each(janelas::fechar);
        } else if desde.elapsed() > Duration::from_secs(15) {
            self.saindo = None;
            self.avisar("Uma janela ficou aberta: responda a ela e clique em Sair", Nivel::Alerta, 15);
        }
    }
}

impl App for Navegador {
    fn botoes(&self) -> Vec<Botao> {
        let atual = self.atual();
        self.itens
            .iter()
            .enumerate()
            .map(|(i, j)| {
                let pedida = self.fila.contains(&i) || self.abrindo.is_some_and(|(a, _)| a == i);
                Botao {
                    rotulo: if pedida { format!("{}…", j.destino.nome) } else { j.destino.nome.clone() },
                    estado: match () {
                        _ if atual == Some(i) => Estado::Ativo,
                        _ if !j.h.is_null() => Estado::Aberto,
                        _ => Estado::Fechado,
                    },
                }
            })
            .collect()
    }

    fn clicar(&mut self, i: usize) {
        if self.saindo.is_some() || i >= self.itens.len() {
            return;
        }
        let h = self.itens[i].h;
        if !h.is_null() && janelas::viva(h) {
            janelas::trazer(h);
            self.ultima = h;
            return;
        }
        self.itens[i].h = null_mut();
        if !self.fila.contains(&i) && !self.abrindo.is_some_and(|(a, _)| a == i) {
            self.fila.push(i);
            self.proxima();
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
        if self.fim {
            return true;
        }
        self.fila.clear();
        // O site pode perguntar se quer mesmo sair (laudo não copiado); a resposta é de quem usa.
        self.janelas_do_motor().into_iter().for_each(janelas::fechar);
        self.saindo = Some(Instant::now());
        self.avisar("Fechando…", Nivel::Normal, 60);
        false
    }

    fn tique(&mut self) {
        self.tiques = self.tiques.wrapping_add(1);
        if !self.comecou {
            self.comecou = true;
            self.clicar(0);
        }
        let ativa = janelas::ativa();
        for (i, j) in self.itens.iter_mut().enumerate() {
            if !j.h.is_null() && !janelas::viva(j.h) {
                if j.h == self.ultima && self.ligada.elapsed() < Duration::from_secs(20) {
                    self.trocando = Some((i, Instant::now()));
                }
                j.h = null_mut();
            } else if !j.h.is_null() && j.h == ativa {
                self.ultima = ativa;
            }
        }
        if let Some(desde) = self.saindo {
            if !self.fim {
                self.continuar_saida(desde);
            }
            return;
        }
        self.esperar_janela();
        self.proxima();
        if self.tiques % 4 == 0 {
            self.ram = janelas::memoria_fisica().0;
        }
        if self.area_pendente > 0 {
            self.conferir_area(barra_hwnd());
        }
        if self.itens.iter().any(|j| !j.h.is_null()) {
            self.laudos();
        }
        self.apagar.retain(|(a, t)| t.elapsed() < Duration::from_secs(10) || (fs::remove_file(a).is_err() && a.exists()));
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
