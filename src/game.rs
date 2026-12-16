//! Estado do cliente e da partida, atualizado por uma thread em segundo plano.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::lcu::{self, Credentials};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientStatus {
    Closed,
    ClientOpen,
    InGame,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    /// "Nome#TAG"; vazio se oculto.
    pub riot_id: String,
    /// Só o nome, sem a tag.
    pub game_name: String,
    /// Nome exibido do campeão (localizado).
    pub champion_name: String,
    /// Id do Data Dragon (ex.: "MonkeyKing"), usado para o ícone.
    pub champion_key: String,
    pub team: String,
    pub is_self: bool,
}

impl Player {
    /// Chave estável para relacionar com a fonte de voice.
    pub fn key(&self) -> String {
        if self.riot_id.is_empty() {
            format!("champ:{}", self.champion_key.to_ascii_lowercase())
        } else {
            self.riot_id.to_ascii_lowercase()
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameState {
    pub status: ClientStatus,
    /// Aliados (inclui você), na ordem da API.
    pub allies: Vec<Player>,
    /// WindowMode do game.cfg: 0 = tela cheia, 1 = janela, 2 = sem bordas.
    pub window_mode: Option<u8>,
    pub lcu: Option<Credentials>,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            status: ClientStatus::Closed,
            allies: vec![],
            window_mode: None,
            lcu: None,
        }
    }
}

impl GameState {
    pub fn exclusive_fullscreen(&self) -> bool {
        self.window_mode == Some(0)
    }
}

/// O Data Dragon usa ids sem espaço; a Live Client API manda
/// `rawChampionName = "game_character_displayname_MonkeyKing"`.
fn champion_key(p: &Value) -> String {
    if let Some(raw) = p["rawChampionName"].as_str() {
        if let Some(k) = raw.strip_prefix("game_character_displayname_") {
            return k.to_string();
        }
    }
    p["championName"]
        .as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

pub fn parse_allies(v: &Value) -> Vec<Player> {
    let me = v["activePlayer"]["riotId"]
        .as_str()
        .or(v["activePlayer"]["summonerName"].as_str())
        .unwrap_or("")
        .to_string();
    let players: Vec<Player> = v["allPlayers"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| {
                    let riot_id = p["riotId"]
                        .as_str()
                        .or(p["summonerName"].as_str())
                        .unwrap_or("")
                        .to_string();
                    let game_name = p["riotIdGameName"]
                        .as_str()
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| riot_id.split('#').next().unwrap_or("").to_string());
                    Player {
                        is_self: !me.is_empty() && riot_id == me,
                        riot_id,
                        game_name,
                        champion_name: p["championName"].as_str().unwrap_or("").to_string(),
                        champion_key: champion_key(p),
                        team: p["team"].as_str().unwrap_or("").to_string(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let my_team = players
        .iter()
        .find(|p| p.is_self)
        .map(|p| p.team.clone())
        .unwrap_or_else(|| "ORDER".into());
    players.into_iter().filter(|p| p.team == my_team).collect()
}

fn read_window_mode(creds: &Credentials) -> Option<u8> {
    let dir = creds.install_dir.as_ref()?;
    let cfg = std::fs::read_to_string(dir.join(r"Config\game.cfg")).ok()?;
    cfg.lines()
        .find_map(|l| l.trim().strip_prefix("WindowMode="))
        .and_then(|v| v.trim().parse().ok())
}

/// Inicia a thread que acompanha o cliente e a partida.
/// `on_change` é chamado quando o estado muda (para repintar a UI).
pub fn spawn_watcher(
    state: Arc<Mutex<GameState>>,
    on_change: impl Fn() + Send + 'static,
) {
    thread::spawn(move || {
        let mut sys = match sysinfo::System::new() {
            Ok(s) => s,
            Err(_) => return,
        };
        let http = lcu::http_client();
        loop {
            let creds = lcu::discover_league(&mut sys);
            let live = http
                .get("https://127.0.0.1:2999/liveclientdata/allgamedata")
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.json::<Value>())
                .ok();

            let mut next = GameState {
                lcu: creds.clone(),
                window_mode: creds.as_ref().and_then(read_window_mode),
                ..Default::default()
            };
            if let Some(v) = live {
                next.status = ClientStatus::InGame;
                next.allies = parse_allies(&v);
            } else if creds.is_some() {
                next.status = ClientStatus::ClientOpen;
            }

            let changed = {
                let mut cur = state.lock().unwrap();
                let changed = cur.status != next.status
                    || cur.allies != next.allies
                    || cur.window_mode != next.window_mode;
                *cur = next;
                changed
            };
            if changed {
                on_change();
            }
            let wait = if changed { 1 } else { 2 };
            thread::sleep(Duration::from_secs(wait));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn allies_are_my_team_and_keys_resolve() {
        let v = json!({
            "activePlayer": { "riotId": "Eu#BR1" },
            "allPlayers": [
                { "riotId": "Eu#BR1", "riotIdGameName": "Eu", "championName": "Wukong",
                  "rawChampionName": "game_character_displayname_MonkeyKing", "team": "CHAOS" },
                { "riotId": "Inimigo#BR1", "championName": "Ahri",
                  "rawChampionName": "game_character_displayname_Ahri", "team": "ORDER" },
                { "riotId": "", "championName": "Lee Sin", "team": "CHAOS" }
            ]
        });
        let allies = parse_allies(&v);
        assert_eq!(allies.len(), 2);
        assert!(allies[0].is_self);
        assert_eq!(allies[0].champion_key, "MonkeyKing");
        assert_eq!(allies[0].game_name, "Eu");
        assert_eq!(allies[1].champion_key, "LeeSin");
        assert_eq!(allies[1].key(), "champ:leesin");
    }
}
