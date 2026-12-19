//! Textos da interface em inglês e português.
//!
//! O idioma vem do Windows (português → pt, qualquer outro → en), a não ser
//! que o usuário escolha um nos ajustes.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    Auto,
    English,
    Portuguese,
}

pub struct Texts {
    pub first_run: &'static str,
    pub fullscreen_notify: &'static str,
    pub ally: &'static str,

    pub tray_settings: &'static str,
    pub tray_edit: &'static str,
    pub tray_test: &'static str,
    pub tray_autostart: &'static str,
    pub tray_quit: &'static str,
    pub tip_closed: &'static str,
    pub tip_client: &'static str,
    pub tip_game: &'static str,
    pub tip_test: &'static str,

    pub edit_title: &'static str,
    pub edit_hint: &'static str,
    pub edit_done: &'static str,
    pub edit_recenter: &'static str,

    pub settings_title: &'static str,
    pub status: &'static str,
    pub st_closed: &'static str,
    pub st_client: &'static str,
    pub st_game: &'static str,
    pub st_voice_connecting: &'static str,
    pub fullscreen_warn: &'static str,
    pub position: &'static str,
    pub side: &'static str,
    pub left: &'static str,
    pub right: &'static str,
    pub height: &'static str,
    pub top: &'static str,
    pub center: &'static str,
    pub bottom: &'static str,
    pub drag: &'static str,
    pub reset_offset: &'static str,
    pub hotkey_ok: &'static str,
    pub hotkey_fail: &'static str,
    pub appearance: &'static str,
    pub size: &'static str,
    pub opacity: &'static str,
    pub hold: &'static str,
    pub name: &'static str,
    pub name_nick: &'static str,
    pub name_champ: &'static str,
    pub show: &'static str,
    pub show_speaking: &'static str,
    pub show_all: &'static str,
    pub show_self: &'static str,
    pub test_mode: &'static str,
    pub restore_defaults: &'static str,
    pub language: &'static str,
    pub lang_auto: &'static str,
    pub about: &'static str,
    pub project_page: &'static str,
    /// Os textos de atualização usam "{v}" no lugar da versão.
    pub update_tray: &'static str,
    pub update_notify: &'static str,
    pub update_available: &'static str,
    pub update_download: &'static str,
}

/// Aviso legal exigido pela política de desenvolvedores da Riot (igual em todos os idiomas).
pub const LEGAL: &str = "League Voice Overlay isn't endorsed by Riot Games and doesn't reflect the views or \
opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. \
Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.";

pub const REPO_URL: &str = "https://github.com/RenanHCosta/leaguevoice-overlay";

static EN: Texts = Texts {
    first_run: "League Voice Overlay is running in the system tray (next to the clock). Right-click the icon for settings.",
    fullscreen_notify: "The game is in Fullscreen, so the overlay can't show on top. Switch to Borderless in Video > Window Mode.",
    ally: "Ally",

    tray_settings: "Settings",
    tray_edit: "Edit position (Ctrl+Shift+O)",
    tray_test: "Test overlay",
    tray_autostart: "Start with Windows",
    tray_quit: "Quit",
    tip_closed: "League Voice Overlay: waiting for the League client",
    tip_client: "League Voice Overlay: client connected",
    tip_game: "League Voice Overlay: in game, overlay active",
    tip_test: "League Voice Overlay: test mode",

    edit_title: "Edit position",
    edit_hint: "Drag the block wherever you want. Press Enter or Esc to finish.",
    edit_done: "Done",
    edit_recenter: "Back to anchor",

    settings_title: "League Voice Overlay: settings",
    status: "Status",
    st_closed: "Waiting for the League client.",
    st_client: "Client connected. The overlay shows up when the game starts.",
    st_game: "In game: overlay active.",
    st_voice_connecting: "Connecting to the client's voice...",
    fullscreen_warn: "The game is in Fullscreen. The overlay only shows in Borderless or Windowed \
(game settings > Video > Window Mode).",
    position: "Position",
    side: "Side:",
    left: "Left",
    right: "Right",
    height: "Height:",
    top: "Top",
    center: "Center",
    bottom: "Bottom",
    drag: "Drag on screen...",
    reset_offset: "Reset offset",
    hotkey_ok: "Shortcut to drag during the game: Ctrl+Shift+O",
    hotkey_fail: "Shortcut Ctrl+Shift+O unavailable (another program is using it).",
    appearance: "Appearance",
    size: "Size",
    opacity: "Opacity",
    hold: "Seconds after they stop talking",
    name: "Name:",
    name_nick: "Riot ID (champion if hidden)",
    name_champ: "Champion",
    show: "Show:",
    show_speaking: "Only who's talking",
    show_all: "All allies",
    show_self: "Also show me when I talk",
    test_mode: "Test overlay (fake data)",
    restore_defaults: "Restore defaults",
    language: "Language:",
    lang_auto: "Automatic",
    about: "About",
    project_page: "Project page",
    update_tray: "Download update (v{v})",
    update_notify: "Version {v} is available. Right-click the tray icon and choose \"Download update\".",
    update_available: "New version available: v{v}",
    update_download: "Download",
};

static PT: Texts = Texts {
    first_run: "O League Voice Overlay está rodando na bandeja do Windows (perto do relógio). Clique com o botão direito no ícone para ajustes.",
    fullscreen_notify: "O jogo está em Tela cheia e o overlay não aparece por cima. Mude para Sem bordas em Vídeo > Modo de janela.",
    ally: "Aliado",

    tray_settings: "Ajustes",
    tray_edit: "Editar posição (Ctrl+Shift+O)",
    tray_test: "Testar overlay",
    tray_autostart: "Iniciar com o Windows",
    tray_quit: "Sair",
    tip_closed: "League Voice Overlay: aguardando o cliente do LoL",
    tip_client: "League Voice Overlay: cliente conectado",
    tip_game: "League Voice Overlay: em partida, overlay ativo",
    tip_test: "League Voice Overlay: modo de teste",

    edit_title: "Editar posição",
    edit_hint: "Arraste o bloco para onde quiser. Enter ou Esc para concluir.",
    edit_done: "Concluir",
    edit_recenter: "Voltar à âncora",

    settings_title: "League Voice Overlay: ajustes",
    status: "Status",
    st_closed: "Aguardando o cliente do LoL.",
    st_client: "Cliente conectado. O overlay aparece quando a partida começar.",
    st_game: "Em partida: overlay ativo.",
    st_voice_connecting: "Conectando ao voice do cliente...",
    fullscreen_warn: "O jogo está em Tela cheia. O overlay só aparece em Sem bordas ou Janela \
(configurações do jogo > Vídeo > Modo de janela).",
    position: "Posição",
    side: "Lado:",
    left: "Esquerda",
    right: "Direita",
    height: "Altura:",
    top: "Topo",
    center: "Centro",
    bottom: "Base",
    drag: "Arrastar na tela...",
    reset_offset: "Zerar deslocamento",
    hotkey_ok: "Atalho para arrastar durante o jogo: Ctrl+Shift+O",
    hotkey_fail: "Atalho Ctrl+Shift+O indisponível (outro programa já usa).",
    appearance: "Aparência",
    size: "Tamanho",
    opacity: "Opacidade",
    hold: "Segundos após parar de falar",
    name: "Nome:",
    name_nick: "Riot ID (campeão se oculto)",
    name_champ: "Campeão",
    show: "Mostrar:",
    show_speaking: "Só quem fala",
    show_all: "Todos os aliados",
    show_self: "Mostrar também quando eu falo",
    test_mode: "Testar overlay (dados simulados)",
    restore_defaults: "Restaurar padrões",
    language: "Idioma:",
    lang_auto: "Automático",
    about: "Sobre",
    project_page: "Página do projeto",
    update_tray: "Baixar atualização (v{v})",
    update_notify: "A versão {v} está disponível. Clique com o botão direito no ícone da bandeja e escolha \"Baixar atualização\".",
    update_available: "Nova versão disponível: v{v}",
    update_download: "Baixar",
};

/// 0 = inglês, 1 = português.
static CURRENT: AtomicU8 = AtomicU8::new(0);

fn system_is_portuguese() -> bool {
    // LANG_PORTUGUESE = 0x16 (pt-BR e pt-PT).
    let lang = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    (lang & 0x3ff) == 0x16
}

pub fn set_language(l: Language) {
    let pt = match l {
        Language::Auto => system_is_portuguese(),
        Language::English => false,
        Language::Portuguese => true,
    };
    CURRENT.store(pt as u8, Ordering::Relaxed);
}

pub fn t() -> &'static Texts {
    if CURRENT.load(Ordering::Relaxed) == 1 {
        &PT
    } else {
        &EN
    }
}
