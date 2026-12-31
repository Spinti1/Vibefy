//! Optional mod preferences and built-in visualizer configuration.
use std::collections::BTreeSet;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::api::models::ArtistRef;
use crate::player::LocalTrack;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Id {
    Nyan,
    WaveLink,
    JuiceVault,
    Oneko,
    CatJam,
    YouTube,
    Vivy,
    TrackPeek,
    SoundVisualizer,
}

pub const ALL: [Id; 5] = [
    Id::JuiceVault,
    Id::TrackPeek,
    Id::Nyan,
    Id::CatJam,
    Id::Oneko,
];

impl Id {
    pub const fn is_visualizer(self) -> bool {
        matches!(self, Self::Vivy | Self::SoundVisualizer)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::SoundVisualizer => "SoundVisualizer",
            Self::Nyan => "Nyan Cat Progress Bar",
            Self::WaveLink => "WaveLink",
            Self::JuiceVault => "JuiceVault",
            Self::Oneko => "Oneko Cat",
            Self::CatJam => "Cat Jam Synced",
            Self::YouTube => "YouTube Playlist Import",
            Self::Vivy => "vivy",
            Self::TrackPeek => "Track Peek",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::SoundVisualizer => {
                "Six built-in audio-reactive modes adapted from CaYatur SoundVisualizer, using the existing audio tap."
            }
            Self::Nyan => {
                "The original Nyan Cat frames animate along a rainbow progress bar at the track's estimated tempo."
            }
            Self::JuiceVault => {
                "Search JuiceVault, connect your account and browse public or private playlists."
            }
            Self::WaveLink => {
                "Native SoundCloud search and playback. Public, unprotected tracks only; account libraries and private tracks are not supported."
            }
            Self::Oneko => "A tiny cat follows your pointer and sleeps when idle.",
            Self::CatJam => {
                "The original Cat Jam animation changes speed with the track's locally estimated BPM."
            }
            Self::YouTube => {
                "Import a public YouTube playlist into a local Vibefy collection. Plays the exact videos, without changing your Spotify library."
            }
            Self::Vivy => {
                "Native ridgeline and drifting ribbons, driven by live audio. Inspired by vivy; does not use Spotify's advance track analysis."
            }
            Self::TrackPeek => {
                "Peek at the previous and next tracks, and preview audio from a track's context menu without changing your queue. Inspired by Spotify Spice."
            }
        }
    }
    pub fn source(self) -> Option<&'static str> {
        match self {
            Self::SoundVisualizer => Some("https://github.com/CaYatur/SoundVisualizer"),
            Self::Nyan => Some("https://github.com/NoahClemmensen/spicetify-nyan-bar-synced"),
            Self::JuiceVault => Some("https://juicevault.xyz/"),
            Self::WaveLink => Some("https://github.com/xoft122/wavelink"),
            Self::Oneko => Some("https://github.com/kyrie25/spicetify-oneko"),
            Self::CatJam => Some("https://github.com/BlafKing/spicetify-cat-jam-synced"),
            Self::Vivy => Some("https://github.com/wairence/vivy"),
            Self::YouTube => None,
            Self::TrackPeek => Some("https://github.com/grasonchan/spotify-spice"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    #[serde(skip)]
    pub require_packages: bool,
    #[serde(skip)]
    pub ready_packages: BTreeSet<Id>,
    #[serde(deserialize_with = "read_ids")]
    pub installed: BTreeSet<Id>,
    pub unreleased_world: bool,
    #[cfg(windows)]
    pub game_radio: Option<bool>,
    #[cfg(windows)]
    pub cuts_radio: Option<bool>,
    #[cfg(windows)]
    #[serde(default)]
    pub radio_clock: bool,
    #[serde(deserialize_with = "read_ids")]
    pub enabled: BTreeSet<Id>,
    #[serde(deserialize_with = "read_visualizer")]
    pub visualizer: Option<Id>,
    pub visual_style: u8,
    pub intensity: f32,
    pub particles: bool,
    pub vivy: Option<VisualConfig>,
    pub soundvisualizer: Option<VisualConfig>,
    pub cat_jam_scale: f32,
}

// Removed/unknown visualizers must not invalidate the user's entire settings file.
fn read_visualizer<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<Option<Id>, D::Error> {
    let name = Option::<String>::deserialize(reader)?;
    Ok(name.and_then(|name| serde_json::from_value(serde_json::Value::String(name)).ok()))
}

fn read_ids<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<BTreeSet<Id>, D::Error> {
    let names = Vec::<String>::deserialize(reader)?;
    Ok(names
        .into_iter()
        .filter_map(|name| serde_json::from_value(serde_json::Value::String(name)).ok())
        .collect())
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            require_packages: false,
            ready_packages: BTreeSet::new(),
            installed: BTreeSet::new(),
            unreleased_world: false,
            #[cfg(windows)]
            game_radio: None,
            #[cfg(windows)]
            cuts_radio: None,
            #[cfg(windows)]
            radio_clock: false,
            enabled: BTreeSet::new(),
            visualizer: None,
            visual_style: 0,
            intensity: 0.0,
            particles: false,
            vivy: None,
            soundvisualizer: None,
            cat_jam_scale: 0.9,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualConfig {
    pub style: u8,
    pub intensity: f32,
    pub particles: bool,
    pub show_cover: bool,
    pub show_title: bool,
    pub brightness: f32,
    pub fps: u16,
    pub smoothing: f32,
    pub speed: f32,
    pub detail: u16,
    pub cover_scale: f32,
    pub artwork_colors: bool,
    pub juice_enabled: bool,
    pub juice_theme: u8,
    pub mirror_center: bool,
}
impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            style: 0,
            intensity: 1.0,
            particles: false,
            show_cover: true,
            show_title: true,
            brightness: 1.0,
            fps: 30,
            smoothing: 0.35,
            speed: 1.0,
            detail: 64,
            cover_scale: 1.0,
            artwork_colors: true,
            juice_enabled: true,
            juice_theme: 0,
            mirror_center: true,
        }
    }
}
impl VisualConfig {
    pub fn sanitized(mut self) -> Self {
        let finite = |v: f32, default: f32, min: f32, max: f32| {
            if v.is_finite() {
                v.clamp(min, max)
            } else {
                default
            }
        };
        self.intensity = finite(self.intensity, 1., 0.2, 3.);
        self.brightness = finite(self.brightness, 1., 0.2, 1.);
        self.smoothing = finite(self.smoothing, 0.35, 0., 1.);
        self.speed = finite(self.speed, 1., 0.25, 2.);
        self.cover_scale = finite(self.cover_scale, 1., 0.5, 1.6);
        self.juice_theme = self.juice_theme.min(5);
        self.detail = if matches!(self.style, 12..=15) {
            self.detail.clamp(16, 128)
        } else {
            self.detail.clamp(24, 96)
        };
        self.fps = self.fps.clamp(15, 60);
        self
    }
}
impl Preferences {
    pub fn cat_scale(&self) -> f32 {
        if self.cat_jam_scale.is_finite() {
            self.cat_jam_scale.clamp(0.5, 2.0)
        } else {
            0.9
        }
    }
    pub fn visual(&self, id: Id) -> VisualConfig {
        let fallback = VisualConfig {
            style: self.visual_style.min(1),
            intensity: if self.intensity.is_finite() && self.intensity > 0.0 {
                self.intensity.clamp(0.2, 3.0)
            } else {
                1.0
            },
            particles: self.particles,
            ..VisualConfig::default()
        };
        let mut config = match id {
            Id::SoundVisualizer => self.soundvisualizer.unwrap_or_default(),
            _ => self.vivy.unwrap_or(fallback),
        };
        if id == Id::SoundVisualizer
            && !matches!(config.style, 0 | 1 | 5 | 6 | 8 | 9 | 16..=39)
            && !(matches!(config.style, 12..=15) && self.active(Id::JuiceVault))
        {
            config.style = 0;
        }
        config.sanitized()
    }
    pub fn visual_mut(&mut self, id: Id) -> &mut VisualConfig {
        if id == Id::SoundVisualizer {
            return self.soundvisualizer.get_or_insert_with(Default::default);
        }
        let old = self.visual(id);
        self.vivy.get_or_insert(old)
    }
    pub fn available_visualizers(&self) -> impl Iterator<Item = Id> + use<> {
        [Id::Vivy, Id::SoundVisualizer].into_iter()
    }

    pub fn migrate_builtin_visualizers(&mut self) {
        if self.soundvisualizer.is_some() {
            self.soundvisualizer = Some(self.visual(Id::SoundVisualizer));
        }
        // Keep the legacy enum readable so existing profiles still deserialize.
        self.installed.remove(&Id::WaveLink);
        self.enabled.remove(&Id::WaveLink);
        self.ready_packages.remove(&Id::WaveLink);
        self.installed
            .retain(|id| !id.is_visualizer() && *id != Id::YouTube);
        self.enabled
            .retain(|id| !id.is_visualizer() && *id != Id::YouTube);
        self.ready_packages
            .retain(|id| !id.is_visualizer() && *id != Id::YouTube);
        if self.visualizer.is_some_and(|id| !id.is_visualizer()) {
            self.visualizer = None;
        }
    }
    pub fn active(&self, id: Id) -> bool {
        if id == Id::WaveLink {
            return false;
        }
        id.is_visualizer()
            || (self.installed.contains(&id)
                && self.enabled.contains(&id)
                && (!self.require_packages || self.ready_packages.contains(&id)))
    }
    pub fn set(&mut self, id: Id, enabled: bool) {
        if id.is_visualizer() || id == Id::WaveLink {
            return;
        }
        if enabled {
            self.installed.insert(id);
            self.enabled.insert(id);
        } else {
            self.enabled.remove(&id);
        }
    }
    pub fn uninstall(&mut self, id: Id) {
        if id.is_visualizer() {
            return;
        }
        self.enabled.remove(&id);
        self.installed.remove(&id);
        if self.visualizer == Some(id) {
            self.visualizer = None;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub title: String,
    pub source: String,
    pub tracks: Vec<LocalTrack>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub owner: Option<String>,
}

impl Collection {
    /// Older saved imports already contain video artwork; no reimport is needed.
    pub fn cover(&self) -> Option<&str> {
        self.image
            .as_deref()
            .filter(|url| safe_art_url(url))
            .or_else(|| {
                self.tracks.iter().find_map(|track| {
                    track
                        .cover_url
                        .as_deref()
                        .or(track.art_url.as_deref())
                        .or(track.art_small_url.as_deref())
                        .filter(|url| safe_art_url(url))
                })
            })
    }
}

#[derive(Clone, Debug)]
pub enum Request {
    YouTube(String),
    SoundCloud(String),
    SoundCloudPlaylist(String),
    JuiceVault(String),
}

#[derive(Clone, Debug)]
pub enum Command {
    LoadJuiceCatalog,
    CancelFetch,
    ReloadNow,
    ReloadLater,
    Enable(Id, bool),
    Uninstall(Id),
    FinishUninstall(Id),
    Fetch(Request),
    SaveCollection,
    DeleteCollection(usize),
    Play { tracks: Vec<LocalTrack>, index: u32 },
    ChooseVisualizer(Id),
    ChooseEffect { id: Id, style: u8 },
    Fullscreen,
    ConfigureVisual(VisualConfig),
    CatJamScale(f32),
    Host,
    PairNearby(crate::nearby::Device),
    Join(String),
    Leave,
    JamMonitor(bool),
    JamDetails,
    JamPlayQueue { index: usize, uri: String },
}

/// Accept source identities, never arbitrary URLs or shell fragments.
pub fn direct_url(uri: &str) -> Option<String> {
    if let Some(id) = uri.strip_prefix("vibefy:juicevault:") {
        return crate::music_accounts::uuid(id)
            .then(|| format!("https://api.juicevault.xyz/music/stream/{id}"));
    }
    if let Some(id) = uri.strip_prefix("vibefy:youtube:") {
        return valid_video_id(id).then(|| format!("https://www.youtube.com/watch?v={id}"));
    }
    let text = uri.strip_prefix("vibefy:soundcloud:")?;
    let url = reqwest::Url::parse(text).ok()?;
    (url.scheme() == "https"
        && url.host_str() == Some("soundcloud.com")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path().split('/').filter(|s| !s.is_empty()).count() == 2
        && url.query().is_none()
        && url.fragment().is_none())
    .then(|| url.to_string())
}
pub fn valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn safe_art_url(text: &str) -> bool {
    if crate::library_covers::valid(text) {
        return true;
    }
    reqwest::Url::parse(text).is_ok_and(|url| {
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && matches!(
                url.host_str(),
                Some(
                    "i.scdn.co"
                        | "api.juicevault.xyz"
                        | "i.ytimg.com"
                        | "img.youtube.com"
                        | "i1.sndcdn.com"
                        | "lh3.googleusercontent.com"
                        | "yt3.ggpht.com"
                        | "yt3.googleusercontent.com"
                )
            )
    })
}

/// Accept only canonical public set pages, never an arbitrary extractor URL.
pub fn soundcloud_set_url(input: &str) -> Option<String> {
    let s = input.trim();
    if s.len() > 500 || s.contains('\\') || s.contains("/../") || s.contains("/./") {
        return None;
    }
    let u = reqwest::Url::parse(s).ok()?;
    if u.scheme() != "https"
        || !matches!(
            u.host_str(),
            Some("soundcloud.com" | "www.soundcloud.com" | "m.soundcloud.com")
        )
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
        || u.query_pairs().any(|(k, _)| k == "secret_token")
    {
        return None;
    }
    let path = u.path().strip_prefix('/')?.trim_end_matches('/');
    let mut parts = path.split('/');
    let owner = parts.next()?;
    if parts.next()? != "sets" {
        return None;
    }
    let set = parts.next()?;
    if parts.next().is_some()
        || ![owner, set].iter().all(|v| {
            !v.is_empty()
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
    {
        return None;
    }
    Some(format!("https://soundcloud.com/{owner}/sets/{set}"))
}

pub fn playlist_url(text: &str) -> Result<String> {
    let url = reqwest::Url::parse(text.trim()).context("Paste a YouTube playlist URL")?;
    ensure!(
        url.scheme() == "https"
            && matches!(
                url.host_str(),
                Some("www.youtube.com" | "youtube.com" | "music.youtube.com")
            )
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none(),
        "Use a youtube.com playlist URL"
    );
    let id = url
        .query_pairs()
        .find(|(k, _)| k == "list")
        .map(|(_, v)| v.into_owned())
        .context("This URL has no playlist ID")?;
    ensure!(
        (10..=100).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
        "Invalid playlist ID"
    );
    Ok(format!("https://www.youtube.com/playlist?list={id}"))
}

pub fn parse_collection(
    value: &serde_json::Value,
    youtube: bool,
    source: String,
) -> Result<Collection> {
    let entries = value
        .get("entries")
        .and_then(|v| v.as_array())
        .context("The source returned no track list")?;
    let mut tracks = Vec::new();
    for entry in entries.iter().take(500) {
        let title = entry["title"].as_str().unwrap_or("");
        if title.is_empty()
            || matches!(title, "[Private video]" | "[Deleted video]")
            || entry["is_live"].as_bool() == Some(true)
            || entry["is_drm"].as_bool() == Some(true)
            || entry["has_drm"].as_bool() == Some(true)
            || matches!(
                entry["availability"].as_str(),
                Some("private" | "premium_only" | "subscriber_only" | "needs_auth")
            )
        {
            continue;
        }
        let uri = if youtube {
            let id = entry["id"].as_str().unwrap_or("");
            if !valid_video_id(id) {
                continue;
            }
            format!("vibefy:youtube:{id}")
        } else {
            format!(
                "vibefy:soundcloud:{}",
                entry["webpage_url"]
                    .as_str()
                    .or_else(|| entry["url"].as_str())
                    .unwrap_or("")
            )
        };
        if direct_url(&uri).is_none() {
            continue;
        }
        let artist = entry["artist"]
            .as_str()
            .filter(|a| !a.trim().is_empty())
            .or_else(|| entry["uploader"].as_str())
            .or_else(|| entry["channel"].as_str())
            .unwrap_or(if youtube { "YouTube" } else { "SoundCloud" });
        let (title, artist) =
            if youtube && entry["artist"].as_str().is_none_or(|a| a.trim().is_empty()) {
                crate::google_youtube::upload_credit(title, artist)
            } else {
                (title, artist)
            };
        let duration = entry["duration"]
            .as_f64()
            .filter(|d| d.is_finite() && *d > 0.0)
            .unwrap_or(0.0);
        let cover = source_thumbnail(entry, youtube);
        tracks.push(LocalTrack {
            uri,
            name: title.into(),
            title: title.into(),
            duration_ms: (duration * 1000.0).min(u32::MAX as f64) as u32,
            artists: vec![ArtistRef {
                name: artist.into(),
                ..Default::default()
            }],
            cover_url: cover.clone(),
            art_url: cover.clone(),
            art_small_url: cover,
            album: if youtube { "YouTube" } else { "SoundCloud" }.into(),
            ..Default::default()
        });
    }
    ensure!(
        !tracks.is_empty(),
        "No public playable tracks were returned. Private, removed or restricted items cannot be imported."
    );
    Ok(Collection {
        title: value["title"]
            .as_str()
            .unwrap_or(if youtube {
                "YouTube playlist"
            } else {
                "SoundCloud results"
            })
            .chars()
            .take(200)
            .collect(),
        source,
        tracks,
        image: value["thumbnail"]
            .as_str()
            .or_else(|| {
                value["thumbnails"]
                    .as_array()?
                    .iter()
                    .rev()
                    .find_map(|image| image["url"].as_str().filter(|url| safe_art_url(url)))
            })
            .filter(|url| safe_art_url(url))
            .map(str::to_owned),
        owner: value["uploader"]
            .as_str()
            .or_else(|| value["channel"].as_str())
            .filter(|name| !name.trim().is_empty())
            .map(|name| name.chars().take(200).collect()),
    })
}

/// Prefer the uploader's main thumbnail, never yt-dlp's numbered video frames.
pub fn source_thumbnail(entry: &serde_json::Value, youtube: bool) -> Option<String> {
    let mut candidates = Vec::new();
    if let Some(url) = entry["thumbnail"].as_str().filter(|url| safe_art_url(url)) {
        candidates.push((0u64, url));
    }
    if let Some(images) = entry["thumbnails"].as_array() {
        for image in images {
            if let Some(url) = image["url"].as_str().filter(|url| safe_art_url(url)) {
                candidates.push((
                    image["width"].as_u64().unwrap_or(0) * image["height"].as_u64().unwrap_or(0),
                    url,
                ));
            }
        }
    }
    candidates.sort_by_key(|(size, url)| {
        (
            crate::music::is_album_art(url),
            url.contains("default."),
            *size,
        )
    });
    let (_, url) = candidates.last()?;
    if youtube {
        let path = reqwest::Url::parse(url).ok()?.path().to_string();
        if path.rsplit('/').next().is_some_and(|name| {
            matches!(
                name,
                "0.jpg"
                    | "1.jpg"
                    | "2.jpg"
                    | "3.jpg"
                    | "mq1.jpg"
                    | "mq2.jpg"
                    | "mq3.jpg"
                    | "hq1.jpg"
                    | "hq2.jpg"
                    | "hq3.jpg"
            )
        }) {
            let id = entry["id"].as_str()?;
            return valid_video_id(id)
                .then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        }
    }
    Some(crate::music::artwork_url(url))
}

// Use the same public metadata service as mobile. Fall back to the local
// helper when the service times out, is offline, or has no usable links.
async fn cloud_search(query: &str, proxy: &crate::settings::ProxyConfig) -> Result<Collection> {
    let response = crate::http::build_collection_client(proxy)
        .map_err(anyhow::Error::msg)?
        .get("https://vibefy-neon.vercel.app/api/soundcloud/search")
        .query(&[("q", query)])
        .timeout(Duration::from_secs(5))
        .send()
        .await?
        .error_for_status()?;
    let data: serde_json::Value = response.json().await?;
    let mut list = soundcloud_collection(&data, format!("scsearch40:{query}"))?;
    list.tracks.retain(|t| direct_url(&t.uri).is_some());
    ensure!(!list.tracks.is_empty(), "No usable SoundCloud links");
    list.title = "SoundCloud results".into();
    Ok(list)
}

pub async fn fetch(request: Request, proxy: crate::settings::ProxyConfig) -> Result<Collection> {
    if let Request::JuiceVault(query) = &request {
        return crate::music_accounts::juice_search(
            &crate::http::Http::from_proxy(&proxy).map_err(anyhow::Error::msg)?,
            query,
        )
        .await;
    }
    if let Request::SoundCloudPlaylist(url) = &request {
        let source = soundcloud_set_url(url).context("Paste a public SoundCloud playlist link")?;
        let response = crate::http::build_collection_client(&proxy)
            .map_err(anyhow::Error::msg)?
            .get("https://vibefy-neon.vercel.app/api/import/soundcloud")
            .query(&[("url", &source)])
            .timeout(Duration::from_secs(30))
            .send()
            .await?;
        let status = response.status();
        let data: serde_json::Value = response
            .json()
            .await
            .context("SoundCloud import unavailable")?;
        ensure!(
            status.is_success(),
            "{}",
            data["detail"]
                .as_str()
                .unwrap_or("SoundCloud import unavailable")
        );
        return soundcloud_collection(&data, source);
    }
    if let Request::SoundCloud(query) = &request
        && (2..=160).contains(&query.trim().chars().count())
        && !query.contains("://")
        && let Ok(list) = cloud_search(query.trim(), &proxy).await
    {
        return Ok(list);
    }
    let binary = crate::player::find_yt_dlp_binary().context("yt-dlp is not installed")?;
    let (target, youtube) = match request {
        Request::JuiceVault(_) => unreachable!(),
        Request::SoundCloudPlaylist(_) => unreachable!(),
        Request::YouTube(url) => (playlist_url(&url)?, true),
        Request::SoundCloud(query) => {
            let query = query.trim();
            ensure!(
                !query.is_empty() && query.chars().count() <= 200,
                "Enter a SoundCloud search (up to 200 characters)"
            );
            (format!("scsearch40:{query}"), false)
        }
    };
    let mut command = tokio::process::Command::new(binary);
    command.args(crate::player::youtube_proxy_args(&proxy));
    command.args([
        "--ignore-config",
        "--no-warnings",
        "--skip-download",
        "--flat-playlist",
        "--ignore-errors",
        "--playlist-end",
        "500",
        "--socket-timeout",
        "10",
        "--retries",
        "1",
        "-J",
        "--",
        &target,
    ]);
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let output = tokio::time::timeout(Duration::from_secs(90), command.output())
        .await
        .context("The source took too long to respond")??;
    ensure!(
        output.status.success() || (!youtube && !output.stdout.is_empty()),
        "The source could not be loaded. Check the URL, availability and connection."
    );
    ensure!(
        output.stdout.len() <= 20_000_000,
        "The source returned too much data"
    );
    let data: serde_json::Value =
        serde_json::from_slice(&output.stdout).context("Invalid source response")?;
    parse_collection(&data, youtube, target)
}

fn soundcloud_collection(data: &serde_json::Value, source: String) -> Result<Collection> {
    let tracks = data["tracks"]
        .as_array()
        .context("Missing SoundCloud tracks")?;
    ensure!(
        tracks.len() <= 500,
        "SoundCloud import supports up to 500 tracks."
    );
    let entries: Vec<_> = tracks
        .iter()
        .map(|t| {
            serde_json::json!({
                "title": t["title"], "artist": t["artist"], "duration": t["duration"],
                "thumbnail": t["image"], "webpage_url": t["permalink"]
            })
        })
        .collect();
    let mut list = parse_collection(
        &serde_json::json!({
            "title": data["title"], "entries": entries
        }),
        false,
        source,
    )?;
    list.title = list.title.trim().chars().take(150).collect();
    if list.title.is_empty() || list.title == "SoundCloud results" {
        list.title = "SoundCloud playlist".into();
    }
    Ok(list)
}

pub fn source_error(stderr: &[u8]) -> &'static str {
    let text = String::from_utf8_lossy(stderr).to_ascii_lowercase();
    if text.contains("429") || text.contains("too many requests") {
        "The source is temporarily rate limiting requests. Try again later."
    } else if text.contains("timed out")
        || text.contains("timeout")
        || text.contains("unable to download")
        || text.contains("connection")
        || text.contains("name resolution")
        || text.contains("network is unreachable")
    {
        "Cannot reach the audio source. Check your connection and try again."
    } else if text.contains("drm") {
        "This track is DRM-protected and cannot be played in Vibefy. Choose a public, unprotected upload."
    } else if text.contains("geo") || text.contains("country") || text.contains("region") {
        "This track is not available in your region."
    } else {
        "This source is unavailable or restricted. Try another public, unprotected track."
    }
}

#[derive(Default)]
pub struct Runtime {
    #[cfg(windows)]
    pub(crate) radio: crate::game_radio::Radio,
    #[cfg(windows)]
    pub(crate) radio_installer: crate::game_radio::Installer,
    pub(crate) unreleased_world: crate::unreleased_world::State,
    pub modules: std::collections::BTreeMap<Id, std::sync::Arc<crate::mod_packages::Guest>>,
    pub package_busy: BTreeSet<Id>,
    pub package_pending: BTreeSet<Id>,
    pub package_errors: std::collections::BTreeMap<Id, String>,
    pub reload_notice: Option<Id>,
    pub reload_requested: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub settings_open: Option<Id>,
    pub artwork_checked: BTreeSet<String>,
    pub artwork_active: Option<String>,
    pub juice_catalog: crate::juice_catalog::State,
    pub juice_query: String,
    pub juice_result: Option<Collection>,
    pub juice_message: Option<String>,
    pub fetching_juice: bool,
    pub tempo_recording: Option<String>,
    pub tempo_bpm: Option<f32>,
    pub tempo_pending: bool,
    pub tempo_cache: std::collections::HashMap<String, Option<f32>>,
    pub filter: String,
    pub collections: Vec<Collection>,
    pub collections_revision: u64,
    pub analyser: crate::vis::WideAnalyser,
    pub ridges: std::collections::VecDeque<Vec<f32>>,
    pub audio_time: f64,
    pub history_time: f64,
    pub waveform: Vec<f32>,
    pub bands: Vec<f32>,
    pub juice_bins: Vec<f32>,
    pub visual_track: Option<String>,
    pub beat: BeatDetector,
    pub active_tracks: Vec<LocalTrack>,
    pub active_collection: Option<String>,
    pub query: String,
    pub youtube_url: String,
    pub busy: bool,
    pub request: u64,
    pub result: Option<Collection>,
    pub message: Option<String>,
    pub fullscreen: bool,
    pub was_fullscreen: bool,
    pub jam_message: Option<String>,
    pub jam_invite: String,
    pub jam_tracks: std::collections::HashMap<String, LocalTrack>,
    pub jam: Option<crate::jam::Session>,
    pub jam_monitor_open: bool,
    pub pending_sync: Option<(crate::jam::Snapshot, std::time::Instant)>,
    pub last_sync: Option<std::time::Instant>,
    pub last_play_attempt: Option<std::time::Instant>,
}

impl Runtime {
    /// Keep current bands and the last 24 Vivy frames without allocating each frame.
    pub fn update_visual_levels(&mut self, levels: &[f32], keep_history: bool) {
        self.bands.clear();
        self.bands.extend_from_slice(levels);
        if keep_history {
            let mut ridge = if self.ridges.len() >= 24 {
                self.ridges.pop_back().unwrap_or_default()
            } else {
                Vec::with_capacity(levels.len())
            };
            ridge.clear();
            ridge.extend_from_slice(levels);
            self.ridges.push_front(ridge);
        }
    }
}

pub fn load_collections(path: &std::path::Path) -> Vec<Collection> {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    // Enforce the bound while reading, before an oversized file is allocated.
    let mut bytes = Vec::new();
    if file.take(20_000_001).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    if bytes.len() > 20_000_000 {
        return Vec::new();
    }
    let Ok(collections) = serde_json::from_slice::<Vec<Collection>>(&bytes) else {
        return Vec::new();
    };
    collections
        .into_iter()
        .filter(|c| crate::personal_library::validate(c))
        .map(|mut c| {
            if playlist_url(&c.source).is_ok() {
                for t in &mut c.tracks {
                    if !t.uri.starts_with("vibefy:youtube:")
                        || t.artists.len() != 1
                        || t.artists[0].id.is_some()
                    {
                        continue;
                    }
                    let (title, credit) =
                        crate::google_youtube::upload_credit(&t.title, &t.artists[0].name);
                    if title != t.title && credit != t.artists[0].name {
                        let (name, artist) = (title.to_owned(), credit.to_owned());
                        t.name = name.clone();
                        t.title = name;
                        t.artists[0].name = artist;
                    }
                }
            }
            c
        })
        .collect()
}

/// Adaptive live onset detector; it does not claim a fixed BPM for every song.
#[derive(Default)]
pub struct BeatDetector {
    previous: f32,
    pub baseline: f32,
    pub pulse: f32,
    last: f64,
}
impl BeatDetector {
    pub fn step(&mut self, energy: f32, time: f64, elapsed: f32) {
        let energy = if energy.is_finite() {
            energy.max(0.0)
        } else {
            0.0
        };
        self.pulse *= (-elapsed.max(0.0) * 8.0).exp();
        let attack = energy - self.previous;
        self.previous = energy;
        if energy > 0.012
            && attack > (self.baseline * 0.17).max(0.006)
            && energy > self.baseline * 1.08
            && time - self.last > 0.15
        {
            self.pulse = 1.0;
            self.last = time;
        }
        let blend = 1.0 - (-elapsed.clamp(0.0, 0.2) * 2.0).exp();
        self.baseline += blend * (energy - self.baseline);
    }
}

#[test]
fn soundcloud_playlist_import_is_public_ordered_and_persistent() {
    let url = soundcloud_set_url("https://m.soundcloud.com/user/sets/test?si=abc").unwrap();
    assert_eq!(url, "https://soundcloud.com/user/sets/test");
    assert!(soundcloud_set_url("https://soundcloud.com/user/sets/test?secret_token=x").is_none());
    assert!(soundcloud_set_url("https://soundcloud.com.example.org/user/sets/test").is_none());
    let t = serde_json::json!({"title":"Test","artist":"Example","permalink":"https://soundcloud.com/user/test"});
    let list =
        soundcloud_collection(&serde_json::json!({"tracks":[t,t],"title":"Test"}), url).unwrap();
    assert_eq!(list.tracks.len(), 2);
    assert!(crate::personal_library::validate(&list));
}
