//! navegador.ini: destinos, pasta dos laudos e opções. Puro, testável em Linux.

#[derive(Clone, PartialEq, Debug)]
pub struct Destino {
    pub nome: String,
    pub url: String,
}

#[derive(PartialEq, Debug)]
pub struct Config {
    pub destinos: Vec<Destino>,
    /// Pasta do motor, relativa ao programa.
    pub motor: String,
    /// Pasta dos geradores: cada .html vira um botão.
    pub laudos: String,
    pub guardar_senhas: bool,
    pub apagar_tudo_ao_sair: bool,
    /// Domínios que o motor nem tenta abrir (rastreadores).
    pub bloquear: Vec<String>,
}

/// Escrito na primeira execução, se não houver navegador.ini.
pub const PADRAO: &str = include_str!("../navegador.ini");

pub fn ler(texto: &str) -> Config {
    let mut c = Config {
        destinos: Vec::new(),
        motor: "motor".into(),
        laudos: "laudos".into(),
        guardar_senhas: false,
        apagar_tudo_ao_sair: false,
        bloquear: Vec::new(),
    };
    let mut secao = String::new();
    for linha in texto.trim_start_matches('\u{feff}').lines() {
        let linha = linha.trim();
        if linha.is_empty() || linha.starts_with(';') || linha.starts_with('#') {
            continue;
        }
        if let Some(s) = linha.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            secao = s.trim().to_lowercase();
            if secao == "destino" {
                c.destinos.push(Destino { nome: String::new(), url: String::new() });
            }
            continue;
        }
        let Some((chave, valor)) = linha.split_once('=') else { continue };
        let (chave, valor) = (chave.trim().to_lowercase(), valor.trim());
        match (secao.as_str(), chave.as_str()) {
            ("destino", "nome") => ultimo(&mut c).nome = valor.into(),
            ("destino", "endereco" | "endereço" | "url") => ultimo(&mut c).url = valor.into(),
            ("geral", "motor") if !valor.is_empty() => c.motor = valor.into(),
            ("geral", "laudos") if !valor.is_empty() => c.laudos = valor.into(),
            ("geral", "guardar_senhas") => c.guardar_senhas = sim(valor),
            ("geral", "apagar_tudo_ao_sair") => c.apagar_tudo_ao_sair = sim(valor),
            ("geral", "bloquear") => {
                c.bloquear = valor.split(',').map(str::trim).filter(|d| dominio(d)).map(str::to_lowercase).collect()
            }
            _ => {}
        }
    }
    // Só http e https: um destino file:// ou com espaço viraria argumento solto do motor.
    c.destinos.retain(|d| endereco(&d.url));
    for d in &mut c.destinos {
        if d.nome.is_empty() {
            d.nome = d.url.split('/').nth(2).unwrap_or("Site").into();
        }
    }
    c
}

fn ultimo(c: &mut Config) -> &mut Destino {
    if c.destinos.is_empty() {
        c.destinos.push(Destino { nome: String::new(), url: String::new() });
    }
    let n = c.destinos.len() - 1;
    &mut c.destinos[n]
}

fn sim(v: &str) -> bool {
    matches!(v.to_lowercase().as_str(), "sim" | "s" | "1" | "true")
}

fn dominio(d: &str) -> bool {
    d.contains('.') && d.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '*'))
}

fn endereco(u: &str) -> bool {
    let resto = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://"));
    resto.is_some_and(|r| !r.is_empty()) && !u.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"')
}

/// Caminho do Windows para endereço file:///, com os bytes fora do comum em %XX.
pub fn arquivo_para_url(caminho: &str) -> String {
    let c = caminho.strip_prefix(r"\\?\").unwrap_or(caminho).replace('\\', "/");
    // \\servidor\pasta vira file://servidor/pasta.
    let (inicio, c) = match c.strip_prefix("//") {
        Some(rede) => ("file://", rede.to_string()),
        None => ("file:///", c),
    };
    let mut s = String::from(inicio);
    for b in c.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b':' | b'-' | b'_' | b'.' | b'~') {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Nome do botão: Gerador_Laudos_revisado.html vira "Laudos".
pub fn rotulo(arquivo: &str) -> String {
    let base = arquivo.rsplit_once('.').map_or(arquivo, |(b, _)| b);
    let palavras: Vec<&str> = base
        .split(['_', ' ', '-'])
        .filter(|p| !p.is_empty() && !matches!(p.to_lowercase().as_str(), "gerador" | "de" | "revisado"))
        .collect();
    if palavras.is_empty() { base.to_string() } else { palavras.join(" ") }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn padrao_abre() {
        let c = ler(PADRAO);
        assert_eq!(c.destinos.len(), 1);
        assert_eq!(c.destinos[0].url, "https://amigoapp.com.br/");
        assert!(!c.guardar_senhas && !c.apagar_tudo_ao_sair);
        assert!(!c.bloquear.is_empty());
    }

    #[test]
    fn varios_destinos_e_lixo() {
        let c = ler("\u{feff}[destino]\r\nnome = A\r\nurl=https://a.com/x?y=1\r\nlixo\r\n[destino]\nurl=http://127.0.0.1:8765/\n\
                     [destino]\nurl=file:///c:/x\n[destino]\nurl=https://a.com --no-sandbox\n[geral]\nguardar_senhas = SIM\nbloquear = a.com, b , *.c.com");
        assert_eq!(c.destinos.len(), 2);
        assert_eq!(c.destinos[0].url, "https://a.com/x?y=1");
        assert_eq!(c.destinos[1].nome, "127.0.0.1:8765");
        assert!(c.guardar_senhas);
        assert_eq!(c.bloquear, ["a.com", "*.c.com"]);
    }

    #[test]
    fn enderecos_de_arquivo() {
        assert_eq!(arquivo_para_url(r"C:\Navegador\laudos\Laudo é.html"), "file:///C:/Navegador/laudos/Laudo%20%C3%A9.html");
        assert_eq!(arquivo_para_url(r"\\?\C:\a#b.html"), "file:///C:/a%23b.html");
        assert_eq!(arquivo_para_url(r"\\srv\p\a.html"), "file://srv/p/a.html");
    }

    #[test]
    fn rotulos() {
        assert_eq!(rotulo("Gerador_Laudos_revisado.html"), "Laudos");
        assert_eq!(rotulo("Gerador_Tilt.html"), "Tilt");
        assert_eq!(rotulo("gerador.html"), "gerador");
    }
}
