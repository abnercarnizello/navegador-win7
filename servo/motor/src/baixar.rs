//! Arquivos que o servidor manda para salvar, ou que o motor não mostra, como PDF: vão para a pasta Downloads.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

use net::download::{Download, DownloadHandler, Sink};
use percent_encoding::percent_decode;
use servo::WebViewId;
use winit::event_loop::EventLoopProxy;

use crate::{Pedido, criar, nome_de_arquivo, sistema};

pub struct Baixar(pub EventLoopProxy<Pedido>);

impl DownloadHandler for Baixar {
    fn start(&self, d: Download) -> Option<Box<dyn Sink>> {
        let pasta = sistema::downloads();
        match criar(&pasta, &nome(&d)) {
            Ok((arquivo, nome)) => {
                // O Windows avisa antes de abrir programa que veio da internet.
                #[cfg(windows)]
                let _ = std::fs::write(pasta.join(format!("{nome}:Zone.Identifier")), "[ZoneTransfer]\r\nZoneId=3\r\n");
                Some(Box::new(Salvando { arquivo: Some(arquivo), caminho: pasta.join(&nome), nome, de: d.webview, aviso: self.0.clone(), erro: None }))
            }
            Err(e) => {
                let _ = self.0.send_event(Pedido::Avisa(format!("Não consegui salvar o arquivo: {e}"), d.webview));
                None
            }
        }
    }
}

struct Salvando {
    arquivo: Option<File>,
    caminho: PathBuf,
    nome: String,
    de: Option<WebViewId>,
    aviso: EventLoopProxy<Pedido>,
    erro: Option<String>,
}

impl Sink for Salvando {
    fn write(&mut self, dados: &[u8]) -> bool {
        if let Some(Err(e)) = self.arquivo.as_mut().map(|a| a.write_all(dados)) {
            self.erro = Some(e.to_string());
        }
        self.erro.is_none()
    }
    fn is_wanted(&self) -> bool {
        self.erro.is_none()
    }
    fn finish(mut self: Box<Self>, r: Result<(), String>) {
        match r {
            Ok(()) if self.erro.is_none() => {
                self.arquivo = None;
                let _ = self.aviso.send_event(Pedido::Avisa(format!("Salvo na pasta Downloads: {}", self.nome), self.de));
            }
            _ => self.erro = Some(self.erro.take().unwrap_or("a conexão caiu".into())),
        }
    }
}

/// O que não chegou inteiro não fica.
impl Drop for Salvando {
    fn drop(&mut self) {
        if self.arquivo.take().is_some() {
            let _ = std::fs::remove_file(&self.caminho);
            let e = self.erro.take().unwrap_or("a conexão caiu".into());
            let _ = self.aviso.send_event(Pedido::Avisa(format!("Não consegui salvar {}: {e}", self.nome), self.de));
        }
    }
}

/// O nome que o link dá, o do servidor ou o do endereço, com a extensão do tipo se faltar.
fn nome(d: &Download) -> String {
    let do_endereco = || {
        let ultimo = d.url.path_segments()?.next_back()?.to_owned();
        Some(percent_decode(ultimo.as_bytes()).decode_utf8_lossy().into_owned())
    };
    let n = d.name.clone().filter(|n| !n.is_empty()).or_else(|| do_servidor(d.disposition.as_ref()?)).or_else(do_endereco);
    completo(nome_de_arquivo(&n.unwrap_or_default()), d.mime_type.as_deref())
}

fn completo(nome: String, tipo: Option<&str>) -> String {
    let ext = tipo.and_then(|t| t.rsplit('/').next()).filter(|e| e.len() <= 4 && e.chars().all(|c| c.is_ascii_alphanumeric()));
    match ext {
        Some(ext) if !nome.contains('.') => format!("{nome}.{ext}"),
        _ => nome,
    }
}

/// `filename*` antes de `filename`, como manda o RFC 6266. Sem codificação declarada, UTF-8 ou Latin-1.
fn do_servidor(cabecalho: &[u8]) -> Option<String> {
    let texto = String::from_utf8(cabecalho.to_vec()).unwrap_or_else(|_| cabecalho.iter().map(|&b| b as char).collect());
    let (mut simples, mut dentro) = (None, false);
    // Um ponto e vírgula entre aspas é do nome.
    for parte in texto.split(|c: char| { dentro ^= c == '"'; c == ';' && !dentro }) {
        let Some((chave, valor)) = parte.split_once('=') else { continue };
        let valor = valor.trim().trim_matches('"');
        match chave.trim().to_ascii_lowercase().as_str() {
            "filename*" => {
                let mut p = valor.splitn(3, '\'');
                let (codigo, _, v) = (p.next()?, p.next(), p.next());
                let bytes: Vec<u8> = percent_decode(v.unwrap_or(codigo).as_bytes()).collect();
                return Some(String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| b as char).collect()));
            }
            "filename" => simples = Some(percent_decode(valor.replace('\\', "").as_bytes()).decode_utf8_lossy().into_owned()),
            _ => {}
        }
    }
    simples
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nomes() {
        let n = |c: &[u8]| do_servidor(c);
        assert_eq!(n(b"attachment; filename=\"laudo; 1.pdf\"").unwrap(), "laudo; 1.pdf");
        assert_eq!(n(b"attachment; filename=x.pdf; filename*=UTF-8''laudo%20%C3%A9.pdf").unwrap(), "laudo é.pdf");
        assert_eq!(n(b"inline;filename=\"evolu\xe7\xe3o.pdf\"").unwrap(), "evolução.pdf");
        assert_eq!(n(b"attachment"), None);
        assert_eq!(completo("relatorio".into(), Some("application/pdf")), "relatorio.pdf");
        assert_eq!(completo("a.bin".into(), Some("application/pdf")), "a.bin");
        assert_eq!(completo("a".into(), Some("application/octet-stream")), "a");
    }
}
