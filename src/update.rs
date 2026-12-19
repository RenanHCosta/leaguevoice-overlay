//! Verifica no GitHub se saiu uma versão nova.
//!
//! Consulta a última release pública na inicialização e depois a cada 6 horas
//! (o app costuma ficar aberto o dia todo). Só lê: não baixa nem instala nada;
//! o usuário abre a página da release e baixa por lá.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::i18n::REPO_URL;

const API_URL: &str =
    "https://api.github.com/repos/RenanHCosta/leaguevoice-overlay/releases/latest";
const INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// Nova tentativa mais cedo quando a consulta falha (sem internet, GitHub fora etc.).
const RETRY: Duration = Duration::from_secs(30 * 60);
const FIRST_DELAY: Duration = Duration::from_secs(10);

/// Versão mais nova encontrada (ex.: "0.2.0"), se houver.
pub type Shared = Arc<Mutex<Option<String>>>;

/// Página onde o usuário baixa a versão nova.
pub fn download_url() -> String {
    format!("{REPO_URL}/releases/latest")
}

pub fn spawn_checker(found: Shared, on_found: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_DELAY);
        let current = parse_version(env!("CARGO_PKG_VERSION")).unwrap_or_default();
        loop {
            let latest = fetch_latest();
            #[cfg(debug_assertions)]
            eprintln!("[update] atual {current:?}, github {latest:?}");
            let Some(latest) = latest else {
                std::thread::sleep(RETRY);
                continue;
            };
            if parse_version(&latest).is_some_and(|v| v > current) {
                let mut f = found.lock().unwrap();
                if f.as_deref() != Some(latest.as_str()) {
                    *f = Some(latest);
                    drop(f);
                    on_found();
                }
            }
            std::thread::sleep(INTERVAL);
        }
    });
}

/// Versão da última release, sem o "v" (ex.: "0.2.0").
fn fetch_latest() -> Option<String> {
    from_redirect().or_else(from_api)
}

fn client(redirects: bool) -> Option<reqwest::blocking::Client> {
    let policy = if redirects {
        reqwest::redirect::Policy::default()
    } else {
        reqwest::redirect::Policy::none()
    };
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("leaguevoice-overlay/", env!("CARGO_PKG_VERSION")))
        .redirect(policy)
        .build()
        .ok()
}

/// `github.com/.../releases/latest` redireciona para `.../releases/tag/vX.Y.Z`.
/// Não tem o limite de 60 consultas por hora por IP da API (que estoura fácil
/// atrás de CGNAT, comum em operadoras brasileiras).
fn from_redirect() -> Option<String> {
    let resp = client(false)?.head(download_url()).send().ok()?;
    let location = resp
        .headers()
        .get(reqwest::header::LOCATION)?
        .to_str()
        .ok()?;
    tag_from_location(location)
}

fn tag_from_location(location: &str) -> Option<String> {
    let tag = location.rsplit_once("/releases/tag/")?.1;
    clean_tag(tag)
}

/// Reserva, caso o GitHub mude o redirecionamento.
fn from_api() -> Option<String> {
    let resp = client(true)?
        .get(API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().ok()?;
    clean_tag(json.get("tag_name")?.as_str()?)
}

/// "v0.2.0" → "0.2.0", recusando o que não for versão.
fn clean_tag(tag: &str) -> Option<String> {
    let v = tag.trim().trim_start_matches(['v', 'V']);
    parse_version(v)?;
    Some(v.to_string())
}

/// "1.2.3" → (1, 2, 3). Ignora sufixos como "-beta". Recusa o que não for número.
fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let core = s.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>());
    let major = it.next()?.ok()?;
    let minor = it.next().unwrap_or(Ok(0)).ok()?;
    let patch = it.next().unwrap_or(Ok(0)).ok()?;
    if it.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Abre a página de download no navegador padrão.
pub fn open_download_page() {
    let _ = std::process::Command::new("explorer")
        .arg(download_url())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::{fetch_latest, from_redirect, parse_version, tag_from_location};

    /// Consulta o GitHub de verdade: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn fetches_latest_release() {
        let v = fetch_latest().expect("release no GitHub");
        assert!(parse_version(&v).is_some(), "{v}");
        println!("última release: {v}");
        assert_eq!(from_redirect().as_deref(), Some(v.as_str()));
    }

    #[test]
    fn reads_tag_from_redirect() {
        let base = "https://github.com/RenanHCosta/leaguevoice-overlay/releases";
        assert_eq!(
            tag_from_location(&format!("{base}/tag/v0.2.0")).as_deref(),
            Some("0.2.0")
        );
        // Sem release publicada o GitHub manda para a lista de releases.
        assert_eq!(tag_from_location(base), None);
        assert_eq!(tag_from_location(&format!("{base}/tag/latest")), None);
    }

    #[test]
    fn compares_versions() {
        assert_eq!(parse_version("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_version("1.2"), Some((1, 2, 0)));
        assert_eq!(parse_version("0.2.0-beta"), Some((0, 2, 0)));
        assert_eq!(parse_version("abc"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert!(parse_version("0.10.0") > parse_version("0.9.9"));
        assert!(parse_version("0.1.1") > parse_version("0.1.0"));
        assert!(parse_version("0.1.0") <= parse_version("0.1.0"));
    }
}
