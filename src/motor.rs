//! O motor web: acha, prepara o perfil e abre janelas. Roda como processo separado.

use crate::config::Config;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo {
    Chromium,
    Firefox,
}

pub struct Motor {
    pub tipo: Tipo,
    pub exe: PathBuf,
}

const NOMES: [(&str, Tipo); 4] = [
    ("chrome.exe", Tipo::Chromium),
    ("r3dfox.exe", Tipo::Firefox),
    ("r3dfox_esr.exe", Tipo::Firefox),
    ("firefox.exe", Tipo::Firefox),
];

const FLAGS: &str = include_str!("../motores/supermium.txt");
const PREFS: &str = include_str!("../motores/firefox.js");
/// Esconde abas e barra de endereço: cada janela mostra só o site.
const CHROME_CSS: &str = "#navigator-toolbox { visibility: collapse !important; }\n";

/// Procura o motor na pasta e até dois níveis abaixo (os pacotes vêm com pastas próprias).
pub fn achar(pasta: &Path) -> Option<Motor> {
    let mut nivel = vec![pasta.to_path_buf()];
    for _ in 0..3 {
        for p in &nivel {
            for (nome, tipo) in NOMES {
                let exe = p.join(nome);
                if exe.is_file() {
                    return Some(Motor { tipo, exe });
                }
            }
        }
        nivel = nivel
            .iter()
            .filter_map(|p| fs::read_dir(p).ok())
            .flat_map(|d| d.flatten())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect();
    }
    None
}

impl Motor {
    pub fn pasta(&self) -> &Path {
        self.exe.parent().unwrap_or(&self.exe)
    }

    /// Escreve as preferências do perfil. Chamada antes da primeira janela, com o motor fechado.
    pub fn preparar(&self, perfil: &Path, downloads: &Path, c: &Config) -> io::Result<()> {
        fs::create_dir_all(perfil)?;
        match self.tipo {
            Tipo::Firefox => {
                fs::create_dir_all(perfil.join("chrome"))?;
                fs::write(perfil.join("chrome/userChrome.css"), CHROME_CSS)?;
                fs::write(perfil.join("user.js"), prefs_firefox(downloads, c))
            }
            Tipo::Chromium => {
                // Só na criação do perfil: depois o arquivo é do motor.
                let arquivo = perfil.join("Default/Preferences");
                if !arquivo.exists() {
                    fs::create_dir_all(perfil.join("Default"))?;
                    fs::write(arquivo, prefs_chromium(downloads, c))?;
                }
                Ok(())
            }
        }
    }

    /// Abre o endereço numa janela própria; se o motor já roda, ele só recebe o pedido.
    pub fn abrir(&self, perfil: &Path, c: &Config, url: &str) -> io::Result<()> {
        let mut cmd = Command::new(&self.exe);
        match self.tipo {
            Tipo::Firefox => {
                cmd.arg("-profile").arg(perfil).arg("-new-window").arg(url).env("MOZ_CRASHREPORTER_DISABLE", "1");
            }
            Tipo::Chromium => {
                let mut u = std::ffi::OsString::from("--user-data-dir=");
                u.push(perfil);
                cmd.arg(u).args(flags()).arg(regras(&c.bloquear)).arg(format!("--app={url}"));
            }
        }
        cmd.current_dir(self.pasta()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        cmd.spawn().map(drop)
    }

    /// Pastas de cache dentro do perfil: saem ao fechar.
    pub fn caches(&self) -> &'static [&'static str] {
        match self.tipo {
            Tipo::Firefox => &["cache2", "startupCache", "sessionstore-backups"],
            Tipo::Chromium => &["Default/Cache", "Default/Code Cache", "Default/Sessions", "GrShaderCache", "ShaderCache"],
        }
    }
}

pub fn flags() -> impl Iterator<Item = &'static str> {
    FLAGS.lines().map(str::trim).filter(|l| l.starts_with("--"))
}

fn regras(bloquear: &[String]) -> String {
    let r: Vec<String> = bloquear.iter().map(|d| format!("MAP {d} ~NOTFOUND")).collect();
    format!("--host-rules={}", r.join(","))
}

/// Texto entre aspas, válido em JSON e em user.js.
fn aspas(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => o.extend(['\\', c]),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn prefs_chromium(downloads: &Path, c: &Config) -> String {
    format!(
        "{{\"credentials_enable_service\":{s},\"credentials_enable_autosignin\":false,\
         \"profile\":{{\"password_manager_enabled\":{s}}},\"autofill\":{{\"credit_card_enabled\":false}},\
         \"download\":{{\"default_directory\":{d},\"prompt_for_download\":false,\"directory_upgrade\":true}},\
         \"translate\":{{\"enabled\":false}},\"browser\":{{\"check_default_browser\":false}}}}",
        s = c.guardar_senhas,
        d = aspas(&downloads.to_string_lossy()),
    )
}

fn prefs_firefox(downloads: &Path, c: &Config) -> String {
    format!(
        "{PREFS}\nuser_pref(\"signon.rememberSignons\", {});\nuser_pref(\"browser.download.folderList\", 2);\n\
         user_pref(\"browser.download.dir\", {});\n",
        c.guardar_senhas,
        aspas(&downloads.to_string_lossy()),
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nunca_sem_sandbox() {
        assert!(flags().count() > 5);
        assert!(!flags().any(|f| f.contains("no-sandbox") || f.contains("single-process") || f.contains("disable-web-security")));
    }

    #[test]
    fn textos() {
        assert_eq!(regras(&["*.a.com".into(), "b.com".into()]), "--host-rules=MAP *.a.com ~NOTFOUND,MAP b.com ~NOTFOUND");
        let c = crate::config::ler("");
        assert!(prefs_chromium(Path::new(r"C:\Users\Zé\Downloads"), &c).contains(r#""default_directory":"C:\\Users\\Zé\\Downloads""#));
    }

    #[test]
    fn acha_em_subpasta() {
        let base = std::env::temp_dir().join(format!("navegador-teste-{}", std::process::id()));
        fs::create_dir_all(base.join("a/b")).unwrap();
        assert!(achar(&base).is_none());
        fs::write(base.join("a/b/chrome.exe"), b"").unwrap();
        assert_eq!(achar(&base).unwrap().tipo, Tipo::Chromium);
        fs::remove_dir_all(&base).unwrap();
    }
}
