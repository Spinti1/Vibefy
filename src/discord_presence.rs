use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const APP_ID: &str = "1582498918942511126";
const LOGO: &str = "https://vibefy-neon.vercel.app/assets/icon.png";
const PREFERENCE: &str = "discord-presence.enabled";

#[derive(Clone, Debug)]
struct Song {
    title: String,
    artist: String,
    image: String,
    start: u64,
    duration: u64,
}

impl Song {
    fn same_activity(&self, other: &Self) -> bool {
        self.title == other.title
            && self.artist == other.artist
            && self.image == other.image
            && self.duration == other.duration
            && self.start.abs_diff(other.start) < 2
    }

    fn activity(&self) -> Value {
        let mut value = json!({
            "type": 2, "details": self.title,
            "assets": {"large_image":self.image, "large_text":self.title, "small_image":LOGO, "small_text":"Vibefy"},
            "timestamps":{"start":self.start},
            "buttons": [{"label": "Vibefy on GitHub", "url": "https://github.com/Spinti1/Vibefy"}]
        });
        if !self.artist.is_empty() {
            value["state"] = json!(self.artist);
        }
        if self.duration > 0 {
            value["timestamps"]["end"] = json!(self.start + self.duration);
        }
        value
    }
}

// Never send file paths, private playlist URLs or signed image parameters.
fn public_cover(image: &str) -> Option<String> {
    let url = reqwest::Url::parse(image).ok()?;
    (url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && image.len() <= 256
        && matches!(
            url.host_str()?,
            "i.scdn.co"
                | "i.ytimg.com"
                | "lh3.googleusercontent.com"
                | "yt3.ggpht.com"
                | "is1-ssl.mzstatic.com"
        ))
    .then(|| url.to_string())
}

#[derive(Default)]
pub(crate) struct Presence {
    pub(crate) enabled: bool,
    initialized: bool,
    sender: Option<SyncSender<Option<Song>>>,
    next_poll: Option<Instant>,
}

impl Presence {
    pub(crate) fn load(config: &std::path::Path) -> Self {
        let enabled = std::fs::read_to_string(config.join(PREFERENCE))
            .map(|s| s.trim() == "on")
            .unwrap_or_else(|_| std::env::var("VIBEFY_DISCORD_APP_ID").is_ok());
        Self {
            enabled,
            ..Self::default()
        }
    }

    pub(crate) fn set_enabled(
        &mut self,
        config: &std::path::Path,
        enabled: bool,
    ) -> io::Result<()> {
        std::fs::create_dir_all(config)?;
        std::fs::write(config.join(PREFERENCE), if enabled { "on" } else { "off" })?;
        *self = Self {
            enabled,
            ..Self::default()
        };
        Ok(())
    }

    pub(crate) fn tick(
        &mut self,
        now: impl FnOnce() -> Option<crate::app::NowPlaying>,
        ctx: &egui::Context,
    ) {
        if !self.enabled {
            return;
        }
        if !self.initialized {
            self.initialized = true;
            let id = std::env::var("VIBEFY_DISCORD_APP_ID")
                .ok()
                .or_else(|| Some(APP_ID.to_owned()));
            if let Some(id) = id.filter(|id| id.parse::<u64>().is_ok()) {
                let (send, receive) = mpsc::sync_channel(1);
                if std::thread::Builder::new()
                    .name("discord-presence".into())
                    .spawn(move || run(&id, receive))
                    .is_ok()
                {
                    self.sender = Some(send);
                }
            }
        }
        let Some(sender) = &self.sender else { return };
        let delay = Duration::from_secs(3);
        if self
            .next_poll
            .is_none_or(|deadline| deadline <= Instant::now())
        {
            self.next_poll = Some(Instant::now() + delay);
            let activity = now()
                .filter(|track| track.playing && !track.loading)
                .map(|track| {
                    let artist = if track.artists.is_empty() {
                        track.subtitle
                    } else {
                        track
                            .artists
                            .iter()
                            .map(|a| a.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default();
                    Song {
                        title: track.title.chars().take(120).collect(),
                        artist: artist.chars().take(120).collect(),
                        image: track
                            .art_url
                            .as_deref()
                            .and_then(public_cover)
                            .unwrap_or_else(|| LOGO.to_owned()),
                        start: now
                            .saturating_sub(Duration::from_millis(track.position_ms.into()))
                            .as_secs(),
                        duration: u64::from(track.duration_ms.div_ceil(1000)),
                    }
                });
            let _ = sender.try_send(activity);
        }
        ctx.request_repaint_after(delay);
    }
}

fn frame(pipe: &mut File, opcode: u32, body: &[u8]) -> io::Result<()> {
    let mut packet = Vec::with_capacity(8 + body.len());
    packet.extend(opcode.to_le_bytes());
    packet.extend((body.len() as u32).to_le_bytes());
    packet.extend(body);
    pipe.write_all(&packet)
}

fn connect(id: &str) -> io::Result<File> {
    let mut pipe = (0..10)
        .find_map(|slot| {
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!(r"\\.\pipe\discord-ipc-{slot}"))
                .ok()
        })
        .ok_or(io::ErrorKind::NotConnected)?;
    frame(
        &mut pipe,
        0,
        json!({"v":1,"client_id":id}).to_string().as_bytes(),
    )?;
    let ready = response(&mut pipe)?;
    if ready.get("evt").and_then(Value::as_str) != Some("READY") {
        return Err(io::ErrorKind::ConnectionRefused.into());
    }
    Ok(pipe)
}

fn response(pipe: &mut File) -> io::Result<Value> {
    loop {
        let mut header = [0; 8];
        pipe.read_exact(&mut header)?;
        let opcode = u32::from_le_bytes(header[..4].try_into().unwrap());
        let len = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
        if len > 64 * 1024 || opcode == 2 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = vec![0; len];
        pipe.read_exact(&mut bytes)?;
        if opcode == 3 {
            frame(pipe, 4, &bytes)?;
        } else if opcode == 1 {
            return serde_json::from_slice(&bytes).map_err(io::Error::other);
        }
    }
}

fn run(id: &str, receive: mpsc::Receiver<Option<Song>>) {
    let mut pipe = None;
    let mut last = None;
    let mut nonce = 0u64;
    let mut refresh = Instant::now();
    let mut retry = Instant::now();
    loop {
        let activity = match receive.recv_timeout(Duration::from_secs(20)) {
            Ok(value) => value,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if pipe.is_none() && activity.is_some() && Instant::now() >= retry {
            pipe = connect(id).ok();
            retry = Instant::now() + Duration::from_secs(20);
            refresh = Instant::now();
        }
        if activity.is_none() && last.is_none() {
            continue;
        }
        if activity
            .as_ref()
            .zip(last.as_ref())
            .is_some_and(|(a, b)| a.same_activity(b))
            && Instant::now() < refresh
        {
            continue;
        }
        let Some(connected) = &mut pipe else { continue };
        nonce = nonce.wrapping_add(1);
        let value = activity.as_ref().map(Song::activity);
        let payload = json!({"cmd":"SET_ACTIVITY", "args":{"pid":std::process::id(),"activity":value}, "nonce":nonce.to_string()});
        if frame(connected, 1, payload.to_string().as_bytes())
            .and_then(|()| response(connected))
            .is_ok_and(|reply| reply["evt"] != "ERROR" && reply["cmd"] == "SET_ACTIVITY")
        {
            last = activity;
            refresh = Instant::now() + Duration::from_secs(30);
        } else {
            pipe = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires running Discord Desktop"]
    fn discord_desktop_accepts_vibefy() {
        let _pipe = connect(APP_ID).expect("Discord READY");
    }
    #[test]
    fn listening_activity_uses_song_clock_and_only_public_covers() {
        assert!(public_cover("https://i.scdn.co/image/abc").is_some());
        assert!(public_cover("https://i.scdn.co/image/abc?token=private").is_none());
        assert!(public_cover("file:///private/cover.png").is_none());
        let song = Song {
            title: "Example".into(),
            artist: "Artist".into(),
            image: LOGO.into(),
            start: 1000,
            duration: 240,
        };
        let activity = song.activity();
        assert_eq!(activity["type"], 2);
        assert_eq!(activity["timestamps"]["end"], 1240);
        assert!(song.same_activity(&Song {
            start: 1001,
            ..song.clone()
        }));
        assert!(!song.same_activity(&Song {
            start: 1080,
            ..song.clone()
        }));
    }
}
