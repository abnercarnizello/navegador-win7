//! Imprimir com Ctrl+P ou quando a página pede. O Servo não imprime: o Sanderling redesenha a página em folhas e faz um PDF, que
//! aqui vai para a pasta Downloads e abre no leitor do Windows, de onde sai para a impressora.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use servo::{JSValue, Servo, WebView, WindowRenderingContext};
use winit::window::Window;

#[path = "../base/src/printing.rs"]
#[allow(dead_code, unused_imports)]
mod printing;

use printing::pdf::Pdf;
use printing::{Form, Paged, Paper};

const FORMA: Form = Form { paper: Paper::A4, is_landscape: false, has_backgrounds: true };

pub struct Impressao {
    pagina: WebView,
    window: Rc<Window>,
    contexto: Rc<WindowRenderingContext>,
    /// A página escrita em HTML sem scripts; `None` por dentro se não deu.
    copia: Rc<RefCell<Option<Option<String>>>>,
    folhas: Option<Paged>,
    pdf: Option<Pdf<Vec<u8>>>,
    pronta: usize,
    pintando: bool,
}

pub enum Passo {
    Espera(Option<Instant>),
    /// O título da página e o PDF.
    Pronto(String, Vec<u8>),
    Falhou(String),
}

impl Impressao {
    pub fn nova(pagina: WebView, window: Rc<Window>, contexto: Rc<WindowRenderingContext>) -> Self {
        let copia = Rc::new(RefCell::new(None));
        let (resposta, w) = (copia.clone(), window.clone());
        pagina.evaluate_javascript(format!("({})()", printing::COPY), move |r| {
            *resposta.borrow_mut() = Some(if let Ok(JSValue::String(html)) = r { Some(html) } else { None });
            w.request_redraw();
        });
        Self { pagina, window, contexto, copia, folhas: None, pdf: None, pronta: 0, pintando: false }
    }

    pub fn da(&self, w: &Window) -> bool {
        self.window.id() == w.id()
    }

    fn titulo(&self) -> String {
        self.pagina.page_title().filter(|t| !t.trim().is_empty()).unwrap_or("Impressão".into())
    }

    pub fn passo(&mut self, servo: &Servo) -> Passo {
        self.andar(servo).unwrap_or_else(Passo::Falhou)
    }

    fn andar(&mut self, servo: &Servo) -> Result<Passo, String> {
        if let Some(html) = self.copia.take() {
            let (html, url) = html.zip(self.pagina.url()).ok_or("a página não deixou copiar")?;
            self.folhas = Some(Paged::new(servo, self.window.clone(), &self.contexto, url, html, FORMA));
        }
        let Some(folhas) = &self.folhas else { return Ok(Passo::Espera(None)) };
        let volta = folhas.tick();
        if folhas.has_failed() {
            return Err("não consegui dividir a página em folhas".into());
        }
        let Some(total) = folhas.count() else { return Ok(Passo::Espera(volta)) };
        let e = |e: std::io::Error| e.to_string();
        if self.pdf.is_none() {
            self.pdf = Some(Pdf::new(Vec::new(), FORMA.size(), &self.titulo()).map_err(e)?);
        }
        if let Some(folha) = folhas.take() {
            self.pdf.as_mut().unwrap().add(&folha?.1).map_err(e)?;
            (self.pronta, self.pintando) = (self.pronta + 1, false);
        }
        if self.pronta >= total {
            return Ok(Passo::Pronto(self.titulo(), self.pdf.take().unwrap().finish().map_err(e)?));
        }
        if !self.pintando {
            self.pintando = true;
            folhas.paint(self.pronta);
        }
        Ok(Passo::Espera(volta))
    }
}
