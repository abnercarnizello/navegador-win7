//! O motor web: acha, prepara o perfil e abre janelas. Roda como processo separado.

use crate::config::Config;
use serde_json::{json, Value};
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
const CHROME_CSS: &str = "#TabsToolbar, #nav-bar, #PersonalToolbar { visibility: collapse !important; }\n";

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
                let arquivo = perfil.join("Default/Preferences");
                fs::create_dir_all(perfil.join("Default"))?;
                // O arquivo é do motor: troca só as nossas chaves.
                let mut prefs = fs::read(&arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
                juntar(&mut prefs, prefs_chromium(downloads, c));
                fs::write(arquivo, prefs.to_string())
            }
        }
    }

    /// Abre o endereço numa janela própria; se o motor já roda, ele só recebe o pedido.
    pub fn abrir(&self, perfil: &Path, url: &str) -> io::Result<()> {
        let mut cmd = Command::new(&self.exe);
        match self.tipo {
            Tipo::Firefox => {
                cmd.arg("-profile").arg(perfil).arg("-new-window").arg(url).env("MOZ_CRASHREPORTER_DISABLE", "1");
            }
            Tipo::Chromium => {
                let mut u = std::ffi::OsString::from("--user-data-dir=");
                u.push(perfil);
                cmd.arg(u).args(flags()).arg(format!("--app={url}"));
            }
        }
        cmd.current_dir(self.pasta()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        cmd.spawn().map(drop)
    }

    /// Pastas de cache dentro do perfil: saem ao fechar.
    pub fn caches(&self) -> &'static [&'static str] {
        match self.tipo {
            Tipo::Firefox => &["cache2", "startupCache", "sessionstore-backups", "sessionstore.jsonlz4"],
            Tipo::Chromium => &["Default/Cache", "Default/Code Cache", "Default/Sessions", "GrShaderCache", "ShaderCache"],
        }
    }
}

pub fn flags() -> impl Iterator<Item = &'static str> {
    FLAGS.lines().map(str::trim).filter(|l| l.starts_with("--"))
}

/// Sobrepõe `novo` em `base`, objeto por objeto.
fn juntar(base: &mut Value, novo: Value) {
    match (base, novo) {
        (Value::Object(b), Value::Object(n)) => {
            for (k, v) in n {
                juntar(b.entry(k).or_insert(Value::Null), v);
            }
        }
        (b, n) => *b = n,
    }
}

fn prefs_chromium(downloads: &Path, c: &Config) -> Value {
    json!({
        "credentials_enable_service": c.guardar_senhas,
        "credentials_enable_autosignin": false,
        "profile": { "password_manager_enabled": c.guardar_senhas },
        // Nome de paciente digitado num campo não deve virar sugestão.
        "autofill": { "enabled": false, "profile_enabled": false, "credit_card_enabled": false },
        "download": { "default_directory": downloads.to_string_lossy(), "prompt_for_download": false, "directory_upgrade": true },
        "translate": { "enabled": false },
        "browser": { "check_default_browser": false },
    })
}

fn prefs_firefox(downloads: &Path, c: &Config) -> String {
    let pasta = json!(downloads.to_string_lossy());
    format!(
        "{PREFS}\nuser_pref(\"signon.rememberSignons\", {});\nuser_pref(\"browser.download.folderList\", 2);\n\
         user_pref(\"browser.download.dir\", {pasta});\n",
        c.guardar_senhas,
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
        let c = crate::config::ler("");
        let pasta = Path::new(r"C:\Users\Zé\Downloads");
        assert!(prefs_firefox(pasta, &c).contains(r#"user_pref("browser.download.dir", "C:\\Users\\Zé\\Downloads");"#));
        // Trocar o ini vale no perfil que já existe, sem perder o que é do motor.
        let mut p = json!({ "credentials_enable_service": true, "profile": { "password_manager_enabled": true, "name": "x" } });
        juntar(&mut p, prefs_chromium(pasta, &c));
        assert_eq!(p["credentials_enable_service"], false);
        assert_eq!(p["profile"], json!({ "password_manager_enabled": false, "name": "x" }));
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
