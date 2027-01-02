/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Motor de páginas em Rust: o Servo com uma janela por endereço, tudo num processo só.
//!
//! Uso: chrome --user-data-dir=<pasta do perfil> --app=<endereço>
//! São os argumentos que a barra passa ao Chromium; os outros são ignorados. Se já houver um rodando com o mesmo perfil, ele recebe o endereço e este termina.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod baixar;
mod flash;
mod imprimir;
mod sistema;
mod teclas;
mod uso;
/// Onde o printing.rs do Sanderling procura a janela.
mod window {
    pub use winit::window::Window;
}

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use euclid::Scale;
use keyboard_types::{Key, Modifiers, NamedKey};
use servo::*;
use url::Url;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, StartCause, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{CursorIcon, Window, WindowId};

const LINHA: f64 = 38.0; // pontos por passo da roda, como no servoshell
const PAGINA_JS: &str = concat!(include_str!("pagina.js"), include_str!("flash.js"), include_str!("campos.js"), include_str!("caches.js"));
/// Separa HTML de texto no que o pagina.js manda para a área de transferência.
const MARCA: &str = "\u{1}html\u{1}";
/// Recados do pagina.js ao motor, por prompt(), que é síncrono: ler o guardado, guardar, baixar.
const LE: &str = "\u{1}le\u{1}";
const GUARDA: &str = "\u{1}guarda\u{1}";
const BAIXA: &str = "\u{1}baixa\u{1}";

enum Pedido {
    Acorda,
    Abre(String),
    /// Vem de outra linha de execução, como a que baixa arquivos.
    Avisa(String, Option<WebViewId>),
}

#[derive(Clone)]
struct Despertador(EventLoopProxy<Pedido>);

impl EventLoopWaker for Despertador {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }
    fn wake(&self) {
        let _ = self.0.send_event(Pedido::Acorda);
    }
}

struct Janela {
    window: Rc<Window>,
    contexto: Rc<WindowRenderingContext>,
    webview: WebView,
    mouse: Cell<DevicePoint>,
    teclas: RefCell<HashMap<InputEventId, KeyboardEvent>>,
    /// Quando devolver ao sistema a memória que só serviu para desenhar a página, e desde quando isso espera uma folga.
    faxina: Cell<Option<(Instant, Instant)>>,
    /// A faxina desenha a tela mais uma vez, e isso não pede outra.
    limpa_ate: Cell<Option<Instant>>,
    minimizada: Cell<bool>,
    coberta: Cell<bool>,
    /// Quando ver de novo se outra janela a cobre: enquanto ela desenha, ou para saber que voltou.
    olhar: Cell<Option<Instant>>,
}

impl Janela {
    /// Coberta por outra janela, a página não precisa animar. O winit só avisa disso fora do Windows.
    fn ve_se_cobrem(&self) {
        let coberta = !self.minimizada.get() && sistema::coberta(&self.window);
        self.olhar.set(coberta.then(|| Instant::now() + Duration::from_millis(250)));
        if self.coberta.replace(coberta) != coberta && !self.minimizada.get() {
            if coberta { self.webview.hide() } else { self.webview.show() }
        }
    }

    /// Marca a faxina para quando a tela parar, ou para daqui a pouco se ela nunca para.
    fn mexeu(&self) {
        let agora = Instant::now();
        if self.limpa_ate.get().is_none_or(|t| t < agora) {
            let desde = self.faxina.get().map_or(agora, |(_, desde)| desde);
            self.faxina.set(Some(((agora + FOLGA).min(desde + 10 * FOLGA), desde)));
        }
    }
}

/// Quanto a tela tem de ficar parada para a faxina.
const FOLGA: Duration = Duration::from_secs(3);
/// Quanto a página de onde se saiu ainda fica inteira, para Voltar ser na hora. Com algo digitado, dez vezes isso.
const GUARDA_PAGINA: Duration = Duration::from_secs(30);

/// Para medir: com MOTOR_MEMORIA=<arquivo>, grava nele, a cada 30 s, o que cada parte do Servo diz ocupar e, desde o
/// começo, o total de cada processo. Sem os endereços das páginas.
fn relatar_memoria(servo: &Servo, coberta: bool) -> Option<Instant> {
    let arquivo = std::env::var_os("MOTOR_MEMORIA")?;
    thread_local!(static QUANDO: Cell<Option<Instant>> = const { Cell::new(None) });
    static TOTAIS: Mutex<String> = Mutex::new(String::new());
    let (agora, depois) = (Instant::now(), Instant::now() + Duration::from_secs(30));
    let quando = QUANDO.get().unwrap_or(depois);
    QUANDO.set(Some(if quando <= agora { depois } else { quando }));
    if quando <= agora && let Ok(r) = GenericCallback::new(move |r: Result<profile_traits::mem::MemoryReportResult, _>| {
        // As partes de uma página vêm com o endereço dela, que pode ter o número de um paciente.
        let sem = |p: &str| if p.contains("://") || p.starts_with("url(") { "página".into() } else { p.to_owned() };
        let mut t = String::new();
        for p in r.into_iter().flat_map(|r| r.results) {
            t += &format!("## processo {} principal={}\n", p.pid, p.is_main_process);
            if let Some(u) = uso::uso(p.pid as u32) {
                TOTAIS.lock().unwrap().push_str(&format!("processo {}: na RAM {} MB, reservada {} MB, processador {:.1} s, coberta {coberta}\n", p.pid, u.ram >> 20, u.reservado >> 20, u.segundos));
            }
            p.reports.iter().for_each(|x| t += &format!("{}\t{:?}\t{}\n", x.size / 1024, x.kind, x.path.iter().map(|p| sem(p)).collect::<Vec<_>>().join("/")));
        }
        let _ = std::fs::write(&arquivo, format!("motor {}\n{}{t}", env!("CARGO_PKG_VERSION"), TOTAIS.lock().unwrap()));
    }) {
        servo.create_memory_report(r);
    }
    QUANDO.get()
}

/// O que o Servo avisa no meio do trabalho dele fica guardado e é feito depois: menus e caixas do Windows têm laço de
/// mensagens próprio e reentrariam no Servo.
enum Tarefa {
    Controle(WebViewId, EmbedderControl),
    Nova(CreateNewWebViewRequest),
    Fecha(WebViewId),
    Imprime(WebViewId),
}

struct Estado {
    servo: Servo,
    conteudo: Rc<UserContentManager>,
    janelas: RefCell<HashMap<WindowId, Rc<Janela>>>,
    tarefas: RefCell<Vec<Tarefa>>,
    modificadores: Cell<ModifiersState>,
}

impl Estado {
    fn da(&self, id: WebViewId) -> Option<Rc<Janela>> {
        self.janelas.borrow().values().find(|j| j.webview.id() == id).cloned()
    }
}

/// O delegado é por janela só no papel: guarda o estado e acha a janela pela página.
struct Delegado(std::rc::Weak<Estado>);

impl Delegado {
    fn estado(&self) -> Option<Rc<Estado>> {
        self.0.upgrade()
    }
    fn janela(&self, w: &WebView) -> Option<Rc<Janela>> {
        self.estado()?.da(w.id())
    }
    fn tarefa(&self, t: Tarefa) {
        if let Some(e) = self.estado() {
            e.tarefas.borrow_mut().push(t);
        }
    }
}

impl WebViewDelegate for Delegado {
    fn notify_new_frame_ready(&self, w: WebView) {
        if let Some(j) = self.janela(&w) {
            j.mexeu();
            j.window.request_redraw();
        }
    }

    fn notify_page_title_changed(&self, w: WebView, titulo: Option<String>) {
        if let Some(j) = self.janela(&w) {
            j.window.set_title(titulo.as_deref().filter(|t| !t.is_empty()).unwrap_or("Navegador"));
        }
    }

    fn notify_cursor_changed(&self, w: WebView, c: Cursor) {
        let Some(j) = self.janela(&w) else { return };
        j.window.set_cursor_visible(!matches!(c, Cursor::None));
        j.window.set_cursor(match c {
            Cursor::Pointer => CursorIcon::Pointer,
            Cursor::Text | Cursor::VerticalText => CursorIcon::Text,
            Cursor::Wait => CursorIcon::Wait,
            Cursor::Progress => CursorIcon::Progress,
            Cursor::NotAllowed | Cursor::NoDrop => CursorIcon::NotAllowed,
            Cursor::Move | Cursor::AllScroll => CursorIcon::Move,
            Cursor::Crosshair => CursorIcon::Crosshair,
            Cursor::EwResize | Cursor::EResize | Cursor::WResize | Cursor::ColResize => CursorIcon::EwResize,
            Cursor::NsResize | Cursor::NResize | Cursor::SResize | Cursor::RowResize => CursorIcon::NsResize,
            _ => CursorIcon::Default,
        });
    }

    fn notify_load_status_changed(&self, w: WebView, s: LoadStatus) {
        if let (LoadStatus::Complete, Some(j)) = (s, self.janela(&w)) {
            j.mexeu();
        }
    }

    fn notify_closed(&self, w: WebView) {
        self.tarefa(Tarefa::Fecha(w.id()));
    }

    fn notify_input_event_handled(&self, w: WebView, id: InputEventId, r: InputEventResult) {
        let Some(j) = self.janela(&w) else { return };
        let Some(e) = j.teclas.borrow_mut().remove(&id) else { return };
        if !r.intersects(InputEventResult::DefaultPrevented | InputEventResult::Consumed) {
            if e.event.state == KeyState::Down && e.event.modifiers == Modifiers::CONTROL && matches!(&e.event.key, Key::Character(c) if c.eq_ignore_ascii_case("p")) {
                return self.tarefa(Tarefa::Imprime(w.id()));
            }
            atalho(&w, &e);
        }
    }

    fn notify_crashed(&self, _: WebView, motivo: String, pilha: Option<String>) {
        anotar(&format!("a página caiu: {motivo}\n{}", pilha.unwrap_or_default()));
    }

    fn notify_print_requested(&self, w: WebView) {
        self.tarefa(Tarefa::Imprime(w.id()));
    }

    fn request_create_new(&self, _: WebView, r: CreateNewWebViewRequest) {
        self.tarefa(Tarefa::Nova(r));
    }

    fn show_embedder_control(&self, w: WebView, c: EmbedderControl) {
        self.tarefa(Tarefa::Controle(w.id(), c));
    }
}

impl ClipboardDelegate for Delegado {
    fn clear(&self, w: WebView) {
        if let Some(j) = self.janela(&w) {
            sistema::copiar(&j.window, None, "");
        }
    }

    fn get_text(&self, w: WebView, r: StringRequest) {
        match self.janela(&w).and_then(|j| sistema::colar(&j.window)) {
            Some(t) => r.success(t),
            None => r.failure("área de transferência sem texto".into()),
        }
    }

    fn set_text(&self, w: WebView, conteudo: String) {
        let Some(j) = self.janela(&w) else { return };
        let (html, texto) = separar(&conteudo);
        sistema::copiar(&j.window, html, texto);
    }
}

fn separar(conteudo: &str) -> (Option<&str>, &str) {
    match conteudo.strip_prefix(MARCA).and_then(|r| r.split_once(MARCA)) {
        Some((html, texto)) => (Some(html), texto),
        None => (None, conteudo),
    }
}

/// Teclas que a página não usou.
fn atalho(w: &WebView, e: &KeyboardEvent) {
    if e.event.state != KeyState::Down {
        return;
    }
    let m = e.event.modifiers & (Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT);
    match &e.event.key {
        Key::Named(NamedKey::F5) => w.reload(),
        Key::Named(NamedKey::ArrowLeft) if m == Modifiers::ALT && w.can_go_back() => drop(w.go_back(1)),
        Key::Named(NamedKey::ArrowRight) if m == Modifiers::ALT && w.can_go_forward() => drop(w.go_forward(1)),
        Key::Character(c) if m.contains(Modifiers::CONTROL) => match c.as_str() {
            "=" | "+" => w.set_page_zoom(w.page_zoom() + 0.1),
            "-" => w.set_page_zoom(w.page_zoom() - 0.1),
            "0" => w.set_page_zoom(1.0),
            "r" | "R" => w.reload(),
            _ => {}
        },
        _ => {}
    }
}

struct App {
    perfil: PathBuf,
    primeiro: Option<String>,
    despertador: Despertador,
    estado: Option<Rc<Estado>>,
    impressao: Option<imprimir::Impressao>,
}

/// Partes do CSS que o Servo não deixa ligar pelas preferências dele.
fn ligar_estilos() {
    stylo_static_prefs::set_pref!("layout.css.svg-properties.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.has-selector.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.at-scope.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.masking.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.counters.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.style-queries.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.grid-template-subgrid-value.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.transform-box.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.appearance.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.text-overflow.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.line-clamp.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.display-webkit-box.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.text-wrap-style.balance.enabled", true);
}

impl App {
    fn ligar(&mut self) -> Rc<Estado> {
        if let Some(e) = &self.estado {
            return e.clone();
        }
        let opts = Opts { config_dir: Some(self.perfil.clone()), multiprocess: true, hard_fail: false, ..Default::default() };
        ligar_estilos();
        let mut prefs = Preferences {
            // O que o Servo já tem, mas deixa desligado, e as páginas de hoje usam. A lista é a do Sanderling.
            dom_adoptedstylesheet_enabled: true,
            dom_async_clipboard_enabled: true,
            dom_composition_event_enabled: true,
            dom_entries_api_enabled: true,
            dom_exec_command_enabled: true,
            dom_fontface_enabled: true,
            dom_indexeddb_enabled: true,
            dom_intersection_observer_enabled: true,
            dom_offscreen_canvas_enabled: true,
            dom_permissions_enabled: true,
            dom_storage_manager_api_enabled: true,
            dom_visual_viewport_enabled: true,
            dom_web_animations_enabled: true,
            dom_webgl2_enabled: true, // sem ele o Ruffle não desenha telas em Flex
            layout_css_aspect_ratio_enabled: true,
            layout_css_backdrop_filter_enabled: true,
            layout_css_container_queries_enabled: true,
            layout_css_font_variations_enabled: true,
            layout_css_webkit_text_fill_color_enabled: true,
            user_agent: UserAgentPlatform::default().to_user_agent_string().replace("Servo/", "Gecko/20100101 Servo/"),
            session_history_max_length: 1,
            // Dois núcleos e 2 GB: menos linhas de layout e memória devolvida cedo.
            layout_threads: 1,
            thread_pool_async_runtime_workers_max: 2,
            js_mem_gc_compacting_enabled: true,
            network_http_cache_size: 100,
            network_local_directory_listing_enabled: false,
            ..Default::default()
        };
        // Ajustes sem compilar de novo: linhas "nome = valor" com as preferências do Servo. Num Windows 7 com a lista de
        // certificados velha, "network_use_webpki_roots = true" usa a da Mozilla, embutida.
        for l in std::fs::read_to_string(self.perfil.join("motor-rust.ini")).unwrap_or_default().lines() {
            let Some((k, v)) = l.split_once('=').map(|(k, v)| (k.trim().to_string(), PrefValue::from_booleanish_str(v.trim()))) else { continue };
            // Nome ou tipo errado causa pânico no Servo: fica o que estava.
            let antes = prefs.clone();
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { prefs.set_value(&k, v); prefs })) {
                Ok(novas) => { anotar(&format!("ajuste: {}", l.trim())); prefs = novas }
                Err(_) => prefs = antes,
            }
        }
        let mut protocolos = servo::protocol_handler::ProtocolRegistry::default();
        let pasta = std::env::current_exe().unwrap_or_default().with_file_name("flash");
        if pasta.join("ruffle.js").exists() {
            let _ = protocolos.register("flash", flash::Flash { pasta, sites: None });
        }
        let servo = ServoBuilder::default()
            .opts(opts)
            .preferences(prefs)
            .event_loop_waker(Box::new(self.despertador.clone()))
            .protocol_registry(protocolos)
            .build();
        servo.setup_logging();
        servo.keep_left_pages_for(GUARDA_PAGINA);
        servo_allocator::give_back_while_resting();
        let conteudo = Rc::new(UserContentManager::new(&servo));
        conteudo.add_script(Rc::new(UserScript::new(PAGINA_JS.into(), None)));
        let e = Rc::new(Estado {
            servo,
            conteudo,
            janelas: Default::default(),
            tarefas: Default::default(),
            modificadores: Default::default(),
        });
        self.estado = Some(e.clone());
        e
    }

    /// Janela nova: para um endereço, ou para a página que outra página pediu.
    fn abrir(&mut self, laco: &ActiveEventLoop, alvo: Result<Url, CreateNewWebViewRequest>) {
        let window = match laco.create_window(sistema::atributos()) {
            Ok(w) => Rc::new(w),
            Err(e) => return falhar(&format!("Não consegui criar a janela: {e}")),
        };
        let contexto = {
            let (Ok(tela), Ok(j)) = (laco.display_handle(), window.window_handle()) else { return };
            // As janelas desenham com o mesmo contexto de vídeo: um para cada custava uns 30 MB.
            let outra = self.estado.as_ref().and_then(|e| Some(e.janelas.borrow().values().next()?.contexto.clone()));
            let contexto = match outra {
                Some(c) => c.new_beside(j, tamanho(&window)),
                None => WindowRenderingContext::new(tela, j, tamanho(&window)),
            };
            match contexto {
                Ok(c) => Rc::new(c),
                Err(e) => return falhar(&format!("O vídeo deste PC não aceitou o motor: {e:?}")),
            }
        };
        let _ = contexto.make_current();
        let estado = self.ligar();
        let delegado = Rc::new(Delegado(Rc::downgrade(&estado)));
        let construtor = match alvo {
            Ok(url) => WebViewBuilder::new(&estado.servo, contexto.clone()).url(url),
            Err(pedido) => pedido.builder(contexto.clone()),
        };
        let webview = construtor
            .hidpi_scale_factor(Scale::new(window.scale_factor() as f32))
            .user_content_manager(estado.conteudo.clone())
            .clipboard_delegate(delegado.clone())
            .delegate(delegado)
            .build();
        webview.set_focused(true);
        window.set_visible(true);
        window.focus_window();
        let j = Janela { window: window.clone(), contexto, webview, mouse: Default::default(), teclas: Default::default(), faxina: Default::default(), limpa_ate: Default::default(), minimizada: Default::default(), coberta: Default::default(), olhar: Default::default() };
        estado.janelas.borrow_mut().insert(window.id(), Rc::new(j));
        anotar("janela aberta");
    }

    fn abrir_endereco(&mut self, laco: &ActiveEventLoop, endereco: &str) {
        match endereco_valido(endereco) {
            Some(u) => self.abrir(laco, Ok(u)),
            None => anotar("endereço recusado"),
        }
    }

    fn girar(&mut self, laco: &ActiveEventLoop) {
        let Some(e) = self.estado.clone() else { return };
        e.servo.spin_event_loop();
        loop {
            // Fora do `while let`, para o empréstimo não durar o corpo.
            let Some(t) = ({ let mut f = e.tarefas.borrow_mut(); (!f.is_empty()).then(|| f.remove(0)) }) else { break };
            match t {
                Tarefa::Nova(r) => self.abrir(laco, Err(r)),
                Tarefa::Fecha(id) => {
                    if let Some(j) = e.da(id) {
                        self.fechar(laco, j.window.id());
                    }
                }
                Tarefa::Imprime(id) => {
                    if let (Some(j), None) = (e.da(id), &self.impressao) {
                        self.impressao = Some(imprimir::Impressao::nova(j.webview.clone(), j.window.clone(), j.contexto.clone()));
                    }
                }
                Tarefa::Controle(id, c) => {
                    if let Some(j) = e.da(id) {
                        controle(&j, c);
                    }
                }
            }
        }
    }

    /// Um passo da impressão em curso. Devolve quando voltar.
    fn imprimir(&mut self) -> Option<Instant> {
        use imprimir::Passo::*;
        let e = self.estado.clone()?;
        let texto = match self.impressao.as_mut()?.passo(&e.servo) {
            Espera(quando) => return quando,
            Pronto(titulo, pdf) => match salvar(&sistema::downloads(), &nome_de_arquivo(&format!("{}.pdf", titulo.replace(['/', '\\'], "-"))), &pdf) {
                Ok(nome) if sistema::abrir(&sistema::downloads().join(&nome)) => None,
                Ok(nome) => Some(format!("O PDF para imprimir está na pasta Downloads: {nome}")),
                Err(e) => Some(format!("Não consegui salvar o PDF para imprimir: {e}")),
            },
            Falhou(erro) => Some(format!("Não consegui imprimir: {erro}")),
        };
        self.impressao = None;
        if let Some(texto) = texto {
            let _ = self.despertador.0.send_event(Pedido::Avisa(texto, None));
        }
        None
    }

    fn fechar(&mut self, laco: &ActiveEventLoop, id: WindowId) {
        let Some(e) = &self.estado else { return };
        let j = e.janelas.borrow_mut().remove(&id);
        self.impressao.take_if(|i| j.as_ref().is_some_and(|j| i.da(&j.window)));
        drop(j);
        if e.janelas.borrow().is_empty() {
            // Como no Chrome: o login que o site quis só até fechar não vai para o disco.
            e.servo.site_data_manager().clear_session_cookies(None);
            laco.exit();
        }
    }
}

fn controle(j: &Janela, c: EmbedderControl) {
    match c {
        EmbedderControl::SelectElement(mut s) => {
            let mut itens = Vec::new();
            let atual = s.selected_options();
            let mut opcao = |o: &SelectElementOption| {
                itens.push(sistema::Item { id: Some(o.id), texto: o.label.clone(), ativo: !o.is_disabled, marcado: atual.contains(&o.id) });
            };
            for o in s.options() {
                match o {
                    SelectElementOptionOrOptgroup::Option(o) => opcao(o),
                    SelectElementOptionOrOptgroup::Optgroup { options, .. } => options.iter().for_each(&mut opcao),
                }
            }
            let p = s.position();
            if let Some(id) = sistema::menu(&j.window, p.min.x, p.max.y, &itens) {
                let mut novas = vec![id];
                if s.allow_select_multiple() {
                    // Cada escolha liga ou desliga uma opção.
                    novas = atual.iter().copied().filter(|&x| x != id).collect();
                    if !atual.contains(&id) {
                        novas.push(id);
                    }
                }
                s.select(novas);
            }
            s.submit();
        }
        EmbedderControl::ContextMenu(m) => {
            let itens: Vec<_> = m.items().iter().enumerate().map(|(i, x)| match x {
                ContextMenuItem::Item { action, enabled, label } => sistema::Item {
                    id: Some(i), texto: em_portugues(*action).unwrap_or(label).into(), ativo: *enabled, marcado: false,
                },
                ContextMenuItem::Separator => sistema::Item { id: None, texto: String::new(), ativo: false, marcado: false },
            }).collect();
            let p = m.position();
            let escolha = sistema::menu(&j.window, p.min.x, p.min.y, &itens).and_then(|i| match m.items().get(i) {
                Some(ContextMenuItem::Item { action, .. }) => Some(*action),
                _ => None,
            });
            match escolha {
                Some(a) => m.select(a),
                None => m.dismiss(),
            }
        }
        EmbedderControl::SimpleDialog(SimpleDialog::Alert(d)) => {
            sistema::caixa(&j.window, d.message(), false);
            d.confirm();
        }
        EmbedderControl::SimpleDialog(SimpleDialog::Confirm(d)) => {
            if sistema::caixa(&j.window, d.message(), true) { d.confirm() } else { d.dismiss() }
        }
        EmbedderControl::SimpleDialog(SimpleDialog::Prompt(mut d)) => {
            match recado(&j.window, j.webview.url().is_some_and(|u| u.scheme() == "file"), d.message()) {
                Some(r) => {
                    d.set_current_value(&r);
                    d.confirm();
                }
                // shortcut: pergunta com campo de texto responde "cancelado"; fazer quando um dos dois destinos pedir.
                None => d.dismiss(),
            }
        }
        EmbedderControl::FilePicker(mut f) => {
            let tipos: Vec<_> = f.filter_patterns().iter().map(|p| p.0.clone()).collect();
            // shortcut: um arquivo por vez; aceitar vários quando a página precisar.
            match sistema::escolher(&j.window, &tipos) {
                Some(a) => {
                    f.select(&[a]);
                    f.submit();
                }
                None => f.dismiss(),
            }
        }
        _ => {}
    }
}

/// O localStorage das páginas do disco, que o Servo não dá, e os arquivos que qualquer página baixa.
fn recado(janela: &Window, do_disco: bool, m: &str) -> Option<String> {
    let guardado = || Some(argumento("--user-data-dir=")?.join("guardado.json"));
    if m == LE && do_disco {
        return std::fs::read_to_string(guardado()?).ok();
    }
    if let Some(json) = m.strip_prefix(GUARDA).filter(|_| do_disco) {
        // Grava ao lado e troca: uma queda no meio não perde o que já havia.
        let (arquivo, novo) = (guardado()?, guardado()?.with_extension("novo"));
        return std::fs::write(&novo, json).and_then(|_| std::fs::rename(novo, arquivo)).ok().map(|_| String::new());
    }
    let (nome, hex) = m.strip_prefix(BAIXA)?.split_once('\u{1}')?;
    let dados = de_hex(hex)?;
    let r = salvar(&sistema::downloads(), &nome_de_arquivo(nome), &dados);
    match &r {
        // A barra leva este para a área de transferência e apaga o arquivo: sem caixa no caminho.
        Ok(n) if n.to_lowercase().starts_with("laudomicromed_") => {}
        Ok(n) => drop(sistema::caixa(janela, &format!("Salvo na pasta Downloads: {n}"), false)),
        Err(e) => drop(sistema::caixa(janela, &format!("Não consegui salvar o arquivo: {e}"), false)),
    }
    r.ok()
}

fn de_hex(h: &str) -> Option<Vec<u8>> {
    let d = |b: u8| (b as char).to_digit(16).map(|x| x as u8);
    h.as_bytes().chunks(2).map(|p| Some(d(p[0])? << 4 | d(*p.get(1)?)?)).collect()
}

/// Só o nome, sem pasta e sem o que o Windows não aceita.
fn nome_de_arquivo(n: &str) -> String {
    let n: String = n.rsplit(['/', '\\']).next().unwrap_or("").chars()
        .map(|c| if c.is_control() || r#"<>:"|?*"#.contains(c) { '_' } else { c }).take(120).collect();
    let n = n.trim_matches([' ', '.']);
    if n.is_empty() { "arquivo".into() } else { n.into() }
}

/// Nunca por cima de outro: "laudo.rtf", "laudo (1).rtf"...
fn criar(pasta: &std::path::Path, nome: &str) -> std::io::Result<(std::fs::File, String)> {
    let (base, ext) = nome.rsplit_once('.').map_or((nome, String::new()), |(b, e)| (b, format!(".{e}")));
    for n in 0.. {
        let tentativa = if n == 0 { nome.to_string() } else { format!("{base} ({n}){ext}") };
        match std::fs::File::create_new(pasta.join(&tentativa)) {
            Ok(f) => return Ok((f, tentativa)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 999 => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

fn salvar(pasta: &std::path::Path, nome: &str, dados: &[u8]) -> std::io::Result<String> {
    let (mut f, nome) = criar(pasta, nome)?;
    f.write_all(dados).map(|_| nome)
}

fn em_portugues(a: ContextMenuAction) -> Option<&'static str> {
    Some(match a {
        ContextMenuAction::GoBack => "Voltar",
        ContextMenuAction::GoForward => "Avançar",
        ContextMenuAction::Reload => "Recarregar",
        ContextMenuAction::Cut => "Recortar",
        ContextMenuAction::Copy => "Copiar",
        ContextMenuAction::Paste => "Colar",
        ContextMenuAction::SelectAll => "Selecionar tudo",
        _ => return None,
    })
}

fn tamanho(w: &Window) -> PhysicalSize<u32> {
    let t = w.inner_size();
    PhysicalSize::new(t.width.max(1), t.height.max(1))
}

/// Só páginas: nada de `data:` ou `javascript:` vindo de fora.
fn endereco_valido(e: &str) -> Option<Url> {
    Url::parse(e).ok().filter(|u| matches!(u.scheme(), "http" | "https" | "file"))
}

impl ApplicationHandler<Pedido> for App {
    fn resumed(&mut self, laco: &ActiveEventLoop) {
        if let Some(u) = self.primeiro.take() {
            self.abrir_endereco(laco, &u);
            if self.estado.is_none() {
                laco.exit();
            }
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {
        let Some(e) = &self.estado else { return };
        for j in e.janelas.borrow().values() {
            if j.coberta.get() && j.olhar.get().is_some_and(|t| t <= Instant::now()) {
                j.ve_se_cobrem();
            }
            if j.faxina.get().is_some_and(|(t, _)| t <= Instant::now()) {
                j.faxina.set(None);
                j.limpa_ate.set(Some(Instant::now() + Duration::from_millis(500)));
                // Os arquivos já viraram página: a cópia deles não volta a servir enquanto ela estiver aberta.
                e.servo.network_manager().clear_cache();
                e.servo.release_render_targets();
                servo_allocator::release_memory();
            }
        }
    }

    fn about_to_wait(&mut self, laco: &ActiveEventLoop) {
        let faxina = self.estado.as_ref().and_then(|e| e.janelas.borrow().values().filter_map(|j| Some(j.faxina.get()?.0)).min());
        let olhar = self.estado.as_ref().and_then(|e| e.janelas.borrow().values().filter(|j| j.coberta.get()).filter_map(|j| j.olhar.get()).min());
        let medida = self.estado.as_ref().and_then(|e| relatar_memoria(&e.servo, e.janelas.borrow().values().all(|j| j.coberta.get() || j.minimizada.get())));
        let proxima = faxina.into_iter().chain(self.imprimir()).chain(medida).chain(olhar).min();
        laco.set_control_flow(proxima.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn user_event(&mut self, laco: &ActiveEventLoop, p: Pedido) {
        match p {
            Pedido::Acorda => {}
            Pedido::Abre(u) => self.abrir_endereco(laco, &u),
            Pedido::Avisa(texto, de) => {
                let mut js: Vec<_> = self.estado.as_ref().map(|e| e.janelas.borrow().values().cloned().collect()).unwrap_or_default();
                // A janela aberta só para baixar o arquivo não tem página: fecha.
                let vazia = |j: &Rc<Janela>| Some(j.webview.id()) == de && j.webview.url().is_none_or(|u| u.as_str() == "about:blank");
                if js.len() > 1 && let Some(n) = js.iter().position(vazia) {
                    self.fechar(laco, js.swap_remove(n).window.id());
                }
                if let Some(j) = js.iter().find(|j| j.window.has_focus()).or(js.first()) {
                    sistema::caixa(&j.window, &texto, false);
                }
            }
        }
        self.girar(laco);
    }

    fn window_event(&mut self, laco: &ActiveEventLoop, id: WindowId, evento: WindowEvent) {
        let Some(e) = self.estado.clone() else { return };
        let Some(j) = e.janelas.borrow().get(&id).cloned() else { return };
        let w = &j.webview;
        match evento {
            WindowEvent::CloseRequested => return self.fechar(laco, id),
            WindowEvent::RedrawRequested => {
                w.paint();
                j.contexto.present();
                if j.olhar.get().is_none_or(|t| t <= Instant::now()) {
                    j.ve_se_cobrem();
                    j.olhar.set(j.olhar.get().or(Some(Instant::now() + Duration::from_secs(1))));
                }
            }
            WindowEvent::Resized(t) if t.width > 0 && t.height > 0 => {
                if j.minimizada.replace(false) {
                    j.coberta.set(false);
                    w.show();
                }
                w.resize(t)
            }
            // Minimizar, no Windows, chega assim: a página não precisa animar.
            WindowEvent::Resized(_) if !j.minimizada.replace(true) => w.hide(),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => w.set_hidpi_scale_factor(Scale::new(scale_factor as f32)),
            WindowEvent::Focused(f) => {
                w.set_focused(f);
                j.ve_se_cobrem();
            }
            // Janela minimizada ou coberta não precisa animar.
            WindowEvent::Occluded(coberta) => if coberta { w.hide() } else { w.show() },
            WindowEvent::ModifiersChanged(m) => e.modificadores.set(m.state()),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                for t in teclas::eventos(&event, e.modificadores.get()) {
                    let id = w.notify_input_event(InputEvent::Keyboard(t.clone()));
                    j.teclas.borrow_mut().insert(id, t);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = DevicePoint::new(position.x as f32, position.y as f32);
                j.mouse.set(p);
                w.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(p.into())));
            }
            WindowEvent::CursorLeft { .. } => {
                w.notify_input_event(InputEvent::MouseLeftViewport(MouseLeftViewportEvent::default()));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let botao = match button {
                    MouseButton::Left => servo::MouseButton::Primary,
                    MouseButton::Right => servo::MouseButton::Secondary,
                    MouseButton::Middle => servo::MouseButton::Auxiliary,
                    MouseButton::Back => servo::MouseButton::Back,
                    MouseButton::Forward => servo::MouseButton::Forward,
                    MouseButton::Other(n) => servo::MouseButton::Other(n),
                };
                let acao = match state {
                    ElementState::Pressed => MouseButtonAction::Down,
                    ElementState::Released => MouseButtonAction::Up,
                };
                w.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(acao, botao, j.mouse.get().into())));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (x, y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x as f64 * LINHA * 2.0, y as f64 * LINHA * 2.0),
                    MouseScrollDelta::PixelDelta(d) => (d.x, d.y),
                };
                if e.modificadores.get().control_key() {
                    w.set_page_zoom((w.page_zoom() + 0.1 * y.signum() as f32).clamp(0.3, 3.0));
                } else {
                    let d = WheelDelta { x, y, z: 0.0, mode: WheelMode::DeltaPixel };
                    let m = teclas::keyboard_modifiers_from_winit_modifiers(e.modificadores.get());
                    w.notify_input_event(InputEvent::Wheel(WheelEvent::new(d, j.mouse.get().into(), m)));
                }
            }
            _ => {}
        }
        self.girar(laco);
    }
}

thread_local!(static AVISAR: Cell<bool> = const { Cell::new(true) });

/// Uma linha em motor-rust.txt, na pasta do perfil. Sem endereços nem textos da página.
fn anotar(texto: &str) {
    static ARQUIVO: std::sync::OnceLock<Option<std::sync::Mutex<std::fs::File>>> = std::sync::OnceLock::new();
    let f = ARQUIVO.get_or_init(|| {
        std::fs::File::create(argumento("--user-data-dir=")?.join("motor-rust.txt")).ok().map(Into::into)
    });
    if let Some(Ok(mut f)) = f.as_ref().map(|f| f.lock()) {
        let _ = writeln!(f, "{texto}");
    }
}

fn falhar(texto: &str) {
    anotar(&format!("ERRO: {texto}"));
    if AVISAR.replace(false) {
        sistema::erro(texto);
    }
}

/// Valor de um `--nome=valor`.
fn argumento(nome: &str) -> Option<PathBuf> {
    std::env::args_os().skip(1).find_map(|a| Some(a.to_str()?.strip_prefix(nome)?.into()))
}

fn main() {
    servo_allocator::save_memory();
    // O próprio motor abre este programa de novo para cada site, num processo sem direito a arquivo, rede ou janela.
    let mut args = std::env::args().skip(1);
    if let (Some("--content-process"), Some(senha)) = (args.next().as_deref(), args.next()) {
        #[cfg(windows)]
        sanderling_sandbox::wait_exactly();
        return servo::run_content_process(senha, || None);
    }
    // Carregada tarde pelo build.rs, mas antes de desenhar: assim vale a que estiver ao lado do programa, como o Mesa.
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::LibraryLoader::LoadLibraryA(c"opengl32.dll".as_ptr().cast());
        windows_sys::Win32::Media::timeBeginPeriod(1);
    }
    let (Some(perfil), Some(endereco)) = (argumento("--user-data-dir="), argumento("--app=").and_then(|a| a.into_os_string().into_string().ok())) else {
        return sistema::erro("Este programa é aberto pela barra: use o Navegador.exe.");
    };
    let perfil = std::path::absolute(&perfil).unwrap_or(perfil);
    let laco = EventLoop::<Pedido>::with_user_event().build().expect("laço de eventos");
    let proxy = laco.create_proxy();
    if !sistema::primeiro(&perfil, &endereco, move |u| drop(proxy.send_event(Pedido::Abre(u)))) {
        return;
    }
    let _ = std::fs::create_dir_all(&perfil);
    anotar(concat!("motor-rust ", env!("CARGO_PKG_VERSION"), ", Servo 0.9.0"));
    let padrao = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        anotar(&format!("pânico em {:?}: {i}", std::thread::current().name()));
        padrao(i);
    }));
    sanderling_crypto::provider().install_default().expect("criptografia");
    net::download::set_download_handler(Some(std::sync::Arc::new(baixar::Baixar(laco.create_proxy()))));
    let mut app = App { perfil, primeiro: Some(endereco), despertador: Despertador(laco.create_proxy()), estado: None, impressao: None };
    if let Err(e) = laco.run_app(&mut app) {
        falhar(&format!("O motor parou: {e}"));
    }
    anotar("fim");
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn copia() {
        assert_eq!(separar("a"), (None, "a"));
        assert_eq!(separar("\u{1}html\u{1}<b>x</b>\u{1}html\u{1}x"), (Some("<b>x</b>"), "x"));
        assert!(PAGINA_JS.contains(r#""\u0001html\u0001""#));
    }

    #[test]
    fn enderecos() {
        assert!(endereco_valido("https://exemplo.invalid/").is_some());
        assert!(endereco_valido("file:///C:/Navegador/laudos/a.html").is_some());
        assert!(endereco_valido("javascript:alert(1)").is_none());
        assert!(endereco_valido("--opcao").is_none());
    }

    #[test]
    fn baixar() {
        assert_eq!(de_hex("7b5cFF").unwrap(), b"{\\\xff");
        assert_eq!(de_hex("7"), None);
        assert_eq!(nome_de_arquivo(r"..\..\a:b?.rtf "), "a_b_.rtf");
        assert_eq!(nome_de_arquivo("../"), "arquivo");
        let p = std::env::temp_dir().join(format!("motor-rust-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        assert_eq!(salvar(&p, "l.rtf", b"1").unwrap(), "l.rtf");
        assert_eq!(salvar(&p, "l.rtf", b"2").unwrap(), "l (1).rtf");
        assert_eq!(std::fs::read(p.join("l.rtf")).unwrap(), b"1");
        std::fs::remove_dir_all(p).unwrap();
    }
}
