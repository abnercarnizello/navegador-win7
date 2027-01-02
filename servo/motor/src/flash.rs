//! Flash: serve o Ruffle, que emula o Flash em Rust, às páginas que pedem um SWF. Os arquivos ficam na pasta `flash`, ao lado do programa.
use std::{future::ready, path::PathBuf, pin::Pin};

use net_traits::request::Origin;
use servo::protocol_handler::*;

pub struct Flash {
    pub pasta: PathBuf,
    /// Além da rede interna, só estes sites o alcançam. `None` é todos.
    pub sites: Option<Vec<String>>,
}

impl ProtocolHandler for Flash {
    fn load<'a>(&'a self, pedido: &'a mut Request, _: &mut DoneChannel, _: &FetchContext) -> Pin<Box<dyn Future<Output = Response> + Send + 'a>> {
        let url = pedido.current_url();
        let pede = match &pedido.origin {
            Origin::Origin(o) => o.host().map(|h| h.to_string()).unwrap_or_default(),
            Origin::Client => String::new(),
        };
        if self.sites.as_ref().is_some_and(|s| !net::privacy::is_inside(&pede) && !s.iter().any(|s| pede == *s || pede.ends_with(&format!(".{s}")))) {
            return Box::pin(ready(Response::network_error(NetworkError::ResourceLoadError("o Flash não está ligado neste site".into()))));
        }
        let nome = url.path().trim_start_matches('/').to_string();
        // Só os arquivos dele: um nome simples, sem pasta.
        let tipo = match nome.rsplit_once('.') {
            Some((n, "js")) if simples(n) => "text/javascript",
            Some((n, "wasm")) if simples(n) => "application/wasm",
            _ => return Box::pin(ready(Response::network_error(NetworkError::ResourceLoadError(nome)))),
        };
        Box::pin(ready(match std::fs::read(self.pasta.join(&nome)) {
            Ok(dados) => {
                let mut r = Response::new(url, ResourceFetchTiming::new(pedido.timing_type()));
                *r.body.lock() = ResponseBody::Done(dados);
                r.headers.insert("content-type", tipo.parse().unwrap());
                r.headers.insert("access-control-allow-origin", "*".parse().unwrap());
                r.status = HttpStatus::default();
                r
            }
            Err(e) => Response::network_error(NetworkError::ResourceLoadError(format!("{nome}: {e}"))),
        }))
    }

    fn is_fetchable(&self) -> bool {
        true
    }

    fn is_secure(&self) -> bool {
        true
    }
}

fn simples(n: &str) -> bool {
    n.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

#[test]
fn nome_simples() {
    assert!(simples("ruffle_web-wasm_mvp_bg.UMWKJ7EM"));
    assert!(!simples("../perfil/cookies"));
    assert!(!simples("..\\x"));
    assert!(!simples("%2e%2e%2fx"));
}
