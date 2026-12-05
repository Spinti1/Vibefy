use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[derive(Default)]
pub(crate) struct Presence {
    initialized: bool,
    sender: Option<SyncSender<Option<(String, String)>>>,
    next_poll: Option<Instant>,
}

impl Presence {
    pub(crate) fn tick(
        &mut self,
        now: impl FnOnce() -> Option<crate::app::NowPlaying>,
        ctx: &egui::Context,
    ) {
        if !self.initialized {
            self.initialized = true;
            let id = std::env::var("VIBEFY_DISCORD_APP_ID")
                .ok()
                .or_else(|| option_env!("VIBEFY_DISCORD_APP_ID").map(str::to_owned));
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
        let delay = Duration::from_secs(5);
        if self
            .next_poll
            .is_none_or(|deadline| deadline <= Instant::now())
        {
            self.next_poll = Some(Instant::now() + delay);
            let activity = now()
                .filter(|track| track.playing && !track.loading)
                .map(|track| {
                    (
                        track.title.chars().take(120).collect(),
                        track.subtitle.chars().take(120).collect(),
                    )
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

fn run(id: &str, receive: mpsc::Receiver<Option<(String, String)>>) {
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
        if activity == last && Instant::now() < refresh {
            continue;
        }
        let Some(connected) = &mut pipe else { continue };
        nonce = nonce.wrapping_add(1);
        let value = activity.as_ref().map(|(song, artist)| json!({
            "type": 2, "details": song, "state": artist,
            "buttons": [{"label": "Vibefy on GitHub", "url": "https://github.com/Spinti1/Vibefy"}]
        }));
        let payload = json!({"cmd":"SET_ACTIVITY", "args":{"pid":std::process::id(),"activity":value}, "nonce":nonce.to_string()});
        if frame(connected, 1, payload.to_string().as_bytes())
            .and_then(|()| response(connected))
            .is_ok()
        {
            last = activity;
            refresh = Instant::now() + Duration::from_secs(30);
        } else {
            pipe = None;
        }
    }
}
