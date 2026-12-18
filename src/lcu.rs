//! Acesso às APIs locais do League Client (LCU) e do Riot Client.
//!
//! As duas expõem HTTPS + WebSocket (WAMP) em 127.0.0.1 com certificado
//! próprio e autenticação básica `riot:<token>`.

use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use base64::Engine;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Connector, Message, WebSocket};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientKind {
    League,
    Riot,
}

impl ClientKind {
    pub fn label(self) -> &'static str {
        match self {
            ClientKind::League => "lcu",
            ClientKind::Riot => "riot-client",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Credentials {
    pub kind: ClientKind,
    pub port: u16,
    pub token: String,
    /// Pasta de instalação do League (só para o LCU).
    pub install_dir: Option<PathBuf>,
}

impl Credentials {
    pub fn base_url(&self) -> String {
        format!("https://127.0.0.1:{}", self.port)
    }

    pub fn auth_header(&self) -> String {
        let raw = format!("riot:{}", self.token);
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(raw)
        )
    }

    pub fn get(&self, path: &str) -> Result<serde_json::Value, String> {
        let resp = http_client()
            .get(format!("{}{}", self.base_url(), path))
            .header("Authorization", self.auth_header())
            .send()
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let text = resp.text().map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("HTTP {status}: {text}"));
        }
        serde_json::from_str(&text).map_err(|e| format!("JSON inválido: {e}"))
    }
}

/// Cliente HTTP que aceita os certificados autoassinados da Riot (só 127.0.0.1).
pub fn http_client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(3))
        .build()
        .expect("cliente HTTP")
}

fn arg_value(args: &[String], key: &str) -> Option<String> {
    let prefix = format!("--{key}=");
    args.iter().find_map(|a| {
        a.trim_matches('"')
            .strip_prefix(&prefix)
            .map(|v| v.to_string())
    })
}

fn parse_lockfile(path: &PathBuf, kind: ClientKind) -> Option<Credentials> {
    // Formato: nome:pid:porta:senha:protocolo
    let text = std::fs::read_to_string(path).ok()?;
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() < 5 {
        return None;
    }
    Some(Credentials {
        kind,
        port: parts[2].parse().ok()?,
        token: parts[3].to_string(),
        install_dir: path.parent().map(|p| p.to_path_buf()),
    })
}

/// Encontra o League Client pelo processo `LeagueClientUx.exe`
/// (argumentos de linha de comando) ou pelo lockfile na pasta de instalação.
pub fn discover_league(sys: &mut System) -> Option<Credentials> {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::OnlyIfNotSet),
    );
    let proc_ = sys
        .processes()
        .values()
        .find(|p| p.name().eq_ignore_ascii_case("LeagueClientUx.exe"))?;
    let args: Vec<String> = proc_
        .cmd()
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let install_dir = arg_value(&args, "install-directory")
        .map(PathBuf::from)
        .or_else(|| {
            proc_
                .exe()
                .and_then(|e| e.parent())
                .map(|p| p.to_path_buf())
        });

    if let (Some(port), Some(token)) = (
        arg_value(&args, "app-port").and_then(|p| p.parse().ok()),
        arg_value(&args, "remoting-auth-token"),
    ) {
        return Some(Credentials {
            kind: ClientKind::League,
            port,
            token,
            install_dir,
        });
    }
    let dir = install_dir?;
    parse_lockfile(&dir.join("lockfile"), ClientKind::League)
}

/// Encontra o Riot Client pelo lockfile em %LOCALAPPDATA%.
pub fn discover_riot_client() -> Option<Credentials> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let path = PathBuf::from(local).join(r"Riot Games\Riot Client\Config\lockfile");
    parse_lockfile(&path, ClientKind::Riot)
}

pub type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// Tópico WAMP de um endpoint: "/lol-team-voice/v1/session" vira
/// "OnJsonApiEvent_lol-team-voice_v1_session".
pub fn topic_for(path: &str) -> String {
    format!("OnJsonApiEvent{}", path.replace('/', "_"))
}

/// Abre o WebSocket WAMP e assina todos os eventos JSON da API.
pub fn connect_events(creds: &Credentials) -> Result<Socket, String> {
    connect_topics(creds, &["OnJsonApiEvent".to_string()])
}

/// Abre o WebSocket WAMP e assina só os tópicos pedidos.
pub fn connect_topics(creds: &Credentials, topics: &[String]) -> Result<Socket, String> {
    let url = format!("wss://127.0.0.1:{}/", creds.port);
    let mut req = url.into_client_request().map_err(|e| e.to_string())?;
    let headers = req.headers_mut();
    headers.insert(
        "Authorization",
        creds.auth_header().parse().map_err(|_| "header inválido")?,
    );
    headers.insert("Sec-WebSocket-Protocol", "wamp".parse().unwrap());

    let stream = TcpStream::connect(("127.0.0.1", creds.port)).map_err(|e| e.to_string())?;
    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
        .map_err(|e| e.to_string())?;
    let (mut ws, _) =
        tungstenite::client_tls_with_config(req, stream, None, Some(Connector::NativeTls(tls)))
            .map_err(|e| e.to_string())?;
    // WAMP 1.0: [5, tópico] = subscribe
    for t in topics {
        ws.send(Message::text(format!(
            "[5, {}]",
            serde_json::Value::from(t.as_str())
        )))
        .map_err(|e| e.to_string())?;
    }
    Ok(ws)
}

/// Evento recebido do WebSocket.
#[derive(Debug, Clone)]
pub struct ApiEvent {
    pub uri: String,
    pub event_type: String,
    pub data: serde_json::Value,
}

/// Converte uma mensagem WAMP `[8, "OnJsonApiEvent", {uri, eventType, data}]`.
pub fn parse_event(text: &str) -> Option<ApiEvent> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let arr = v.as_array()?;
    if arr.first()?.as_i64()? != 8 {
        return None;
    }
    let payload = arr.get(2)?;
    Some(ApiEvent {
        uri: payload.get("uri")?.as_str()?.to_string(),
        event_type: payload
            .get("eventType")
            .and_then(|e| e.as_str())
            .unwrap_or("")
            .to_string(),
        data: payload
            .get("data")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    })
}
