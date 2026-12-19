//! Ícone na bandeja do Windows, com cor por estado e menu.

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::game::ClientStatus;
use crate::i18n::t;

pub enum TrayAction {
    Settings,
    EditPosition,
    TestOverlay,
    Autostart(bool),
    Update,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    menu: Menu,
    update: MenuItem,
    /// Versão nova já mostrada no menu.
    update_shown: Option<String>,
    settings: MenuItem,
    edit: MenuItem,
    test: CheckMenuItem,
    autostart: CheckMenuItem,
    quit: MenuItem,
    shown: Option<(ClientStatus, bool)>,
}

/// Ícone 32×32 desenhado na hora: círculo com a cor do estado e um microfone branco.
fn make_icon(rgb: [u8; 3]) -> Icon {
    const N: usize = 32;
    let mut px = vec![0u8; N * N * 4];
    let c = (N as f32 - 1.0) / 2.0;
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32, y as f32);
            let d = ((fx - c).powi(2) + (fy - c).powi(2)).sqrt();
            let i = (y * N + x) * 4;
            if d > 15.5 {
                continue;
            }
            let alpha = ((15.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
            // Microfone: cápsula + haste + base.
            let capsule = (fx - c).abs() <= 4.0 && (8.0..=18.0).contains(&fy)
                || ((fx - c).powi(2) + (fy - 8.0).powi(2)).sqrt() <= 4.0
                || ((fx - c).powi(2) + (fy - 18.0).powi(2)).sqrt() <= 4.0;
            let stem = (fx - c).abs() <= 1.0 && (22.0..=25.0).contains(&fy);
            let base = (fx - c).abs() <= 5.0 && (25.0..=26.5).contains(&fy);
            let color = if capsule || stem || base {
                [255, 255, 255]
            } else {
                rgb
            };
            px[i..i + 4].copy_from_slice(&[color[0], color[1], color[2], alpha]);
        }
    }
    Icon::from_rgba(px, N as u32, N as u32).expect("ícone")
}

fn status_look(status: ClientStatus, test: bool) -> ([u8; 3], &'static str) {
    let tx = t();
    if test {
        return ([200, 140, 30], tx.tip_test);
    }
    match status {
        ClientStatus::Closed => ([110, 110, 110], tx.tip_closed),
        ClientStatus::ClientOpen => ([40, 110, 210], tx.tip_client),
        ClientStatus::InGame => ([40, 170, 80], tx.tip_game),
    }
}

impl Tray {
    pub fn new(autostart_on: bool) -> Self {
        let tx = t();
        let settings = MenuItem::new(tx.tray_settings, true, None);
        let edit = MenuItem::new(tx.tray_edit, true, None);
        let test = CheckMenuItem::new(tx.tray_test, true, false, None);
        let autostart = CheckMenuItem::new(tx.tray_autostart, true, autostart_on, None);
        let quit = MenuItem::new(tx.tray_quit, true, None);
        let menu = Menu::new();
        for item in [&settings as &dyn tray_icon::menu::IsMenuItem, &edit, &test] {
            menu.append(item).expect("menu");
        }
        menu.append(&PredefinedMenuItem::separator()).expect("menu");
        menu.append(&autostart).expect("menu");
        menu.append(&PredefinedMenuItem::separator()).expect("menu");
        menu.append(&quit).expect("menu");

        let (rgb, tip) = status_look(ClientStatus::Closed, false);
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_tooltip(tip)
            .with_icon(make_icon(rgb))
            .build()
            .expect("ícone da bandeja");
        Self {
            icon,
            menu,
            update: MenuItem::new("", true, None),
            update_shown: None,
            settings,
            edit,
            test,
            autostart,
            quit,
            shown: None,
        }
    }

    pub fn set_status(&mut self, status: ClientStatus, test: bool) {
        if self.shown == Some((status, test)) {
            return;
        }
        self.shown = Some((status, test));
        let (rgb, tip) = status_look(status, test);
        let _ = self.icon.set_icon(Some(make_icon(rgb)));
        let _ = self.icon.set_tooltip(Some(tip));
        self.test.set_checked(test);
    }

    pub fn action(&self, ev: &MenuEvent) -> Option<TrayAction> {
        let id = &ev.id;
        if id == self.settings.id() {
            Some(TrayAction::Settings)
        } else if id == self.edit.id() {
            Some(TrayAction::EditPosition)
        } else if id == self.test.id() {
            Some(TrayAction::TestOverlay)
        } else if id == self.autostart.id() {
            Some(TrayAction::Autostart(self.autostart.is_checked()))
        } else if id == self.update.id() {
            Some(TrayAction::Update)
        } else if id == self.quit.id() {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }

    /// Reaplica os textos depois de trocar o idioma.
    pub fn refresh_texts(&mut self) {
        let tx = t();
        self.settings.set_text(tx.tray_settings);
        self.edit.set_text(tx.tray_edit);
        self.test.set_text(tx.tray_test);
        self.autostart.set_text(tx.tray_autostart);
        self.quit.set_text(tx.tray_quit);
        if let Some(v) = &self.update_shown {
            self.update.set_text(tx.update_tray.replace("{v}", v));
        }
        self.shown = None; // força atualizar a dica do ícone
    }

    /// Põe "Baixar atualização (vX)" no topo do menu.
    pub fn show_update(&mut self, version: &str) {
        if self.update_shown.as_deref() == Some(version) {
            return;
        }
        self.update
            .set_text(t().update_tray.replace("{v}", version));
        if self.update_shown.is_none() {
            let _ = self
                .menu
                .insert_items(&[&self.update, &PredefinedMenuItem::separator()], 0);
        }
        self.update_shown = Some(version.to_string());
    }

    pub fn set_autostart_checked(&self, on: bool) {
        self.autostart.set_checked(on);
    }
}
