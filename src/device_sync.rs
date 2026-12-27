use crate::{api::models::ArtistRef, backend::Waker, player::LocalTrack, settings::ProxyConfig};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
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
    image: Option<String>,
}

impl Track {
    pub fn playback(&self) -> Option<LocalTrack> {
        let uri = if crate::addons::valid_video_id(&self.id) {
            format!("vibefy:youtube:{}", self.id)
        } else if let Some(id) = self.id.strip_prefix("spotify:") {
            format!("spotify:track:{id}")
        } else if let Some(id) = self.id.strip_prefix("jv:") {
            format!("vibefy:juicevault:{id}")
        } else {
            return None;
        };
        Some(self.metadata(uri))
    }

    pub fn display(&self) -> LocalTrack {
        self.playback()
            .unwrap_or_else(|| self.metadata(format!("vibefy:connect:{}", self.id)))
    }

    fn metadata(&self, uri: String) -> LocalTrack {
        let cover = self
            .image
            .as_deref()
            .filter(|url| public_cover(url))
            .map(str::to_owned)
            .or_else(|| {
                self.id
                    .strip_prefix("jv:")
                    .map(|id| format!("https://api.juicevault.xyz/cdn/music/covers/{id}"))
            });
        LocalTrack {
            uri,
            title: self.title.clone(),
            name: self.title.clone(),
            artists: vec![ArtistRef {
                name: self.artist.clone(),
                ..Default::default()
            }],
            duration_ms: (self.duration * 1000.0).clamp(0.0, 86_400_000.0) as u32,
            cover_url: cover.clone(),
            art_url: cover.clone(),
            art_small_url: cover,
            ..Default::default()
        }
    }
}

fn public_cover(url: &str) -> bool {
    url.len() <= 384
        && crate::addons::safe_art_url(url)
        && reqwest::Url::parse(url)
            .is_ok_and(|url| url.query().is_none() && url.fragment().is_none())
}

pub(crate) fn track(track: &LocalTrack) -> Option<Value> {
    let id = if let Some(id) = track.uri.strip_prefix("vibefy:youtube:") {
        if !crate::addons::valid_video_id(id) {
            return None;
        }
        id.to_owned()
    } else if let Some(id) = track.uri.strip_prefix("vibefy:juicevault:") {
        format!("jv:{id}")
    } else if let Some(id) = track.uri.strip_prefix("spotify:track:") {
        if id.len() != 22 || !id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return None;
        }
        format!("spotify:{id}")
    } else {
        return None;
    };
    let image = [
        track.cover_url.as_deref(),
        track.art_url.as_deref(),
        track.art_small_url.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|url| public_cover(url));
    Some(
        json!({"id":id,"title":track.title,"artist":track.artist_names(),"duration":f64::from(track.duration_ms)/1000.0,"image":image}),
    )
}

#[derive(Clone, Deserialize)]
pub(crate) struct State {
    pub revision: u64,
    #[serde(default, deserialize_with = "decode_queue")]
    pub queue: Arc<[Track]>,
    #[serde(default, rename = "queueVersion")]
    pub queue_version: u64,
    #[serde(default, rename = "seekVersion")]
    pub seek_version: u64,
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

fn decode_queue<'de, D: serde::Deserializer<'de>>(data: D) -> Result<Arc<[Track]>, D::Error> {
    Vec::<Track>::deserialize(data).map(Arc::from)
}

impl State {
    // Reclaim only a brief, involuntary interruption of this exact queue entry.
    // The relay must still accept the revision before the audio can start.
    pub fn resume_after_drop(&self, old: &Self, id: &str, uri: &str, elapsed: Duration) -> bool {
        let Some(handoff) = &self.handoff else {
            return false;
        };
        elapsed < Duration::from_secs(15)
            && old.playing
            && old.handoff.is_none()
            && !self.playing
            && self.output.as_deref() == Some(id)
            && old.output == self.output
            && handoff["interrupted"] == true
            && handoff["playing"] == true
            && handoff.get("device").is_some_and(Value::is_null)
            && old.revision.checked_add(1) == Some(self.revision)
            && old.queue_version == self.queue_version
            && old.seek_version == self.seek_version
            && self.index == old.index
            && usize::try_from(self.index).is_ok_and(|at| {
                self.recording_index(uri) == Some(at) && old.recording_index(uri) == Some(at)
            })
    }

    pub fn playback_position(&self, now: u64) -> u32 {
        let age_ms = if self.playing {
            now.saturating_sub(self.updated_at)
        } else {
            0
        };
        let duration = usize::try_from(self.index)
            .ok()
            .and_then(|index| self.queue.get(index))
            .map(|track| track.duration)
            .filter(|duration| *duration > 0.0)
            .unwrap_or(86_400.0);
        (self
            .position
            .mul_add(1000.0, age_ms as f64)
            .clamp(0.0, duration * 1000.0)) as u32
    }

    pub fn duration(&self, index: usize) -> f64 {
        self.queue.get(index).map_or(0.0, |track| track.duration)
    }

    pub fn recording_index(&self, uri: &str) -> Option<usize> {
        let matches = |track: &Track| {
            if let Some(id) = uri.strip_prefix("vibefy:youtube:") {
                return track.id == id;
            }
            [
                ("vibefy:juicevault:", "jv:"),
                ("spotify:track:", "spotify:"),
            ]
            .iter()
            .any(|(local, shared)| {
                uri.strip_prefix(*local)
                    .zip(track.id.strip_prefix(*shared))
                    .is_some_and(|(local, shared)| local == shared)
            })
        };
        let current = usize::try_from(self.index)
            .ok()
            .filter(|index| self.queue.get(*index).is_some_and(matches));
        current.or_else(|| self.queue.iter().position(matches))
    }

    pub fn neighbour_index(&self, next: bool) -> Option<usize> {
        let index = usize::try_from(self.index).ok()?;
        self.queue.get(index)?;
        let order = self.order.as_deref();
        let at = match order {
            Some(order) => order.iter().position(|&entry| entry == index)?,
            None => index,
        };
        let len = order.map_or(self.queue.len(), <[usize]>::len);
        let destination = if next {
            (at + 1 < len)
                .then_some(at + 1)
                .or_else(|| self.repeat.then_some(0))?
        } else {
            at.checked_sub(1)
                .or_else(|| self.repeat.then_some(len - 1))?
        };
        match order {
            Some(order) => order.get(destination).copied(),
            None => Some(destination),
        }
    }

    pub fn upcoming_index(&self, row: usize) -> Option<usize> {
        let order = self
            .order
            .clone()
            .unwrap_or_else(|| (0..self.queue.len()).collect());
        let start = order
            .iter()
            .position(|index| *index as i32 == self.index)
            .map_or(0, |index| index + 1);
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
    #[serde(default, rename = "outputSeenAt")]
    output_seen_at: Option<u64>,
    #[serde(skip)]
    pub received: Option<Instant>,
}

impl Snapshot {
    pub fn position(&self) -> u32 {
        let since_packet = self
            .received
            .map_or(0, |received| received.elapsed().as_millis() as u64);
        let now = self.now.saturating_add(since_packet);
        let sample = self
            .output_seen_at
            .map_or(now, |seen| now.min(seen.saturating_add(25_000)));
        self.state.playback_position(sample)
    }

    pub fn output_responsive(&self) -> bool {
        let age = self
            .received
            .map_or(0, |time| time.elapsed().as_millis() as u64);
        self.output_seen_at
            .is_none_or(|seen| self.now.saturating_add(age).saturating_sub(seen) < 25_000)
    }
}

#[derive(Default)]
struct Shared {
    dropped_at: Option<Instant>,
    taste_changed: bool,
    snapshot: Option<Snapshot>,
    status: String,
    needs_google: bool,
}

fn device_label(text: &str) -> String {
    let name: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(32)
        .collect();
    if name.is_empty() || name == "Vibefy" {
        "Vibefy Windows".into()
    } else {
        name
    }
}

pub(crate) struct Session {
    pub name_input: String,
    label: Arc<Mutex<String>>,
    pub id: String,
    shared: Arc<Mutex<Shared>>,
    sender: mpsc::SyncSender<Value>,
    stop: Arc<AtomicBool>,
    pub applied: Option<State>,
    pub released: Option<u64>,
    pause_requested: Option<Instant>,
    pub applied_at: Instant,
    pub disconnecting: Option<Instant>,
    pub needs_snapshot: bool,
    pub interrupted_at: Option<Instant>,
    pub seeded_empty_revision: Option<u64>,
    pub pending_seek: Option<(u64, u64, i32, u32, Instant)>,
    pub pending_volume: Option<(u8, Instant)>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Session {
    #[cfg(test)]
    pub(crate) fn empty_fixture() -> (Self, mpsc::Receiver<Value>) {
        let (sender, receiver) = mpsc::sync_channel(4);
        let snapshot = serde_json::from_value(json!({
            "state": {"revision": 0, "queue": [], "index": -1, "position": 0.0,
                "updatedAt": 0, "playing": false, "shuffle": false, "repeat": false, "volume": 80},
            "devices": [], "now": 0
        }))
        .unwrap();
        let session = Self {
            name_input: String::new(),
            label: Default::default(),
            id: Self::new_id(),
            shared: Arc::new(Mutex::new(Shared {
                snapshot: Some(snapshot),
                ..Shared::default()
            })),
            sender,
            stop: Arc::new(AtomicBool::new(false)),
            applied: None,
            released: None,
            pause_requested: None,
            applied_at: Instant::now(),
            disconnecting: None,
            needs_snapshot: true,
            interrupted_at: None,
            seeded_empty_revision: None,
            pending_seek: None,
            pending_volume: None,
        };
        (session, receiver)
    }

    pub fn new_id() -> String {
        let raw = format!("{:032x}", rand::random::<u128>());
        format!(
            "{}-{}-{}-{}-{}",
            &raw[..8],
            &raw[8..12],
            &raw[12..16],
            &raw[16..20],
            &raw[20..]
        )
    }

    pub fn connect(
        id: String,
        config: PathBuf,
        proxy: ProxyConfig,
        waker: Waker,
        name: &str,
    ) -> Self {
        let name_input = device_label(name);
        let label = Arc::new(Mutex::new(name_input.clone()));
        let current_label = label.clone();
        let shared = Arc::new(Mutex::new(Shared {
            status: "Connecting…".into(),
            ..Shared::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = mpsc::sync_channel(24);
        let (background, cancelled, identity) = (shared.clone(), stop.clone(), id.clone());
        std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                background.lock().unwrap().status = "Device sync could not start.".into();
                return;
            };
            while !cancelled.load(Ordering::Relaxed) {
                let ticket = runtime.block_on(ticket(&config, &proxy));
                let needs_google = matches!(&ticket, Ok(None));
                if let Ok(Some(ticket)) = ticket {
                    background.lock().unwrap().needs_google = false;
                    if run(
                        &identity,
                        &ticket,
                        &current_label,
                        &background,
                        &receiver,
                        &cancelled,
                        &waker,
                    )
                    .is_err()
                        && !cancelled.load(Ordering::Relaxed)
                    {
                        log::warn!("Connect transport interrupted");
                    }
                }
                let mut status = background.lock().unwrap();
                let established = status.snapshot.is_some();
                if established {
                    status.dropped_at.get_or_insert_with(Instant::now);
                }
                status.snapshot = None;
                status.needs_google = needs_google;
                status.status = if needs_google {
                    "Sign in with the same Google account as your other devices."
                } else {
                    "Reconnecting to Vibefy Connect…"
                }
                .into();
                drop(status);
                waker.wake();
                while receiver.try_recv().is_ok() {}
                for _ in 0..(if established { 8 } else { 150 }) {
                    if cancelled.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        Self {
            name_input,
            label,
            id,
            shared,
            sender,
            stop,
            applied: None,
            released: None,
            pause_requested: None,
            applied_at: Instant::now(),
            disconnecting: None,
            needs_snapshot: true,
            interrupted_at: None,
            seeded_empty_revision: None,
            pending_seek: None,
            pending_volume: None,
        }
    }

    pub fn should_pause_output(&mut self, now: Instant) -> bool {
        if self
            .pause_requested
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(500))
        {
            return false;
        }
        self.pause_requested = Some(now);
        true
    }

    pub fn clear_output_pause(&mut self) {
        self.pause_requested = None;
    }

    // A minimized window may miss the entire gap between two snapshots.
    pub fn poll_connection(&self) -> (Option<Snapshot>, Option<Instant>) {
        let mut shared = self.shared.lock().unwrap();
        (shared.snapshot.clone(), shared.dropped_at.take())
    }

    #[cfg(test)]
    pub(crate) fn simulate_connection(&self, snapshot: Option<Snapshot>) {
        let mut shared = self.shared.lock().unwrap();
        if snapshot.is_none() {
            shared.dropped_at = Some(Instant::now());
        }
        shared.snapshot = snapshot;
    }

    pub fn snapshot(&self) -> Option<Snapshot> {
        self.shared.lock().unwrap().snapshot.clone()
    }
    pub fn remote_neighbour(&self, next: bool) -> Option<Option<LocalTrack>> {
        let shared = self.shared.lock().unwrap();
        let state = &shared.snapshot.as_ref()?.state;
        if state.output.as_deref()? == self.id {
            return None;
        }
        Some(
            state
                .neighbour_index(next)
                .and_then(|index| state.queue.get(index))
                .map(Track::display),
        )
    }
    pub fn notify_taste(&self) {
        let has_peer = self
            .shared
            .lock()
            .unwrap()
            .snapshot
            .as_ref()
            .is_some_and(|s| s.devices.len() > 1);
        if has_peer {
            let _ = self.sender.try_send(json!({"type":"taste-changed"}));
        }
    }
    pub fn take_taste_change(&self) -> bool {
        std::mem::take(&mut self.shared.lock().unwrap().taste_changed)
    }
    pub fn rename(&mut self, value: &str) {
        self.name_input = device_label(value);
        let mut label = self.label.lock().unwrap();
        if *label == self.name_input {
            return;
        }
        *label = self.name_input.clone();
        let _ = self
            .sender
            .try_send(json!({"type":"rename","name":self.name_input}));
    }

    pub fn status(&self) -> String {
        self.shared.lock().unwrap().status.clone()
    }
    pub fn needs_google(&self) -> bool {
        self.shared.lock().unwrap().needs_google
    }
    pub fn displayed_volume(&self, state: &State) -> u8 {
        self.pending_volume
            .filter(|(_, since)| since.elapsed() < Duration::from_secs(2))
            .map_or(state.volume, |(volume, _)| volume)
    }

    pub fn displayed_position(&self, snapshot: &Snapshot) -> u32 {
        let state = &snapshot.state;
        if let Some((_, queue_version, index, position, since)) = self.pending_seek
            && queue_version == state.queue_version
            && index == state.index
            && since.elapsed() < Duration::from_secs(2)
        {
            return if state.playing {
                position.saturating_add(since.elapsed().as_millis() as u32)
            } else {
                position
            };
        }
        snapshot.position()
    }

    pub fn send_at(&self, revision: u64, mut command: Value) -> bool {
        command["revision"] = json!(revision);
        self.sender.try_send(command).is_ok()
    }
}

async fn ticket(config: &std::path::Path, proxy: &ProxyConfig) -> anyhow::Result<Option<String>> {
    let session = crate::music_accounts::youtube_session(config, proxy).await?;
    let Some((_, token)) = session.stats_token(proxy).await? else {
        return Ok(None);
    };
    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .post(format!("https://{RELAY}/devices/ticket"))
        .bearer_auth(token)
        .send()
        .await?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Ok(None);
    }
    let response: Value = response.error_for_status()?.json().await?;
    let ticket = response["ticket"]
        .as_str()
        .filter(|ticket| ticket.len() <= 256)
        .ok_or_else(|| anyhow::anyhow!("Invalid device session ticket"))?;
    Ok(Some(ticket.to_owned()))
}

fn run(
    id: &str,
    ticket: &str,
    label: &Mutex<String>,
    shared: &Mutex<Shared>,
    receiver: &mpsc::Receiver<Value>,
    stop: &AtomicBool,
    waker: &Waker,
) -> anyhow::Result<()> {
    let mut request = format!("wss://{RELAY}/devices/session").into_client_request()?;
    request.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        format!("vibefy-device, {ticket}").parse()?,
    );
    let config = tungstenite::protocol::WebSocketConfig::default().max_message_size(Some(600_000));
    let (mut socket, _) = tungstenite::client::connect_with_config(request, Some(config), 0)?;
    if let MaybeTlsStream::Rustls(stream) = socket.get_mut() {
        stream
            .sock
            .set_read_timeout(Some(Duration::from_millis(40)))?;
        stream
            .sock
            .set_write_timeout(Some(Duration::from_secs(5)))?;
    }
    let name = label.lock().unwrap().clone();
    socket.send(Message::Text(json!({"type":"hello","id":id,"name":name,"kind":"desktop","compact":true,"resumeOutput":true}).to_string().into()))?;
    let mut last_ping = Instant::now();
    let mut last_response = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        while let Ok(command) = receiver.try_recv() {
            socket.send(Message::Text(command.to_string().into()))?;
        }
        if last_ping.elapsed() >= Duration::from_secs(10) {
            socket.send(Message::Text(json!({"type":"ping"}).to_string().into()))?;
            last_ping = Instant::now();
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                last_response = Instant::now();
                let packet: Value = serde_json::from_str(&text)?;
                if packet["type"] == "pong" {
                    continue;
                }
                let mut state = shared.lock().unwrap();
                match packet["type"].as_str() {
                    Some("session") => {
                        let full_queue = packet["state"].get("queue").is_some();
                        let mut next: Snapshot = serde_json::from_value(packet)?;
                        if !full_queue {
                            let previous = state
                                .snapshot
                                .as_ref()
                                .filter(|previous| {
                                    previous.state.queue_version == next.state.queue_version
                                })
                                .ok_or_else(|| anyhow::anyhow!("Missing Vibefy Connect queue"))?;
                            next.state.queue = previous.state.queue.clone();
                        }
                        next.received = Some(last_response);
                        state.snapshot = Some(next);
                        state.status = "Connected".into();
                    }
                    Some("taste-changed") => state.taste_changed = true,
                    Some("command_rejected") => {
                        state.status = "Session changed or action unavailable. Try again.".into()
                    }
                    _ => {}
                }
                drop(state);
                waker.wake();
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => last_response = Instant::now(),
            Err(tungstenite::Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(error) => return Err(error.into()),
        }
        anyhow::ensure!(
            last_response.elapsed() < Duration::from_secs(25),
            "Device connection timed out"
        );
    }
    let _ = socket.close(None);
    Ok(())
}

#[cfg(test)]
mod connect_preview_tests {
    use super::*;

    #[test]
    fn resume_requires_same_active_output_and_uninterrupted_intent() {
        let old: State = serde_json::from_value(json!({
            "revision": 8, "index": 0, "position": 36.0, "updatedAt": 1000, "output":"pc",
            "playing": true, "shuffle": false, "repeat": false, "volume": 80,
            "queue":[{"id":"abcdefghijk","title":"Test","artist":"Test","duration":120.0}]
        }))
        .unwrap();
        let mut next = old.clone();
        let uri = "vibefy:youtube:abcdefghijk";
        let brief = Duration::from_secs(2);
        let allowed = |s: &State| s.resume_after_drop(&old, "pc", uri, brief);
        assert!(!allowed(&next));
        next.playing = false;
        next.revision += 1;
        next.handoff = Some(json!({"device":null,"playing":true,"interrupted":true}));
        assert!(allowed(&next));
        assert!(!next.resume_after_drop(&old, "pc", uri, Duration::from_secs(15)));
        assert!(!next.resume_after_drop(&old, "phone", uri, brief));
        assert!(!next.resume_after_drop(&old, "pc", "vibefy:youtube:bcdefghijkl", brief));
        next.queue_version += 1;
        assert!(!allowed(&next));
        next.queue_version -= 1;
        next.handoff.as_mut().unwrap()["playing"] = json!(false);
        assert!(!allowed(&next));
        next.handoff = Some(json!({"device":"phone","playing":true}));
        assert!(!allowed(&next));
    }

    #[test]
    fn track_peek_uses_shared_play_order_and_repeat() {
        let queue = ["abcdefghijk", "bcdefghijkl", "cdefghijklm"]
            .map(|id| json!({"id": id, "title": id, "artist": "Test", "duration": 120.0}));
        let mut state: State = serde_json::from_value(json!({
            "revision": 1, "index": 2, "position": 42.0, "updatedAt": 1000,
            "playing": true, "shuffle": true, "repeat": false, "volume": 80,
            "queue": queue,
            "order": [1, 2, 0]
        }))
        .unwrap();
        assert_eq!(state.neighbour_index(false), Some(1));
        assert_eq!(state.neighbour_index(true), Some(0));
        state.index = 0;
        assert_eq!(state.neighbour_index(true), None);
        state.repeat = true;
        assert_eq!(state.neighbour_index(true), Some(1));
        state.index = 1;
        assert_eq!(state.neighbour_index(false), Some(0));
        state.order = None;
        assert_eq!(state.neighbour_index(false), Some(0));
        assert_eq!(state.neighbour_index(true), Some(2));
    }
}
