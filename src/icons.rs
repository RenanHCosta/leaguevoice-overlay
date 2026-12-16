//! Ícones e ids de campeão via Data Dragon, com cache em disco.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use serde_json::Value;

use crate::config::cache_dir;

const DDRAGON: &str = "https://ddragon.leagueoflegends.com";

#[derive(Default)]
struct Shared {
    version: Option<String>,
    /// championId numérico → id do Data Dragon ("81" → "Ezreal").
    by_key: HashMap<i64, String>,
    ready: Vec<(String, ColorImage)>,
}

pub struct Icons {
    shared: Arc<Mutex<Shared>>,
    requests: Sender<String>,
    requested: HashSet<String>,
    textures: HashMap<String, TextureHandle>,
}

fn get_cached(client: &reqwest::blocking::Client, url: &str, file: &PathBuf) -> Option<Vec<u8>> {
    if let Ok(b) = std::fs::read(file) {
        return Some(b);
    }
    let bytes = client
        .get(url)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .bytes()
        .ok()?
        .to_vec();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, &bytes);
    Some(bytes)
}

fn latest_version(client: &reqwest::blocking::Client) -> Option<String> {
    let online = client
        .get(format!("{DDRAGON}/api/versions.json"))
        .send()
        .ok()
        .and_then(|r| r.json::<Vec<String>>().ok())
        .and_then(|v| v.into_iter().next());
    let marker = cache_dir().join("version.txt");
    match online {
        Some(v) => {
            let _ = std::fs::create_dir_all(cache_dir());
            let _ = std::fs::write(&marker, &v);
            Some(v)
        }
        // Sem internet: usa a última versão baixada.
        None => std::fs::read_to_string(marker).ok(),
    }
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

impl Icons {
    pub fn new(ctx: egui::Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx): (Sender<String>, Receiver<String>) = mpsc::channel();
        let s = shared.clone();
        thread::spawn(move || {
            let client = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .expect("cliente HTTP");
            let version = loop {
                if let Some(v) = latest_version(&client) {
                    break v;
                }
                thread::sleep(Duration::from_secs(30));
            };
            let vdir = cache_dir().join(&version);
            let champs = get_cached(
                &client,
                &format!("{DDRAGON}/cdn/{version}/data/en_US/champion.json"),
                &vdir.join("champion.json"),
            )
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            {
                let mut sh = s.lock().unwrap();
                sh.version = Some(version.clone());
                if let Some(obj) = champs.as_ref().and_then(|c| c["data"].as_object()) {
                    for (id, c) in obj {
                        if let Some(k) = c["key"].as_str().and_then(|k| k.parse().ok()) {
                            sh.by_key.insert(k, id.clone());
                        }
                    }
                }
            }
            ctx.request_repaint();
            for id in rx {
                let file = vdir.join("img").join(format!("{id}.png"));
                let url = format!("{DDRAGON}/cdn/{version}/img/champion/{id}.png");
                if let Some(img) = get_cached(&client, &url, &file).and_then(|b| decode(&b)) {
                    s.lock().unwrap().ready.push((id, img));
                    ctx.request_repaint();
                }
            }
        });
        Self {
            shared,
            requests: tx,
            requested: HashSet::new(),
            textures: HashMap::new(),
        }
    }

    /// Id do Data Dragon a partir do championId numérico (ex.: 81 → "Ezreal").
    pub fn champion_id(&self, key: i64) -> Option<String> {
        self.shared.lock().unwrap().by_key.get(&key).cloned()
    }

    /// Move ícones baixados para texturas. Chamar uma vez por frame.
    pub fn upload(&mut self, ctx: &egui::Context) {
        let ready = std::mem::take(&mut self.shared.lock().unwrap().ready);
        for (id, img) in ready {
            let tex = ctx.load_texture(format!("champ-{id}"), img, TextureOptions::LINEAR);
            self.textures.insert(id, tex);
        }
    }

    /// Textura do campeão; pede o download na primeira vez.
    pub fn get(&mut self, champion_key: &str) -> Option<&TextureHandle> {
        if champion_key.is_empty() {
            return None;
        }
        if !self.requested.contains(champion_key) {
            self.requested.insert(champion_key.to_string());
            let _ = self.requests.send(champion_key.to_string());
        }
        self.textures.get(champion_key)
    }
}
