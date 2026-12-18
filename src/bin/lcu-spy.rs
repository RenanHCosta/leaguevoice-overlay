//! Etapa 0: descobre de onde vem o sinal "está falando".
//!
//! Conecta no League Client e no Riot Client, grava TODOS os eventos da API
//! em `spy-output/<hora>/events.jsonl`, lista endpoints ligados a voice e
//! mostra no console os eventos que parecem ser de voice.
//!
//! Durante o teste: aperte ENTER ao começar a falar e de novo ao parar.
//! Cada ENTER grava um marcador no log e tira uma foto dos endpoints de voice.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use leaguevoice_overlay::lcu::{self, Credentials};
use serde_json::{Value, json};

const KEYWORDS: &[&str] = &[
    "voice", "vivox", "speak", "talk", "audio", "mic", "comms", "rtc", "energy", "mute",
];

fn is_voiceish(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    KEYWORDS.iter().any(|k| l.contains(k))
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}

struct Shared {
    log: Mutex<File>,
    counts: Mutex<BTreeMap<String, u64>>,
    start: Instant,
}

impl Shared {
    fn write(&self, v: Value) {
        let mut f = self.log.lock().unwrap();
        let _ = writeln!(f, "{v}");
    }
    fn elapsed(&self) -> f32 {
        self.start.elapsed().as_secs_f32()
    }
}

/// Coleta todas as strings do JSON que mencionam voice.
fn collect_voice_strings(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::String(s) if is_voiceish(s) && s.len() < 200 => {
            out.insert(s.clone());
        }
        Value::Array(a) => a.iter().for_each(|x| collect_voice_strings(x, out)),
        Value::Object(o) => {
            for (k, x) in o {
                if is_voiceish(k) && k.len() < 200 {
                    out.insert(k.clone());
                }
                collect_voice_strings(x, out);
            }
        }
        _ => {}
    }
}

/// Paths GET sem parâmetro que podemos consultar diretamente.
fn candidate_paths(strings: &BTreeSet<String>) -> Vec<String> {
    strings
        .iter()
        .filter(|s| s.starts_with('/') && !s.contains('{') && !s.contains(' '))
        .cloned()
        .collect()
}

fn dump_help(creds: &Credentials, dir: &Path) -> Vec<String> {
    let label = creds.kind.label();
    let mut strings = BTreeSet::new();
    for path in ["/help?format=Full", "/help"] {
        match creds.get(path) {
            Ok(v) => {
                let _ = fs::write(
                    dir.join(format!("{label}-help.json")),
                    serde_json::to_string_pretty(&v).unwrap(),
                );
                collect_voice_strings(&v, &mut strings);
                break;
            }
            Err(e) => println!("  [{label}] {path} falhou: {e}"),
        }
    }
    let _ = fs::write(
        dir.join(format!("{label}-voice-names.txt")),
        strings.iter().cloned().collect::<Vec<_>>().join("\n"),
    );
    println!(
        "  [{label}] {} nomes ligados a voice na API (ver {label}-voice-names.txt)",
        strings.len()
    );
    for s in strings.iter().take(40) {
        println!("     {s}");
    }
    candidate_paths(&strings)
}

fn snapshot(creds: &Credentials, paths: &[String], file: &Path) {
    let mut out = serde_json::Map::new();
    for p in paths {
        let r = creds.get(p).unwrap_or_else(|e| json!({ "error": e }));
        out.insert(p.clone(), r);
    }
    let _ = fs::write(
        file,
        serde_json::to_string_pretty(&Value::Object(out)).unwrap(),
    );
}

fn watch_events(creds: Credentials, shared: Arc<Shared>) {
    let label = creds.kind.label();
    loop {
        match lcu::connect_events(&creds) {
            Ok(mut ws) => {
                println!("  [{label}] WebSocket conectado, gravando eventos");
                let mut last_print: BTreeMap<String, Instant> = BTreeMap::new();
                loop {
                    let msg = match ws.read() {
                        Ok(m) => m,
                        Err(e) => {
                            println!("  [{label}] WebSocket caiu: {e}");
                            break;
                        }
                    };
                    let Ok(text) = msg.to_text() else { continue };
                    let Some(ev) = lcu::parse_event(text) else {
                        continue;
                    };
                    *shared
                        .counts
                        .lock()
                        .unwrap()
                        .entry(format!("{label} {}", ev.uri))
                        .or_default() += 1;
                    shared.write(json!({
                        "t": now_ms(), "src": label, "uri": ev.uri,
                        "type": ev.event_type, "data": ev.data,
                    }));
                    let data_str = ev.data.to_string();
                    if is_voiceish(&ev.uri) || is_voiceish(&data_str) {
                        // No máximo 1 linha a cada 300 ms por uri, para o console não travar.
                        let now = Instant::now();
                        let show = last_print
                            .get(&ev.uri)
                            .is_none_or(|t| now.duration_since(*t) > Duration::from_millis(300));
                        if show {
                            last_print.insert(ev.uri.clone(), now);
                            let short: String = data_str.chars().take(220).collect();
                            println!(
                                "{:>7.1}s [{label}] {} {}  {short}",
                                shared.elapsed(),
                                ev.event_type,
                                ev.uri
                            );
                        }
                    }
                }
            }
            Err(e) => println!("  [{label}] não conectou no WebSocket: {e}"),
        }
        thread::sleep(Duration::from_secs(3));
    }
}

fn watch_live_game(dir: PathBuf, shared: Arc<Shared>) {
    let client = lcu::http_client();
    let mut seen = false;
    loop {
        let r = client
            .get("https://127.0.0.1:2999/liveclientdata/allgamedata")
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json::<Value>());
        match r {
            Ok(v) => {
                if !seen {
                    seen = true;
                    let players: Vec<String> = v["allPlayers"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .map(|p| {
                                    format!(
                                        "{} | {} | {}",
                                        p["team"].as_str().unwrap_or("?"),
                                        p["championName"].as_str().unwrap_or("?"),
                                        p["riotId"]
                                            .as_str()
                                            .or(p["summonerName"].as_str())
                                            .unwrap_or("?")
                                    )
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    println!("  [partida] Live Client Data API respondeu. Jogadores:");
                    for p in players {
                        println!("     {p}");
                    }
                    shared.write(
                        json!({ "t": now_ms(), "src": "live", "note": "partida detectada" }),
                    );
                }
                let _ = fs::write(
                    dir.join("allgamedata.json"),
                    serde_json::to_string_pretty(&v).unwrap(),
                );
            }
            Err(_) if seen => {
                seen = false;
                println!("  [partida] Live Client Data API parou de responder (fim de jogo?)");
            }
            Err(_) => {}
        }
        thread::sleep(Duration::from_secs(5));
    }
}

fn main() {
    let dir = PathBuf::from("spy-output").join(format!("{}", now_ms() / 1000));
    fs::create_dir_all(&dir).expect("criar pasta de saída");
    println!("lcu-spy: gravando em {}", dir.display());

    let shared = Arc::new(Shared {
        log: Mutex::new(File::create(dir.join("events.jsonl")).unwrap()),
        counts: Mutex::new(BTreeMap::new()),
        start: Instant::now(),
    });

    let mut sys = sysinfo::System::new().expect("sysinfo");
    println!("Procurando o League Client...");
    let league = loop {
        if let Some(c) = lcu::discover_league(&mut sys) {
            break c;
        }
        thread::sleep(Duration::from_secs(2));
    };
    println!(
        "  [lcu] porta {} (instalação: {})",
        league.port,
        league
            .install_dir
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or("?".into())
    );
    if let Some(d) = &league.install_dir {
        if let Ok(cfg) = fs::read_to_string(d.join(r"Config\game.cfg")) {
            if let Some(l) = cfg.lines().find(|l| l.starts_with("WindowMode=")) {
                println!("  [lcu] game.cfg {l}  (0 = tela cheia, 1 = janela, 2 = sem bordas)");
            }
        }
    }
    let riot = lcu::discover_riot_client();
    match &riot {
        Some(c) => println!("  [riot-client] porta {}", c.port),
        None => println!("  [riot-client] lockfile não encontrado"),
    }

    println!("Listando endpoints de voice...");
    let mut targets: Vec<(Credentials, Vec<String>)> = vec![];
    let paths = dump_help(&league, &dir);
    targets.push((league.clone(), paths));
    if let Some(r) = &riot {
        let paths = dump_help(r, &dir);
        targets.push((r.clone(), paths));
    }
    for (c, paths) in &targets {
        snapshot(
            c,
            paths,
            &dir.join(format!("{}-voice-snapshot-0.json", c.kind.label())),
        );
    }

    for (c, _) in &targets {
        let (c, s) = (c.clone(), shared.clone());
        thread::spawn(move || watch_events(c, s));
    }
    {
        let (d, s) = (dir.clone(), shared.clone());
        thread::spawn(move || watch_live_game(d, s));
    }
    {
        let (d, s) = (dir.clone(), shared.clone());
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_secs(5));
                let counts = s.counts.lock().unwrap().clone();
                let mut lines: Vec<_> = counts.into_iter().collect();
                lines.sort_by(|a, b| b.1.cmp(&a.1));
                let text: Vec<String> = lines.iter().map(|(u, n)| format!("{n:>7}  {u}")).collect();
                let _ = fs::write(d.join("uri-counts.txt"), text.join("\n"));
            }
        });
    }

    println!();
    println!("Pronto. ENTER = marcador (aperte ao começar e ao parar de falar). Ctrl+C = sair.");
    let mut n = 0;
    for _ in std::io::stdin().lock().lines() {
        n += 1;
        println!("{:>7.1}s ===== MARCADOR {n} =====", shared.elapsed());
        shared.write(json!({ "t": now_ms(), "src": "marker", "n": n }));
        for (c, paths) in &targets {
            snapshot(
                c,
                paths,
                &dir.join(format!("{}-voice-snapshot-{n}.json", c.kind.label())),
            );
        }
    }
}
