//! Barra fina no topo da tela (AppBar), desenhada com GDI.
//!
//! O mouse não ativa a barra (WS_EX_NOACTIVATE + MA_NOACTIVATE): a janela do motor segue ativa.
//! Para usar pelo teclado, Ctrl+Alt+B dá o foco à barra e Esc o devolve.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::{offset_of, size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::registro;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Estado {
    Fechado,
    Aberto,
    Ativo,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Botao {
    pub rotulo: String,
    pub estado: Estado,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nivel {
    Normal,
    Bom,
    Alerta,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Aviso {
    pub texto: String,
    pub nivel: Nivel,
}

pub trait App {
    fn botoes(&self) -> Vec<Botao>;
    fn clicar(&mut self, i: usize);
    fn recarregar(&mut self);
    /// `true` fecha a barra.
    fn sair(&mut self) -> bool;
    /// A cada 500 ms.
    fn tique(&mut self);
    /// A área de transferência mudou (inclusive por ação do próprio App).
    fn area_mudou(&mut self, barra: HWND);
    fn aviso(&self) -> Option<Aviso>;
    fn memoria(&self) -> Option<Aviso>;
}

const CLASSE: &str = "NavegadorWin7Barra";
const TITULO: &str = "Navegador";
const WM_APPBAR: u32 = WM_APP + 1;
/// Fim do teste de abertura.
const WM_FIM: u32 = WM_APP + 2;
const TIMER: usize = 1;
const ATALHO: i32 = 1;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

// ---------------------------------------------------------------- caixas de mensagem

static MOSTRANDO_ERRO: AtomicBool = AtomicBool::new(false);

/// Há uma caixa de erro esperando resposta: a demora é de quem lê, não do programa.
pub fn mostrando_erro() -> bool {
    MOSTRANDO_ERRO.load(Ordering::Relaxed)
}

pub fn erro(titulo: &str, texto: &str) {
    MOSTRANDO_ERRO.store(true, Ordering::Relaxed);
    let (texto, titulo) = (w(texto), w(titulo));
    // Sem dono, MB_TASKMODAL desabilita a barra enquanto a caixa estiver aberta.
    let tipo = MB_OK | MB_ICONERROR | MB_TASKMODAL | MB_TOPMOST | MB_SETFOREGROUND;
    unsafe { MessageBoxW(null_mut(), texto.as_ptr(), titulo.as_ptr(), tipo) };
    MOSTRANDO_ERRO.store(false, Ordering::Relaxed);
}

// ---------------------------------------------------------------- instância única

/// Se já há uma barra nesta sessão, traz à frente e devolve `true`.
/// O mutex cobre o intervalo em que a primeira instância ainda não criou a janela.
pub fn ja_aberta() -> bool {
    unsafe {
        let classe = w(CLASSE);
        // O handle fica aberto até o processo acabar, de propósito.
        let mutex = CreateMutexW(null(), 0, w(&format!("Local\\{CLASSE}")).as_ptr());
        for _ in 0..100 {
            let h = FindWindowW(classe.as_ptr(), null());
            if !h.is_null() && IsWindowVisible(h) != 0 {
                if IsHungAppWindow(h) == 0 {
                    SetForegroundWindow(h);
                    return true;
                }
                break;
            }
            if mutex.is_null() {
                return false;
            }
            // Livre ou abandonado: agora é nosso. Ocupado: a outra está abrindo ou saindo.
            if WaitForSingleObject(mutex, 100) != WAIT_TIMEOUT {
                return false;
            }
        }
        // Outra cópia está presa sem responder: sai ela e fica esta.
        crate::janelas::encerrar_copias();
        WaitForSingleObject(mutex, 5000);
        false
    }
}

// ---------------------------------------------------------------- aparência

const fn cor(rgb: u32) -> COLORREF {
    (rgb & 0xFF) << 16 | rgb & 0xFF00 | rgb >> 16
}

#[derive(Clone, Copy)]
struct Cores {
    fundo: COLORREF,
    texto: COLORREF,
    apagado: COLORREF,
    linha: COLORREF,
    destaque: COLORREF,
    bom: COLORREF,
    alerta: COLORREF,
    /// (fundo, texto) do botão ativo, sob o mouse e pressionado.
    ativo: (COLORREF, COLORREF),
    sobre: (COLORREF, COLORREF),
    pressionado: (COLORREF, COLORREF),
}

/// HIGHCONTRASTW; declarada aqui para não puxar a feature Win32_UI_Accessibility.
#[repr(C)]
struct AltoContraste {
    tamanho: u32,
    opcoes: u32,
    esquema: *mut u16,
}

fn cores() -> Cores {
    unsafe {
        let tamanho = size_of::<AltoContraste>() as u32;
        let mut ac = AltoContraste { tamanho, opcoes: 0, esquema: null_mut() };
        let ok = SystemParametersInfoW(SPI_GETHIGHCONTRAST, tamanho, &mut ac as *mut _ as *mut c_void, 0);
        if ok != 0 && ac.opcoes & 1 != 0 {
            let texto = GetSysColor(COLOR_WINDOWTEXT);
            let selecao = (GetSysColor(COLOR_HIGHLIGHT), GetSysColor(COLOR_HIGHLIGHTTEXT));
            return Cores {
                fundo: GetSysColor(COLOR_WINDOW),
                texto,
                apagado: texto,
                linha: texto,
                destaque: texto,
                bom: texto,
                alerta: texto,
                ativo: selecao,
                sobre: selecao,
                pressionado: selecao,
            };
        }
    }
    let (texto, destaque) = (cor(0x1F2A30), cor(0x0F5F73));
    Cores {
        fundo: cor(0xF3F4F5),
        texto,
        apagado: cor(0x5E6A72),
        linha: cor(0xCDD3D7),
        destaque,
        bom: cor(0x1E6B3A),
        alerta: cor(0x9A4B00),
        ativo: (cor(0xFFFFFF), destaque),
        sobre: (cor(0xE4E8EA), texto),
        pressionado: (cor(0xD3D9DD), texto),
    }
}

struct Fonte(HFONT);

impl Fonte {
    fn nova(pt: i32, dpi: i32) -> Fonte {
        unsafe {
            let mut f: LOGFONTW = zeroed();
            f.lfHeight = -((pt * dpi + 36) / 72);
            f.lfWeight = FW_NORMAL as i32;
            f.lfCharSet = DEFAULT_CHARSET;
            f.lfQuality = CLEARTYPE_QUALITY;
            for (d, s) in f.lfFaceName.iter_mut().zip("Segoe UI".encode_utf16()) {
                *d = s;
            }
            Fonte(CreateFontIndirectW(&f))
        }
    }
}

impl Drop for Fonte {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.0) };
    }
}

// ---------------------------------------------------------------- estado

/// O que está na tela; só se redesenha quando muda.
#[derive(PartialEq, Default)]
struct Quadro {
    botoes: Vec<Botao>,
    aviso: Option<Aviso>,
    memoria: Option<Aviso>,
}

#[derive(Default)]
struct Arranjo {
    /// Destinos, depois "Recarregar" e "Sair".
    itens: Vec<RECT>,
    aviso: RECT,
    memoria: RECT,
    divisa: i32,
}

/// Só há referências compartilhadas a esta estrutura, porque a janela é reentrante
/// (MessageBox e SHAppBarMessage despacham mensagens). Nenhum empréstimo de `quadro`
/// ou `arranjo` atravessa chamada que possa despachar.
struct Barra {
    app: RefCell<Box<dyn App>>,
    quadro: RefCell<Quadro>,
    arranjo: RefCell<Arranjo>,
    cores: Cell<Cores>,
    fonte: Fonte,
    fonte_menor: Fonte,
    dpi: i32,
    dica: Cell<HWND>,
    sobre: Cell<Option<usize>>,
    pressionado: Cell<Option<usize>>,
    foco: Cell<usize>,
    /// Mostra o contorno de foco (só depois de usar o teclado).
    teclado: Cell<bool>,
    /// Janela que estava ativa antes do atalho; Esc volta a ela.
    anterior: Cell<HWND>,
    rastreando: Cell<bool>,
    registrada: Cell<bool>,
    posicionando: Cell<bool>,
    area_pendente: Cell<bool>,
    msg_barra_criada: u32,
}

impl Barra {
    fn px(&self, v: i32) -> i32 {
        (v * self.dpi + 48) / 96
    }

    /// Chama o App se ele estiver livre; ocupado (uma caixa dele está aberta), devolve None.
    fn com_app<R>(&self, f: impl FnOnce(&mut dyn App) -> R) -> Option<R> {
        let mut app = self.app.try_borrow_mut().ok()?;
        Some(f(&mut **app))
    }

    // ------------------------------------------------------------ AppBar

    fn appbar(&self, h: HWND, msg: u32) {
        unsafe {
            let mut d: APPBARDATA = zeroed();
            d.cbSize = size_of::<APPBARDATA>() as u32;
            d.hWnd = h;
            SHAppBarMessage(msg, &mut d);
        }
    }

    fn registrar(&self, h: HWND) {
        unsafe {
            let mut d: APPBARDATA = zeroed();
            d.cbSize = size_of::<APPBARDATA>() as u32;
            d.hWnd = h;
            d.uCallbackMessage = WM_APPBAR;
            // Falha se já estava registrada; nesse caso continua valendo.
            if SHAppBarMessage(ABM_NEW, &mut d) != 0 {
                self.registrada.set(true);
            }
        }
        self.posicionar(h);
    }

    fn remover(&self, h: HWND) {
        if self.registrada.replace(false) {
            self.appbar(h, ABM_REMOVE);
        }
    }

    fn posicionar(&self, h: HWND) {
        if self.posicionando.replace(true) {
            return;
        }
        unsafe {
            let altura = self.px(38);
            let mut d: APPBARDATA = zeroed();
            d.cbSize = size_of::<APPBARDATA>() as u32;
            d.hWnd = h;
            d.uEdge = ABE_TOP;
            // Primário: origem em (0, 0).
            d.rc = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: altura };
            if self.registrada.get() {
                SHAppBarMessage(ABM_QUERYPOS, &mut d);
                d.rc.bottom = d.rc.top + altura;
                SHAppBarMessage(ABM_SETPOS, &mut d);
            }
            let r = d.rc;
            let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER;
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, altura, flags);
        }
        self.posicionando.set(false);
    }

    // ------------------------------------------------------------ conteúdo

    fn atualizar(&self, h: HWND) {
        let novo = match self.app.try_borrow() {
            Ok(a) => Quadro { botoes: a.botoes(), aviso: a.aviso(), memoria: a.memoria() },
            Err(_) => return,
        };
        if *self.quadro.borrow() == novo {
            return;
        }
        let antes = self.quadro.replace(novo).botoes.len();
        if antes != self.quadro.borrow().botoes.len() {
            // Os índices mudaram de dono.
            self.sobre.set(None);
            self.pressionado.set(None);
            self.foco.set(0);
        }
        self.arranjar(h);
    }

    fn arranjar(&self, h: HWND) {
        unsafe {
            let mut area: RECT = zeroed();
            GetClientRect(h, &mut area);
            let (largura, altura) = (area.right, area.bottom);

            let dc = GetDC(h);
            let antiga = SelectObject(dc, self.fonte.0);
            let medir = |s: &str| {
                let t: Vec<u16> = s.encode_utf16().collect();
                let mut tam: SIZE = zeroed();
                GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32, &mut tam);
                tam.cx
            };
            let folga = self.px(14);
            let q = self.quadro.borrow();
            let mut larguras: Vec<i32> = q.botoes.iter().map(|b| medir(&b.rotulo) + 2 * folga).collect();
            let recarregar = medir("Recarregar") + 2 * folga;
            let sair = medir("Sair") + 2 * folga;
            SelectObject(dc, self.fonte_menor.0);
            let medir_aviso = |a: &Option<Aviso>| a.as_ref().map_or(0, |a| medir(&a.texto) + folga);
            let (l_aviso, l_memoria) = (medir_aviso(&q.aviso), medir_aviso(&q.memoria));
            drop(q);
            SelectObject(dc, antiga);
            ReleaseDC(h, dc);

            let ret = |x: i32, l: i32| RECT { left: x, top: 0, right: x + l, bottom: altura };
            // Margem morta à direita: quem joga o mouse no canto para fechar a janela não acerta "Sair".
            let x_sair = largura - self.px(10) - sair;
            let x_recarregar = x_sair - recarregar;
            let livre = (x_recarregar - self.px(8)).max(0);

            // Falta de espaço: encolhe o aviso, some a memória, por fim os destinos encolhem.
            let soma: i32 = larguras.iter().sum();
            if soma > livre {
                larguras.iter_mut().for_each(|l| *l = *l * livre / soma);
            }
            let mut a = Arranjo { divisa: x_recarregar - self.px(4), ..Default::default() };
            let mut x = 0;
            for l in larguras {
                a.itens.push(ret(x, l));
                x += l;
            }
            a.itens.push(ret(x_recarregar, recarregar));
            a.itens.push(ret(x_sair, sair));

            let mut fim = livre;
            if l_memoria > 0 && x + l_memoria <= fim {
                fim -= l_memoria;
                a.memoria = ret(fim, l_memoria - folga);
            }
            let l = l_aviso.min(fim - x - folga);
            if l_aviso > 0 && l >= self.px(60) {
                a.aviso = ret(fim - l, l - folga);
            }
            let r_aviso = a.aviso;
            self.arranjo.replace(a);
            self.por_dica(h, r_aviso);
            InvalidateRect(h, null(), 0);
        }
    }

    // ------------------------------------------------------------ dica do aviso cortado

    fn criar_dica(&self, h: HWND) {
        unsafe {
            let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
            InitCommonControlsEx(&icc);
            let dica = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                TOOLTIPS_CLASSW,
                null(),
                WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
                0,
                0,
                0,
                0,
                h,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if !dica.is_null() {
                SendMessageW(dica, TTM_SETMAXTIPWIDTH, 0, self.px(480) as LPARAM);
                let vazio = [0u16];
                let mut t = ferramenta(h, zeroed(), vazio.as_ptr());
                SendMessageW(dica, TTM_ADDTOOLW, 0, &mut t as *mut _ as LPARAM);
                self.dica.set(dica);
            }
        }
    }

    fn por_dica(&self, h: HWND, r: RECT) {
        let dica = self.dica.get();
        if dica.is_null() {
            return;
        }
        let texto = w(self.quadro.borrow().aviso.as_ref().map_or("", |a| &a.texto));
        let mut t = ferramenta(h, r, texto.as_ptr());
        unsafe {
            SendMessageW(dica, TTM_NEWTOOLRECTW, 0, &mut t as *mut _ as LPARAM);
            SendMessageW(dica, TTM_UPDATETIPTEXTW, 0, &mut t as *mut _ as LPARAM);
        }
    }

    // ------------------------------------------------------------ desenho

    fn pintar(&self, h: HWND) {
        unsafe {
            let mut ps: PAINTSTRUCT = zeroed();
            let tela = BeginPaint(h, &mut ps);
            if tela.is_null() {
                return;
            }
            let mut r: RECT = zeroed();
            GetClientRect(h, &mut r);
            let dc = CreateCompatibleDC(tela);
            let bmp = CreateCompatibleBitmap(tela, r.right, r.bottom);
            if !dc.is_null() && !bmp.is_null() {
                let bmp_antigo = SelectObject(dc, bmp);
                let fonte_antiga = SelectObject(dc, self.fonte.0);
                self.desenhar(dc, r);
                BitBlt(tela, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
                SelectObject(dc, fonte_antiga);
                SelectObject(dc, bmp_antigo);
            }
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            EndPaint(h, &ps);
        }
    }

    unsafe fn desenhar(&self, dc: HDC, area: RECT) {
        let c = self.cores.get();
        let q = self.quadro.borrow();
        let a = self.arranjo.borrow();
        unsafe {
            SetBkMode(dc, TRANSPARENT as i32);
            encher(dc, &area, c.fundo);
            encher(dc, &RECT { top: area.bottom - 1, ..area }, c.linha);
            let recuo = self.px(10);
            encher(dc, &RECT { left: a.divisa, top: recuo, right: a.divisa + 1, bottom: area.bottom - recuo }, c.linha);

            let folga = self.px(14);
            for (i, r) in a.itens.iter().enumerate() {
                let (rotulo, estado) = match q.botoes.get(i) {
                    Some(b) => (b.rotulo.as_str(), Some(b.estado)),
                    None if i == q.botoes.len() => ("Recarregar", None),
                    None => ("Sair", None),
                };
                let ativo = estado == Some(Estado::Ativo);
                let sob_mouse = self.sobre.get() == Some(i);
                let par = match self.pressionado.get() {
                    Some(p) if p == i && sob_mouse => Some(c.pressionado),
                    None if sob_mouse && !ativo => Some(c.sobre),
                    _ if ativo => Some(c.ativo),
                    _ => None,
                };
                if let Some((fundo, _)) = par {
                    encher(dc, &RECT { bottom: r.bottom - 1, ..*r }, fundo);
                }
                let tinta = match par {
                    Some((_, t)) => t,
                    None if estado == Some(Estado::Fechado) => c.apagado,
                    None => c.texto,
                };
                texto(dc, rotulo, RECT { left: r.left + folga, right: r.right - folga, ..*r }, tinta, DT_CENTER);

                match estado {
                    Some(Estado::Ativo) => encher(dc, &RECT { top: r.bottom - self.px(3), ..*r }, c.destaque),
                    Some(Estado::Aberto) => {
                        let d = self.px(5);
                        let (x, y) = ((r.left + r.right - d) / 2, r.bottom - self.px(3) - d);
                        let cor = if par.is_some() { tinta } else { c.destaque };
                        SetDCBrushColor(dc, cor);
                        SetDCPenColor(dc, cor);
                        let pincel = SelectObject(dc, GetStockObject(DC_BRUSH));
                        let pena = SelectObject(dc, GetStockObject(DC_PEN));
                        Ellipse(dc, x, y, x + d, y + d);
                        SelectObject(dc, pena);
                        SelectObject(dc, pincel);
                    }
                    _ => {}
                }
                if self.teclado.get() && self.foco.get() == i {
                    SetDCBrushColor(dc, if par.is_some() { tinta } else { c.destaque });
                    for n in 3..5 {
                        let n = self.px(n);
                        let f = RECT { left: r.left + n, top: r.top + n, right: r.right - n, bottom: r.bottom - n };
                        FrameRect(dc, &f, GetStockObject(DC_BRUSH));
                    }
                }
            }

            SelectObject(dc, self.fonte_menor.0);
            for (aviso, r) in [(&q.aviso, a.aviso), (&q.memoria, a.memoria)] {
                if let Some(v) = aviso.as_ref().filter(|_| r.right > r.left) {
                    let tinta = match v.nivel {
                        Nivel::Normal => c.texto,
                        Nivel::Bom => c.bom,
                        Nivel::Alerta => c.alerta,
                    };
                    texto(dc, &v.texto, r, tinta, DT_LEFT);
                }
            }
        }
    }

    // ------------------------------------------------------------ entrada

    fn item_em(&self, l: LPARAM) -> Option<usize> {
        // Coordenadas com sinal: com a captura, o mouse pode estar fora da janela.
        let (x, y) = (l as u16 as i16 as i32, (l >> 16) as u16 as i16 as i32);
        self.arranjo.borrow().itens.iter().position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    fn acionar(&self, h: HWND, i: usize) {
        unsafe { UpdateWindow(h) }; // mostra o botão solto antes de uma ação demorada
        let n = self.quadro.borrow().botoes.len();
        if i < n {
            self.com_app(|a| a.clicar(i));
        } else if i == n {
            self.com_app(|a| a.recarregar());
        } else {
            self.fechar(h);
        }
        // Se a janela foi destruída, não há o que atualizar.
        if unsafe { IsWindow(h) } != 0 {
            self.atualizar(h);
        }
    }

    fn fechar(&self, h: HWND) {
        if self.com_app(|a| a.sair()) == Some(true) {
            unsafe { DestroyWindow(h) };
        }
    }

    fn tecla(&self, h: HWND, vk: u16, repetida: bool) {
        let n = self.arranjo.borrow().itens.len();
        if n == 0 {
            return;
        }
        let i = self.foco.get().min(n - 1);
        let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
        let novo = match vk {
            VK_TAB if shift => (i + n - 1) % n,
            VK_LEFT => (i + n - 1) % n,
            VK_TAB | VK_RIGHT => (i + 1) % n,
            VK_HOME => 0,
            VK_END => n - 1,
            VK_RETURN | VK_SPACE => {
                if !repetida {
                    self.acionar(h, i);
                }
                return;
            }
            VK_ESCAPE => {
                let antes = self.anterior.get();
                if !antes.is_null() && antes != h {
                    unsafe { SetForegroundWindow(antes) };
                }
                return;
            }
            _ => return,
        };
        // A primeira tecla só mostra onde está o foco.
        if self.teclado.replace(true) {
            self.foco.set(novo);
        }
        unsafe { InvalidateRect(h, null(), 0) };
    }

    // ------------------------------------------------------------ mensagens

    /// None: segue para DefWindowProcW.
    unsafe fn mensagem(&self, h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        unsafe {
            match msg {
                WM_PAINT => self.pintar(h),
                WM_ERASEBKGND => return Some(1),
                WM_SIZE => self.arranjar(h),

                WM_TIMER if wp == TIMER => {
                    if self.area_pendente.get() && self.com_app(|a| a.area_mudou(h)).is_some() {
                        self.area_pendente.set(false);
                    }
                    self.com_app(|a| a.tique());
                    self.atualizar(h);
                }
                WM_CLIPBOARDUPDATE => {
                    // App ocupado: fica para o próximo tique.
                    if self.com_app(|a| a.area_mudou(h)).is_none() {
                        self.area_pendente.set(true);
                    }
                    self.atualizar(h);
                }

                WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as LRESULT),
                WM_MOUSEMOVE => {
                    if !self.rastreando.get() {
                        let mut t = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        };
                        self.rastreando.set(TrackMouseEvent(&mut t) != 0);
                    }
                    let i = self.item_em(lp);
                    if self.sobre.replace(i) != i {
                        InvalidateRect(h, null(), 0);
                    }
                }
                WM_MOUSELEAVE => {
                    self.rastreando.set(false);
                    if self.sobre.take().is_some() {
                        InvalidateRect(h, null(), 0);
                    }
                }
                WM_LBUTTONDOWN => {
                    let i = self.item_em(lp);
                    if i.is_some() {
                        self.sobre.set(i);
                        self.pressionado.set(i);
                        SetCapture(h);
                        InvalidateRect(h, null(), 0);
                    }
                }
                WM_LBUTTONUP => {
                    // Antes de ReleaseCapture, que envia WM_CAPTURECHANGED.
                    let p = self.pressionado.take();
                    if let Some(i) = p {
                        ReleaseCapture();
                        InvalidateRect(h, null(), 0);
                        if self.item_em(lp) == Some(i) {
                            self.acionar(h, i);
                        }
                    }
                }
                WM_CAPTURECHANGED => {
                    if self.pressionado.take().is_some() {
                        InvalidateRect(h, null(), 0);
                    }
                }

                WM_HOTKEY => {
                    let atual = GetForegroundWindow();
                    if atual != h {
                        self.anterior.set(atual);
                        let ativo = self.quadro.borrow().botoes.iter().position(|b| b.estado == Estado::Ativo);
                        self.foco.set(ativo.unwrap_or(0));
                        SetForegroundWindow(h);
                    }
                    self.teclado.set(true);
                    InvalidateRect(h, null(), 0);
                }
                WM_KEYDOWN => self.tecla(h, wp as u16, lp & (1 << 30) != 0),
                WM_KILLFOCUS => {
                    self.teclado.set(false);
                    InvalidateRect(h, null(), 0);
                }

                WM_APPBAR => match wp as u32 {
                    ABN_POSCHANGED => self.posicionar(h),
                    ABN_FULLSCREENAPP => {
                        let ordem = if lp != 0 { HWND_BOTTOM } else { HWND_TOPMOST };
                        SetWindowPos(h, ordem, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                    }
                    _ => {}
                },
                WM_DISPLAYCHANGE => self.posicionar(h),
                WM_ACTIVATE | WM_WINDOWPOSCHANGED => {
                    if self.registrada.get() {
                        self.appbar(h, if msg == WM_ACTIVATE { ABM_ACTIVATE } else { ABM_WINDOWPOSCHANGED });
                    }
                    return None; // DefWindowProcW dá o foco e gera WM_SIZE
                }
                // O Explorer reiniciou e esqueceu as barras registradas.
                m if m == self.msg_barra_criada && m != 0 => self.registrar(h),

                WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
                    self.cores.set(cores());
                    InvalidateRect(h, null(), 0);
                    return None;
                }

                WM_CLOSE => self.fechar(h),
                WM_FIM => {
                    DestroyWindow(h);
                }
                WM_ENDSESSION => {
                    if wp != 0 {
                        self.remover(h);
                    }
                }
                WM_DESTROY => {
                    KillTimer(h, TIMER);
                    UnregisterHotKey(h, ATALHO);
                    RemoveClipboardFormatListener(h);
                    self.remover(h);
                    PostQuitMessage(0);
                }
                _ => return None,
            }
        }
        Some(0)
    }
}

fn ferramenta(h: HWND, rect: RECT, texto: *const u16) -> TTTOOLINFOW {
    let mut t: TTTOOLINFOW = unsafe { zeroed() };
    // Tamanho sem lpReserved: aceito pela comctl32 5 (sem manifesto) e pela 6.
    t.cbSize = offset_of!(TTTOOLINFOW, lpReserved) as u32;
    t.uFlags = TTF_SUBCLASS;
    t.hwnd = h;
    t.uId = 1;
    t.rect = rect;
    t.lpszText = texto as *mut u16;
    t
}

/// O pincel do DC dispensa criar e guardar um por cor.
unsafe fn encher(dc: HDC, r: &RECT, c: COLORREF) {
    unsafe {
        SetDCBrushColor(dc, c);
        FillRect(dc, r, GetStockObject(DC_BRUSH));
    }
}

unsafe fn texto(dc: HDC, s: &str, mut r: RECT, c: COLORREF, alinhar: u32) {
    let t: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        SetTextColor(dc, c);
        let modo = alinhar | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
        DrawTextW(dc, t.as_ptr(), t.len() as i32, &mut r, modo);
    }
}

unsafe extern "system" fn procedimento(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let c = &*(lp as *const CREATESTRUCTW);
            SetWindowLongPtrW(h, GWLP_USERDATA, c.lpCreateParams as _);
        }
        let b = GetWindowLongPtrW(h, GWLP_USERDATA) as *const Barra;
        if msg == WM_NCDESTROY {
            SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        } else if let Some(b) = b.as_ref() {
            if let Some(r) = b.mensagem(h, msg, wp, lp) {
                return r;
            }
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

/// Cria a barra e roda o laço de mensagens até ela fechar.
pub fn rodar(app: Box<dyn App>, teste: bool) -> i32 {
    unsafe {
        let tela = GetDC(null_mut());
        let dpi = match GetDeviceCaps(tela, LOGPIXELSY as i32) {
            d if d > 0 => d,
            _ => 96,
        };
        ReleaseDC(null_mut(), tela);

        // Vive nesta pilha até depois do laço; a janela guarda só o ponteiro.
        let barra = Barra {
            app: RefCell::new(app),
            quadro: RefCell::default(),
            arranjo: RefCell::default(),
            cores: Cell::new(cores()),
            fonte: Fonte::nova(10, dpi),
            fonte_menor: Fonte::nova(9, dpi),
            dpi,
            dica: Cell::new(null_mut()),
            sobre: Cell::new(None),
            pressionado: Cell::new(None),
            foco: Cell::new(0),
            teclado: Cell::new(false),
            anterior: Cell::new(null_mut()),
            rastreando: Cell::new(false),
            registrada: Cell::new(false),
            posicionando: Cell::new(false),
            area_pendente: Cell::new(false),
            msg_barra_criada: RegisterWindowMessageW(w("TaskbarCreated").as_ptr()),
        };

        let instancia = GetModuleHandleW(null());
        let (classe, titulo) = (w(CLASSE), w(TITULO));
        let mut wc: WNDCLASSEXW = zeroed();
        wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(procedimento);
        wc.hInstance = instancia;
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.lpszClassName = classe.as_ptr();
        RegisterClassExW(&wc);

        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            classe.as_ptr(),
            titulo.as_ptr(),
            WS_POPUP,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            barra.px(38),
            null_mut(),
            null_mut(),
            instancia,
            &barra as *const Barra as *const c_void,
        );
        if h.is_null() {
            registro::erro(&format!("Não foi possível criar a barra do navegador: {}", std::io::Error::last_os_error()));
            return registro::SAIDA_ERRO;
        }

        barra.criar_dica(h);
        barra.atualizar(h);
        // Na tela antes de falar com o Explorer, que pode demorar a responder.
        ShowWindow(h, SW_SHOWNOACTIVATE);
        UpdateWindow(h);
        registro::visivel();
        barra.registrar(h);
        registro::anotar("espaço no topo reservado");
        AddClipboardFormatListener(h);
        RegisterHotKey(h, ATALHO, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'B' as u32);
        SetTimer(h, TIMER, 500, None);
        if teste {
            let alvo = h as usize;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(2));
                PostMessageW(alvo as HWND, WM_FIM, 0, 0);
            });
        }

        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        // Se o laço acabou por outro motivo, a janela não pode sobreviver à `barra`.
        if IsWindow(h) != 0 {
            DestroyWindow(h);
        }
        m.wParam as i32
    }
}
