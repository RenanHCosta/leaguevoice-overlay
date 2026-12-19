use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2, ViewportCommand,
};
use tray_icon::menu::MenuEvent;

use crate::config::{Config, DisplayMode, HAnchor, NameMode, VAnchor, autostart};
use crate::fonts::Fonts;
use crate::game::{ClientStatus, GameState, Player};
use crate::i18n::{self, Language, t};
use crate::icons::Icons;
use crate::tray::{Tray, TrayAction};
use crate::update;
use crate::voice::VoiceState;
use crate::win::{self, Hwnd};

/// Distância da borda vertical da tela.
const MARGIN: f32 = 16.0;
/// Distância da borda lateral: livra o botão que o jogo põe na borda esquerda.
const SIDE_MARGIN: f32 = 44.0;
/// Alfa do fundo. 0 = transparente; `LVO_OPAQUE_BG=1` simula um driver que
/// ignora o alfa (para testar a cor-chave).
static CLEAR_ALPHA_ENV: std::sync::LazyLock<f32> = std::sync::LazyLock::new(|| {
    if std::env::var_os("LVO_OPAQUE_BG").is_some() {
        1.0
    } else {
        0.0
    }
});
const GREEN: Color32 = Color32::from_rgb(70, 210, 120);

/// Uma linha do overlay.
#[derive(Clone)]
struct Entry {
    key: String,
    player: Player,
    speaking: bool,
    /// Silenciado no voice.
    muted: bool,
}

/// Histórico de fala por jogador, para o atraso de saída e ordem estável.
struct Track {
    since: Instant,
    last_speaking: Instant,
}

pub enum UiEvent {
    Menu(MenuEvent),
    OpenSettings,
    ToggleEdit,
}

pub struct App {
    hwnd: Option<Hwnd>,
    /// Precisa ficar vivo para o atalho continuar registrado.
    _hotkeys: Option<global_hotkey::GlobalHotKeyManager>,
    hotkey_ok: bool,
    config: Config,
    game: Arc<Mutex<GameState>>,
    voice: Arc<Mutex<VoiceState>>,
    events: Receiver<UiEvent>,
    tray: Tray,
    icons: Icons,
    fonts: Fonts,
    tracks: HashMap<String, Track>,
    test_mode: bool,
    edit_mode: bool,
    settings_open: bool,
    settings_focus: bool,
    autostart_on: bool,
    fullscreen_warned: bool,
    fitted_for: Option<Vec2>,
    started: Instant,
    /// Versão nova encontrada pelo verificador de atualização.
    update: update::Shared,
}

impl App {
    pub fn new(
        ctx: &egui::Context,
        hwnd: Option<Hwnd>,
        game: Arc<Mutex<GameState>>,
        voice: Arc<Mutex<VoiceState>>,
        events: Receiver<UiEvent>,
        hotkeys: Option<global_hotkey::GlobalHotKeyManager>,
        hotkey_ok: bool,
        update: update::Shared,
    ) -> Self {
        let mut config = Config::load();
        let autostart_on = autostart::is_enabled();
        if !config.first_run_done {
            notify(t().first_run);
            config.first_run_done = true;
            config.save();
        }
        Self {
            hwnd,
            _hotkeys: hotkeys,
            hotkey_ok,
            config,
            game,
            voice,
            events,
            tray: Tray::new(autostart_on),
            icons: Icons::new(ctx.clone()),
            fonts: Fonts::default(),
            tracks: HashMap::new(),
            // Flags de desenvolvimento: --test (dados simulados), --settings (abre ajustes).
            test_mode: std::env::args().any(|a| a == "--test"),
            edit_mode: false,
            settings_open: std::env::args().any(|a| a == "--settings"),
            settings_focus: true,
            autostart_on,
            fullscreen_warned: false,
            fitted_for: None,
            started: Instant::now(),
            update,
        }
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.events.try_recv() {
            let action = match ev {
                UiEvent::OpenSettings => Some(TrayAction::Settings),
                UiEvent::ToggleEdit if self.edit_mode => {
                    self.set_edit_mode(ctx, false);
                    None
                }
                UiEvent::ToggleEdit => Some(TrayAction::EditPosition),
                UiEvent::Menu(m) => self.tray.action(&m),
            };
            match action {
                Some(TrayAction::Settings) => {
                    self.settings_open = true;
                    self.settings_focus = true;
                }
                Some(TrayAction::EditPosition) => self.set_edit_mode(ctx, true),
                Some(TrayAction::TestOverlay) => self.test_mode = !self.test_mode,
                Some(TrayAction::Autostart(on)) => {
                    if autostart::set(on).is_ok() {
                        self.autostart_on = on;
                    }
                    self.tray.set_autostart_checked(self.autostart_on);
                }
                Some(TrayAction::Update) => update::open_download_page(),
                Some(TrayAction::Quit) => ctx.send_viewport_cmd(ViewportCommand::Close),
                None => {}
            }
        }
    }

    fn set_edit_mode(&mut self, ctx: &egui::Context, on: bool) {
        self.edit_mode = on;
        if let Some(h) = self.hwnd {
            win::set_click_through(h, !on);
        }
        if on {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        } else {
            self.config.save();
        }
    }

    /// Mantém a janela transparente do tamanho do monitor.
    /// Só age quando o tamanho do monitor muda: reenviar a cada frame causa
    /// um loop de repaint (o Windows deixa a janela 1 px deslocada).
    fn fit_to_monitor(&mut self, ctx: &egui::Context) {
        let monitor = ctx.input(|i| i.viewport().monitor_size);
        if let Some(m) = monitor {
            if self.fitted_for != Some(m) {
                self.fitted_for = Some(m);
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::ZERO));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(m));
            }
        }
    }

    /// Jogadores com estado de fala, vindos do voice real ou do modo de teste.
    fn current_entries(&self, now: f64) -> Vec<Entry> {
        if self.test_mode
            || (self.edit_mode && self.game.lock().unwrap().status != ClientStatus::InGame)
        {
            return test_entries(now, self.edit_mode);
        }
        let game = self.game.lock().unwrap();
        if game.status != ClientStatus::InGame {
            return vec![];
        }
        let voice = self.voice.lock().unwrap();
        let mut entries: Vec<Entry> = game
            .allies
            .iter()
            .map(|p| Entry {
                key: p.key(),
                player: p.clone(),
                speaking: false,
                muted: false,
            })
            .collect();

        // Ligação participante → jogador só pelo campeão: nunca buscamos o nick
        // pelo puuid, para não revelar nomes que o jogo esconde.
        for part in &voice.participants {
            let champ = voice
                .roster
                .get(&part.puuid)
                .and_then(|r| self.icons.champion_id(r.champion_id));
            let found = entries.iter_mut().find(|e| {
                champ
                    .as_deref()
                    .is_some_and(|c| c.eq_ignore_ascii_case(&e.player.champion_key))
            });
            match found {
                Some(e) => {
                    e.speaking |= part.speaking && !part.muted;
                    e.muted |= part.muted;
                }
                // Participante sem correspondência na partida: mostra só o campeão.
                None if part.speaking => {
                    entries.push(Entry {
                        key: format!("puuid:{}", part.puuid),
                        player: Player {
                            game_name: String::new(),
                            riot_id: String::new(),
                            champion_name: champ.clone().unwrap_or_else(|| t().ally.into()),
                            champion_key: champ.unwrap_or_default(),
                            team: String::new(),
                            is_self: false,
                        },
                        speaking: true,
                        muted: false,
                    });
                }
                None => {}
            }
        }
        entries
    }

    fn display_name(&self, p: &Player) -> String {
        match self.config.name_mode {
            NameMode::Nick if !p.game_name.trim().is_empty() => p.game_name.clone(),
            _ if !p.champion_name.is_empty() => p.champion_name.clone(),
            _ => t().ally.into(),
        }
    }

    /// Lista final com transparência (fade) de cada item.
    fn visible(&mut self, entries: Vec<Entry>) -> Vec<(Entry, f32)> {
        let now = Instant::now();
        let hold = Duration::from_millis(self.config.hold_ms);
        let fade = Duration::from_millis(300).min(hold);
        let entries: Vec<Entry> = entries
            .into_iter()
            .filter(|e| self.config.show_self || !e.player.is_self)
            .collect();

        for e in &entries {
            if e.speaking {
                let t = self.tracks.entry(e.key.clone()).or_insert(Track {
                    since: now,
                    last_speaking: now,
                });
                if now.duration_since(t.last_speaking) > hold {
                    t.since = now; // novo episódio de fala: vai para o fim da fila
                }
                t.last_speaking = now;
            }
        }
        self.tracks
            .retain(|_, t| now.duration_since(t.last_speaking) < hold + Duration::from_secs(5));

        let alpha_for = |e: &Entry, tracks: &HashMap<String, Track>| -> f32 {
            if e.speaking {
                return 1.0;
            }
            match tracks.get(&e.key) {
                Some(t) => {
                    let gone = now.duration_since(t.last_speaking);
                    if gone >= hold {
                        0.0
                    } else if gone + fade > hold {
                        (hold - gone).as_secs_f32() / fade.as_secs_f32()
                    } else {
                        1.0
                    }
                }
                None => 0.0,
            }
        };

        match self.config.display_mode {
            DisplayMode::AllAllies => entries
                .into_iter()
                .map(|e| {
                    let a = alpha_for(&e, &self.tracks);
                    (e, a)
                })
                .collect(),
            DisplayMode::SpeakingOnly => {
                let mut v: Vec<(Entry, f32, Instant)> = entries
                    .into_iter()
                    .filter_map(|e| {
                        let a = alpha_for(&e, &self.tracks);
                        let since = self.tracks.get(&e.key).map(|t| t.since)?;
                        (a > 0.0).then_some((e, a, since))
                    })
                    .collect();
                v.sort_by_key(|(_, _, since)| *since);
                v.into_iter().map(|(e, a, _)| (e, a)).collect()
            }
        }
    }

    fn block_rect(&self, screen: Rect, n: usize) -> Rect {
        let s = self.config.scale;
        let size = Vec2::new(
            card_width(s),
            n as f32 * card_height(s) + n.saturating_sub(1) as f32 * gap(s),
        );
        let x = match self.config.h_anchor {
            HAnchor::Left => screen.left() + SIDE_MARGIN,
            HAnchor::Right => screen.right() - SIDE_MARGIN - size.x,
        };
        let y = match self.config.v_anchor {
            VAnchor::Top => screen.top() + MARGIN,
            VAnchor::Center => screen.center().y - size.y / 2.0,
            VAnchor::Bottom => screen.bottom() - MARGIN - size.y,
        };
        Rect::from_min_size(Pos2::new(x, y) + Vec2::from(self.config.offset), size)
    }

    fn paint_card(&mut self, ui: &egui::Ui, rect: Rect, entry: &Entry, alpha: f32, t: f64) {
        let s = self.config.scale;
        let dim = if self.config.display_mode == DisplayMode::AllAllies && !entry.speaking {
            0.45
        } else {
            1.0
        };
        let a = (self.config.opacity
            * dim
            * if self.config.display_mode == DisplayMode::AllAllies {
                1.0
            } else {
                alpha
            })
        .clamp(0.0, 1.0);
        let fade = |c: Color32| c.gamma_multiply(a);
        let painter = ui.painter();
        let radius = CornerRadius::same((rect.height() / 2.0) as u8);

        painter.rect_filled(rect, radius, fade(Color32::from_black_alpha(170)));
        if entry.speaking {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(2.0 * s, fade(GREEN)),
                egui::StrokeKind::Inside,
            );
        }

        // Ícone redondo do campeão.
        let r = rect.height() / 2.0 - 4.0 * s;
        let center = Pos2::new(rect.left() + 4.0 * s + r, rect.center().y);
        let icon_rect = Rect::from_center_size(center, Vec2::splat(r * 2.0));
        match self.icons.get(&entry.player.champion_key) {
            Some(tex) => {
                egui::Image::from_texture(tex)
                    .corner_radius(CornerRadius::same(r as u8))
                    .tint(fade(Color32::WHITE))
                    .paint_at(ui, icon_rect);
            }
            None => {
                painter.circle_filled(center, r, fade(Color32::from_gray(70)));
                let initial: String = entry.player.champion_name.chars().take(1).collect();
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::proportional(18.0 * s),
                    fade(Color32::WHITE),
                );
            }
        }
        if entry.speaking {
            painter.circle_stroke(center, r + 1.0 * s, Stroke::new(2.0 * s, fade(GREEN)));
        }

        // Nome com contorno, legível sobre qualquer fundo.
        let name = self.display_name(&entry.player);
        self.fonts.ensure(ui.ctx(), &name);
        let font = FontId::proportional(17.0 * s);
        let text_pos = Pos2::new(center.x + r + 10.0 * s, rect.center().y);
        let bars_w = 22.0 * s;
        let max_w = rect.right() - bars_w - 10.0 * s - text_pos.x;
        let name = truncate_to_width(ui, &name, &font, max_w);
        for d in [
            Vec2::new(-1.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, -1.0),
            Vec2::new(0.0, 1.0),
        ] {
            painter.text(
                text_pos + d * s,
                Align2::LEFT_CENTER,
                &name,
                font.clone(),
                fade(Color32::BLACK),
            );
        }
        painter.text(
            text_pos,
            Align2::LEFT_CENTER,
            &name,
            font,
            fade(Color32::WHITE),
        );

        // Indicador de fala: três barras animadas.
        if entry.speaking {
            let base_x = rect.right() - bars_w - 6.0 * s;
            for i in 0..3 {
                let phase = t * 9.0 + i as f64 * 1.7;
                let h = (6.0 + 10.0 * (0.5 + 0.5 * phase.sin()) as f32) * s;
                let x = base_x + i as f32 * 7.0 * s;
                let bar = Rect::from_center_size(
                    Pos2::new(x + 2.0 * s, rect.center().y),
                    Vec2::new(4.0 * s, h),
                );
                painter.rect_filled(bar, CornerRadius::same((2.0 * s) as u8), fade(GREEN));
            }
        } else if entry.muted {
            // Ícone de mudo: círculo vermelho cortado.
            let c = Pos2::new(rect.right() - bars_w / 2.0 - 8.0 * s, rect.center().y);
            let red = fade(Color32::from_rgb(230, 70, 70));
            painter.circle_stroke(c, 8.0 * s, Stroke::new(2.0 * s, red));
            let d = Vec2::splat(5.6 * s);
            painter.line_segment([c - d, c + d], Stroke::new(2.0 * s, red));
        }
    }

    fn overlay_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let t = self.started.elapsed().as_secs_f64();
        let entries = self.current_entries(t);
        let list = self.visible(entries);
        let screen = ctx.content_rect();

        if self.edit_mode {
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(90));
        }

        let n = if self.edit_mode {
            list.len().max(3)
        } else {
            list.len()
        };
        if n > 0 {
            let block = self.block_rect(screen, n);
            let s = self.config.scale;
            for (i, (entry, alpha)) in list.iter().enumerate() {
                let top = block.top() + i as f32 * (card_height(s) + gap(s));
                let rect = Rect::from_min_size(
                    Pos2::new(block.left(), top),
                    Vec2::new(card_width(s), card_height(s)),
                );
                self.paint_card(ui, rect, entry, *alpha, t);
            }
            if self.edit_mode {
                let resp = ui.interact(
                    block.expand(6.0),
                    egui::Id::unique("drag-block"),
                    Sense::drag(),
                );
                ui.painter().rect_stroke(
                    block.expand(6.0),
                    CornerRadius::same(8),
                    Stroke::new(2.0, Color32::from_rgb(255, 200, 60)),
                    egui::StrokeKind::Outside,
                );
                if resp.dragged() {
                    let d = resp.drag_delta();
                    self.config.offset[0] += d.x;
                    self.config.offset[1] += d.y;
                }
                ctx.set_cursor_icon(if resp.dragged() {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
        }

        if self.edit_mode {
            self.edit_toolbar(&ctx, screen);
        }

        let animating = list.iter().any(|(e, a)| e.speaking || *a < 1.0) || self.test_mode;
        // Parado, não redesenha: as threads de jogo e voice pedem repaint quando algo muda.
        if animating {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    fn edit_toolbar(&mut self, ctx: &egui::Context, screen: Rect) {
        let mut done =
            ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter));
        egui::Area::new(egui::Id::unique("edit-toolbar"))
            .fixed_pos(Pos2::new(screen.center().x - 210.0, screen.top() + 40.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style()).show(ui, |ui| {
                    ui.set_width(420.0);
                    ui.heading(t().edit_title);
                    ui.label(t().edit_hint);
                    ui.horizontal(|ui| {
                        if ui.button(t().edit_done).clicked() {
                            done = true;
                        }
                        if ui.button(t().edit_recenter).clicked() {
                            self.config.offset = [0.0, 0.0];
                        }
                    });
                });
            });
        if done {
            self.set_edit_mode(ctx, false);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let builder = egui::ViewportBuilder::default()
            .with_title(t().settings_title)
            .with_icon(app_icon())
            .with_inner_size([460.0, 700.0])
            .with_resizable(false);
        let mut close = false;
        let mut start_edit = false;
        let before = serde_json::to_string(&self.config).unwrap_or_default();
        let status = self.game.lock().unwrap().status;
        let fullscreen = self.game.lock().unwrap().exclusive_fullscreen();
        let voice_connected = self.voice.lock().unwrap().connected;
        let focus = std::mem::take(&mut self.settings_focus);
        let hotkey_ok = self.hotkey_ok;

        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("settings"),
            builder,
            |ui, _| {
                if focus {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
                }
                if ui.input(|i| i.viewport().close_requested()) {
                    close = true;
                }
                egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    let tx = t();
                    let c = &mut self.config;
                    ui.heading(tx.status);
                    ui.label(match status {
                        ClientStatus::Closed => tx.st_closed,
                        ClientStatus::ClientOpen => tx.st_client,
                        ClientStatus::InGame => tx.st_game,
                    });
                    if status != ClientStatus::Closed && !voice_connected {
                        ui.label(tx.st_voice_connecting);
                    }
                    if fullscreen {
                        ui.colored_label(Color32::from_rgb(240, 170, 60), tx.fullscreen_warn);
                    }
                    ui.separator();

                    ui.heading(tx.position);
                    ui.horizontal(|ui| {
                        ui.label(tx.side);
                        ui.radio_value(&mut c.h_anchor, HAnchor::Left, tx.left);
                        ui.radio_value(&mut c.h_anchor, HAnchor::Right, tx.right);
                    });
                    ui.horizontal(|ui| {
                        ui.label(tx.height);
                        ui.radio_value(&mut c.v_anchor, VAnchor::Top, tx.top);
                        ui.radio_value(&mut c.v_anchor, VAnchor::Center, tx.center);
                        ui.radio_value(&mut c.v_anchor, VAnchor::Bottom, tx.bottom);
                    });
                    ui.horizontal(|ui| {
                        if ui.button(tx.drag).clicked() {
                            start_edit = true;
                        }
                        if ui.button(tx.reset_offset).clicked() {
                            c.offset = [0.0, 0.0];
                        }
                    });
                    ui.label(if hotkey_ok {
                        tx.hotkey_ok
                    } else {
                        tx.hotkey_fail
                    });
                    ui.separator();

                    ui.heading(tx.appearance);
                    ui.add(egui::Slider::new(&mut c.scale, 0.6..=2.0).text(tx.size));
                    ui.add(egui::Slider::new(&mut c.opacity, 0.2..=1.0).text(tx.opacity));
                    let mut hold = c.hold_ms as f32 / 1000.0;
                    if ui
                        .add(egui::Slider::new(&mut hold, 0.3..=5.0).text(tx.hold))
                        .changed()
                    {
                        c.hold_ms = (hold * 1000.0) as u64;
                    }
                    ui.horizontal(|ui| {
                        ui.label(tx.name);
                        ui.radio_value(&mut c.name_mode, NameMode::Nick, tx.name_nick);
                        ui.radio_value(&mut c.name_mode, NameMode::Champion, tx.name_champ);
                    });
                    ui.horizontal(|ui| {
                        ui.label(tx.show);
                        ui.radio_value(
                            &mut c.display_mode,
                            DisplayMode::SpeakingOnly,
                            tx.show_speaking,
                        );
                        ui.radio_value(&mut c.display_mode, DisplayMode::AllAllies, tx.show_all);
                    });
                    ui.checkbox(&mut c.show_self, tx.show_self);
                    ui.horizontal(|ui| {
                        ui.label(tx.language);
                        ui.radio_value(&mut c.language, Language::Auto, tx.lang_auto);
                        ui.radio_value(&mut c.language, Language::English, "English");
                        ui.radio_value(&mut c.language, Language::Portuguese, "Português");
                    });
                    ui.separator();

                    ui.checkbox(&mut self.test_mode, tx.test_mode);
                    if ui.button(tx.restore_defaults).clicked() {
                        *c = Config {
                            first_run_done: true,
                            ..Config::default()
                        };
                    }
                    ui.separator();

                    ui.heading(tx.about);
                    ui.label(format!(
                        "League Voice Overlay v{}",
                        env!("CARGO_PKG_VERSION")
                    ));
                    if let Some(v) = self.update.lock().unwrap().clone() {
                        ui.horizontal(|ui| {
                            ui.colored_label(GREEN, tx.update_available.replace("{v}", &v));
                            ui.hyperlink_to(tx.update_download, update::download_url());
                        });
                    }
                    ui.hyperlink_to(tx.project_page, i18n::REPO_URL);
                    ui.add_space(4.0);
                    ui.small(i18n::LEGAL);
                });
            },
        );

        if serde_json::to_string(&self.config).unwrap_or_default() != before {
            self.config.save();
            i18n::set_language(self.config.language);
            self.tray.refresh_texts();
        }
        if start_edit {
            self.set_edit_mode(ctx, true);
        }
        if close {
            self.settings_open = false;
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let [r, g, b] = win::KEY_RGB.map(|c| c as f32 / 255.0);
        [r, g, b, *CLEAR_ALPHA_ENV]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_events(&ctx);
        self.fit_to_monitor(&ctx);
        if let Some(h) = self.hwnd {
            win::set_click_through(h, !self.edit_mode);
        }
        self.icons.upload(&ctx);

        let (status, fullscreen) = {
            let g = self.game.lock().unwrap();
            (g.status, g.exclusive_fullscreen())
        };
        self.tray.set_status(status, self.test_mode);
        if status == ClientStatus::InGame && fullscreen && !self.fullscreen_warned {
            self.fullscreen_warned = true;
            notify(t().fullscreen_notify);
        } else if status != ClientStatus::InGame {
            self.fullscreen_warned = false;
        }

        self.check_update();
        self.overlay_ui(ui);
        self.settings_window(&ctx);
    }
}

impl App {
    /// Mostra a versão nova no menu e notifica uma vez por versão.
    fn check_update(&mut self) {
        let Some(v) = self.update.lock().unwrap().clone() else {
            return;
        };
        self.tray.show_update(&v);
        if self.config.update_notified != v {
            notify(&t().update_notify.replace("{v}", &v));
            self.config.update_notified = v;
            self.config.save();
        }
    }
}

fn card_height(s: f32) -> f32 {
    44.0 * s
}
fn card_width(s: f32) -> f32 {
    250.0 * s
}
fn gap(s: f32) -> f32 {
    6.0 * s
}

fn truncate_to_width(ui: &egui::Ui, text: &str, font: &FontId, max_w: f32) -> String {
    let width = |t: &str| {
        ui.painter()
            .layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(text) <= max_w {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>() + "…";
        if width(&t) <= max_w {
            return t;
        }
    }
    String::new()
}

/// Ícone da janela de ajustes (o mesmo do .exe).
fn app_icon() -> Arc<egui::IconData> {
    static ICON: std::sync::OnceLock<Arc<egui::IconData>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let img = image::load_from_memory(include_bytes!("../assets/icon.png"))
            .expect("ícone embutido")
            .resize(64, 64, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        Arc::new(egui::IconData {
            width: img.width(),
            height: img.height(),
            rgba: img.into_raw(),
        })
    })
    .clone()
}

fn notify(body: &str) {
    let _ = notify_rust::Notification::new()
        .summary("League Voice Overlay")
        .body(body)
        .show();
}

/// Dados falsos para o modo de teste: cinco aliados falando em momentos diferentes.
fn test_entries(t: f64, all_speaking: bool) -> Vec<Entry> {
    let fake = [
        ("Kiwi", "Ahri", "Ahri", false),
        ("Demacia Forever", "Garen", "Garen", false),
        ("pew pew", "Jinx", "Jinx", true),
        ("태양의소녀", "Leona", "Leona", false), // testa fonte coreana
        ("", "Lee Sin", "LeeSin", false),        // nick oculto: mostra o campeão
    ];
    fake.iter()
        .enumerate()
        .map(|(i, (nick, champ, key, me))| {
            // Cada um fala em janelas de 2 s, com padrão pseudoaleatório.
            let bucket = (t / 2.0) as u64 + i as u64 * 7;
            let h = bucket.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17) % 5;
            Entry {
                key: format!("test:{i}"),
                player: Player {
                    riot_id: if nick.is_empty() {
                        String::new()
                    } else {
                        format!("{nick}#BR1")
                    },
                    game_name: nick.to_string(),
                    champion_name: champ.to_string(),
                    champion_key: key.to_string(),
                    team: "ORDER".into(),
                    is_self: *me,
                },
                speaking: all_speaking || (h < 2 && i != 1),
                // Garen aparece silenciado no teste, para mostrar o ícone.
                muted: i == 1 && !all_speaking,
            }
        })
        .collect()
}
