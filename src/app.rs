use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2, ViewportCommand,
};
use tray_icon::menu::MenuEvent;

use crate::config::{autostart, Config, DisplayMode, HAnchor, NameMode, VAnchor};
use crate::game::{ClientStatus, GameState, Player};
use crate::fonts::Fonts;
use crate::icons::Icons;
use crate::tray::{Tray, TrayAction};
use crate::voice::VoiceState;
use crate::win::{self, Hwnd};

/// Distância da borda vertical da tela.
const MARGIN: f32 = 16.0;
/// Distância da borda lateral: livra o botão que o jogo põe na borda esquerda.
const SIDE_MARGIN: f32 = 44.0;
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
    ) -> Self {
        let mut config = Config::load();
        let autostart_on = autostart::is_enabled();
        if !config.first_run_done {
            notify(
                "O League Voice Overlay está rodando na bandeja do Windows (perto do relógio). \
                 Clique com o botão direito no ícone para ajustes.",
            );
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
        if self.test_mode || (self.edit_mode && self.game.lock().unwrap().status != ClientStatus::InGame) {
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
            .map(|p| Entry { key: p.key(), player: p.clone(), speaking: false, muted: false })
            .collect();

        for part in &voice.participants {
            let roster = voice.roster.get(&part.puuid);
            let champ = roster.and_then(|r| self.icons.champion_id(r.champion_id));
            let riot_id = roster.and_then(|r| r.riot_id.clone());
            let found = entries.iter_mut().find(|e| {
                champ.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(&e.player.champion_key))
                    || riot_id.as_deref().is_some_and(|id| {
                        !e.player.riot_id.is_empty() && id.eq_ignore_ascii_case(&e.player.riot_id)
                    })
            });
            match found {
                Some(e) => {
                    e.speaking |= part.speaking && !part.muted;
                    e.muted |= part.muted;
                }
                // Participante sem correspondência na partida: mostra o que tivermos.
                None if part.speaking => {
                    let riot_id = riot_id.unwrap_or_default();
                    entries.push(Entry {
                        key: format!("puuid:{}", part.puuid),
                        player: Player {
                            game_name: riot_id.split('#').next().unwrap_or("").to_string(),
                            riot_id,
                            champion_name: champ.clone().unwrap_or_else(|| "Aliado".into()),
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
            _ => "Aliado".into(),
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
                let t = self.tracks.entry(e.key.clone()).or_insert(Track { since: now, last_speaking: now });
                if now.duration_since(t.last_speaking) > hold {
                    t.since = now; // novo episódio de fala: vai para o fim da fila
                }
                t.last_speaking = now;
            }
        }
        self.tracks.retain(|_, t| now.duration_since(t.last_speaking) < hold + Duration::from_secs(5));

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
        let size = Vec2::new(card_width(s), n as f32 * card_height(s) + n.saturating_sub(1) as f32 * gap(s));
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
        let a = (self.config.opacity * dim * if self.config.display_mode == DisplayMode::AllAllies { 1.0 } else { alpha })
            .clamp(0.0, 1.0);
        let fade = |c: Color32| c.gamma_multiply(a);
        let painter = ui.painter();
        let radius = CornerRadius::same((rect.height() / 2.0) as u8);

        painter.rect_filled(rect, radius, fade(Color32::from_black_alpha(170)));
        if entry.speaking {
            painter.rect_stroke(rect, radius, Stroke::new(2.0 * s, fade(GREEN)), egui::StrokeKind::Inside);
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
                painter.text(center, Align2::CENTER_CENTER, initial, FontId::proportional(18.0 * s), fade(Color32::WHITE));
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
        for d in [Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0)] {
            painter.text(text_pos + d * s, Align2::LEFT_CENTER, &name, font.clone(), fade(Color32::BLACK));
        }
        painter.text(text_pos, Align2::LEFT_CENTER, &name, font, fade(Color32::WHITE));

        // Indicador de fala: três barras animadas.
        if entry.speaking {
            let base_x = rect.right() - bars_w - 6.0 * s;
            for i in 0..3 {
                let phase = t * 9.0 + i as f64 * 1.7;
                let h = (6.0 + 10.0 * (0.5 + 0.5 * phase.sin()) as f32) * s;
                let x = base_x + i as f32 * 7.0 * s;
                let bar = Rect::from_center_size(Pos2::new(x + 2.0 * s, rect.center().y), Vec2::new(4.0 * s, h));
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
            ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(90));
        }

        let n = if self.edit_mode { list.len().max(3) } else { list.len() };
        if n > 0 {
            let block = self.block_rect(screen, n);
            let s = self.config.scale;
            for (i, (entry, alpha)) in list.iter().enumerate() {
                let top = block.top() + i as f32 * (card_height(s) + gap(s));
                let rect = Rect::from_min_size(Pos2::new(block.left(), top), Vec2::new(card_width(s), card_height(s)));
                self.paint_card(ui, rect, entry, *alpha, t);
            }
            if self.edit_mode {
                let resp = ui.interact(block.expand(6.0), egui::Id::unique("drag-block"), Sense::drag());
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
                ctx.set_cursor_icon(if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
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
        let mut done = ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter));
        egui::Area::new(egui::Id::unique("edit-toolbar"))
            .fixed_pos(Pos2::new(screen.center().x - 210.0, screen.top() + 40.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style()).show(ui, |ui| {
                    ui.set_width(420.0);
                    ui.heading("Editar posição");
                    ui.label("Arraste o bloco para onde quiser. Enter ou Esc para concluir.");
                    ui.horizontal(|ui| {
                        if ui.button("Concluir").clicked() {
                            done = true;
                        }
                        if ui.button("Voltar ao centro da âncora").clicked() {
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
            .with_title("League Voice Overlay: ajustes")
            .with_inner_size([440.0, 560.0])
            .with_resizable(false);
        let mut close = false;
        let mut start_edit = false;
        let before = serde_json::to_string(&self.config).unwrap_or_default();
        let status = self.game.lock().unwrap().status;
        let fullscreen = self.game.lock().unwrap().exclusive_fullscreen();
        let voice_connected = self.voice.lock().unwrap().connected;
        let focus = std::mem::take(&mut self.settings_focus);
        let hotkey_ok = self.hotkey_ok;

        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("settings"), builder, |ui, _| {
            if focus {
                ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
            }
            if ui.input(|i| i.viewport().close_requested()) {
                close = true;
            }
            egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let c = &mut self.config;
                ui.heading("Status");
                ui.label(match status {
                    ClientStatus::Closed => "Aguardando o cliente do LoL.",
                    ClientStatus::ClientOpen => "Cliente conectado. O overlay aparece quando a partida começar.",
                    ClientStatus::InGame => "Em partida: overlay ativo.",
                });
                if status != ClientStatus::Closed && !voice_connected {
                    ui.label("Conectando ao voice do cliente...");
                }
                if fullscreen {
                    ui.colored_label(
                        Color32::from_rgb(240, 170, 60),
                        "O jogo está em Tela cheia. O overlay só aparece em Sem bordas ou Janela \
                         (Configurações do jogo > Vídeo > Modo de janela).",
                    );
                }
                ui.separator();

                ui.heading("Posição");
                ui.horizontal(|ui| {
                    ui.label("Lado:");
                    ui.radio_value(&mut c.h_anchor, HAnchor::Left, "Esquerda");
                    ui.radio_value(&mut c.h_anchor, HAnchor::Right, "Direita");
                });
                ui.horizontal(|ui| {
                    ui.label("Altura:");
                    ui.radio_value(&mut c.v_anchor, VAnchor::Top, "Topo");
                    ui.radio_value(&mut c.v_anchor, VAnchor::Center, "Centro");
                    ui.radio_value(&mut c.v_anchor, VAnchor::Bottom, "Base");
                });
                ui.horizontal(|ui| {
                    if ui.button("Arrastar na tela...").clicked() {
                        start_edit = true;
                    }
                    if ui.button("Zerar deslocamento").clicked() {
                        c.offset = [0.0, 0.0];
                    }
                });
                ui.label(if hotkey_ok {
                    "Atalho para arrastar durante o jogo: Ctrl+Shift+O"
                } else {
                    "Atalho Ctrl+Shift+O indisponível (outro programa já usa)."
                });
                ui.separator();

                ui.heading("Aparência");
                ui.add(egui::Slider::new(&mut c.scale, 0.6..=2.0).text("Tamanho"));
                ui.add(egui::Slider::new(&mut c.opacity, 0.2..=1.0).text("Opacidade"));
                let mut hold = c.hold_ms as f32 / 1000.0;
                if ui.add(egui::Slider::new(&mut hold, 0.3..=5.0).text("Segundos após parar de falar")).changed() {
                    c.hold_ms = (hold * 1000.0) as u64;
                }
                ui.horizontal(|ui| {
                    ui.label("Nome:");
                    ui.radio_value(&mut c.name_mode, NameMode::Nick, "Nick (campeão se oculto)");
                    ui.radio_value(&mut c.name_mode, NameMode::Champion, "Campeão");
                });
                ui.horizontal(|ui| {
                    ui.label("Mostrar:");
                    ui.radio_value(&mut c.display_mode, DisplayMode::SpeakingOnly, "Só quem fala");
                    ui.radio_value(&mut c.display_mode, DisplayMode::AllAllies, "Todos os aliados");
                });
                ui.checkbox(&mut c.show_self, "Mostrar também quando eu falo");
                ui.separator();

                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.test_mode, "Testar overlay (dados simulados)");
                });
                if ui.button("Restaurar padrões").clicked() {
                    *c = Config { first_run_done: true, ..Config::default() };
                }
            });
        });

        if serde_json::to_string(&self.config).unwrap_or_default() != before {
            self.config.save();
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
        [0.0, 0.0, 0.0, 0.0]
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
            notify("O jogo está em Tela cheia e o overlay não aparece por cima. Mude para Sem bordas em Vídeo > Modo de janela.");
        } else if status != ClientStatus::InGame {
            self.fullscreen_warned = false;
        }

        self.overlay_ui(ui);
        self.settings_window(&ctx);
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
    let width = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x;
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
        ("", "Lee Sin", "LeeSin", false), // nick oculto: mostra o campeão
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
                    riot_id: if nick.is_empty() { String::new() } else { format!("{nick}#BR1") },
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
