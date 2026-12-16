//! Fonte real do sinal "está falando": `/lol-team-voice/v1/session` do LCU.
//!
//! Confirmado no spike (modo treino, dez/2026): cada participante traz
//! `puuid`, `isSpeaking` e `energy`; o evento chega pelo WebSocket assim que a
//! fala começa e termina. `energy` só muda nessas transições, então usamos
//! `isSpeaking`.
//!
//! Para relacionar `puuid` → campeão usamos `/lol-gameflow/v1/session`
//! (`gameData.teamOne/teamTwo[].puuid/championId`), que funciona mesmo com
//! nomes ocultos; o Riot ID vem de `/lol-summoner/v2/summoners/puuid/{puuid}`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::game::GameState;
use crate::lcu::{self, Credentials};

const SESSION: &str = "/lol-team-voice/v1/session";
const GAMEFLOW: &str = "/lol-gameflow/v1/session";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Participant {
    pub puuid: String,
    pub speaking: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RosterEntry {
    pub champion_id: i64,
    /// "Nome#TAG", se o cliente informar.
    pub riot_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct VoiceState {
    pub connected: bool,
    pub participants: Vec<Participant>,
    pub roster: HashMap<String, RosterEntry>,
}

fn parse_participants(session: &Value) -> Vec<Participant> {
    session["participants"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    Some(Participant {
                        puuid: p["puuid"].as_str()?.to_string(),
                        speaking: p["isSpeaking"].as_bool().unwrap_or(false),
                        muted: p["isMuted"].as_bool().unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_roster(gameflow: &Value) -> HashMap<String, RosterEntry> {
    let mut out = HashMap::new();
    for team in ["teamOne", "teamTwo"] {
        for p in gameflow["gameData"][team].as_array().into_iter().flatten() {
            if let Some(puuid) = p["puuid"].as_str().filter(|s| !s.is_empty()) {
                out.insert(
                    puuid.to_string(),
                    RosterEntry {
                        champion_id: p["championId"].as_i64().unwrap_or(0),
                        riot_id: None,
                    },
                );
            }
        }
    }
    out
}

fn fill_riot_ids(creds: &Credentials, roster: &mut HashMap<String, RosterEntry>, known: &mut HashMap<String, Option<String>>) {
    for (puuid, entry) in roster.iter_mut() {
        let id = known
            .entry(puuid.clone())
            .or_insert_with(|| {
                creds
                    .get(&format!("/lol-summoner/v2/summoners/puuid/{puuid}"))
                    .ok()
                    .and_then(|v| {
                        let name = v["gameName"].as_str().filter(|s| !s.is_empty())?;
                        let tag = v["tagLine"].as_str().unwrap_or("");
                        Some(format!("{name}#{tag}"))
                    })
            })
            .clone();
        entry.riot_id = id;
    }
}

/// Inicia a thread que acompanha o voice. Usa as credenciais do LCU que o
/// `game::spawn_watcher` descobre.
pub fn spawn_watcher(
    game: Arc<Mutex<GameState>>,
    state: Arc<Mutex<VoiceState>>,
    on_change: impl Fn() + Send + 'static,
) {
    thread::spawn(move || {
        let topics = [lcu::topic_for(SESSION), lcu::topic_for(GAMEFLOW)];
        let mut names: HashMap<String, Option<String>> = HashMap::new();
        loop {
            let creds = game.lock().unwrap().lcu.clone();
            let Some(creds) = creds else {
                *state.lock().unwrap() = VoiceState::default();
                thread::sleep(Duration::from_secs(2));
                continue;
            };
            let mut ws = match lcu::connect_topics(&creds, &topics) {
                Ok(ws) => ws,
                Err(_) => {
                    thread::sleep(Duration::from_secs(3));
                    continue;
                }
            };

            // Estado inicial (o WebSocket só manda mudanças).
            {
                let mut roster = creds.get(GAMEFLOW).map(|v| parse_roster(&v)).unwrap_or_default();
                fill_riot_ids(&creds, &mut roster, &mut names);
                let participants = creds.get(SESSION).map(|v| parse_participants(&v)).unwrap_or_default();
                #[cfg(debug_assertions)]
                eprintln!("[voice] conectado; roster={:?} participantes={}", roster, participants.len());
                *state.lock().unwrap() = VoiceState { connected: true, participants, roster };
                on_change();
            }

            while let Ok(msg) = ws.read() {
                let Ok(text) = msg.to_text() else { continue };
                let Some(ev) = lcu::parse_event(text) else { continue };
                let deleted = ev.event_type == "Delete";
                match ev.uri.as_str() {
                    SESSION => {
                        let participants = if deleted { vec![] } else { parse_participants(&ev.data) };
                        let mut s = state.lock().unwrap();
                        if s.participants != participants {
                            #[cfg(debug_assertions)]
                            eprintln!("[voice] {:?}", participants.iter().map(|p| (&p.puuid[..8.min(p.puuid.len())], p.speaking)).collect::<Vec<_>>());
                            s.participants = participants;
                            drop(s);
                            on_change();
                        }
                    }
                    GAMEFLOW => {
                        let mut roster = if deleted { HashMap::new() } else { parse_roster(&ev.data) };
                        let changed = state.lock().unwrap().roster.keys().ne(roster.keys());
                        if changed {
                            fill_riot_ids(&creds, &mut roster, &mut names);
                            state.lock().unwrap().roster = roster;
                            on_change();
                        }
                    }
                    _ => {}
                }
            }
            // Socket caiu (cliente fechou ou reiniciou).
            *state.lock().unwrap() = VoiceState::default();
            on_change();
            thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_session_like_spike_capture() {
        // Formato capturado no spike.
        let v = json!({"handle":"","id":"025dd3b2","isMuted":false,"isTransmitEnabled":true,
            "participants":[{"energy":26,"id":"6f6d","isMuted":false,"isSpeaking":true,
            "puuid":"5e33","volume":50}],"status":"active","volume":50});
        let p = parse_participants(&v);
        assert_eq!(p, vec![Participant { puuid: "5e33".into(), speaking: true, muted: false }]);
    }

    #[test]
    fn parses_roster_from_gameflow() {
        let v = json!({"phase":"InProgress","gameData":{
            "teamOne":[{"puuid":"5e33","championId":81,"summonerName":""}],
            "teamTwo":[{"puuid":"","championId":1}]}});
        let r = parse_roster(&v);
        assert_eq!(r.len(), 1);
        assert_eq!(r["5e33"].champion_id, 81);
    }
}
