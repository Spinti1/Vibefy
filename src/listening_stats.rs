//! Listening aggregates for a verified YouTube profile on this device.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const ORIGIN: &str = "https://vibefy-neon.vercel.app";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stats {
    #[serde(default)]
    pub(crate) years: BTreeMap<String, YearHighlights>,
    #[serde(default)]
    pub(crate) months: BTreeMap<String, Period>,
    pub milliseconds: u64,
    pub plays: u64,
    pub(crate) tracks: BTreeMap<String, Entry>,
    pub(crate) playlists: BTreeMap<String, Entry>,
    pub(crate) artists: BTreeMap<String, Entry>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Entry {
    pub label: String,
    milliseconds: u64,
    plays: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Period {
    pub milliseconds: u64,
    pub plays: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct YearHighlights {
    pub tracks: BTreeMap<String, Entry>,
    pub artists: BTreeMap<String, Entry>,
}

pub(crate) fn month_key() -> String {
    jiff::Timestamp::now().strftime("%Y-%m").to_string()
}

pub(crate) fn period(months: &BTreeMap<String, Period>, prefix: &str) -> Period {
    let mut total = Period::default();
    for (_, month) in months.iter().filter(|(k, _)| k.starts_with(prefix)) {
        total.milliseconds += month.milliseconds;
        total.plays += month.plays;
    }
    total
}

impl Entry {
    fn note(&mut self, label: &str, elapsed: u64, new_play: bool) {
        if self.label != label {
            self.label = label.into();
        }
        self.milliseconds += elapsed;
        self.plays += u64::from(new_play);
    }
}

impl Stats {
    pub fn path(root: &Path, scope: &str) -> PathBuf {
        root.join(format!("listening-stats-{scope}.json"))
    }

    pub async fn load(path: &Path) -> Result<Self, String> {
        match tokio::fs::read(path).await {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| "The listening stats file could not be read.".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("Listening stats could not be opened on this device.".into()),
        }
    }

    pub(crate) fn top(entries: &BTreeMap<String, Entry>) -> &str {
        entries
            .values()
            .max_by_key(|entry| (entry.plays, entry.milliseconds))
            .map_or("—", |entry| entry.label.as_str())
    }

    pub fn note(
        &mut self,
        now: &crate::app::NowPlaying,
        playlist: Option<(&str, &str)>,
        elapsed: u64,
        new_play: bool,
    ) {
        self.milliseconds += elapsed;
        self.plays += u64::from(new_play);
        let key = month_key();
        let year = self.years.entry(key[..4].to_owned()).or_default();
        year.tracks
            .entry(now.uri.clone())
            .or_default()
            .note(&now.title, elapsed, new_play);
        if let Some(artist) = now.artists.first().filter(|a| !a.name.is_empty()) {
            year.artists
                .entry(artist.name.to_lowercase())
                .or_default()
                .note(&artist.name, elapsed, new_play);
        }
        let month = self.months.entry(key).or_default();
        month.milliseconds += elapsed;
        month.plays += u64::from(new_play);
        self.tracks
            .entry(now.uri.clone())
            .or_default()
            .note(&now.title, elapsed, new_play);
        if let Some((id, title)) = playlist {
            self.playlists
                .entry(id.into())
                .or_default()
                .note(title, elapsed, new_play);
        }
        if let Some(artist) = now.artists.first().filter(|artist| !artist.name.is_empty()) {
            self.artists
                .entry(artist.name.to_lowercase())
                .or_default()
                .note(&artist.name, elapsed, new_play);
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct CloudTotals {
    pub(crate) months: Option<BTreeMap<String, Period>>,
    pub seconds: u64,
    pub plays: u64,
    pub songs: usize,
    pub playlists: usize,
    pub track: Option<String>,
    pub playlist: Option<String>,
    pub artist: Option<String>,
}

fn credential_name(scope: &str) -> anyhow::Result<String> {
    anyhow::ensure!(
        scope.len() == 64 && scope.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid listening profile"
    );
    Ok(format!("listening-stats-{scope}"))
}

pub(crate) fn fingerprint(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

async fn pair_device(
    config: &Path,
    scope: &str,
    client: &reqwest::Client,
    endpoint: &str,
    device: &str,
) -> anyhow::Result<()> {
    let proxy = crate::settings::ProxyConfig::Off;
    let session = crate::music_accounts::youtube_session(config, &proxy).await?;
    let (channel, token) = session
        .stats_token(&proxy)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Google authorization is unavailable"))?;
    let (account, _) = session.identity(&proxy).await?;
    anyhow::ensure!(fingerprint(&account) == scope, "Listening profile changed");
    let mut auth = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}"))?;
    auth.set_sensitive(true);
    client
        .post(endpoint)
        .header(reqwest::header::AUTHORIZATION, auth)
        .timeout(Duration::from_secs(20))
        .json(&serde_json::json!({"device": fingerprint(device), "channel": channel}))
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}

pub async fn sync(
    config: &Path,
    scope: &str,
    stats: Option<Stats>,
    linked: bool,
    google_ready: bool,
) -> anyhow::Result<Option<CloudTotals>> {
    let slot = credential_name(scope)?;
    let device = match crate::music_accounts::protected_named(config, slot.clone(), None).await? {
        Some(bytes) => String::from_utf8(bytes)?,
        None if google_ready => {
            let device = rand::random::<[u8; 32]>()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            crate::music_accounts::protected_named(
                config,
                slot,
                Some(Some(device.as_bytes().to_vec())),
            )
            .await?;
            device
        }
        None => return Ok(None),
    };
    let mut auth = reqwest::header::HeaderValue::from_str(&format!("VibefyDevice {device}"))?;
    auth.set_sensitive(true);
    let client = crate::http::build_collection_client(&crate::settings::ProxyConfig::Off)
        .map_err(anyhow::Error::msg)?;
    let endpoint = format!("{ORIGIN}/api/listening-stats/device");
    if !linked || stats.is_none() {
        let get = || {
            client
                .get(&endpoint)
                .header(reqwest::header::AUTHORIZATION, auth.clone())
                .timeout(Duration::from_secs(15))
        };
        let lookup = get().send().await?;
        if lookup.status() == reqwest::StatusCode::UNAUTHORIZED {
            if !google_ready {
                return Ok(None);
            }
            pair_device(config, scope, &client, &endpoint, &device).await?;
            if stats.is_none() {
                return Ok(Some(get().send().await?.error_for_status()?.json().await?));
            }
        } else {
            let lookup = lookup.error_for_status()?;
            if stats.is_none() {
                return Ok(Some(lookup.json().await?));
            }
        }
    }
    let Some(mut stats) = stats else {
        return Ok(None);
    };
    stats.tracks = stats
        .tracks
        .into_iter()
        .map(|(key, entry)| {
            let key = if let Some(id) = key.strip_prefix("vibefy:youtube:") {
                id.into()
            } else if key.starts_with("spotify:track:") || key.starts_with("vibefy:juicevault:") {
                key
            } else {
                fingerprint(&key)
            };
            (key, entry)
        })
        .collect();
    stats.playlists = stats
        .playlists
        .into_iter()
        .map(|(key, entry)| {
            (
                key.strip_prefix("local-collection:")
                    .unwrap_or(&key)
                    .to_owned(),
                entry,
            )
        })
        .collect();
    for entries in [&mut stats.tracks, &mut stats.playlists, &mut stats.artists] {
        *entries = std::mem::take(entries)
            .into_iter()
            .map(|(key, mut entry)| {
                let key = if key.is_empty() || key.chars().count() > 240 {
                    fingerprint(&key)
                } else {
                    key
                };
                entry.label = entry.label.chars().take(300).collect();
                (key, entry)
            })
            .collect();
    }
    let reply = client
        .put(endpoint)
        .header(reqwest::header::AUTHORIZATION, auth)
        .timeout(Duration::from_secs(15))
        .json(&stats)
        .send()
        .await?;
    if reply.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Ok(None);
    }
    Ok(Some(reply.error_for_status()?.json().await?))
}

pub(crate) struct Sample {
    uri: String,
    track_sequence: u64,
    seek_sequence: u64,
    position: u32,
    at: Instant,
    playing: bool,
    listened: u64,
}

impl Sample {
    pub fn advance(
        sample: &mut Option<Self>,
        now: &crate::app::NowPlaying,
        track_sequence: u64,
        seek_sequence: u64,
    ) -> Option<(u64, bool)> {
        let at = Instant::now();
        let playing = now.playing && !now.loading;
        let Some(last) = sample
            .as_mut()
            .filter(|last| last.uri == now.uri && last.track_sequence == track_sequence)
        else {
            *sample = Some(Self {
                uri: now.uri.clone(),
                track_sequence,
                seek_sequence,
                position: now.position_ms,
                at,
                playing,
                listened: 0,
            });
            return None;
        };
        let wall_time = at.duration_since(last.at);
        let advanced = u64::from(now.position_ms.saturating_sub(last.position));
        let continuous = playing
            && last.playing
            && last.seek_sequence == seek_sequence
            && wall_time <= Duration::from_secs(5)
            && advanced <= wall_time.as_millis() as u64 + 350;
        last.position = now.position_ms;
        last.at = at;
        last.playing = playing;
        last.seek_sequence = seek_sequence;
        if !continuous || advanced == 0 {
            return None;
        }
        let before = last.listened;
        last.listened += advanced;
        Some((advanced, before < 1000 && last.listened >= 1000))
    }
}

#[test]
fn listening_stats_calendar_ignores_undated_history() {
    let mut stats: Stats = serde_json::from_str(
        r#"{"milliseconds":1000,"plays":1,"tracks":{},"artists":{},"playlists":{}}"#,
    )
    .unwrap();
    assert!(stats.months.is_empty());
    assert_eq!(month_key().len(), 7);
    for (key, n) in [("2025-01", 2), ("2025-02", 3), ("2026-01", 7)] {
        stats.months.insert(
            key.to_owned(),
            Period {
                milliseconds: n * 1000,
                plays: n,
            },
        );
    }
    assert_eq!(period(&stats.months, "2025").plays, 5);
    assert_eq!(period(&stats.months, "2025-02").milliseconds, 3000);
}
