//! Short local leases. No account data, URLs or song names cross this channel.
use std::{
    fs,
    io::{Read, Write},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub const GAME: &str = "wheel-v3";
pub const APP: &str = "player-v3";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub session: u64,
    pub seq: u64,
    pub mode: u8,
    pub data: String,
}

fn parse(line: &str, time: u64) -> Option<Frame> {
    let mut parts = line.split(' ');
    let sent: u64 = parts.next()?.parse().ok()?;
    if time.checked_sub(sent)? > 3500 {
        return None;
    }
    let frame = Frame {
        session: parts.next()?.parse().ok()?,
        seq: parts.next()?.parse().ok()?,
        mode: parts.next()?.parse().ok()?,
        data: parts.next()?.to_owned(),
    };
    (frame.session > 0
        && frame.mode <= 3
        && parts.next().is_none()
        && frame.data.len() <= 24
        && frame.data.bytes().all(|c| c.is_ascii_lowercase()))
    .then_some(frame)
}

fn dir() -> Option<std::path::PathBuf> {
    let base = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    base.is_absolute().then(|| base.join("VibefyRadio"))
}

#[allow(dead_code)]
pub fn saved_volume() -> Option<u8> {
    let mut line = String::new();
    fs::File::open(dir()?.join("hud-v1"))
        .ok()?
        .take(129)
        .read_to_string(&mut line)
        .ok()?;
    let value = line.split_whitespace().nth(2)?.parse::<u8>().ok()?;
    (value <= 100).then_some(value)
}

pub fn read(name: &str) -> Option<Frame> {
    let mut text = String::new();
    fs::File::open(dir()?.join(name))
        .ok()?
        .take(129)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() > 128 {
        return None;
    }
    let time = now();
    let frame = parse(&text, time)?;
    if name == "hud-v1"
        && frame.mode > 0
        && time.saturating_sub(text.split_once(' ')?.0.parse().ok()?) > 500
    {
        return None;
    }
    Some(frame)
}

pub fn write(name: &str, frame: &Frame) -> std::io::Result<()> {
    let base = dir().ok_or(std::io::ErrorKind::NotFound)?;
    fs::create_dir_all(&base)?;
    let tmp = base.join(format!("{name}-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = write!(
        file,
        "{} {} {} {} {}",
        now(),
        frame.session,
        frame.seq,
        frame.mode,
        frame.data
    );
    drop(file);
    let result = result.and_then(|_| fs::rename(&tmp, base.join(name)));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_stale_future_or_unknown_frames() {
        assert!(parse("3000 71 8 1 n", 6500).is_some());
        for line in [
            "2999 71 8 1 n",
            "6501 71 8 1 n",
            "3000 71 8 5 n",
            "3000 71 8 1 a/b",
            "3000 0 8 1 n",
        ] {
            assert!(parse(line, 6500).is_none());
        }
    }
}
