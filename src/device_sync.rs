use crate::{api::models::ArtistRef, player::LocalTrack, settings::ProxyConfig};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc},
    time::{Duration, Instant},
};
use tungstenite::{Message, client::IntoClientRequest, stream::MaybeTlsStream};

const RELAY: &str = "vibefy-jam.pex-am.workers.dev";

#[derive(Clone, Deserialize)]
pub(crate) struct Track {
    pub id: String,
    title: String,
    artist: String,
    duration: f64,
}

impl Track {
    pub fn playback(&self) -> Option<LocalTrack> {
        let uri = if crate::addons::valid_video_id(&self.id) {
            format!("vibefy:youtube:{}", self.id)
        } else if let Some(id) = self.id.strip_prefix("spotify:") {
            format!("spotify:track:{id}")
        } else if let Some(id) = self.id.strip_prefix("jv:") {
            format!("vibefy:juicevault:{id}")
        } else { return None };
        Some(LocalTrack {
            uri, title: self.title.clone(), name: self.title.clone(),
            artists: vec![ArtistRef { name: self.artist.clone(), ..Default::default() }],
            duration_ms: (self.duration * 1000.0).clamp(0.0, 86_400_000.0) as u32,
            ..Default::default()
        })
    }
}

pub(crate) fn track(track: &LocalTrack) -> Option<Value> {
    let id = if let Some(id) = track.uri.strip_prefix("vibefy:youtube:") {
        if !crate::addons::valid_video_id(id) { return None; }
        id.to_owned()
    } else if let Some(id) = track.uri.strip_prefix("vibefy:juicevault:") {
        format!("jv:{id}")
    } else if let Some(id) = track.uri.strip_prefix("spotify:track:") {
        if id.len() != 22 || !id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return None;
        }
        format!("spotify:{id}")
    } else { return None };
    Some(json!({"id":id,"title":track.title,"artist":track.artist_names(),"duration":f64::from(track.duration_ms)/1000.0}))
}

#[derive(Clone, Deserialize)]
pub(crate) struct State {
    pub revision: u64,
    pub queue: Vec<Track>,
    pub index: i32,
    pub position: f64,
    #[serde(rename = "updatedAt")]
    pub updated_at: u64,
    pub playing: bool,
    pub output: Option<String>,
    pub handoff: Option<Value>,
    pub order: Option<Vec<usize>>,
    pub repeat: bool,
    pub shuffle: bool,
    pub volume: u8,
}

impl State {
    pub fn upcoming_index(&self, row: usize) -> Option<usize> {
        let order = self.order.clone().unwrap_or_else(|| (0..self.queue.len()).collect());
        let start = order.iter().position(|index| *index as i32 == self.index).map_or(0, |index| index + 1);
        order.get(start.checked_add(row)?).copied()
    }
}

#[derive(Clone, Deserialize)]
pub(crate) struct Device {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Deserialize)]
pub(crate) struct Snapshot {
    pub state: State,
    pub devices: Vec<Device>,
    pub now: u64,
}

#[derive(Default)]
struct Shared {
    snapshot: Option<Snapshot>,
    status: String,
}

pub(crate) struct Session {
    pub id: String,
    shared: Arc<Mutex<Shared>>,
    sender: mpsc::SyncSender<Value>,
    stop: Arc<AtomicBool>,
    pub applied: Option<State>,
    pub released: Option<u64>,
    pub applied_at: Instant,
    pub disconnecting: Option<Instant>,
    pub needs_snapshot: bool,
}

impl Drop for Session {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); }
}

impl Session {
    pub fn new_id() -> String {
        let raw = format!("{:032x}", rand::random::<u128>());
        format!("{}-{}-{}-{}-{}", &raw[..8], &raw[8..12], &raw[12..16], &raw[16..20], &raw[20..])
    }

    pub fn connect(id: String, config: PathBuf, proxy: ProxyConfig) -> Self {
        let shared = Arc::new(Mutex::new(Shared { status: "Connecting…".into(), snapshot: None }));
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = mpsc::sync_channel(24);
        let (background, cancelled, identity) = (shared.clone(), stop.clone(), id.clone());
        std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
                background.lock().unwrap().status = "Device sync could not start.".into();
                return;
            };
            while !cancelled.load(Ordering::Relaxed) {
                let result = runtime.block_on(ticket(&config, &proxy))
                    .and_then(|ticket| run(&identity, &ticket, &background, &receiver, &cancelled));
                let mut status = background.lock().unwrap();
                status.snapshot = None;
                status.status = if result.is_err() { "Device sync unavailable. Reconnecting…".into() } else { "Disconnected".into() };
                drop(status);
                while receiver.try_recv().is_ok() {}
                for _ in 0..15 {
                    if cancelled.load(Ordering::Relaxed) { return; }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        Self { id, shared, sender, stop, applied: None, released: None, applied_at: Instant::now(), disconnecting: None, needs_snapshot: true }
    }

    pub fn snapshot(&self) -> Option<Snapshot> { self.shared.lock().unwrap().snapshot.clone() }
    pub fn status(&self) -> String { self.shared.lock().unwrap().status.clone() }
    pub fn send_at(&self, revision: u64, mut command: Value) -> bool {
        command["revision"] = json!(revision);
        self.sender.try_send(command).is_ok()
    }
}

async fn ticket(config: &std::path::Path, proxy: &ProxyConfig) -> anyhow::Result<String> {
    let session = crate::music_accounts::youtube_session(config, proxy).await?;
    let (_, token) = session.stats_token(proxy).await?.ok_or_else(|| anyhow::anyhow!("Google connection required"))?;
    let response: Value = reqwest::Client::builder().timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none()).build()?
        .post(format!("https://{RELAY}/devices/ticket")).bearer_auth(token).send().await?
        .error_for_status()?.json().await?;
    response["ticket"].as_str().filter(|ticket| ticket.len() <= 256)
        .map(str::to_owned).ok_or_else(|| anyhow::anyhow!("Invalid device session ticket"))
}

fn run(id: &str, ticket: &str, shared: &Mutex<Shared>, receiver: &mpsc::Receiver<Value>, stop: &AtomicBool) -> anyhow::Result<()> {
    let mut request = format!("wss://{RELAY}/devices/session").into_client_request()?;
    request.headers_mut().insert("Sec-WebSocket-Protocol", format!("vibefy-device, {ticket}").parse()?);
    let config = tungstenite::protocol::WebSocketConfig::default().max_message_size(Some(600_000));
    let (mut socket, _) = tungstenite::client::connect_with_config(request, Some(config), 0)?;
    if let MaybeTlsStream::Rustls(stream) = socket.get_mut() {
        stream.sock.set_read_timeout(Some(Duration::from_millis(150)))?;
        stream.sock.set_write_timeout(Some(Duration::from_secs(5)))?;
    }
    socket.send(Message::Text(json!({"type":"hello","id":id,"name":"Vibefy Windows"}).to_string().into()))?;
    let mut last_ping = Instant::now();
    let mut last_response = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        while let Ok(command) = receiver.try_recv() {
            socket.send(Message::Text(command.to_string().into()))?;
        }
        if last_ping.elapsed() >= Duration::from_secs(10) {
            socket.send(Message::Ping(Vec::new().into()))?;
            last_ping = Instant::now();
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                last_response = Instant::now();
                let packet: Value = serde_json::from_str(&text)?;
                let mut state = shared.lock().unwrap();
                match packet["type"].as_str() {
                    Some("session") => {
                        state.snapshot = Some(serde_json::from_value(packet)?);
                        state.status = "Connected".into();
                    }
                    Some("command_rejected") => state.status = "Session changed or action unavailable. Try again.".into(),
                    _ => {}
                }
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => last_response = Instant::now(),
            Err(tungstenite::Error::Io(error)) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(error) => return Err(error.into()),
        }
        anyhow::ensure!(last_response.elapsed() < Duration::from_secs(25), "Device connection timed out");
    }
    let _ = socket.close(None);
    Ok(())
}
