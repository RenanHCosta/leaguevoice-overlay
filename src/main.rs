// Sem janela de console em release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod fonts;
mod game;
mod i18n;
mod icons;
mod tray;
mod update;
mod voice;
mod win;

use leaguevoice_overlay::lcu;

use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use tray_icon::TrayIconEvent;
use tray_icon::menu::MenuEvent;

use app::{App, UiEvent};

fn main() -> eframe::Result {
    i18n::set_language(config::Config::load().language);
    if !win::acquire_single_instance() {
        let _ = notify_rust::Notification::new()
            .summary("League Voice Overlay")
            .body(i18n::t().first_run)
            .show();
        return Ok(());
    }
    let game = Arc::new(Mutex::new(game::GameState::default()));
    let voice_state = Arc::new(Mutex::new(voice::VoiceState::default()));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("League Voice Overlay")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_active(false)
            .with_resizable(false)
            .with_position([0.0, 0.0])
            .with_inner_size([800.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "League Voice Overlay",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let hwnd = win::hwnd_of(cc);
            if let Some(h) = hwnd {
                win::set_click_through(h, true);
            }
            let (tx, rx) = mpsc::channel();

            // Eventos da bandeja → canal da UI + repaint.
            {
                let (tx, ctx) = (tx.clone(), ctx.clone());
                MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                    let _ = tx.send(UiEvent::Menu(e));
                    ctx.request_repaint();
                })));
            }
            {
                let (tx, ctx) = (tx.clone(), ctx.clone());
                TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                    if matches!(e, TrayIconEvent::DoubleClick { .. }) {
                        let _ = tx.send(UiEvent::OpenSettings);
                        ctx.request_repaint();
                    }
                }));
            }

            // Atalho global Ctrl+Shift+O: liga/desliga a edição de posição.
            let hotkeys = GlobalHotKeyManager::new().ok();
            let edit_key = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyO);
            let hotkey_ok = hotkeys
                .as_ref()
                .is_some_and(|m| m.register(edit_key).is_ok());
            {
                let (tx, ctx) = (tx.clone(), ctx.clone());
                let id = edit_key.id();
                GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                    if e.id == id && e.state == HotKeyState::Pressed {
                        let _ = tx.send(UiEvent::ToggleEdit);
                        ctx.request_repaint();
                    }
                }));
            }

            {
                let ctx = ctx.clone();
                game::spawn_watcher(game.clone(), move || ctx.request_repaint());
            }
            let update_found = update::Shared::default();
            {
                let ctx = ctx.clone();
                update::spawn_checker(update_found.clone(), move || ctx.request_repaint());
            }
            {
                let ctx = ctx.clone();
                voice::spawn_watcher(game.clone(), voice_state.clone(), move || {
                    ctx.request_repaint()
                });
            }

            Ok(Box::new(App::new(
                &ctx,
                hwnd,
                game,
                voice_state,
                rx,
                hotkeys,
                hotkey_ok,
                update_found,
            )))
        }),
    )
}
