//! Converte o HTML do laudo (CF_HTML) em RTF. Puro: sem Windows, sem dependências.

const LIMITE: usize = 4 * 1024 * 1024;
const FUNDO: usize = 256; // níveis de tags com estilo próprio; além disso o texto segue, sem estilo novo

pub struct Recorte {
    pub html: String,
    pub origem: Option<String>,
}

/// Interpreta o cabeçalho CF_HTML e devolve o fragmento copiado.
pub fn recorte_cf_html(bytes: &[u8]) -> Option<Recorte> {
    let bytes = bytes.split(|b| *b == 0).next()?;
    if bytes.len() > LIMITE {
        return None;
    }
    let (mut pos, mut versao, mut origem) = (0, false, None);
    let mut desloc: [Option<usize>; 4] = [None; 4]; // StartHTML, EndHTML, StartFragment, EndFragment
    while pos < bytes.len() {
        let resto = &bytes[pos..];
        let fim = resto.iter().position(|b| matches!(b, b'\r' | b'\n')).unwrap_or(resto.len());
        if fim > 0 {
            let linha = String::from_utf8_lossy(&resto[..fim]);
            let Some((chave, valor)) = linha.split_once(':') else { break };
            if chave.trim_start().starts_with('<') {
                break;
            }
            let valor = valor.trim();
            let n = match chave.trim().to_ascii_lowercase().as_str() {
                "version" => { versao = true; None }
                "sourceurl" => { origem.get_or_insert_with(|| valor.to_string()); None }
                "starthtml" => Some(0),
                "endhtml" => Some(1),
                "startfragment" => Some(2),
                "endfragment" => Some(3),
                _ => None,
            };
            if let Some(n) = n {
                desloc[n] = desloc[n].or(valor.parse().ok()); // -1 não cabe em usize: fica None
            }
        }
        pos = (pos + fim + 1).min(bytes.len());
    }
    if !versao {
        return None;
    }
    let trecho = |a: usize, b: usize| match (desloc[a], desloc[b]) {
        (Some(i), Some(f)) if i >= pos && i < f => bytes.get(i..f),
        _ => None,
    };
    let html = String::from_utf8_lossy(trecho(2, 3).or_else(|| trecho(0, 1))?).into_owned();
    Some(Recorte { html, origem: origem.filter(|o| !o.is_empty()) })
}

// ---------- caracteres ----------

/// cp1252 de 0x80 a 0x9F (0 = posição sem caractere).
const CP1252: [u16; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0,
    0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

fn de_cp1252(b: u8) -> u16 {
    match b {
        0x80..=0x9F if CP1252[b as usize - 0x80] != 0 => CP1252[b as usize - 0x80],
        _ => b as u16,
    }
}

/// Entidades de U+00A0 a U+00FF, em ordem.
const LATIN1: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn \
sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml \
Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times \
Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute \
ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml \
yacute thorn yuml";

fn entidade(nome: &str) -> Option<char> {
    if let Some(num) = nome.strip_prefix('#') {
        let n = match num.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16),
            None => num.parse(),
        }
        .ok()?;
        let n = if (0x80..0xA0).contains(&n) { de_cp1252(n as u8) as u32 } else { n };
        return Some(char::from_u32(n).filter(|c| *c != '\0').unwrap_or('\u{FFFD}'));
    }
    Some(match nome {
        "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'',
        "ndash" => '–', "mdash" => '—', "hellip" => '…', "bull" => '•', "euro" => '€', "trade" => '™',
        "lsquo" => '‘', "rsquo" => '’', "ldquo" => '“', "rdquo" => '”', "minus" => '−',
        "le" => '≤', "ge" => '≥', "ne" => '≠', "asymp" => '≈', "infin" => '∞',
        "larr" => '←', "uarr" => '↑', "rarr" => '→', "darr" => '↓',
        "alpha" => 'α', "beta" => 'β', "Delta" => 'Δ', "mu" => 'μ',
        _ => {
            let i = LATIN1.split(' ').position(|n| n == nome)?;
            return char::from_u32(0xA0 + i as u32);
        }
    })
}

fn decodificar(s: &str) -> String {
    let mut saida = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        saida.push_str(&resto[..i]);
        resto = &resto[i + 1..];
        let n = resto.bytes().take(12).take_while(|b| b.is_ascii_alphanumeric() || *b == b'#').count();
        match entidade(&resto[..n]) {
            Some(c) if resto[n..].starts_with(';') => { saida.push(c); resto = &resto[n + 1..]; }
            _ => saida.push('&'),
        }
    }
    saida + resto
}

fn escapar(s: &str, saida: &mut String) {
    for c in s.chars() {
        match c {
            '\\' | '{' | '}' => { saida.push('\\'); saida.push(c); }
            '\t' => saida.push_str("\\tab "),
            ' '..='~' => saida.push(c),
            '\0'..='\u{9F}' => {}
            _ => {
                let mut par = [0u16; 2];
                let par = c.encode_utf16(&mut par);
                let alto = CP1252.iter().position(|u| *u == par[0]).map(|i| i + 0x80);
                match alto.or((par[0] <= 0xFF).then_some(par[0] as usize)) {
                    Some(b) => saida.push_str(&format!("\\'{b:02x}")),
                    None => par.iter().for_each(|u| saida.push_str(&format!("\\u{}?", *u as i16))),
                }
            }
        }
    }
}

// ---------- HTML para RTF ----------

/// (nome no CSS, índice em FONTES)
const FAMILIAS: [(&str, usize); 14] = [
    ("arial", 0), ("helvetica", 0), ("sans-serif", 0), ("times new roman", 1), ("times", 1), ("serif", 1),
    ("courier new", 2), ("courier", 2), ("monospace", 2), ("calibri", 3), ("verdana", 4), ("tahoma", 5),
    ("segoe ui", 6), ("georgia", 7),
];
const FONTES: [&str; 8] = [
    "\\fswiss\\fcharset0 Arial", "\\froman\\fcharset0 Times New Roman", "\\fmodern\\fcharset0 Courier New",
    "\\fswiss\\fcharset0 Calibri", "\\fswiss\\fcharset0 Verdana", "\\fswiss\\fcharset0 Tahoma",
    "\\fswiss\\fcharset0 Segoe UI", "\\froman\\fcharset0 Georgia",
];

#[derive(Clone, Copy, PartialEq)]
struct Estilo {
    negrito: bool,
    italico: bool,
    sublinhado: bool,
    pre: bool,
    corpo: f32, // pt
    fonte: usize,
    alinha: char, // l, c, r, j
}

struct Aberta {
    nome: String,
    bloco: bool,
    estilo: Estilo,
    abaixo: f32, // margem inferior, pt
}

fn bloco(nome: &str) -> bool {
    matches!(nome, "div" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" | "html" | "body" | "section"
        | "article" | "header" | "footer" | "main" | "blockquote" | "address" | "center")
}

/// Medida CSS em pt; `base` serve a em e %.
fn medida(v: &str, base: f32) -> Option<f32> {
    let v = v.trim();
    let n = v.bytes().take_while(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-')).count();
    let x: f32 = v[..n].parse().ok()?;
    let fator = match &v[n..] {
        "pt" => 1.0,
        "px" => 0.75,
        "em" => base,
        "rem" => 12.0,
        "%" => base / 100.0,
        "" if x == 0.0 => 0.0,
        _ => return None,
    };
    Some((x * fator).clamp(0.0, 1500.0))
}

struct Conversor {
    pilha: Vec<Aberta>,
    excesso: usize,
    linha: Vec<(Estilo, String)>,
    espaco: bool, // a linha termina em espaço colapsável
    margem: f32,  // margem pendente entre blocos, já colapsada
    usadas: [bool; FONTES.len()],
    corpo: String,
    tem_texto: bool,
}

impl Conversor {
    fn estilo(&self) -> Estilo {
        self.pilha.last().map_or(
            Estilo { negrito: false, italico: false, sublinhado: false, pre: false, corpo: 12.0, fonte: 0, alinha: 'l' },
            |a| a.estilo,
        )
    }

    /// Fecha a linha atual num parágrafo; `forcar` aceita linha vazia (<br>).
    fn quebra(&mut self, forcar: bool) {
        if std::mem::take(&mut self.espaco) {
            if let Some((_, t)) = self.linha.last_mut() {
                t.pop();
            }
        }
        if self.linha.is_empty() && !forcar {
            return;
        }
        let base = self.linha.first().map_or(self.estilo(), |(e, _)| *e);
        if !self.corpo.is_empty() {
            self.corpo.push_str("\\par\n");
        }
        self.corpo.push_str(&format!("\\pard\\plain\\q{}\\sb{:.0}\\f{}\\fs{:.0} ",
            base.alinha, std::mem::take(&mut self.margem) * 20.0, base.fonte, base.corpo * 2.0));
        self.usadas[base.fonte] = true;
        for (e, texto) in self.linha.drain(..) {
            self.usadas[e.fonte] = true;
            self.corpo.push_str(&format!("{{\\f{}\\fs{:.0}{}{}{} ", e.fonte, e.corpo * 2.0,
                if e.negrito { "\\b" } else { "" }, if e.italico { "\\i" } else { "" },
                if e.sublinhado { "\\ul" } else { "" }));
            escapar(&texto, &mut self.corpo);
            self.corpo.push('}');
        }
    }

    fn texto(&mut self, s: &str) {
        let e = self.estilo();
        for c in decodificar(s).chars() {
            let branco = matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0C');
            if e.pre && c == '\n' {
                self.quebra(true);
                continue;
            }
            if e.pre && c == '\r' || branco && !e.pre && (self.espaco || self.linha.is_empty()) {
                continue;
            }
            self.espaco = branco && !e.pre;
            self.tem_texto |= !c.is_whitespace() && !c.is_control();
            let c = if self.espaco { ' ' } else { c };
            match self.linha.last_mut() {
                Some((ult, t)) if *ult == e => t.push(c),
                _ => self.linha.push((e, c.into())),
            }
        }
    }

    fn abrir(&mut self, nome: String, css: &str) {
        let bloco = bloco(&nome);
        if bloco {
            self.fechar("p"); // <p> não contém blocos
            self.quebra(false);
        }
        if self.pilha.len() >= FUNDO {
            self.excesso += 1;
            return;
        }
        let pai = self.estilo();
        let mut e = Estilo { sublinhado: false, ..pai };
        let (mut acima, mut abaixo) = (0.0, 0.0);
        match nome.as_str() {
            "strong" | "b" => e.negrito = true,
            "em" | "i" => e.italico = true,
            "u" => e.sublinhado = true,
            "pre" => { e.pre = true; e.fonte = 2; }
            "center" => e.alinha = 'c',
            "h1" => e.corpo = 24.0,
            "h2" => e.corpo = 18.0,
            "h3" => e.corpo = 14.0,
            _ => {}
        }
        let titulo = matches!(nome.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
        e.negrito |= titulo;
        let css = css.to_ascii_lowercase().replace("!important", "");
        let regras = || css.split(';').filter_map(|r| r.split_once(':')).map(|(k, v)| (k.trim(), v.trim()));
        // O tamanho vem antes: margens em "em" dependem dele.
        if let Some(t) = regras().filter(|r| r.0 == "font-size").filter_map(|r| medida(r.1, pai.corpo)).last() {
            e.corpo = t.max(1.0);
        }
        if nome == "p" || titulo {
            (acima, abaixo) = (e.corpo, e.corpo);
        }
        for (k, v) in regras() {
            match k {
                "font-weight" => match v {
                    "bold" | "bolder" => e.negrito = true,
                    "normal" | "lighter" => e.negrito = false,
                    _ => if let Ok(n) = v.parse::<f32>() { e.negrito = n >= 600.0 },
                },
                "font-style" => e.italico = v.starts_with("italic") || v.starts_with("oblique") || v == "inherit" && pai.italico,
                "text-decoration" | "text-decoration-line" => e.sublinhado = v.contains("underline"),
                "white-space" => e.pre = v.starts_with("pre") || v == "break-spaces",
                "text-align" if bloco => match v {
                    "left" | "start" => e.alinha = 'l',
                    "right" | "end" => e.alinha = 'r',
                    "center" | "-webkit-center" => e.alinha = 'c',
                    "justify" => e.alinha = 'j',
                    _ => {}
                },
                "font-family" => {
                    let achada = v.split(',').map(|f| f.trim().trim_matches(['"', '\'']))
                        .find_map(|f| FAMILIAS.iter().find(|(n, _)| *n == f));
                    if let Some((_, f)) = achada { e.fonte = *f; }
                }
                "margin" => {
                    let lados: Vec<f32> = v.split_whitespace().take(4).map(|m| medida(m, e.corpo).unwrap_or(0.0)).collect();
                    acima = lados.first().copied().unwrap_or(acima);
                    abaixo = lados.get(2).copied().unwrap_or(acima);
                }
                "margin-top" => acima = medida(v, e.corpo).unwrap_or(acima),
                "margin-bottom" => abaixo = medida(v, e.corpo).unwrap_or(abaixo),
                _ => {}
            }
        }
        e.sublinhado |= pai.sublinhado; // como no CSS, o filho não desfaz o do pai
        if bloco {
            self.margem = self.margem.max(acima);
        }
        self.pilha.push(Aberta { nome, bloco, estilo: e, abaixo });
    }

    fn fechar(&mut self, nome: &str) {
        // Fechamento de tag em linha não atravessa um bloco aberto.
        let em_linha = !bloco(nome);
        let alvo = self.pilha.iter().rposition(|a| a.nome == nome || em_linha && a.bloco);
        let Some(i) = alvo.filter(|i| self.pilha[*i].nome == nome) else { return };
        while self.pilha.len() > i {
            if self.pilha.last().is_some_and(|a| a.bloco) {
                self.quebra(false);
            }
            if let Some(a) = self.pilha.pop().filter(|a| a.bloco) {
                self.margem = self.margem.max(a.abaixo);
            }
        }
    }
}

/// Lê a tag que começa em `s` (logo após '<'); devolve nome, valor de style e tamanho lido, com o '>'.
fn ler_tag(s: &str) -> Option<(String, String, usize)> {
    let b = s.as_bytes();
    let separa = |c: &u8| c.is_ascii_whitespace() || matches!(c, b'/' | b'>');
    let ate = |i: usize, f: &dyn Fn(&u8) -> bool| b[i..].iter().position(f).map(|n| i + n);
    let mut i = ate(0, &separa)?;
    let nome = s[..i].to_ascii_lowercase();
    let mut css = String::new();
    loop {
        i = ate(i, &|c| !c.is_ascii_whitespace() && *c != b'/')?;
        if b[i] == b'>' {
            return Some((nome, css, i + 1));
        }
        let ini = i;
        i = ate(i + 1, &|c| separa(c) || *c == b'=')?;
        let atributo = &s[ini..i];
        let j = ate(i, &|c| !c.is_ascii_whitespace())?;
        if b[j] != b'=' {
            continue;
        }
        i = ate(j + 1, &|c| !c.is_ascii_whitespace())?;
        let aspas = b[i];
        let valor = if matches!(aspas, b'"' | b'\'') {
            let f = ate(i + 1, &|c| *c == aspas)?;
            let v = &s[i + 1..f];
            i = f + 1;
            v
        } else {
            let f = ate(i, &|c| c.is_ascii_whitespace() || *c == b'>')?;
            let v = &s[i..f];
            i = f;
            v
        };
        if css.is_empty() && atributo.eq_ignore_ascii_case("style") {
            css = decodificar(valor);
        }
    }
}

/// None se houver tabela, imagem ou lista, ou se não sobrar texto: aí vale o HTML original.
pub fn html_para_rtf(html: &str) -> Option<String> {
    if html.len() > LIMITE {
        return None;
    }
    let mut c = Conversor {
        pilha: Vec::new(), excesso: 0, linha: Vec::new(), espaco: false, margem: 0.0,
        usadas: [false; FONTES.len()], corpo: String::new(), tem_texto: false,
    };
    c.usadas[0] = true;
    let mut resto = html;
    while !resto.is_empty() {
        let Some(tag) = resto.strip_prefix('<') else {
            let n = resto.find('<').unwrap_or(resto.len());
            c.texto(&resto[..n]);
            resto = &resto[n..];
            continue;
        };
        if let Some(com) = tag.strip_prefix("!--") {
            resto = com.find("-->").map_or("", |n| &com[n + 3..]);
            continue;
        }
        let fecha = tag.starts_with('/');
        let tag = tag.strip_prefix('/').unwrap_or(tag);
        if !tag.starts_with(|l: char| l.is_ascii_alphabetic()) {
            if fecha || tag.starts_with(['!', '?']) {
                resto = tag.find('>').map_or("", |n| &tag[n + 1..]);
            } else {
                c.texto("<"); // "FC <85" sem escape
                resto = tag;
            }
            continue;
        }
        let Some((nome, css, n)) = ler_tag(tag) else { break }; // tag cortada no fim
        resto = &tag[n..];
        match nome.as_str() {
            "table" | "tr" | "td" | "img" | "svg" | "ul" | "ol" | "li" => return None,
            "script" | "style" | "title" if !fecha => {
                let fim = resto.match_indices("</").find(|(i, _)| {
                    resto.as_bytes().get(i + 2..i + 2 + nome.len()).is_some_and(|t| t.eq_ignore_ascii_case(nome.as_bytes()))
                });
                resto = fim.map_or("", |(i, _)| &resto[i..]);
            }
            "br" => c.quebra(true),
            "meta" | "link" | "hr" | "input" | "wbr" | "base" | "col" => {}
            _ if !fecha => c.abrir(nome, &css),
            _ if c.excesso > 0 => {
                c.excesso -= 1;
                if bloco(&nome) { c.quebra(false); }
            }
            _ => c.fechar(&nome),
        }
    }
    c.quebra(false);
    if !c.tem_texto {
        return None;
    }
    let fontes: String = FONTES.iter().enumerate().filter(|(i, _)| c.usadas[*i])
        .map(|(i, f)| format!("{{\\f{i}{f};}}")).collect();
    Some(format!("{{\\rtf1\\ansi\\ansicpg1252\\deff0{{\\fonttbl{fontes}}}\\uc1\n{}}}", c.corpo))
}

// ---------- RTF para texto ----------

pub fn rtf_para_texto(rtf: &str) -> String {
    let b = rtf.as_bytes();
    let mut saida: Vec<u16> = Vec::new();
    let mut pilha: Vec<(usize, bool)> = Vec::new();
    let (mut uc, mut mudo) = (1usize, false); // \ucN e grupo ignorado
    let mut pular = 0usize; // caracteres substitutos após \uN
    let mut i = 0;
    while i < b.len() {
        let mut por = |us: &[u16]| {
            if pular > 0 { pular -= 1 } else if !mudo { saida.extend_from_slice(us) }
        };
        let quebra = [13, 10];
        match b[i] {
            b'{' => { pilha.push((uc, mudo)); pular = 0; i += 1; }
            b'}' => { (uc, mudo) = pilha.pop().unwrap_or((uc, mudo)); pular = 0; i += 1; }
            b'\r' | b'\n' | 0 => i += 1,
            b'\\' => {
                i += 1;
                let Some(&s) = b.get(i) else { break };
                if !s.is_ascii_alphabetic() {
                    i += if s.is_ascii() { 1 } else { 0 };
                    match s {
                        b'\'' => {
                            let hex = rtf.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
                            if let Some(h) = hex { por(&[de_cp1252(h)]); i += 2; }
                        }
                        b'*' => mudo = true,
                        b'~' => por(&[0xA0]),
                        b'_' => por(&[b'-' as u16]),
                        b'\\' | b'{' | b'}' => por(&[s as u16]),
                        b'\r' | b'\n' => por(&quebra),
                        _ => {}
                    }
                    continue;
                }
                let ini = i;
                while b.get(i).is_some_and(|c| c.is_ascii_alphabetic()) { i += 1 }
                let palavra = &rtf[ini..i];
                let ini = i;
                if b.get(i) == Some(&b'-') { i += 1 }
                while b.get(i).is_some_and(|c| c.is_ascii_digit()) { i += 1 }
                let num: Option<i32> = rtf[ini..i].parse().ok();
                if b.get(i) == Some(&b' ') { i += 1 }
                match palavra {
                    "par" | "line" | "sect" | "page" | "row" => por(&quebra),
                    "tab" | "cell" => por(&[9]),
                    "emdash" => por(&[0x2014]),
                    "endash" => por(&[0x2013]),
                    "bullet" => por(&[0x2022]),
                    "lquote" => por(&[0x2018]),
                    "rquote" => por(&[0x2019]),
                    "ldblquote" => por(&[0x201C]),
                    "rdblquote" => por(&[0x201D]),
                    "uc" => uc = num.unwrap_or(1).max(0) as usize,
                    "u" => {
                        if let Some(n) = num {
                            if !mudo { saida.push(n as u16) }
                            pular = uc;
                        }
                    }
                    "bin" => i = i.saturating_add(num.unwrap_or(0).max(0) as usize),
                    "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header" | "headerl" | "headerr"
                    | "headerf" | "footer" | "footerl" | "footerr" | "footerf" => mudo = true,
                    _ => {}
                }
                while i < b.len() && !rtf.is_char_boundary(i) { i += 1 } // após \bin
            }
            _ => {
                let Some(c) = rtf[i..].chars().next() else { break };
                por(c.encode_utf16(&mut [0; 2]));
                i += c.len_utf8();
            }
        }
    }
    String::from_utf16_lossy(&saida)
}

#[cfg(test)]
mod testes {
    use super::*;

    const LAUDO: &str = r#"<div style="font-family:Arial,sans-serif;color:#000;font-size:12pt;line-height:1.35"><div style="font-size:17pt;font-weight:700;text-align:center;margin:0 0 26pt">TESTE ERGOMÉTRICO</div><div style="margin-bottom:18pt">Paciente: X<br>Data: 01/02/2026</div><div class="report-block" style="margin:0 0 15pt"><strong style="font-weight:700">CONCLUSÃO:</strong><br>Texto com <span style="white-space:nowrap">0,56 mg/kg</span> e aspas &quot;ST&quot;.</div><div style="font-size:9pt;margin-top:25pt">Nota…</div></div>"#;

    fn volta(html: &str) -> String {
        let rtf = html_para_rtf(html).expect("deveria converter");
        assert!(rtf.is_ascii());
        rtf_para_texto(&rtf)
    }

    fn cf(html: &str) -> Vec<u8> {
        let topo = |a: usize, b: usize| format!("Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{a:010}\r\nEndFragment:{b:010}\r\nSourceURL:file:///C:/laudo.html\r\n");
        let n = topo(0, 0).len();
        format!("{}{html}\0", topo(n, n + html.len())).into_bytes()
    }

    #[test]
    fn laudo_ida_e_volta() {
        assert_eq!(volta(LAUDO), "TESTE ERGOMÉTRICO\r\nPaciente: X\r\nData: 01/02/2026\r\nCONCLUSÃO:\r\nTexto com 0,56 mg/kg e aspas \"ST\".\r\nNota…");
        let rtf = html_para_rtf(LAUDO).unwrap();
        assert!(rtf.contains(r"\qc\sb0\f0\fs34 {\f0\fs34\b TESTE ERGOM\'c9TRICO}\par"), "{rtf}");
        assert!(rtf.contains(r"\ql\sb520\f0\fs24 {\f0\fs24 Paciente: X}\par"), "{rtf}");
        assert!(rtf.contains(r"\b CONCLUS\'c3O:}\par"), "{rtf}");
        assert!(rtf.contains(r"{\f0\fs24 Texto com 0,56 mg/kg e aspas"), "{rtf}");
        assert!(rtf.contains(r"\sb500\f0\fs18 "), "{rtf}"); // 15pt e 25pt colapsam em 25pt
    }

    #[test]
    fn cabecalho_cf_html() {
        let r = recorte_cf_html(&cf(LAUDO)).unwrap();
        assert_eq!(r.html, LAUDO);
        assert_eq!(r.origem.as_deref(), Some("file:///C:/laudo.html"));
        let t = "Version:1.0\nStartHTML:-1\nEndHTML:-1\nStartFragment:070\nEndFragment:073\n";
        let t = format!("{t:<70}oi!<b>");
        assert_eq!(recorte_cf_html(t.as_bytes()).unwrap().html, "oi!");
    }

    #[test]
    fn cabecalho_hostil() {
        let mut ruim = cf("<b>\u{e9}x</b>");
        let n = ruim.len();
        ruim[n - 7] = 0xFF;
        assert!(recorte_cf_html(&ruim).unwrap().html.contains('\u{FFFD}'));
        for s in ["", "\0", "Version", ":::", "<b>oi</b>", "Version:0.9\r\n<b>x</b>",
            "Version:0.9\r\nStartFragment:5\r\nEndFragment:9\r\nabc",
            "Version:0.9\r\nStartFragment:60\r\nEndFragment:999999\r\nabc",
            "Version:0.9\r\nStartFragment:99999999999999999999999\r\nEndFragment:-3\r\n",
            "Version:0.9\r\nStartHTML:80\r\nEndHTML:70\r\n"] {
            assert!(recorte_cf_html(s.as_bytes()).is_none(), "{s:?}");
        }
        assert!(recorte_cf_html(&cf(&"a".repeat(LIMITE))).is_none());
    }

    #[test]
    fn embrulho_de_navegador() {
        let h = "<html><head><title>t</title><style>p{}</style></head><body>\r\n<!--StartFragment--><meta charset='utf-8'><div style='color: rgb(0, 0, 0); font-family: \"Times New Roman\"; font-size: 16px; orphans: 2; white-space: pre-wrap; -webkit-text-stroke-width: 0px; text-decoration-color: initial;'>a  b\nc</div><!--EndFragment-->\r\n</body></html>";
        assert_eq!(volta(h), "a  b\r\nc");
        assert!(html_para_rtf(h).unwrap().contains("{\\f1\\froman\\fcharset0 Times New Roman;}"));
    }

    #[test]
    fn entidades_e_escape() {
        let h = "<p>&lt;5&nbsp;%  \n &#8805;&#x2265; &eacute; &ccedil;&atilde;o &deg; \\{x}\u{1F600} \u{FFFD} &nada; A&B FC <85 &#150;</p>";
        assert_eq!(volta(h), "<5\u{a0}% ≥≥ é ção ° \\{x}\u{1F600} \u{FFFD} &nada; A&B FC <85 –");
        let rtf = html_para_rtf(h).unwrap();
        assert!(rtf.contains(r"\u8805?") && rtf.contains(r"\u-10179?\u-8704?") && rtf.contains(r"\\\{x\}"), "{rtf}");
    }

    #[test]
    fn estilos_e_blocos() {
        let r = html_para_rtf("<h2>T</h2><p align=x STYLE=text-align:justify>a <i>b</i><u>c</u><b>d<span style='font-weight:normal'>e</span></b><p>f<div><br></div>g").unwrap();
        assert_eq!(rtf_para_texto(&r), "T\r\na bcde\r\nf\r\n\r\ng");
        for t in [r"\fs36\b T}", r"\qj\sb", r"\i b}", r"\ul c}", r"\b d}{\f0\fs24 e}"] {
            assert!(r.contains(t), "{t}: {r}");
        }
        assert_eq!(volta("<b>N:</b> <span>v</span> <br> fim "), "N: v\r\nfim");
    }

    #[test]
    fn devolve_none() {
        for h in ["<table><tr><td>a</table>", "a<img src=x>", "a<svg/>", "<ul><li>a</ul>", "<OL>", "", " <br>&nbsp;", "<script>a</script>"] {
            assert!(html_para_rtf(h).is_none(), "{h}");
        }
    }

    #[test]
    fn html_hostil_nao_quebra() {
        assert_eq!(volta("</b></div>a<b><div>b</b>c<span style=\"x"), "a\r\nbc");
        assert_eq!(volta("a<!-- sem fim <b>"), "a");
        let n = 200_000;
        assert_eq!(volta(&format!("{}x{}y", "<div>".repeat(n), "</div>".repeat(n))), "x\r\ny");
        volta(&format!("x{}", "<b></i>".repeat(n)));
        volta(&format!("x{}{}", "&".repeat(n), "</".repeat(n)));
        volta("<div style='font-size:-1pt;margin:9999999999999999999999999999999999999999999pt 1é;:;;font-family'>x</div>");
        for i in (0..LAUDO.len()).filter(|i| LAUDO.is_char_boundary(*i)) {
            let _ = html_para_rtf(&LAUDO[..i]);
            let _ = html_para_rtf(&LAUDO[i..]);
        }
    }

    #[test]
    fn rtf_alheio() {
        let r = "{\\rtf1{\\fonttbl{\\f0 Arial;}}{\\*\\generator X;}{\\info{\\title t}}\\uc2\\u8805\\'3e=a{\\uc0\\u233 b}\\tab c\\line\\'e9\\~d\\par}";
        assert_eq!(rtf_para_texto(r), "≥aéb\tc\r\né\u{a0}d\r\n");
        for s in ["\\", "\\'", "\\'é", "}}}\\u", "\\é", "\\bin99999999 a", "\\bin1 é", "\\u99999999999 a", "\\uc-5\\u-1x"] {
            let _ = rtf_para_texto(s);
        }
        rtf_para_texto(&"{".repeat(1_000_000));
        let rtf = html_para_rtf(LAUDO).unwrap();
        (0..rtf.len()).for_each(|i| { rtf_para_texto(&rtf[i..]); rtf_para_texto(&rtf[..i]); });
    }
}
