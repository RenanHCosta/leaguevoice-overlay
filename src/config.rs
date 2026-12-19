use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HAnchor {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VAnchor {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NameMode {
    /// Nick do Riot ID; cai para o campeão se estiver oculto.
    Nick,
    Champion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    /// Só quem está falando aparece.
    SpeakingOnly,
    /// Os aliados sempre aparecem; quem fala fica em destaque.
    AllAllies,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub h_anchor: HAnchor,
    pub v_anchor: VAnchor,
    /// Deslocamento em pontos a partir da âncora.
    pub offset: [f32; 2],
    pub scale: f32,
    pub opacity: f32,
    pub name_mode: NameMode,
    pub display_mode: DisplayMode,
    pub show_self: bool,
    /// Quanto tempo o cartão fica depois que a pessoa para de falar.
    pub hold_ms: u64,
    pub language: Language,
    pub first_run_done: bool,
    /// Última versão nova já avisada por notificação (avisa uma vez por versão).
    pub update_notified: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            h_anchor: HAnchor::Left,
            v_anchor: VAnchor::Center,
            offset: [0.0, 0.0],
            scale: 1.0,
            opacity: 0.9,
            name_mode: NameMode::Nick,
            display_mode: DisplayMode::SpeakingOnly,
            show_self: true,
            hold_ms: 1500,
            language: Language::Auto,
            first_run_done: false,
            update_notified: String::new(),
        }
    }
}

pub fn app_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("leaguevoice-overlay")
}

pub fn cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("leaguevoice-overlay").join("cache")
}

impl Config {
    fn path() -> PathBuf {
        app_dir().join("config.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

/// "Iniciar com o Windows": chave Run do usuário atual.
pub mod autostart {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "LeagueVoiceOverlay";

    pub fn is_enabled() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_READ)
            .and_then(|k| k.get_value::<String, _>(NAME))
            .is_ok()
    }

    pub fn set(enabled: bool) -> std::io::Result<()> {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_WRITE)?;
        if enabled {
            let exe = std::env::current_exe()?;
            key.set_value(NAME, &format!("\"{}\"", exe.display()))
        } else {
            match key.delete_value(NAME) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                r => r,
            }
        }
    }
}
