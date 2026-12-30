//! YouTube playback engine for Spotifast fork.
//!
//! Replaces librespot with a YouTube audio streaming player.
//! Uses `yt-dlp` to query and resolve audio stream URLs, fetches the stream,
//! decodes with Symphonia, and outputs via the Rodio / fastframe-audio sink.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Cursor;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use sha1::{Digest, Sha1};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use symphonia::core::audio::SampleBuffer;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::api::models::ArtistRef;
use crate::recording_match::{Recording, Reference, SourceKind};
use crate::sink::{
    AudioControl, Converter, NUM_CHANNELS, RodioSink, SAMPLE_RATE, Sink, VolumeGetter,
};
use crate::vis::AudioTap;

/// Finds the `yt-dlp` binary in the application folder, PATH, or common Windows directories.
pub fn find_yt_dlp_binary() -> Option<PathBuf> {
    // 0. Check alongside the running executable first (portable mode)
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(parent) = current_exe.parent() {
            let candidate = parent.join("yt-dlp.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
            let candidate_no_ext = parent.join("yt-dlp");
            if candidate_no_ext.is_file() {
                return Some(candidate_no_ext);
            }
        }
    }

    // 1. Try running yt-dlp from PATH
    let mut cmd = std::process::Command::new("yt-dlp");
    cmd.arg("--version");
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    if let Ok(output) = cmd.output() {
        if output.status.success() {
            return Some(PathBuf::from("yt-dlp"));
        }
    }

    // 2. On Windows, check common Python Scripts and AppData directories
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let local_path = PathBuf::from(&local_app_data);
            // Search in LOCALAPPDATA\Python\*\Scripts\yt-dlp.exe
            let python_dir = local_path.join("Python");
            if let Ok(entries) = std::fs::read_dir(&python_dir) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("Scripts").join("yt-dlp.exe");
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
            // Search in LOCALAPPDATA\Programs\Python\Python*\Scripts\yt-dlp.exe
            let programs_python = local_path.join("Programs").join("Python");
            if let Ok(entries) = std::fs::read_dir(&programs_python) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("Scripts").join("yt-dlp.exe");
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
        if let Ok(user_profile) = std::env::var("USERPROFILE") {
            let scoop_candidate = PathBuf::from(&user_profile)
                .join("scoop")
                .join("shims")
                .join("yt-dlp.exe");
            if scoop_candidate.is_file() {
                return Some(scoop_candidate);
            }
            let pip_user_candidate = PathBuf::from(&user_profile)
                .join("AppData")
                .join("Roaming")
                .join("Python")
                .join("Scripts")
                .join("yt-dlp.exe");
            if pip_user_candidate.is_file() {
                return Some(pip_user_candidate);
            }
        }
    }

    None
}

#[derive(Clone, Debug)]
pub struct EngineConfig {
    pub device_name: String,
    pub bitrate_kbps: u16,
    pub normalisation: bool,
    pub autoplay: bool,
    pub gapless: bool,
    pub crossfade_seconds: u8,
    pub audio_device: Option<String>,
    pub initial_volume: u16,
    pub volume_dir: PathBuf,
    pub audio_cache_dir: Option<PathBuf>,
    pub audio_cache_limit: Option<u64>,
    pub buffer_ms: u32,
    pub tap: Arc<AudioTap>,
    pub eq: crate::eq::SharedEq,
    pub proxy: crate::settings::ProxyConfig,
    pub local_files: Option<PathBuf>,
}

impl EngineConfig {
    pub fn device_id(&self) -> String {
        hex(&Sha1::digest(self.device_name.as_bytes()))
    }

    pub fn open_cache(&self) -> Result<()> {
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Playback {
    #[default]
    Stopped,
    Loading,
    Playing,
    Paused,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Off,
    Context,
    Track,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Context,
            Self::Context => Self::Track,
            Self::Track => Self::Off,
        }
    }

    pub fn api_name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Context => "context",
            Self::Track => "track",
        }
    }

    pub fn from_api(name: &str) -> Self {
        match name {
            "track" => Self::Track,
            "context" => Self::Context,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalTrack {
    pub uri: String,
    pub name: String,
    pub title: String,
    pub album: String,
    pub album_name: String,
    pub artists: Vec<ArtistRef>,
    pub duration_ms: u32,
    pub cover_url: Option<String>,
    pub art_url: Option<String>,
    pub art_small_url: Option<String>,
    pub is_episode: bool,
}

impl LocalTrack {
    pub fn has_recording_metadata(&self) -> bool {
        if crate::addons::direct_url(&self.uri).is_some() {
            return !self.title.trim().is_empty();
        }
        !self.title.trim().is_empty()
            && self
                .artists
                .iter()
                .any(|artist| !artist.name.trim().is_empty() && artist.name != "Unknown Artist")
    }

    pub fn artist_names(&self) -> String {
        crate::api::models::join_names(self.artists.iter().map(|a| a.name.as_str()))
    }

    pub fn to_playable_item(&self) -> crate::api::models::PlayableItem {
        let images = if let Some(url) = self.cover_url.as_ref().or(self.art_url.as_ref()) {
            vec![crate::api::models::Image {
                url: url.clone(),
                width: Some(300),
                height: Some(300),
            }]
        } else if let Some(url) = &self.art_small_url {
            vec![crate::api::models::Image {
                url: url.clone(),
                width: Some(64),
                height: Some(64),
            }]
        } else {
            Vec::new()
        };

        let album_name = if !self.album.is_empty() {
            self.album.clone()
        } else if !self.album_name.is_empty() {
            self.album_name.clone()
        } else {
            "YouTube Audio".to_string()
        };

        let album = crate::api::models::Album {
            name: album_name,
            images,
            ..Default::default()
        };

        let raw_id = extract_spotify_id(&self.uri);
        let id = if raw_id.is_empty() || self.uri.starts_with("vibefy:") {
            None
        } else {
            Some(raw_id)
        };
        let track_name = if !self.name.is_empty() {
            self.name.clone()
        } else if !self.title.is_empty() {
            self.title.clone()
        } else {
            "Track".to_string()
        };

        crate::api::models::PlayableItem::Track(crate::api::models::Track {
            id,
            name: track_name,
            uri: self.uri.clone(),
            duration_ms: self.duration_ms,
            artists: self.artists.clone(),
            album: Some(album),
            is_playable: Some(true),
            ..Default::default()
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct LocalState {
    pub quality: Option<String>,
    pub natural_end: bool,
    pub source: Option<PlaybackSource>,
    pub playback: Playback,
    pub track: Option<LocalTrack>,
    pub previous_track: Option<LocalTrack>,
    pub shuffle_next: Option<LocalTrack>,
    pub shuffle_upcoming: Option<Vec<usize>>,
    pub manual_queue_count: usize,
    pub position_ms: u32,
    pub position_at: Option<Instant>,
    pub volume: u16,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub connected: bool,
    pub username: String,
    pub error: Option<String>,
    pub queue: Vec<String>,
    pub queue_tracks: Vec<LocalTrack>,
    pub queue_index: usize,
    pub loading: bool,
    pub track_sequence: u64,
    pub seek_sequence: u64,
}

#[derive(Clone, Debug)]
pub struct PlaybackSource {
    pub youtube_id: String,
    pub title: String,
    pub duration_ms: u32,
}

impl LocalState {
    pub(crate) fn upcoming_indices(&self) -> impl Iterator<Item = usize> + '_ {
        let start = self
            .queue_index
            .saturating_add(1)
            .min(self.queue_tracks.len());
        let end = if self.shuffle_upcoming.is_some() {
            start
                .saturating_add(self.manual_queue_count)
                .min(self.queue_tracks.len())
        } else {
            self.queue_tracks.len()
        };
        (start..end).chain(self.shuffle_upcoming.iter().flatten().copied())
    }

    /// Reserve shuffle's next recording so the player and Track Peek agree.
    pub fn plan_shuffle_next(&mut self) {
        self.shuffle_next = None;
        if let Some(order) = &self.shuffle_upcoming {
            self.shuffle_next = order
                .first()
                .and_then(|index| self.queue_tracks.get(*index))
                .cloned();
            return;
        }
        if !self.shuffle || self.queue_tracks.len() < 2 {
            return;
        }
        let current = self.queue_index.min(self.queue_tracks.len() - 1);
        let pick = rand::random_range(0..self.queue_tracks.len() - 1);
        let index = if pick >= current { pick + 1 } else { pick };
        self.shuffle_next = self.queue_tracks.get(index).cloned();
    }

    /// The same upcoming recording used by transport Next, including manual inserts.
    pub fn next_track(&self) -> Option<&LocalTrack> {
        if self.manual_queue_count > 0 && self.queue_index + 1 < self.queue_tracks.len() {
            return self.queue_tracks.get(self.queue_index + 1);
        }
        if self.shuffle {
            if let Some(order) = &self.shuffle_upcoming {
                return order
                    .first()
                    .and_then(|index| self.queue_tracks.get(*index));
            }
            return self.shuffle_next.as_ref().and_then(|planned| {
                self.queue_tracks
                    .iter()
                    .enumerate()
                    .find(|(i, t)| *i != self.queue_index && t.uri == planned.uri)
                    .map(|(_, track)| track)
            });
        }
        self.queue_tracks.get(self.queue_index + 1).or_else(|| {
            (self.repeat == RepeatMode::Context)
                .then(|| self.queue_tracks.first())
                .flatten()
        })
    }

    pub fn is_active(&self) -> bool {
        self.connected && !matches!(self.playback, Playback::Stopped)
    }

    // The catalogue length is a matching reference. Keep it intact for retries.
    pub fn playback_duration_ms(&self) -> u32 {
        self.source
            .as_ref()
            .map(|source| source.duration_ms)
            .filter(|duration| *duration > 0)
            .unwrap_or_else(|| self.track.as_ref().map_or(0, |track| track.duration_ms))
    }

    pub fn position_now(&self) -> u32 {
        if self.playback != Playback::Playing || self.loading || !self.connected {
            return self.position_ms;
        }
        let Some(at) = self.position_at else {
            return self.position_ms;
        };
        let duration = self.playback_duration_ms();
        let elapsed = at.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
        if duration > 0 {
            self.position_ms.saturating_add(elapsed).min(duration)
        } else {
            self.position_ms.saturating_add(elapsed)
        }
    }

    pub fn interrupted(&self) -> Option<Interrupted> {
        self.track.as_ref().map(|track| Interrupted {
            track: track.clone(),
            position_ms: self.position_now(),
        })
    }
}

#[cfg(test)]
mod shuffle_peek_tests {
    use super::*;

    fn tracks() -> Vec<LocalTrack> {
        ["a", "b", "c", "d"]
            .into_iter()
            .map(|id| LocalTrack {
                uri: id.into(),
                title: id.into(),
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn shuffle_peek_loading_a_shuffled_context_syncs_the_mode_and_reserved_next() {
        let mut queue = QueueState {
            tracks: tracks(),
            shuffle: true,
            repeat: RepeatMode::Context,
            ..Default::default()
        };
        let mut state = LocalState::default();
        for current in 0..queue.tracks.len() {
            queue.current_index = current;
            queue.sync_local(&mut state);
            assert!(state.shuffle);
            assert_eq!(state.repeat, RepeatMode::Context);
            for _ in 0..32 {
                state.plan_shuffle_next();
                let shown = state
                    .next_track()
                    .expect("a different recording is available");
                let index = queue
                    .next_index(false, state.shuffle_next.as_ref().map(|t| t.uri.as_str()))
                    .unwrap();
                assert_ne!(index, current);
                assert_eq!(shown.uri, queue.tracks[index].uri);
            }
        }
    }

    #[test]
    fn shuffle_peek_manual_queue_precedes_the_shuffle_reservation() {
        let mut queue = QueueState {
            tracks: tracks(),
            shuffle: true,
            manual_queue_count: 2,
            ..Default::default()
        };
        let mut state = LocalState::default();
        queue.sync_local(&mut state);
        state.shuffle_next = Some(queue.tracks[3].clone());
        assert_eq!(state.next_track().unwrap().uri, "b");
        assert_eq!(queue.next_index(false, Some("d")), Some(1));
        queue.current_index = 1;
        queue.manual_queue_count = 1;
        queue.sync_local(&mut state);
        assert_eq!(state.next_track().unwrap().uri, "c");
        assert_eq!(queue.next_index(false, Some("d")), Some(2));
    }

    #[test]
    fn ordered_shuffle_queue_uses_the_visible_order_and_restores_playlist_order() {
        let mut queue = QueueState {
            tracks: tracks(),
            current_index: 1,
            shuffle: true,
            shuffle_order: Some(vec![3, 2, 0]),
            ..Default::default()
        };
        assert!(queue.move_context_row(0, 2, "d"));
        assert_eq!(queue.shuffle_order.as_deref(), Some([2, 0, 3].as_slice()));
        assert!(queue.move_context_row(2, 1, "d"));
        let mut state = LocalState::default();
        queue.sync_local(&mut state);
        assert_eq!(state.next_track().unwrap().uri, "c");
        assert_eq!(queue.next_index(false, None), Some(2));
        queue.select_shuffle_row(2);
        queue.current_index = 2;
        assert_eq!(queue.next_index(false, None), Some(3));
        queue.shuffle = false;
        queue.reset_shuffle();
        queue.sync_local(&mut state);
        assert_eq!(state.next_track().unwrap().uri, "d");
        assert_eq!(
            queue
                .tracks
                .iter()
                .map(|track| track.uri.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c", "d"]
        );
        queue.current_index = 0;
        queue.manual_queue_count = 1;
        queue.manual_positions = vec![1];
        assert!(!queue.move_context_row(1, 0, "b"));
        assert!(queue.move_context_row(1, 0, "d"));
        queue.sync_local(&mut state);
        assert_eq!(state.queue, ["b", "d", "c"]);
    }

    #[test]
    fn shuffle_peek_rejects_stale_reservations_and_preserves_repeat_rules() {
        let mut queue = QueueState {
            tracks: tracks(),
            shuffle: true,
            current_index: 2,
            ..Default::default()
        };
        for plan in [None, Some("missing"), Some("c")] {
            for _ in 0..32 {
                assert_ne!(queue.next_index(false, plan), Some(2));
            }
        }
        queue.repeat = RepeatMode::Track;
        assert_eq!(queue.next_index(true, Some("d")), Some(2));
        assert_eq!(queue.next_index(false, Some("d")), Some(3));
        queue.shuffle = false;
        queue.current_index = 3;
        assert_eq!(queue.next_index(false, None), None);
        queue.repeat = RepeatMode::Context;
        assert_eq!(queue.next_index(false, None), Some(0));
        queue.tracks.clear();
        assert_eq!(queue.next_index(false, None), None);
    }
}

#[derive(Clone, Debug)]
pub struct Interrupted {
    pub track: LocalTrack,
    pub position_ms: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadSpec {
    pub play: bool,
    pub autoplay: bool,
    pub position_ms: u32,
    pub uris: Vec<String>,
    pub offset_uri: Option<String>,
    pub offset_index: Option<u32>,
    pub context_uri: Option<String>,
    pub shuffle: Option<bool>,
    pub repeat: Option<RepeatMode>,
    pub track: Option<LocalTrack>,
    pub queue_tracks: Vec<LocalTrack>,
}

#[derive(Clone, Debug)]
pub enum PlaybackResume {
    Context { uri: String, position_ms: u32 },
    Track { uri: String, position_ms: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerCommand {
    #[cfg(windows)]
    RadioJump(usize, u32, String),
    #[cfg(windows)]
    RadioNext(usize, String),
    #[cfg(windows)]
    StartCuts(Vec<LocalTrack>),
    #[cfg(windows)]
    LeaveCuts {
        play: bool,
    },
    UpdateMetadata(LocalTrack),
    MetadataFailed(String),
    Toggle,
    /// Idempotent shared playback intent; repeated commands cannot toggle it back.
    SetPlaying(bool),
    Next,
    Previous,
    Seek(u32),
    Volume(u16),
    VolumePreview(u16),
    Shuffle(bool),
    Repeat(RepeatMode),
    ClearQueue,
    AddToQueue(String),
    AddResolvedToQueue(LocalTrack),
    SkipTo(usize),
    SkipToUri(String),
    MoveContextQueueRow {
        from: usize,
        to: usize,
        uri: String,
    },
    Transfer,
    Load(LoadSpec),
}

#[derive(Clone, Debug)]
pub struct LocalProgress {
    pub track_sequence: u64,
    pub seek_sequence: u64,
    pub position_ms: u32,
    pub at: Instant,
}
impl LocalProgress {
    pub fn apply(&self, state: &mut LocalState) -> bool {
        if state.playback != Playback::Playing
            || state.loading
            || !state.connected
            || state.track_sequence != self.track_sequence
            || state.seek_sequence != self.seek_sequence
            || state.position_at.is_some_and(|at| at > self.at)
        {
            return false;
        }
        state.position_ms = self.position_ms;
        state.position_at = Some(self.at);
        true
    }
}
pub fn replace_progress(slot: &Mutex<Option<LocalProgress>>, progress: LocalProgress) -> bool {
    let mut latest = slot.lock().unwrap_or_else(|e| e.into_inner());
    let wake = latest.is_none();
    *latest = Some(progress);
    wake
}

#[derive(Clone, Debug)]
pub enum EngineEvent {
    State(LocalState),
    Progress(LocalProgress),
    AudioDevice { name: String, id: String },
    SessionEnded,
}

pub type Notify = Arc<dyn Fn(EngineEvent) + Send + Sync>;

#[derive(Clone)]
pub struct KeptPlayer {
    pub state: Arc<Mutex<LocalState>>,
}

impl KeptPlayer {
    pub fn stop(&self) {}
    pub fn toggle(&self) -> bool {
        false
    }
    pub fn has_song(&self) -> bool {
        self.state
            .lock()
            .ok()
            .and_then(|s| s.track.clone())
            .is_some()
    }
}

#[derive(Clone)]
pub struct Heard {
    state: Arc<Mutex<LocalState>>,
}

impl Heard {
    #[cfg(test)]
    pub(crate) fn at(volume: u16) -> Self {
        Self {
            state: Arc::new(Mutex::new(LocalState {
                volume,
                ..Default::default()
            })),
        }
    }

    pub fn level(&self) -> u16 {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).volume
    }
}

enum AudioWorkerCmd {
    Play {
        input: Box<dyn MediaSource>,
        start_pos_ms: u32,
        generation: u64,
    },
    Pause,
    Resume,
    Seek(u32),
    Stop,
}

enum WorkerEvent {
    TrackEnded { generation: u64 },
}

fn publish_audio_position(
    state: &mut LocalState,
    current: u64,
    expected: u64,
    position: u32,
) -> bool {
    if current != expected || state.playback != Playback::Playing || state.loading {
        return false;
    }
    state.position_ms = position;
    state.position_at = Some(Instant::now());
    true
}

#[cfg(windows)]
static RADIO_MATCHES: std::sync::Mutex<Option<HashMap<String, CachedMatch>>> = Mutex::new(None);
#[cfg(windows)]
pub(crate) fn set_radio_library(linked: bool) {
    RADIO_LIBRARY_LINKED.store(linked, Ordering::Release);
    if !linked {
        if let Ok(mut snapshot) = RADIO_MATCHES.lock() {
            *snapshot = None;
        }
        return;
    }
    tokio::task::spawn_blocking(|| {
        let path = crate::paths::AppDirs::installed()
            .state
            .join("youtube_cache.json");
        let matches = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        if let Ok(mut snapshot) = RADIO_MATCHES.lock()
            && RADIO_LIBRARY_LINKED.load(Ordering::Acquire)
        {
            *snapshot = matches;
        }
    });
}
#[cfg(windows)]
pub(crate) static RADIO_LIBRARY_LINKED: AtomicBool = AtomicBool::new(false);

// Unlike desktop, the standalone radio has no metadata enrichment callback.
pub(crate) fn standalone_radio() -> bool {
    static RADIO: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *RADIO.get_or_init(|| {
        cfg!(windows)
            && std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--radio-tablet"))
    })
}
fn radio_direct_id(track: &LocalTrack) -> bool {
    standalone_radio()
        && track
            .uri
            .strip_prefix("vibefy:youtube:")
            .is_some_and(crate::addons::valid_video_id)
}

fn audio_failed(
    state: &Mutex<LocalState>,
    notify: &Notify,
    generation: &AtomicU64,
    expected: u64,
    message: &str,
) {
    let mut state = state.lock().unwrap_or_else(|e| e.into_inner());
    if generation.load(Ordering::SeqCst) != expected {
        return;
    }
    // Keep the last confirmed audible position, rather than advancing a clock
    // while an unresponsive output was not consuming sound.
    state.position_at = None;
    state.playback = Playback::Stopped;
    state.loading = false;
    state.source = None;
    state.error = Some(message.into());
    notify(EngineEvent::State(state.clone()));
}

fn audio_ended(state: &mut LocalState, current: u64, expected: u64) -> bool {
    if current != expected {
        return false;
    }
    if state.playback == Playback::Paused {
        state.source = None;
        state.position_at = None;
        return false;
    }
    state.playback == Playback::Playing
}

/// Continue past unavailable recordings, but stop after three consecutive failures.
/// A generation is handled once so polling cannot skip multiple queue entries.
#[derive(Default)]
struct UnavailableRecovery {
    handled: Option<u64>,
    consecutive: u8,
}

impl UnavailableRecovery {
    fn should_advance(&mut self, generation: u64, playback: Playback, error: Option<&str>) -> bool {
        if playback == Playback::Playing {
            self.consecutive = 0;
        }
        if playback != Playback::Stopped || self.handled == Some(generation) {
            return false;
        }
        let unavailable = error.is_some_and(|error| {
            matches!(
                error,
                "Radio: missing recording details" | "Radio: recording start timed out"
            ) || error.contains("This source is unavailable or restricted.")
                || error.contains("This track is not available in your region.")
                || error.contains("This track is DRM-protected and cannot be played in Vibefy.")
                || error.contains("No matching YouTube recording found after comparing")
        });
        if !unavailable {
            return false;
        }
        self.handled = Some(generation);
        self.consecutive = self.consecutive.saturating_add(1);
        self.consecutive < 3
    }
}

#[derive(Clone, Debug, Default)]
pub struct QueueState {
    pub tracks: Vec<LocalTrack>,
    pub current_index: usize,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub manual_queue_count: usize,
    shuffle_order: Option<Vec<usize>>,
    shuffle_history: Vec<usize>,
    manual_positions: Vec<usize>,
}

#[cfg(all(test, windows))]
#[test]
fn game_radio_promotes_one_track_without_duplicates() {
    let mut q = QueueState::default();
    q.tracks = (0..5)
        .map(|i| LocalTrack {
            uri: i.to_string(),
            ..Default::default()
        })
        .collect();
    q.current_index = 2;
    q.manual_queue_count = 1;
    q.manual_positions = vec![3];
    q.shuffle = true;
    q.shuffle_order = Some(vec![4, 0]);
    assert!(!q.radio_next(0, "old"));
    assert!(q.radio_next(0, "0"));
    assert_eq!(q.tracks[q.current_index].uri, "2");
    assert_eq!(q.manual_queue_count, 2);
    assert_eq!(q.shuffle_order, Some(vec![4]));
    assert!(q.radio_next(3, "3"));
    assert_eq!(q.manual_queue_count, 2);
    assert_eq!(
        q.tracks.iter().map(|t| t.uri.as_str()).collect::<Vec<_>>(),
        ["1", "2", "3", "0", "4"]
    );
}

impl QueueState {
    fn reset_shuffle(&mut self) {
        self.shuffle_history.clear();
        self.shuffle_order = None;
        if self.shuffle {
            self.refill_shuffle();
        }
    }

    fn refill_shuffle(&mut self) {
        use rand::seq::SliceRandom as _;
        let first_context = self.current_index.saturating_add(self.manual_queue_count);
        let played: HashSet<_> = self
            .shuffle_history
            .iter()
            .chain(&self.manual_positions)
            .copied()
            .collect();
        let mut order: Vec<_> = (0..self.tracks.len())
            .filter(|&index| index < self.current_index || index > first_context)
            .filter(|index| !played.contains(index))
            .collect();
        order.shuffle(&mut rand::rng());
        self.shuffle_order = Some(order);
    }

    fn select_shuffle_row(&mut self, index: usize) {
        if let Some(order) = &mut self.shuffle_order {
            if index == self.current_index {
                return;
            }
            if let Some(position) = order.iter().position(|item| *item == index) {
                order.drain(..=position);
            }
            self.shuffle_history.push(self.current_index);
        }
    }

    fn adjust_shuffle_indexes(&mut self, start: usize, removed: usize, inserted: usize) {
        let end = start + removed;
        for indexes in self
            .shuffle_order
            .iter_mut()
            .chain([&mut self.shuffle_history, &mut self.manual_positions])
        {
            indexes.retain(|index| *index < start || *index >= end);
            for index in indexes.iter_mut().filter(|index| **index >= end) {
                *index = *index - removed + inserted;
            }
        }
    }

    #[cfg(windows)]
    fn radio_next(&mut self, index: usize, uri: &str) -> bool {
        if self.tracks.get(index).is_none_or(|t| t.uri != uri) || index == self.current_index {
            return false;
        }
        let manual = (self.current_index + 1..=self.current_index + self.manual_queue_count)
            .contains(&index);
        if !manual
            && self
                .shuffle_order
                .as_ref()
                .map_or(index < self.current_index, |order| !order.contains(&index))
        {
            return false;
        }
        let track = self.tracks.remove(index);
        self.adjust_shuffle_indexes(index, 1, 0);
        if index < self.current_index {
            self.current_index -= 1;
        }
        let dest = self.current_index + 1;
        self.adjust_shuffle_indexes(dest, 0, 1);
        self.tracks.insert(dest, track);
        self.manual_positions.push(dest);
        if !manual {
            self.manual_queue_count += 1;
        }
        true
    }

    fn skip_to(&mut self, index: usize) {
        if (self.current_index + 1..=self.current_index + self.manual_queue_count).contains(&index)
        {
            self.manual_queue_count -= index - self.current_index;
        } else {
            self.manual_queue_count = 0;
        }
        self.select_shuffle_row(index);
        self.current_index = index;
    }

    fn sync_local(&self, state: &mut LocalState) {
        state.queue_tracks = self.tracks.clone();
        state.queue_index = self.current_index;
        state.manual_queue_count = self.manual_queue_count;
        state.shuffle = self.shuffle;
        state.shuffle_upcoming = self.shuffle_order.clone();
        state.repeat = self.repeat;
        state.queue = state
            .upcoming_indices()
            .map(|i| self.tracks[i].uri.clone())
            .collect();
        if !self.shuffle {
            state.shuffle_next = None;
        } else if self.shuffle_order.is_some() {
            state.plan_shuffle_next();
        }
    }

    fn move_context_row(&mut self, from: usize, to: usize, uri: &str) -> bool {
        if let Some(order) = &mut self.shuffle_order {
            if to >= order.len()
                || order
                    .get(from)
                    .is_none_or(|&index| self.tracks[index].uri != uri)
            {
                return false;
            }
            let index = order.remove(from);
            order.insert(to, index);
            return true;
        }

        let start = self.current_index + 1 + self.manual_queue_count;
        let from = start.saturating_add(from);
        let to = start.saturating_add(to);
        if to >= self.tracks.len() || self.tracks.get(from).is_none_or(|track| track.uri != uri) {
            return false;
        }
        let track = self.tracks.remove(from);
        self.tracks.insert(to, track);
        for index in &mut self.manual_positions {
            if *index == from {
                *index = to;
            } else if from < *index && *index <= to {
                *index -= 1;
            } else if to <= *index && *index < from {
                *index += 1;
            }
        }
        true
    }

    fn next_index(&self, autoplay: bool, planned: Option<&str>) -> Option<usize> {
        if self.tracks.is_empty() {
            return None;
        }
        if self.repeat == RepeatMode::Track && autoplay {
            return Some(self.current_index);
        }
        if self.manual_queue_count > 0 && self.current_index + 1 < self.tracks.len() {
            return Some(self.current_index + 1);
        }
        if let Some(order) = &self.shuffle_order {
            return order.first().copied();
        }
        if self.shuffle && self.tracks.len() > 1 {
            return Some(
                planned
                    .and_then(|uri| {
                        self.tracks
                            .iter()
                            .enumerate()
                            .position(|(i, t)| i != self.current_index && t.uri == uri)
                    })
                    .unwrap_or_else(|| {
                        let pick = rand::random_range(0..self.tracks.len() - 1);
                        if pick >= self.current_index {
                            pick + 1
                        } else {
                            pick
                        }
                    }),
            );
        }
        if self.current_index + 1 < self.tracks.len() {
            return Some(self.current_index + 1);
        }
        (self.repeat == RepeatMode::Context).then_some(0)
    }
}

fn prefetch_order(
    queue: &QueueState,
    planned: Option<&LocalTrack>,
    count: usize,
) -> Vec<LocalTrack> {
    if count == 0 || queue.tracks.is_empty() {
        return Vec::new();
    }
    if let Some(order) = &queue.shuffle_order {
        return (queue.current_index + 1..=queue.current_index + queue.manual_queue_count)
            .chain(order.iter().copied())
            .filter_map(|index| queue.tracks.get(index).cloned())
            .take(count)
            .collect();
    }
    if queue.manual_queue_count == 0 {
        if queue.repeat == RepeatMode::Track {
            return Vec::new();
        }
        if queue.shuffle {
            return planned
                .filter(|p| queue.tracks.iter().any(|t| t.uri == p.uri))
                .cloned()
                .into_iter()
                .collect();
        }
    }
    let count =
        if (queue.shuffle || queue.repeat == RepeatMode::Track) && queue.manual_queue_count > 0 {
            count.min(queue.manual_queue_count)
        } else {
            count
        };
    (1..=count.min(queue.tracks.len()))
        .filter_map(|step| {
            let index = queue.current_index.saturating_add(step);
            if index < queue.tracks.len() {
                queue.tracks.get(index).cloned()
            } else if queue.repeat == RepeatMode::Context {
                queue.tracks.get(index % queue.tracks.len()).cloned()
            } else {
                None
            }
        })
        .collect()
}

// Only explicit queue loads can be duplicates. Metadata completion and
// manual reload also call start_track with an already selected track.
fn loading_same_track(state: &LocalState, track: &LocalTrack, position: u32) -> bool {
    state.playback == Playback::Loading
        && state.loading
        && state.position_ms == position
        && state.track.as_ref() == Some(track)
}

/// Hydrate placeholders without reordering the queue or resuming a paused or
/// superseded request. Returns a track only when the current load was waiting.
pub fn receive_track_metadata(
    state: &mut LocalState,
    queue: &mut QueueState,
    track: &LocalTrack,
) -> Option<LocalTrack> {
    if !track.has_recording_metadata() {
        return None;
    }
    for entry in queue.tracks.iter_mut().chain(state.queue_tracks.iter_mut()) {
        if entry.uri == track.uri && !entry.has_recording_metadata() {
            *entry = track.clone();
        }
    }
    let current = state.track.as_mut()?;
    if current.uri != track.uri || current.has_recording_metadata() {
        return None;
    }
    *current = track.clone();
    (state.playback == Playback::Loading).then(|| track.clone())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedMatch {
    pub youtube_id: String,
    pub title: String,
    pub duration_secs: u32,
    #[serde(default)]
    pub matcher_version: u8,
    #[serde(default)]
    pub reference_key: String,
    #[serde(default)]
    pub source_kind: Option<SourceKind>,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub channel_id: String,
}

impl CachedMatch {
    pub fn matches_track(&self, track: &LocalTrack) -> bool {
        (3..=crate::audio_match::MATCHER_VERSION).contains(&self.matcher_version)
            && crate::audio_match::audio_edition_allowed(&track.title, &self.title)
            && self.source_kind.is_some()
            && (!self.channel_id.is_empty() || self.source_kind == Some(SourceKind::MetadataMatch))
            && self.reference_key == recording_reference_key(track)
            && crate::recording_match::duration_compatible(
                track.duration_ms / 1000,
                self.duration_secs,
                &self.title,
                matches!(
                    self.source_kind,
                    Some(SourceKind::VerifiedArtist | SourceKind::VerifiedPublisher)
                ),
            )
    }
}

pub(crate) fn recording_reference(track: &LocalTrack) -> Reference {
    Reference {
        title: track.title.clone(),
        artists: track
            .artists
            .iter()
            .map(|artist| artist.name.clone())
            .collect(),
        album: if track.album.is_empty() {
            track.album_name.clone()
        } else {
            track.album.clone()
        },
        duration_secs: track.duration_ms / 1000,
    }
}

pub fn recording_reference_key(track: &LocalTrack) -> String {
    let reference = recording_reference(track);
    let bytes = serde_json::to_vec(&(
        reference.title,
        reference.artists,
        reference.album,
        track.duration_ms,
    ))
    .unwrap_or_default();
    hex(&Sha1::digest(&bytes))
}

use crate::playback_report::{self, Event as Diagnostic};

type PreparedStream = (Box<dyn MediaSource>, Option<PlaybackSource>);

#[derive(Default)]
struct Resolution {
    lock: tokio::sync::Mutex<()>,
    stream: Mutex<Option<PreparedStream>>,
    ready: tokio::sync::Notify,
    claimed: AtomicBool,
    incoming: AtomicU64,
    attempts: AtomicU64,
    pending_id: Mutex<Option<String>>,
    rejected: Mutex<std::collections::HashSet<String>>,
    cancel_prefetch: tokio::sync::Notify,
}

#[derive(Debug, PartialEq)]
enum StartupAction {
    Wait,
    Retry,
    Fail,
}

// Watch the current selection, not the age of an already playing stream.
fn startup_action(
    elapsed: Duration,
    idle: Duration,
    retried: bool,
    radio: bool,
    began: bool,
) -> StartupAction {
    if began {
        return StartupAction::Wait;
    }
    if radio {
        return if elapsed >= Duration::from_secs(15) {
            StartupAction::Fail
        } else {
            StartupAction::Wait
        };
    }
    if elapsed >= Duration::from_secs(35) || (retried && idle >= Duration::from_secs(12)) {
        return StartupAction::Fail;
    }
    if !retried && idle >= Duration::from_secs(3) {
        return StartupAction::Retry;
    }
    StartupAction::Wait
}

impl Resolution {
    // All owners of this attempt (including prefetch and the watchdog retry)
    // share the exclusions. A later manual Play gets a fresh resolution.
    // A cold helper or a slow connection can take more than three seconds.
    // A timeout by itself is not evidence that the only match is wrong.
    fn lone_import_source(&self, cache: &MatchCache, track: &LocalTrack) -> bool {
        if !track.uri.starts_with("spotify:track:") {
            return false;
        }
        let Some(id) = self.pending_id.lock().unwrap().clone() else {
            return false;
        };
        let rejected = self.rejected.lock().unwrap();
        if rejected.contains(&id) {
            return false;
        }
        let slots = cache.recent_lookups.lock().unwrap_or_else(|e| e.into_inner());
        !slots.get(&recording_reference_key(track))
            .and_then(|(_, cell)| cell.get())
            .is_some_and(|rows| rows.iter().any(|r| r.id != id && !rejected.contains(&r.id)))
    }

    fn defer_import_retry(&self, cache: &MatchCache, track: &LocalTrack, idle: Duration) -> bool {
        idle < Duration::from_secs(6) && self.lone_import_source(cache, track)
    }

    fn reject_stalled(&self) {
        if let Some(id) = self.pending_id.lock().unwrap().take() {
            self.reject(&id);
        }
    }

    fn reject(&self, id: &str) {
        self.rejected.lock().unwrap().insert(id.to_owned());
    }

    fn exclusions(&self, exclude: Option<&str>) -> std::collections::HashSet<String> {
        let mut ids = self.rejected.lock().unwrap().clone();
        ids.extend(exclude.map(str::to_owned));
        ids
    }

    fn offer(&self, reader: Box<dyn MediaSource>, source: Option<PlaybackSource>) {
        *self.stream.lock().unwrap() = Some((reader, source));
        self.ready.notify_one();
    }

    async fn take(&self) -> PreparedStream {
        loop {
            self.ready.notified().await;
            if let Some(stream) = self.stream.lock().unwrap().take() {
                self.claimed.store(true, Ordering::Release);
                return stream;
            }
        }
    }
}

// Keep the normal stereo path allocation-free and send the resampler
// complete stereo frames, including for single-channel recordings.
fn stereo_frames<'a>(input: &'a [f32], channels: usize, out: &'a mut Vec<f32>) -> &'a [f32] {
    if channels == 2 {
        return input;
    }
    out.clear();
    for frame in input.chunks_exact(channels) {
        let left = frame[0];
        let right = frame.get(1).copied().unwrap_or(left);
        if channels > 2 {
            let center = frame[2] * std::f32::consts::FRAC_1_SQRT_2;
            out.extend([(left + center) * 0.58, (right + center) * 0.58]);
        } else {
            out.extend([left, right]);
        }
    }
    out
}

fn audio_label(
    uri: &str,
    codec: symphonia::core::codecs::CodecType,
    rate: u32,
    channels: usize,
    sample: Option<(u64, u64)>,
) -> String {
    use symphonia::core::codecs::*;
    let format = match codec {
        CODEC_TYPE_AAC => "AAC",
        CODEC_TYPE_MP3 => "MP3",
        CODEC_TYPE_VORBIS => "Vorbis",
        CODEC_TYPE_FLAC => "FLAC",
        _ => "Audio",
    };
    let provider = if uri.starts_with("vibefy:soundcloud:") {
        "SoundCloud"
    } else if uri.starts_with("vibefy:juicevault:") {
        "JuiceVault"
    } else if uri.starts_with("spotify:local:") {
        "Local"
    } else {
        "YouTube"
    };
    let mut text = format!("{provider} · {format} · {} kHz", rate as f32 / 1000.);
    if channels == 1 {
        text.push_str(" · Mono");
    }
    if let Some((bytes, frames)) = sample.filter(|(_, n)| *n > 0) {
        let kbps = (bytes as f64 * 8. * rate as f64 / frames as f64 / 1000.).round() as u64;
        if kbps > 0 {
            text.push_str(&format!(" · ≈{kbps} kbps"));
        }
    }
    text
}

#[test]
fn mono_and_quality_use_original_frames() {
    let mut out = Vec::new();
    assert_eq!(
        stereo_frames(&[0.1, 0.2], 1, &mut out),
        &[0.1, 0.1, 0.2, 0.2]
    );
    assert_eq!(
        audio_label(
            "vibefy:soundcloud:test",
            symphonia::core::codecs::CODEC_TYPE_MP3,
            48000,
            1,
            Some((48000, 144000))
        ),
        "SoundCloud · MP3 · 48 kHz · Mono · ≈128 kbps"
    );
}

struct ReadyAudio {
    uri: String,
    id: String,
    bytes: Arc<Vec<u8>>,
    at: Instant,
}

type QuickLookup = Arc<tokio::sync::OnceCell<Vec<Recording>>>;

#[derive(Clone)]
pub struct MatchCache {
    interrupted_stream: Arc<AtomicU64>,
    last_fetch_ms: Arc<AtomicU64>,
    // One bounded handoff from the existing prefetch task to the next Play.
    ready: Arc<Mutex<Option<ReadyAudio>>>,
    recent_lookups: Arc<Mutex<HashMap<String, (Instant, QuickLookup)>>>,
    json_path: PathBuf,
    audio_dir: PathBuf,
    entries: Arc<Mutex<HashMap<String, CachedMatch>>>,
    catalogue: Arc<std::sync::OnceLock<crate::music::Client>>,
    resolving: Arc<Mutex<HashMap<String, std::sync::Weak<Resolution>>>>,
    audio_writes: Arc<Mutex<()>>,
    match_writes: Arc<Mutex<()>>,
    compacting: Arc<Mutex<std::collections::HashSet<String>>>,
    compaction_worker: Arc<tokio::sync::Semaphore>,
}

impl MatchCache {
    pub fn new(base_dir: &Path) -> Self {
        let json_path = base_dir.join("youtube_cache.json");
        let audio_dir = base_dir.join("youtube_audio");
        let _ = std::fs::create_dir_all(&audio_dir);

        let entries = if json_path.exists() {
            match std::fs::read_to_string(&json_path) {
                Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
                Err(_) => HashMap::new(),
            }
        } else {
            HashMap::new()
        };

        Self {
            json_path,
            audio_dir,
            entries: Arc::new(Mutex::new(entries)),
            catalogue: Default::default(),
            interrupted_stream: Arc::new(AtomicU64::new(u64::MAX)),
            last_fetch_ms: Default::default(),
            ready: Default::default(),
            recent_lookups: Default::default(),
            resolving: Default::default(),
            audio_writes: Default::default(),
            match_writes: Default::default(),
            compacting: Default::default(),
            compaction_worker: Arc::new(tokio::sync::Semaphore::new(1)),
        }
    }

    pub fn get_video_id(&self, spotify_id: &str) -> Option<String> {
        let entries = self.entries.lock().ok()?;
        entries.get(spotify_id).map(|c| c.youtube_id.clone())
    }

    pub fn get_match(&self, spotify_id: &str) -> Option<CachedMatch> {
        let entries = self.entries.lock().ok()?;
        entries.get(spotify_id).cloned()
    }

    fn stage_ready(&self, track: &LocalTrack, id: String, bytes: Arc<Vec<u8>>) {
        if bytes.capacity() > 8 * 1024 * 1024 {
            return;
        }
        let at = Instant::now();
        *self.ready.lock().unwrap() = Some(ReadyAudio {
            uri: track.uri.clone(),
            id,
            bytes,
            at,
        });
        let slot = Arc::downgrade(&self.ready);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(600)).await;
            if let Some(slot) = slot.upgrade()
                && let Ok(mut item) = slot.lock()
            {
                item.take_if(|entry| entry.at == at);
            }
        });
    }

    fn take_ready(&self, track: &LocalTrack) -> Option<Arc<Vec<u8>>> {
        let item = self.ready.lock().ok()?.take()?;
        if item.uri != track.uri
            || item.at.elapsed() > Duration::from_secs(600)
            || self.reusable_match(track)?.youtube_id != item.id
            || !self.has_cached_audio(&item.id)
        {
            return None;
        }
        Some(item.bytes)
    }

    fn reusable_match(&self, track: &LocalTrack) -> Option<CachedMatch> {
        let key = extract_spotify_id(&track.uri);
        let exact = self.get_match(&key);
        if exact.as_ref().is_some_and(|m| m.matches_track(track)) {
            return exact;
        }
        #[cfg(windows)]
        if RADIO_LIBRARY_LINKED.load(Ordering::Acquire)
            && track.uri.starts_with("spotify:track:")
            && let Ok(snapshot) = RADIO_MATCHES.lock()
            && let Some(m) = snapshot.as_ref().and_then(|map| map.get(&key))
            && crate::addons::valid_video_id(&m.youtube_id)
            && m.matches_track(track)
        {
            return Some(m.clone());
        }
        // Only imported tracks can alias an identical verified reference. Never
        // substitute a different video for a specifically selected YouTube ID.
        if !track.uri.starts_with("spotify:track:")
            || track.duration_ms == 0
            || track.artist_names().trim().is_empty()
        {
            return None;
        }
        let reference = recording_reference_key(track);
        let entries = self.entries.lock().ok()?;
        let mut matches = entries.values().filter(|m| {
            m.reference_key == reference
                && crate::addons::valid_video_id(&m.youtube_id)
                && m.matches_track(track)
        });
        let found = matches.next()?;
        if matches.any(|m| m.youtube_id != found.youtube_id) {
            return None;
        }
        Some(found.clone())
    }

    fn quick_slot(&self, track: &LocalTrack) -> QuickLookup {
        let key = recording_reference_key(track);
        let mut slots = self
            .recent_lookups
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        slots.retain(|_, (time, _)| time.elapsed() < Duration::from_secs(300));
        if let Some((_, cell)) = slots.get(&key) {
            return cell.clone();
        }
        if slots.len() >= 16 {
            if let Some(oldest) = slots
                .iter()
                .min_by_key(|(_, (time, _))| *time)
                .map(|(key, _)| key.clone())
            {
                slots.remove(&oldest);
            }
        }
        let cell = QuickLookup::default();
        slots.insert(key, (Instant::now(), cell.clone()));
        cell
    }

    fn forget_quick(&self, track: &LocalTrack) {
        self.recent_lookups
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&recording_reference_key(track));
    }

    pub fn remove_match(&self, spotify_id: &str) {
        let _persist = self.match_writes.lock().unwrap_or_else(|e| e.into_inner());
        let mut entries = match self.entries.lock() {
            Ok(e) => e,
            Err(p) => p.into_inner(),
        };
        if let Some(old) = entries.remove(spotify_id) {
            let json = serde_json::to_string_pretty(&*entries).ok();
            drop(entries);
            let old_file = self.audio_dir.join(format!("{}.m4a", old.youtube_id));
            let _ = std::fs::remove_file(old_file);
            if let Some(json) = json {
                let _ = fastframe_file::write(&self.json_path, json);
            }
        }
    }

    pub fn get_cached_audio(&self, youtube_id: &str) -> Option<Vec<u8>> {
        let file_path = self.audio_dir.join(format!("{youtube_id}.m4a"));
        let bytes = std::fs::read(&file_path)
            .ok()
            .filter(|bytes| !bytes.is_empty())?;
        self.schedule_audio_compaction(youtube_id, &bytes);
        Some(bytes)
    }
    async fn read_audio(&self, keys: &[String]) -> Option<Vec<u8>> {
        let cache = self.clone();
        let keys = keys.to_vec();
        tokio::task::spawn_blocking(move || {
            let local = keys.iter().find_map(|key| cache.get_cached_audio(key));
            #[cfg(windows)]
            if local.is_none() && RADIO_LIBRARY_LINKED.load(Ordering::Acquire) && standalone_radio()
            {
                let dir = crate::paths::AppDirs::installed().audio_cache_dir();
                return keys.iter().find_map(|key| {
                    if !crate::addons::valid_video_id(key) {
                        return None;
                    }
                    let file = dir.join(format!("{key}.m4a"));
                    let info = file.symlink_metadata().ok()?;
                    if !info.is_file() || !(1..=64 * 1024 * 1024).contains(&info.len()) {
                        return None;
                    }
                    std::fs::read(file).ok()
                });
            }
            local
        })
        .await
        .ok()
        .flatten()
    }
    async fn persist_audio(&self, key: &str, bytes: Vec<u8>) -> Result<Vec<u8>> {
        let cache = self.clone();
        let key = key.to_owned();
        tokio::task::spawn_blocking(move || {
            cache.save_audio(&key, &bytes);
            bytes
        })
        .await
        .context("Audio cache worker stopped")
    }
    async fn persist_match(&self, key: &str, matched: CachedMatch) -> Result<()> {
        let cache = self.clone();
        let key = key.to_owned();
        tokio::task::spawn_blocking(move || cache.store_match(&key, matched))
            .await
            .context("Recording cache worker stopped")
    }
    async fn persist_verified(
        &self,
        track: &LocalTrack,
        recording: &Recording,
        source: SourceKind,
    ) -> Result<()> {
        let cache = self.clone();
        let track = track.clone();
        let recording = recording.clone();
        tokio::task::spawn_blocking(move || cache.save_verified_match(&track, &recording, source))
            .await
            .context("Recording cache worker stopped")
    }
    /// Speculation only needs file presence, not a full allocation/read.
    pub fn has_cached_audio(&self, youtube_id: &str) -> bool {
        std::fs::metadata(self.audio_dir.join(format!("{youtube_id}.m4a")))
            .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
    }

    fn resolution_lock(&self, track: &LocalTrack) -> Arc<Resolution> {
        let key = format!("{}:{}", track.uri, recording_reference_key(track));
        let mut resolving = self.resolving.lock().unwrap_or_else(|e| e.into_inner());
        resolving.retain(|_, lock| lock.strong_count() > 0);
        if let Some(lock) = resolving.get(&key).and_then(std::sync::Weak::upgrade) {
            return lock;
        }
        let lock = Arc::new(Resolution::default());
        resolving.insert(key, Arc::downgrade(&lock));
        lock
    }

    pub fn save_match(&self, spotify_id: &str, youtube_id: &str, title: &str, duration_secs: u32) {
        self.store_match(
            spotify_id,
            CachedMatch {
                youtube_id: youtube_id.to_string(),
                title: title.to_string(),
                duration_secs,
                matcher_version: 0,
                reference_key: String::new(),
                source_kind: None,
                channel: String::new(),
                channel_id: String::new(),
            },
        );
    }

    fn save_verified_match(&self, track: &LocalTrack, recording: &Recording, source: SourceKind) {
        self.store_match(
            &extract_spotify_id(&track.uri),
            CachedMatch {
                youtube_id: recording.id.clone(),
                title: recording.title.clone().unwrap_or_default(),
                duration_secs: recording.duration.unwrap_or_default().round() as u32,
                matcher_version: crate::audio_match::MATCHER_VERSION,
                reference_key: recording_reference_key(track),
                source_kind: Some(source),
                channel: recording
                    .channel
                    .clone()
                    .or(recording.uploader.clone())
                    .unwrap_or_default(),
                channel_id: recording.channel_id.clone().unwrap_or_default(),
            },
        );
    }

    // YouTube Music has already verified the artist, edition and duration at import.
    // Recheck old journals against current metadata before promoting a match.
    pub(crate) fn import_matches<'a>(
        &self,
        pairs: impl Iterator<Item = (&'a LocalTrack, &'a LocalTrack)>,
    ) {
        let mut updates = Vec::new();
        for (original, candidate) in pairs {
            let Some(id) = original.uri.strip_prefix("spotify:track:") else {
                continue;
            };
            let previous = self.get_match(id);
            if previous.as_ref().is_some_and(|m| {
                m.matches_track(original) && crate::addons::valid_video_id(&m.youtube_id)
            }) {
                continue;
            }
            let Some(video) = candidate.uri.strip_prefix("vibefy:youtube:") else {
                continue;
            };
            if crate::playlist_tools::choose_recording(original, std::slice::from_ref(candidate))
                .is_none()
            {
                continue;
            }
            let entry = CachedMatch {
                youtube_id: video.to_owned(),
                title: candidate.title.clone(),
                duration_secs: candidate.duration_ms.div_ceil(1000),
                matcher_version: crate::audio_match::MATCHER_VERSION,
                reference_key: recording_reference_key(original),
                source_kind: Some(SourceKind::MetadataMatch),
                channel: candidate.artist_names(),
                channel_id: candidate
                    .artists
                    .first()
                    .and_then(|a| a.id.clone())
                    .unwrap_or_default(),
            };
            if entry.matches_track(original) {
                updates.push((id.to_owned(), entry, previous));
            }
        }
        if updates.is_empty() {
            return;
        }
        let _persist = self.match_writes.lock().unwrap_or_else(|e| e.into_inner());
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        for (key, entry, previous) in updates {
            // Do not undo a recovery that finished during a background import.
            if entries.get(&key) != previous.as_ref() {
                continue;
            }
            entries.insert(key, entry);
        }
        let snapshot = entries.clone();
        drop(entries);
        if let Ok(json) = serde_json::to_vec(&snapshot)
            && fastframe_file::write(&self.json_path, json).is_err()
        {
            log::warn!("Could not persist imported recording matches");
        }
    }

    fn store_match(&self, spotify_id: &str, matched: CachedMatch) {
        let _persist = self.match_writes.lock().unwrap_or_else(|e| e.into_inner());
        let mut entries = match self.entries.lock() {
            Ok(e) => e,
            Err(p) => p.into_inner(),
        };
        if entries.get(spotify_id) == Some(&matched) {
            return;
        }
        entries.insert(spotify_id.to_string(), matched);

        let json = serde_json::to_string_pretty(&*entries).ok();
        drop(entries);
        if let Some(json) = json {
            let _ = fastframe_file::write(&self.json_path, json);
        }
    }

    pub fn save_audio(&self, youtube_id: &str, bytes: &[u8]) {
        let file_path = self.audio_dir.join(format!("{youtube_id}.m4a"));
        let _guard = self.audio_writes.lock().unwrap_or_else(|e| e.into_inner());
        let _ = fastframe_file::write(&file_path, bytes);
        self.schedule_audio_compaction(youtube_id, bytes);
    }

    fn schedule_audio_compaction(&self, key: &str, bytes: &[u8]) {
        if key.is_empty()
            || key.len() > 128
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            || !crate::audio_only_mp4::contains_video(bytes)
        {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        if !self
            .compacting
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_owned())
        {
            return;
        }
        let cache = self.clone();
        let key = key.to_owned();
        runtime.spawn(async move {
            // Playback receives the original bytes first. One background job
            // at a time avoids competing remux jobs during rapid track changes.
            tokio::time::sleep(Duration::from_secs(2)).await;
            let Ok(_permit) = Arc::clone(&cache.compaction_worker).acquire_owned().await else {
                return;
            };
            let worker = cache.clone();
            let worker_key = key.clone();
            let _ =
                tokio::task::spawn_blocking(move || worker.compact_cached_audio(&worker_key)).await;
            cache
                .compacting
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&key);
        });
    }

    /// Keep the playing buffer intact; atomically replace only an unchanged cache file.
    pub fn compact_cached_audio(&self, key: &str) -> Option<(usize, usize)> {
        if key.is_empty()
            || key.len() > 128
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return None;
        }
        let path = self.audio_dir.join(format!("{key}.m4a"));
        let before = std::fs::symlink_metadata(&path).ok()?;
        if !before.is_file() || before.len() > 128 * 1024 * 1024 {
            return None;
        }
        let modified = before.modified().ok()?;
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .ok()?
            .take(128 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 != before.len() {
            return None;
        }
        let audio = crate::audio_only_mp4::extract(&bytes).ok()??;
        let _guard = self.audio_writes.lock().unwrap_or_else(|e| e.into_inner());
        let current = std::fs::symlink_metadata(&path).ok()?;
        if !current.is_file()
            || current.len() != before.len()
            || current.modified().ok()? != modified
        {
            return None;
        }
        fastframe_file::write(&path, &audio).ok()?;
        log::info!(
            "Audio-only cache compaction: {} -> {} bytes",
            bytes.len(),
            audio.len()
        );
        Some((bytes.len(), audio.len()))
    }

    // TODO: Manual search override: Allow user to right-click track in UI and choose
    // "Search YouTube manually", or provide custom YouTube URL / ID to override this cache entry.
    pub fn override_match(
        &self,
        spotify_id: &str,
        youtube_id: &str,
        title: &str,
        duration_secs: u32,
    ) {
        self.save_match(spotify_id, youtube_id, title, duration_secs);
        let old_file = self.audio_dir.join(format!("{youtube_id}.m4a"));
        let _ = std::fs::remove_file(old_file);
    }
}

#[derive(Debug, Deserialize)]
struct YtFlatPlaylist {
    entries: Option<Vec<Recording>>,
}

fn extract_spotify_id(uri: &str) -> String {
    if let Some(id) = uri.strip_prefix("spotify:track:") {
        id.to_string()
    } else {
        uri.to_string()
    }
}

/// yt-dlp disables proxies with an explicitly empty --proxy value. It has no
/// --no-proxy switch. Keep the empty argument intact when spawning directly.
pub fn youtube_proxy_args(proxy: &crate::settings::ProxyConfig) -> Vec<String> {
    let _ = proxy;
    vec!["--proxy".into(), String::new()]
}

fn apply_yt_proxy(cmd: &mut tokio::process::Command, proxy: &crate::settings::ProxyConfig) {
    cmd.args(youtube_proxy_args(proxy));
}

fn youtube_audio_command(
    yt_dlp: &Path,
    url: &str,
    proxy: &crate::settings::ProxyConfig,
) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(yt_dlp);
    apply_yt_proxy(&mut cmd, proxy);
    cmd.args([
        "--ignore-config",
        "--no-warnings",
        "--max-filesize",
        "128M",
        "--socket-timeout",
        "15",
        "--buffer-size",
        "64K",
        "-f",
        YOUTUBE_AUDIO_FORMAT,
        "--no-playlist",
        "-o",
        "-",
        url,
    ]);
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd
}

async fn download_youtube_audio_by_url(
    yt_dlp: &Path,
    url: &str,
    proxy: &crate::settings::ProxyConfig,
) -> Result<Vec<u8>> {
    let mut cmd = youtube_audio_command(yt_dlp, url, proxy);
    let output = tokio::time::timeout(Duration::from_secs(90), cmd.output())
        .await
        .context("YouTube audio download timed out")?
        .context("Cannot start yt-dlp for audio download")?;
    if !output.status.success() || output.stdout.is_empty() {
        anyhow::bail!(
            "YouTube audio download failed (yt-dlp {}). No standard-quality native audio may be available",
            output.status
        );
    }

    anyhow::ensure!(
        output.stdout.len() <= 128 * 1024 * 1024,
        "This recording exceeds the 128 MB audio limit"
    );
    Ok(output.stdout)
}

/// Native AAC audio only. Never fall back to a combined audio/video file.
pub const YOUTUBE_AUDIO_FORMAT: &str = "ba[ext=m4a][vcodec=none]/ba[acodec^=mp4a][vcodec=none]";

// -J emits one JSON line per search. Consume each result immediately so
// inspections can overlap the next query, without starting a second helper.
fn search_command(
    binary: &Path,
    queries: &[String],
    proxy: &crate::settings::ProxyConfig,
) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(binary);
    apply_yt_proxy(&mut cmd, proxy);
    cmd.args([
        "--ignore-config",
        "--no-warnings",
        "--flat-playlist",
        "--ignore-errors",
        "-J",
        "--",
    ])
    .args(queries.iter().map(|q| format!("ytsearch20:{q}")))
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::null())
    .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd
}

async fn read_search_batch(
    reader: impl tokio::io::AsyncBufRead + Unpin,
    count: usize,
    tx: &tokio::sync::mpsc::Sender<Result<Vec<Recording>>>,
) -> Result<()> {
    use tokio::io::AsyncBufReadExt;
    let mut lines = reader.lines();
    for _ in 0..count {
        let line = lines
            .next_line()
            .await?
            .context("YouTube search ended early")?;
        let result = serde_json::from_str::<YtFlatPlaylist>(&line)
            .context("Invalid YouTube search response")
            .map(|p| p.entries.unwrap_or_default());
        if tx.send(result).await.is_err() {
            break;
        }
    }
    Ok(())
}

async fn run_search_batch(
    mut cmd: tokio::process::Command,
    count: usize,
    tx: tokio::sync::mpsc::Sender<Result<Vec<Recording>>>,
) {
    let run = async {
        let mut child = cmd.spawn().context("Cannot start YouTube search")?;
        let stdout = child.stdout.take().context("Missing search output")?;
        read_search_batch(tokio::io::BufReader::new(stdout), count, &tx).await?;
        child.wait().await?;
        Ok::<_, anyhow::Error>(())
    };
    if let Err(error) = tokio::time::timeout(Duration::from_secs(25), run)
        .await
        .context("YouTube search timed out")
        .and_then(|r| r)
    {
        let _ = tx.send(Err(error)).await;
    }
}

async fn inspect_recording(
    yt_dlp: &Path,
    candidate: &Recording,
    proxy: &crate::settings::ProxyConfig,
) -> Result<(Recording, Vec<u8>)> {
    anyhow::ensure!(
        candidate.id.len() == 11
            && candidate
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'),
        "Invalid YouTube video identity"
    );
    let mut cmd = tokio::process::Command::new(yt_dlp);
    apply_yt_proxy(&mut cmd, proxy);
    cmd.args([
        "--ignore-config",
        "--no-warnings",
        "--skip-download",
        "--no-playlist",
        "--socket-timeout",
        "10",
        "--retries",
        "1",
        "-J",
        &format!("https://www.youtube.com/watch?v={}", candidate.id),
    ]);
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let output = tokio::time::timeout(Duration::from_secs(25), cmd.output())
        .await
        .context("YouTube recording verification timed out")?
        .context("Cannot start yt-dlp for recording verification")?;
    anyhow::ensure!(
        output.status.success(),
        "YouTube recording verification failed (yt-dlp {})",
        output.status
    );
    let mut detailed: Recording =
        serde_json::from_slice(&output.stdout).context("Invalid YouTube recording metadata")?;
    anyhow::ensure!(
        detailed.id == candidate.id,
        "YouTube recording identity changed"
    );
    // Watch pages may omit the verified badge that the search result supplies.
    // Reuse it only when the stable channel IDs agree.
    if detailed.channel_is_verified.is_none()
        && detailed.channel_id.is_some()
        && detailed.channel_id == candidate.channel_id
    {
        detailed.channel_is_verified = candidate.channel_is_verified;
    }
    Ok((detailed, output.stdout))
}

/// Reuse the inspected format list through stdin. Signed media URLs stay in
/// memory and yt-dlp can refresh expired URLs using its normal fallback.
fn inspected_audio_command(
    yt_dlp: &Path,
    proxy: &crate::settings::ProxyConfig,
) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(yt_dlp);
    apply_yt_proxy(&mut command, proxy);
    command.args([
        "--ignore-config",
        "--no-warnings",
        "--no-progress",
        "--no-playlist",
        "--no-simulate",
        "--concurrent-fragments",
        "4",
        "--socket-timeout",
        "10",
        "--retries",
        "1",
        "-f",
        YOUTUBE_AUDIO_FORMAT,
        "-o",
        "-",
        "--load-info-json",
        "-",
    ]);
    command.stdin(std::process::Stdio::piped());
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    command
}

async fn download_inspected_audio(
    yt_dlp: &Path,
    info: &[u8],
    proxy: &crate::settings::ProxyConfig,
) -> Result<Vec<u8>> {
    let mut child = inspected_audio_command(yt_dlp, proxy)
        .spawn()
        .context("Cannot start inspected audio download")?;
    let mut stdin = child
        .stdin
        .take()
        .context("Audio metadata input unavailable")?;
    let (written, output) = tokio::time::timeout(Duration::from_secs(90), async {
        tokio::join!(
            async {
                let result = stdin.write_all(info).await;
                drop(stdin);
                result
            },
            child.wait_with_output()
        )
    })
    .await
    .context("Inspected audio download timed out")?;
    written.context("Could not pass inspected audio metadata")?;
    let output = output.context("Inspected audio download failed")?;
    anyhow::ensure!(
        output.status.success() && !output.stdout.is_empty(),
        "Inspected audio download failed ({})",
        output.status
    );
    Ok(output.stdout)
}

async fn download_recording_audio(
    yt_dlp: &Path,
    id: &str,
    info: Option<&[u8]>,
    proxy: &crate::settings::ProxyConfig,
) -> Result<Vec<u8>> {
    if let Some(info) = info
        && let Ok(bytes) = download_inspected_audio(yt_dlp, info, proxy).await
    {
        return Ok(bytes);
    }
    download_youtube_audio_by_url(
        yt_dlp,
        &format!("https://www.youtube.com/watch?v={id}"),
        proxy,
    )
    .await
}

/// Only complete catalogue evidence can bypass the remaining query variants.
pub fn fast_catalog_match(
    reference: &Reference,
    recording: &Recording,
    matched: &crate::recording_match::Match,
) -> bool {
    (matched.source == SourceKind::DistributedAudio
        || (matched.source == SourceKind::VerifiedArtist
            && !crate::audio_match::normalized(recording.title.as_deref().unwrap_or(""))
                .contains("video")
            && crate::audio_match::normalized(recording.title.as_deref().unwrap_or(""))
                .contains("official audio")))
        && recording
            .duration
            .is_some_and(|duration| (duration - f64::from(reference.duration_secs)).abs() <= 3.0)
}

fn quick_recording(track: &LocalTrack, songs: &[LocalTrack]) -> Option<Recording> {
    let song = crate::playlist_tools::choose_recording(track, songs)?;
    let delta = song.duration_ms.abs_diff(track.duration_ms);
    if delta > 3000 {
        // A reissue may have different lead-in or fade length. Approximate
        // titles still require the original, tighter fast-path tolerance.
        let key = |s: &str| crate::recording_match::title_key(s, &[]);
        let artist = |s: &str| crate::audio_match::normalized(s.trim_end_matches(" - Topic"));
        let lead = artist(&track.artists.first()?.name);
        if delta > 15000
            || key(&song.title) != key(&track.title)
            || !song.artists.iter().any(|a| artist(&a.name) == lead)
        {
            return None;
        }
    }
    Some(Recording {
        id: song.uri.strip_prefix("vibefy:youtube:")?.to_owned(),
        title: Some(song.title),
        duration: Some(f64::from(song.duration_ms) / 1000.0),
        artists: Some(song.artists.into_iter().map(|a| a.name).collect()),
        album: Some(song.album),
        ..Default::default()
    })
}

// Keep the shortlist from a single search. Never promote a runner-up if the
// primary is ambiguous, or a duplicate ID from a compilation.
fn quick_recordings(track: &LocalTrack, mut songs: Vec<LocalTrack>) -> Vec<Recording> {
    let mut result = Vec::new();
    while result.len() < 3 {
        let Some(row) = quick_recording(track, &songs) else {
            break;
        };
        songs.retain(|song| song.uri.strip_prefix("vibefy:youtube:") != Some(row.id.as_str()));
        result.push(row);
    }
    result
}

fn pool_recordings(track: &LocalTrack, data: &serde_json::Value) -> Vec<Recording> {
    let mut out = Vec::new();
    let options = data["options"].as_array().into_iter().flatten();
    for row in std::iter::once(data).chain(options).take(3) {
        let Some(id) = row["id"]
            .as_str()
            .filter(|id| crate::addons::valid_video_id(id))
        else {
            continue;
        };
        let Some(seconds) = row["duration"].as_f64().filter(|s| *s > 0. && *s <= 86400.) else {
            continue;
        };
        let Some(artist) = row["artist"].as_str() else {
            continue;
        };
        let candidate = LocalTrack {
            uri: format!("vibefy:youtube:{id}"),
            title: row["title"].as_str().unwrap_or_default().into(),
            duration_ms: (seconds * 1000.).round() as u32,
            artists: vec![crate::api::models::ArtistRef {
                name: artist.into(),
                ..Default::default()
            }],
            album: row["album"].as_str().unwrap_or_default().into(),
            ..Default::default()
        };
        if let Some(recording) = quick_recording(track, &[candidate])
            && !out.iter().any(|r: &Recording| r.id == recording.id)
        {
            out.push(recording);
        }
    }
    out
}

async fn first_catalogue_hit(
    left: impl std::future::Future<Output = Vec<Recording>>,
    right: impl std::future::Future<Output = Vec<Recording>>,
) -> Vec<Recording> {
    tokio::pin!(left, right);
    tokio::select! {
        biased;
        rows=&mut left=>if rows.is_empty(){right.await}else{rows},
        rows=&mut right=>if rows.is_empty(){left.await}else{rows},
    }
}

async fn quick_catalogue_lookup(
    cache: &MatchCache,
    track: &LocalTrack,
    proxy: &crate::settings::ProxyConfig,
) -> Vec<Recording> {
    catalogue_excluding(cache, track, proxy, &std::collections::HashSet::new()).await
}

fn remaining_recordings(
    mut rows: Vec<Recording>,
    excluded: &std::collections::HashSet<String>,
) -> Vec<Recording> {
    rows.retain(|row| !excluded.contains(&row.id));
    rows
}

fn catalogue_budget(track: &LocalTrack) -> Duration {
    Duration::from_millis(if track.uri.starts_with("spotify:track:") { 2100 } else { 1100 })
}

async fn catalogue_excluding(
    cache: &MatchCache,
    track: &LocalTrack,
    proxy: &crate::settings::ProxyConfig,
    excluded: &std::collections::HashSet<String>,
) -> Vec<Recording> {
    if track.duration_ms == 0
        || !(track.uri.starts_with("spotify:track:")
            || (track.uri.starts_with("vibefy:youtube:") && track.has_recording_metadata()))
    {
        return vec![];
    }
    if cache.catalogue.get().is_none() {
        let Ok(http) = crate::http::Http::from_proxy(proxy) else {
            return vec![];
        };
        let _ = cache.catalogue.set(crate::music::Client::new(http));
    }
    // Never let an already tried ID win the race and cancel another query.
    // A filtered result belongs to this attempt only, not future manual plays.
    let cached = cache.quick_slot(track);
    let cell = if excluded.is_empty() {
        cached
    } else {
        if let Some(rows) = cached.get() {
            let remaining = remaining_recordings(rows.clone(), excluded);
            if !remaining.is_empty() {
                return remaining;
            }
        }
        QuickLookup::default()
    };
    let result = cell
        .get_or_init(|| async {
            let Some(client) = cache.catalogue.get() else {
                return vec![];
            };
            let available = |rows| remaining_recordings(rows, excluded);
            let shared = async {
                if !track.uri.starts_with("spotify:track:") {
                    return vec![];
                }
                client
                    .matching_pool(track)
                    .await
                    .map(|row| available(pool_recordings(track, &row)))
                    .unwrap_or_default()
            };
            let queries = crate::recording_match::catalogue_queries(&recording_reference(track));
            let local = |n: usize, delay: u64| {
                let query = queries.get(n);
                async move {
                    let Some(query) = query else { return vec![] };
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    let Ok(songs) = client.playback_songs(query).await else {
                        return vec![];
                    };
                    available(quick_recordings(track, songs))
                }
            };
            tokio::time::timeout(catalogue_budget(track), async {
                first_catalogue_hit(shared, first_catalogue_hit(local(0, 100), local(1, 300))).await
            })
            .await
            .unwrap_or_else(|_| {
                log::warn!("Playback catalogue timed out after {} ms", catalogue_budget(track).as_millis());
                Vec::new()
            })
        })
        .await
        .clone();
    if result.is_empty() && excluded.is_empty() {
        let mut slots = cache
            .recent_lookups
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let key = recording_reference_key(track);
        if slots
            .get(&key)
            .is_some_and(|(_, existing)| Arc::ptr_eq(existing, &cell))
        {
            slots.remove(&key);
        }
    }
    result
}

/// Resolve against all Spotify artists, title, album and duration. Flat search
/// is only a shortlist; watch-page credits and publisher identity authorize play.
pub async fn resolve_track_audio(
    yt_dlp: &Path,
    cache: &MatchCache,
    track: &LocalTrack,
    proxy: &crate::settings::ProxyConfig,
) -> Result<Vec<u8>> {
    let bytes = prepare_track_audio(yt_dlp, cache, track, proxy, None, None).await?;
    Ok(Arc::unwrap_or_clone(bytes))
}

type PublishAudio<'a> = &'a mut (dyn FnMut(Box<dyn MediaSource>, Option<PlaybackSource>) + Send);
type StartAudio<'a> = &'a mut (dyn FnMut(Box<dyn MediaSource>) + Send);

async fn prepare_track_audio(
    yt_dlp: &Path,
    cache: &MatchCache,
    track: &LocalTrack,
    proxy: &crate::settings::ProxyConfig,
    mut early: Option<PublishAudio<'_>>,
    exclude: Option<&str>,
) -> Result<Arc<Vec<u8>>> {
    // If Play catches the next-track prefetch, wait for its cache result
    // instead of starting another search and download for the same recording.
    let lock = cache.resolution_lock(track);
    let _guard = lock.lock.lock().await;
    let youtube_id = track
        .uri
        .strip_prefix("vibefy:youtube:")
        .filter(|id| crate::addons::valid_video_id(id));
    let is_catalogue = youtube_id.is_some() || !track.uri.starts_with("vibefy:");
    if exclude.is_none()
        && let Some(base) = cache.audio_dir.parent()
        && let Some(bytes) =
            crate::offline_audio::playback(&crate::offline_audio::directory(base), track).await
    {
        let bytes = Arc::new(bytes);
        if !is_catalogue {
            playback_report::mark(Diagnostic::Offline);
            return Ok(bytes);
        }
        if let Ok(bytes) = crate::recording_signal::audible(bytes).await {
            playback_report::mark(Diagnostic::Offline);
            return Ok(bytes);
        }
    }
    if !is_catalogue {
        let url =
            crate::addons::direct_url(&track.uri).context("Unsupported external track address")?;
        let key = hex(&Sha1::digest(track.uri.as_bytes()));
        cache
            .persist_match(
                &track.uri,
                CachedMatch {
                    youtube_id: key.clone(),
                    title: track.title.clone(),
                    duration_secs: track.duration_ms / 1000,
                    matcher_version: crate::audio_match::MATCHER_VERSION,
                    reference_key: recording_reference_key(track),
                    source_kind: Some(SourceKind::MetadataMatch),
                    channel: track.artist_names(),
                    channel_id: String::new(),
                },
            )
            .await?;
        if let Some(bytes) = cache.read_audio(std::slice::from_ref(&key)).await {
            return Ok(Arc::new(bytes));
        }
        if track.uri.starts_with("vibefy:juicevault:") {
            let http = crate::http::Http::from_proxy(proxy).map_err(anyhow::Error::msg)?;
            let mut response = http
                .client()
                .map_err(anyhow::Error::msg)?
                .get(&url)
                .timeout(Duration::from_secs(90))
                .send()
                .await?;
            anyhow::ensure!(
                response.status().is_success(),
                "JuiceVault audio returned HTTP {}",
                response.status().as_u16()
            );
            anyhow::ensure!(
                response.url().scheme() == "https"
                    && response.url().host_str() == Some("api.juicevault.xyz"),
                "Unexpected JuiceVault stream redirect"
            );
            const LIMIT: usize = 128 * 1024 * 1024;
            anyhow::ensure!(
                response.content_length().is_none_or(|n| n <= LIMIT as u64),
                "JuiceVault track exceeds the 128 MB cache limit"
            );
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await? {
                anyhow::ensure!(
                    bytes.len().saturating_add(chunk.len()) <= LIMIT,
                    "JuiceVault track exceeds the 128 MB cache limit"
                );
                bytes.extend_from_slice(&chunk);
                lock.incoming
                    .fetch_add(chunk.len() as u64, Ordering::Relaxed);
            }
            anyhow::ensure!(
                !bytes.is_empty(),
                "JuiceVault returned an empty audio stream"
            );
            return cache.persist_audio(&key, bytes).await.map(Arc::new);
        }
        let mut command = tokio::process::Command::new(yt_dlp);
        apply_yt_proxy(&mut command, proxy);
        command.args([
            "--ignore-config",
            "--no-warnings",
            "--no-playlist",
            "--max-filesize",
            "128M",
            "--concurrent-fragments",
            "4",
            "--fragment-retries",
            "1",
            "--socket-timeout",
            "15",
            "--retries",
            "1",
            "-f",
            "ba[acodec=mp3]/ba[ext=mp3]/ba[ext=m4a]/ba[acodec^=mp4a]/ba[acodec=vorbis]",
            "-o",
            "-",
            "--",
            &url,
        ]);
        command.kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        let output = tokio::time::timeout(Duration::from_secs(90), command.output())
            .await
            .context("Source audio download timed out")??;
        if !output.status.success() || output.stdout.is_empty() {
            anyhow::bail!("{}", crate::addons::source_error(&output.stderr));
        }
        anyhow::ensure!(
            output.stdout.len() <= 128 * 1024 * 1024,
            "This track exceeds the add-on audio cache limit (128 MB)."
        );
        return cache.persist_audio(&key, output.stdout).await.map(Arc::new);
    }
    anyhow::ensure!(
        track.has_recording_metadata() || radio_direct_id(track),
        "Spotify track details are still loading; no YouTube search was made"
    );
    let spotify_id = extract_spotify_id(&track.uri);
    let reference = recording_reference(track);
    let saved = cache
        .reusable_match(track)
        .filter(|entry| crate::addons::valid_video_id(&entry.youtube_id));
    let preferred = saved
        .as_ref()
        .map(|entry| entry.youtube_id.as_str())
        .or(youtube_id);
    let mut failed = lock.exclusions(exclude);
    let mut warmed = None;
    if let Some(id) = preferred.filter(|id| !failed.contains(*id)) {
        if let Some(entry) = saved.as_ref()
            && cache.get_match(&spotify_id).as_ref() != Some(entry)
        {
            cache.persist_match(&spotify_id, entry.clone()).await?;
        }
        let mut keys = vec![id.to_owned()];
        if youtube_id == Some(id) {
            keys.push(hex(&Sha1::digest(track.uri.as_bytes())));
            if saved.is_none() {
                cache
                    .persist_match(
                        &track.uri,
                        CachedMatch {
                            youtube_id: id.to_owned(),
                            title: track.title.clone(),
                            duration_secs: track.duration_ms / 1000,
                            matcher_version: crate::audio_match::MATCHER_VERSION,
                            reference_key: recording_reference_key(track),
                            source_kind: Some(SourceKind::MetadataMatch),
                            channel: track.artist_names(),
                            channel_id: String::new(),
                        },
                    )
                    .await?;
            }
        }
        if let Some(bytes) = cache.read_audio(&keys).await
            && let Ok(audio) = crate::recording_signal::audible(Arc::new(bytes)).await
        {
            playback_report::mark(Diagnostic::Cache);
            return Ok(audio);
        }
        // A damaged local copy may still be healthy at the original source.
        let url = format!("https://www.youtube.com/watch?v={id}");
        let result = if let Some(start) = early.as_deref_mut() {
            let mut began = false;
            let mut on_start = |reader| {
                began = true;
                start(reader, None);
            };
            let primary = download_progressively(
                youtube_audio_command(yt_dlp, &url, proxy),
                None,
                cache,
                id,
                &lock,
                &mut on_start,
            );
            let result =
                if !standalone_radio() && track.duration_ms > 0 && track.has_recording_metadata() {
                    let mut excluded = failed.clone();
                    excluded.insert(id.to_owned());
                    let (outcome, alternatives) = prepare_alternatives(
                        primary,
                        catalogue_excluding(cache, track, proxy, &excluded),
                        &lock,
                        id,
                        Duration::from_millis(450),
                        Duration::from_millis(2500),
                    )
                    .await;
                    warmed = alternatives;
                    outcome
                } else {
                    primary.await
                };
            if began {
                return result;
            }
            result
        } else {
            async {
                let bytes = download_youtube_audio_by_url(yt_dlp, &url, proxy).await?;
                let audio = crate::recording_signal::audible(Arc::new(bytes)).await?;
                cache
                    .persist_audio(id, Arc::unwrap_or_clone(audio))
                    .await
                    .map(Arc::new)
            }
            .await
        };
        match result {
            Ok(audio) => return Ok(audio),
            Err(error) => {
                if track
                    .artists
                    .iter()
                    .all(|artist| artist.name.trim().is_empty() || artist.name == "Unknown Artist")
                {
                    return Err(error);
                }
                log::warn!(
                    "Preferred recording unavailable, checking verified alternatives: {error}"
                );
                lock.reject(id);
                failed.insert(id.to_owned());
            }
        }
    }
    // A cold Spotify track can use the same validated music catalogue as imports.
    // Only persist it after checking the actual audio. Never retry a failed ID.
    let mut playback = RecordingPlayback {
        cache,
        track,
        failed,
        last_error: None,
    };
    let lookup = Instant::now();
    let quick = match warmed {
        Some(rows) => rows,
        None => catalogue_excluding(cache, track, proxy, &playback.failed).await,
    };
    playback_report::mark(Diagnostic::Lookup);
    log::info!(
        "Matching catalogue: {} ms, {} candidates",
        lookup.elapsed().as_millis(),
        quick.len()
    );
    for recording in &quick {
        if playback.failed.contains(&recording.id) {
            continue;
        }
        if let Some(VerifiedRecording::Audio(audio)) = accept_verified_recording(
            yt_dlp,
            proxy,
            recording,
            SourceKind::MetadataMatch,
            None,
            Some(&mut playback),
            &mut early,
        )
        .await?
        {
            return Ok(audio);
        }
        playback.failed.insert(recording.id.clone());
    }
    if !quick.is_empty() {
        cache.forget_quick(track);
    }
    if track.uri.starts_with("spotify:track:") {
        // Give the full matcher its own idle window after the fast catalogue.
        // The overall playback deadline still applies.
        lock.attempts.fetch_add(1, Ordering::Relaxed);
        log::info!("Imported track: full lookup after {} ms, {} excluded",
            lookup.elapsed().as_millis(), playback.failed.len());
    }
    playback_report::mark(Diagnostic::FullSearch);
    match visit_verified_recordings(yt_dlp, &reference, proxy, Some(playback), early).await? {
        Some(VerifiedRecording::Audio(bytes)) => Ok(bytes),
        Some(VerifiedRecording::VideoId(_)) => unreachable!("playback requests audio"),
        None => anyhow::bail!(
            "No matching YouTube recording found after comparing the track title, artist and version. Official channels are preferred but are not required."
        ),
    }
}

// Speculate only on metadata. Both futures are scoped to this play request.
// Once bytes arrive, never cancel a healthy stream to switch recordings.
async fn prepare_alternatives<T>(
    primary: impl std::future::Future<Output = Result<T>>,
    catalogue: impl std::future::Future<Output = Vec<Recording>>,
    progress: &Resolution,
    id: &str,
    grace: Duration,
    deadline: Duration,
) -> (Result<T>, Option<Vec<Recording>>) {
    let baseline = progress.incoming.load(Ordering::Relaxed);
    let idle = || progress.incoming.load(Ordering::Relaxed) == baseline;
    let limit = tokio::time::Instant::now() + deadline;
    tokio::pin!(primary, catalogue);
    tokio::select! {
        biased;
        result = &mut primary => return (result, None),
        _ = tokio::time::sleep(grace) => {}
    }
    if !idle() {
        return (primary.await, None);
    }
    let rows = tokio::select! {
        biased;
        result = &mut primary => {
            if result.is_ok() || !idle() { return (result,None); }
            progress.reject(id);
            return (result,Some(catalogue.await));
        },
        rows = &mut catalogue => rows,
    };
    if rows
        .iter()
        .any(|r| r.id != id && !progress.rejected.lock().unwrap().contains(&r.id))
        && idle()
    {
        tokio::select! {
            biased;
            result = &mut primary => return (result,Some(rows)),
            _ = tokio::time::sleep_until(limit) => {
                if idle() {
                    return (Err(anyhow::anyhow!("No audio bytes before fallback deadline")), Some(rows));
                }
            }
        }
    }
    (primary.await, Some(rows))
}

// Do not write raw helper output (URLs, local paths and tokens) to disk.
fn source_failure_kind(message: &[u8]) -> &'static str {
    let message = String::from_utf8_lossy(message).to_ascii_lowercase();
    for (kind, hints) in [
        ("http-403", &["http error 403", "403 forbidden"][..]),
        ("http-429", &["http error 429", "too many requests"]),
        ("http-404", &["http error 404"]),
        ("http-5xx", &["http error 5"]),
        ("dns", &["getaddrinfo", "name resolution", "resolve host"]),
        ("tls", &["certificate verify", "ssl:", "tls handshake"]),
        ("timeout", &["timed out", "timeout"]),
        ("reset", &["connection reset", "remote end closed"]),
        ("refused", &["connection refused"]),
        ("format", &["requested format is not available"]),
        ("access", &["sign in", "login required"]),
    ] {
        if hints.iter().any(|hint| message.contains(*hint)) {
            return kind;
        }
    }
    "other"
}

async fn download_progressively(
    mut command: tokio::process::Command,
    info: Option<&[u8]>,
    cache: &MatchCache,
    key: &str,
    progress: &Resolution,
    start: StartAudio<'_>,
) -> Result<Arc<Vec<u8>>> {
    use std::process::Stdio;
    playback_report::mark(Diagnostic::Fetch);
    *progress.pending_id.lock().unwrap() = Some(key.to_owned());
    progress.attempts.fetch_add(1, Ordering::Relaxed);
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdin = child.stdin.take();
    let write_info = async move {
        if let Some(bytes) = info {
            let mut input =
                stdin.ok_or_else(|| std::io::Error::other("Audio metadata input unavailable"))?;
            input.write_all(bytes).await?;
        }
        Ok::<_, std::io::Error>(())
    };
    let mut stdout = child.stdout.take().context("Missing audio output")?;
    let stderr = child.stderr.take().context("Missing audio diagnostics")?;
    let fetch_started = Instant::now();
    let transfer = crate::progressive_audio::Transfer::default();
    let read = async {
        let mut chunk = [0; 32 * 1024];
        let mut size = 0;
        let mut started = false;
        let mut next_probe = crate::progressive_audio::FIRST_PROBE;
        let mut first_chunk = true;
        loop {
            let count = stdout.read(&mut chunk).await?;
            if count == 0 {
                break;
            }
            if first_chunk {
                playback_report::mark(Diagnostic::Bytes);
                log::info!(
                    "Audio first bytes: {} ms",
                    fetch_started.elapsed().as_millis()
                );
                first_chunk = false;
            }
            size = transfer.append(&chunk[..count])?;
            if !started {
                progress.incoming.fetch_add(count as u64, Ordering::Relaxed);
            }
            if !started
                && size >= next_probe
                && size <= 2 * 1024 * 1024
                && let Some(reader) = transfer.reader_if_ready()
            {
                next_probe = size * 2;
                if crate::recording_signal::audible_prefix(transfer.prefix()).await {
                    log::info!(
                        "Audio playable prefix: {} ms",
                        fetch_started.elapsed().as_millis()
                    );
                    start(reader);
                    started = true;
                }
            }
        }
        Ok::<_, std::io::Error>((size, started))
    };
    let diagnostics = async {
        // Continue draining stderr even after the retained diagnostic prefix fills.
        let mut stderr = tokio::io::BufReader::new(stderr);
        let mut message = Vec::new();
        (&mut stderr)
            .take(16 * 1024)
            .read_to_end(&mut message)
            .await?;
        tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await?;
        Ok::<_, std::io::Error>(message)
    };
    let ((size, started), message, status, ()) =
        tokio::time::timeout(Duration::from_secs(90), async {
            tokio::try_join!(read, diagnostics, child.wait(), write_info)
        })
        .await
        .context("Source audio download timed out")??;
    if !status.success() || size == 0 {
        playback_report::mark(Diagnostic::Source(source_failure_kind(&message)));
        log::warn!(
            "Audio source failure: category={} elapsed_ms={} bytes={} exit={:?}",
            source_failure_kind(&message),
            fetch_started.elapsed().as_millis(),
            size,
            status.code()
        );
    }
    anyhow::ensure!(
        status.success() && size > 0,
        "{}",
        crate::addons::source_error(&message)
    );
    cache.last_fetch_ms.store(
        fetch_started.elapsed().as_millis() as u64,
        Ordering::Relaxed,
    );
    let buffered = (!started).then(|| transfer.reader());
    let bytes = transfer.finish();
    if let Some(reader) = buffered {
        crate::recording_signal::audible(bytes.clone()).await?;
        start(reader);
    }
    let cache = cache.clone();
    let key = key.to_owned();
    tokio::task::spawn_blocking(move || {
        cache.save_audio(&key, &bytes);
        bytes
    })
    .await
    .context("Audio cache worker stopped")
}

/// Select the recording for a shared playlist using the normal player's candidate
/// order and metadata checks. Sharing publishes an ID and never fetches audio bytes.
pub(crate) async fn resolve_shared_recording(
    yt_dlp: &Path,
    track: &LocalTrack,
    proxy: &crate::settings::ProxyConfig,
) -> Result<Option<String>> {
    let reference = recording_reference(track);
    match visit_verified_recordings(yt_dlp, &reference, proxy, None, None).await? {
        Some(VerifiedRecording::VideoId(id)) => Ok(Some(id)),
        Some(VerifiedRecording::Audio(_)) => unreachable!("sharing requests a recording ID"),
        None => Ok(None),
    }
}

enum VerifiedRecording {
    Audio(Arc<Vec<u8>>),
    VideoId(String),
}

struct RecordingPlayback<'a> {
    cache: &'a MatchCache,
    track: &'a LocalTrack,
    failed: std::collections::HashSet<String>,
    last_error: Option<anyhow::Error>,
}

async fn accept_verified_recording(
    yt_dlp: &Path,
    proxy: &crate::settings::ProxyConfig,
    recording: &Recording,
    source: SourceKind,
    info: Option<&[u8]>,
    playback: Option<&mut RecordingPlayback<'_>>,
    early: &mut Option<PublishAudio<'_>>,
) -> Result<Option<VerifiedRecording>> {
    let Some(playback) = playback else {
        return Ok(Some(VerifiedRecording::VideoId(recording.id.clone())));
    };
    if let Some(bytes) = playback
        .cache
        .read_audio(std::slice::from_ref(&recording.id))
        .await
        && let Ok(bytes) = crate::recording_signal::audible(Arc::new(bytes)).await
    {
        playback
            .cache
            .persist_verified(playback.track, recording, source)
            .await?;
        return Ok(Some(VerifiedRecording::Audio(bytes)));
    }
    if let Some(publish) = early.as_deref_mut() {
        // Keep the inspected format data. Only try a second source before the first sound.
        for metadata in info.into_iter().map(Some).chain(std::iter::once(None)) {
            let command = if metadata.is_some() {
                inspected_audio_command(yt_dlp, proxy)
            } else {
                youtube_audio_command(
                    yt_dlp,
                    &format!("https://www.youtube.com/watch?v={}", recording.id),
                    proxy,
                )
            };
            let mut began = false;
            let result = download_progressively(
                command,
                metadata,
                playback.cache,
                &recording.id,
                &playback.cache.resolution_lock(playback.track),
                &mut |reader| {
                    began = true;
                    publish(
                        reader,
                        Some(PlaybackSource {
                            youtube_id: recording.id.clone(),
                            title: recording.title.clone().unwrap_or_default(),
                            duration_ms: (recording.duration.unwrap_or_default() * 1000.0) as u32,
                        }),
                    );
                },
            )
            .await;
            match result {
                Ok(bytes) => {
                    playback
                        .cache
                        .persist_verified(playback.track, recording, source)
                        .await?;
                    return Ok(Some(VerifiedRecording::Audio(bytes)));
                }
                Err(error) if began => return Err(error),
                Err(error) => playback.last_error = Some(error),
            }
        }
        playback
            .cache
            .resolution_lock(playback.track)
            .reject(&recording.id);
        return Ok(None);
    }
    let audio = async {
        let bytes = download_recording_audio(yt_dlp, &recording.id, info, proxy).await?;
        crate::recording_signal::audible(Arc::new(bytes)).await
    }
    .await;
    match audio {
        Ok(bytes) => {
            let bytes = playback
                .cache
                .persist_audio(&recording.id, Arc::unwrap_or_clone(bytes))
                .await?;
            playback
                .cache
                .persist_verified(playback.track, recording, source)
                .await?;
            Ok(Some(VerifiedRecording::Audio(Arc::new(bytes))))
        }
        Err(error) => {
            playback.last_error = Some(error);
            Ok(None)
        }
    }
}

async fn visit_verified_recordings(
    yt_dlp: &Path,
    reference: &Reference,
    proxy: &crate::settings::ProxyConfig,
    mut playback: Option<RecordingPlayback<'_>>,
    mut early: Option<PublishAudio<'_>>,
) -> Result<Option<VerifiedRecording>> {
    let lookup_started = Instant::now();
    let mut candidates = HashMap::<String, (Recording, i32)>::new();
    let mut inspected = std::collections::HashSet::new();
    let mut inspected_success = std::collections::HashSet::new();
    let mut unavailable = std::collections::HashSet::new();
    let mut verified = Vec::<(Recording, crate::recording_match::Match)>::new();
    let mut inspected_info = HashMap::<String, Vec<u8>>::new();
    let mut completed_searches = 0;
    let mut completed_inspections = 0;
    let mut last_search_error = None;
    let mut last_inspection_error = None;
    let queries = crate::recording_match::search_queries(reference);
    for (batch, pair) in queries.chunks(2).enumerate() {
        let final_batch = (batch + 1) * 2 >= queries.len();
        let (tx, mut results) = tokio::sync::mpsc::channel(pair.len());
        // Dropping the set also cancels a pending search when playback starts.
        let mut searches = tokio::task::JoinSet::new();
        searches.spawn(run_search_batch(
            search_command(yt_dlp, pair, proxy),
            pair.len(),
            tx,
        ));
        for index in 0..pair.len() {
            let result = results
                .recv()
                .await
                .unwrap_or_else(|| Err(anyhow::anyhow!("Search helper ended early")));
            match result {
                Ok(entries) => {
                    completed_searches += 1;
                    for entry in entries {
                        if playback
                            .as_ref()
                            .is_some_and(|p| p.failed.contains(&entry.id))
                        {
                            continue;
                        }
                        if let Some(score) =
                            crate::recording_match::shortlist_score(reference, &entry)
                            && candidates
                                .get(&entry.id)
                                .is_none_or(|(_, old)| score > *old)
                        {
                            candidates.insert(entry.id.clone(), (entry, score));
                        }
                    }
                }
                Err(error) => last_search_error = Some(error),
            }
            let mut shortlist: Vec<_> = candidates.values().cloned().collect();
            shortlist.sort_by(|(a, sa), (b, sb)| sb.cmp(sa).then_with(|| a.id.cmp(&b.id)));
            shortlist.truncate(12);
            let global_order: Vec<_> = shortlist
                .iter()
                .map(|(entry, _)| entry.id.clone())
                .collect();
            shortlist.retain(|(entry, _)| !inspected.contains(&entry.id));
            let final_results = final_batch && index + 1 == pair.len();
            if !final_results {
                // Speculate only on catalogue-like entries. Other uploads retain
                // the full-query ordering and inspection budget.
                shortlist.retain(|(entry, _)| {
                    entry.channel_is_verified == Some(true)
                        || entry.track.is_some()
                        || entry
                            .channel
                            .as_deref()
                            .is_some_and(|channel| channel.ends_with(" - Topic"))
                });
                shortlist.truncate(2);
            }
            'inspection_pairs: for pair in shortlist.chunks(2) {
                for (entry, _) in pair {
                    inspected.insert(entry.id.clone());
                }
                let mut details = tokio::task::JoinSet::new();
                for (entry, _) in pair {
                    let entry = entry.clone();
                    let binary = yt_dlp.to_owned();
                    let proxy = proxy.clone();
                    details.spawn(async move { inspect_recording(&binary, &entry, &proxy).await });
                }
                while let Some(result) = details.join_next().await {
                    let result = result.unwrap_or_else(|error| {
                        Err(anyhow::anyhow!("Inspection task failed: {error}"))
                    });

                    match result {
                        Ok((recording, info)) => {
                            completed_inspections += 1;
                            inspected_success.insert(recording.id.clone());
                            if let Some(matched) =
                                crate::recording_match::verified_match(reference, &recording)
                            {
                                if playback.is_some() {
                                    inspected_info.insert(recording.id.clone(), info);
                                }
                                verified.push((recording, matched));
                            }
                        }
                        Err(error) => last_inspection_error = Some(error),
                    }
                    // A fully inspected catalogue recording with matching duration can
                    // play immediately; fan uploads still wait for every search variant.
                    verified.sort_by(|(a, ma), (b, mb)| {
                        mb.score.cmp(&ma.score).then_with(|| a.id.cmp(&b.id))
                    });
                    // Only the best three download candidates need their larger
                    // format lists retained. Lower-ranked matches keep URL fallback.
                    inspected_info.retain(|id, _| {
                        verified
                            .iter()
                            .take(3)
                            .any(|(recording, _)| &recording.id == id)
                    });
                    for (recording, matched) in verified.iter().filter(|(recording, matched)| {
                        fast_catalog_match(reference, recording, matched)
                    }) {
                        if unavailable.contains(&recording.id) {
                            continue;
                        }
                        let info = inspected_info.get(&recording.id).map(Vec::as_slice);
                        if let Some(result) = accept_verified_recording(
                            yt_dlp,
                            proxy,
                            recording,
                            matched.source,
                            info,
                            playback.as_mut(),
                            &mut early,
                        )
                        .await?
                        {
                            return Ok(Some(result));
                        }
                        unavailable.insert(recording.id.clone());
                    }
                    let prefix_successes = global_order
                        .iter()
                        .take_while(|id| inspected.contains(*id))
                        .filter(|id| inspected_success.contains(*id))
                        .count();
                    let first_pair_inspected =
                        global_order.iter().take(2).all(|id| inspected.contains(id));
                    if final_results
                        && details.is_empty()
                        && ((first_pair_inspected
                            && verified.iter().any(|(recording, matched)| {
                                global_order.iter().take(2).any(|id| id == &recording.id)
                                    && matches!(matched.source, SourceKind::VerifiedArtist)
                                    && recording.duration.is_some_and(|duration| {
                                        (duration - f64::from(reference.duration_secs)).abs() <= 3.0
                                    })
                            }))
                            || (prefix_successes >= 6 && !verified.is_empty()))
                    {
                        break 'inspection_pairs;
                    }
                }
            }
        }
    }
    if completed_searches == 0
        && let Some(error) = last_search_error
    {
        return Err(error)
            .context("Playback cannot search YouTube. Check your internet connection");
    }
    verified.sort_by(|(a, ma), (b, mb)| mb.score.cmp(&ma.score).then_with(|| a.id.cmp(&b.id)));
    for (recording, matched) in verified
        .into_iter()
        .filter(|(recording, _)| !unavailable.contains(&recording.id))
        .take(3)
    {
        log::info!(
            "Recording selected after {} ms ({} searches, {} inspections, {:?})",
            lookup_started.elapsed().as_millis(),
            completed_searches,
            completed_inspections,
            matched.source
        );
        let info = inspected_info.get(&recording.id).map(Vec::as_slice);
        if let Some(result) = accept_verified_recording(
            yt_dlp,
            proxy,
            &recording,
            matched.source,
            info,
            playback.as_mut(),
            &mut early,
        )
        .await?
        {
            return Ok(Some(result));
        }
    }
    if let Some(error) = playback.and_then(|playback| playback.last_error) {
        return Err(error)
            .context("Could not download a verified recording at standard audio quality");
    }
    if completed_inspections == 0
        && let Some(error) = last_inspection_error
    {
        return Err(error)
            .context("Could not verify the recording publisher. Check your internet connection");
    }
    log::info!(
        "No verified recording after {} searches, {} shortlisted, {} inspected",
        completed_searches,
        candidates.len(),
        completed_inspections
    );
    Ok(None)
}

struct YoutubeVolume(Arc<AtomicU32>);

impl VolumeGetter for YoutubeVolume {
    fn attenuation_factor(&self) -> f64 {
        f64::from(self.0.load(Ordering::Relaxed)) / 65535.0
    }
}

pub struct Engine {
    state: Arc<Mutex<LocalState>>,
    notify: Notify,
    device_id: String,
    device_name: String,
    audio: Arc<AudioControl>,
    active: Arc<AtomicBool>,
    yt_dlp_path: Option<PathBuf>,
    cmd_tx: mpsc::Sender<AudioWorkerCmd>,
    volume: Arc<AtomicU32>,
    generation: Arc<AtomicU64>,
    queue: Arc<Mutex<QueueState>>,
    #[cfg(windows)]
    radio_return: Mutex<Option<(QueueState, Option<LocalTrack>, u32)>>,
    cache: MatchCache,
    proxy: Arc<Mutex<crate::settings::ProxyConfig>>,
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::SeqCst);
        let _ = self.cmd_tx.send(AudioWorkerCmd::Stop);
    }
}

impl Engine {
    pub(crate) fn jam_state(&self) -> std::sync::Weak<Mutex<LocalState>> {
        Arc::downgrade(&self.state)
    }
    pub fn match_cache(&self) -> MatchCache {
        self.cache.clone()
    }
    pub fn heard(&self) -> Heard {
        Heard {
            state: Arc::clone(&self.state),
        }
    }

    pub async fn rootlist(&self) -> Result<Rootlist> {
        Ok(Rootlist {
            uris: Vec::new(),
            entries: Vec::new(),
            editable: BTreeSet::new(),
        })
    }

    pub async fn lyrics_json(&self, _track_id: &str) -> Result<Option<serde_json::Value>> {
        Ok(None)
    }

    pub async fn album_is_ep(&self, _album_id: &str) -> Result<bool> {
        Ok(false)
    }

    pub fn session(&self) -> &crate::session_reads::Session {
        static SESSION: crate::session_reads::Session = crate::session_reads::Session;
        &SESSION
    }

    pub async fn connect(
        config: &EngineConfig,
        _proxy: Option<reqwest::Url>,
        _credentials: crate::credentials::Credentials,
        _cache: (),
        notify: Notify,
        _kept: Option<KeptPlayer>,
    ) -> Result<Self> {
        let device_id = config.device_id();
        let device_name = config.device_name.clone();
        let audio = AudioControl::new(config.buffer_ms);

        let yt_dlp_path = find_yt_dlp_binary();
        let yt_error = if yt_dlp_path.is_none() {
            log::warn!(
                "yt-dlp was not found in PATH or known user locations. Audio playback will be unavailable."
            );
            Some("yt-dlp not found in PATH. Install yt-dlp to enable YouTube playback.".to_string())
        } else {
            log::info!("yt-dlp is available");
            None
        };

        let initial_state = LocalState {
            quality: None,
            natural_end: false,
            source: None,
            playback: Playback::Stopped,
            track: None,
            position_ms: 0,
            position_at: None,
            volume: config.initial_volume,
            shuffle: false,
            repeat: RepeatMode::Off,
            connected: true,
            username: "Vibefy".into(),
            error: yt_error,
            queue: Vec::new(),
            previous_track: None,
            shuffle_next: None,
            shuffle_upcoming: None,
            manual_queue_count: 0,
            queue_tracks: Vec::new(),
            queue_index: 0,
            loading: false,
            track_sequence: 1,
            seek_sequence: 1,
        };

        let state = Arc::new(Mutex::new(initial_state.clone()));
        notify(EngineEvent::State(initial_state));

        let active = Arc::new(AtomicBool::new(true));
        let volume = Arc::new(AtomicU32::new(config.initial_volume as u32));
        let generation = Arc::new(AtomicU64::new(0));

        let base_dir = config.volume_dir.parent().unwrap_or(&config.volume_dir);
        let cache = MatchCache::new(base_dir);
        let queue = Arc::new(Mutex::new(QueueState::default()));
        let proxy = Arc::new(Mutex::new(config.proxy.clone()));

        let (cmd_tx, cmd_rx) = mpsc::channel::<AudioWorkerCmd>();
        let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel::<WorkerEvent>();

        // Spawn background dedicated audio worker thread
        let worker_audio = Arc::clone(&audio);
        let worker_tap = Arc::clone(&config.tap);
        let worker_volume = Arc::clone(&volume);
        let worker_state = Arc::clone(&state);
        let worker_notify = Arc::clone(&notify);
        let worker_device = config.audio_device.clone();
        let worker_buffer_ms = config.buffer_ms;
        let normalize = config.normalisation;
        let fade_ms = u32::from(config.crossfade_seconds.min(12)) * 1000;
        let worker_cache = cache.clone();
        let silent = Arc::new(AtomicU64::new(u64::MAX));
        let worker_silent = Arc::clone(&silent);
        let worker_eq = Arc::clone(&config.eq);
        let worker_generation = Arc::clone(&generation);

        std::thread::spawn(move || {
            let mut equalizer = crate::eq::Processor::new(worker_eq);
            let mut sink = RodioSink::new(
                worker_device,
                Arc::new(|e| log::error!("RodioSink error: {e}")),
                Box::new(YoutubeVolume(worker_volume)),
                worker_buffer_ms,
                worker_audio,
            );
            // The standalone radio must expose a silent Windows audio session
            // before the game authorizes its first audible track.
            #[cfg(windows)]
            if standalone_radio() {
                let _ = sink.start();
            }
            let mut converter = Converter::new(None);
            let mut f64_samples = Vec::<f64>::new();

            let mut tail = crate::crossfade::Tail::default();
            let mut pending = None;
            loop {
                // A prepared overlap keeps the output running only until the successor arrives.
                let Some(cmd) = pending.take().or_else(|| {
                    if tail.waiting() {
                        return cmd_rx.recv_timeout(Duration::from_secs(2)).ok()
                            .or(Some(AudioWorkerCmd::Stop));
                    }
                    cmd_rx.recv().ok()
                }) else {
                    break;
                };
                match cmd {
                    AudioWorkerCmd::Play {
                        input,
                        start_pos_ms,
                        generation,
                    } => {
                        if worker_generation.load(Ordering::SeqCst) != generation {
                            continue;
                        }
                        if start_pos_ms != 0
                            || !worker_state
                                .lock()
                                .unwrap()
                                .track
                                .as_ref()
                                .is_some_and(|t| tail.matches(generation, &t.uri))
                        {
                            if tail.waiting() {
                                let _ = sink.stop();
                            }
                            tail = Default::default();
                        }
                        equalizer.reset();
                        let mss = MediaSourceStream::new(input, Default::default());
                        let mut hint = Hint::new();
                        hint.with_extension("m4a");
                        let probed = match symphonia::default::get_probe().format(
                            &hint,
                            mss,
                            &FormatOptions::default(),
                            &MetadataOptions::default(),
                        ) {
                            Ok(p) => p,
                            Err(e) => {
                                log::error!("Failed to probe audio stream: {e}");
                                audio_failed(
                                    &worker_state,
                                    &worker_notify,
                                    &worker_generation,
                                    generation,
                                    "Cannot decode this audio stream. Try playing it again.",
                                );
                                continue;
                            }
                        };

                        let mut format = probed.format;
                        let (track, mut decoder) =
                            match crate::recording_signal::audio_decoder(&*format) {
                                Some(audio) => audio,
                                None => {
                                    log::error!("No audio track found in stream");
                                    audio_failed(
                                        &worker_state,
                                        &worker_notify,
                                        &worker_generation,
                                        generation,
                                        "This source does not contain an audio track.",
                                    );
                                    continue;
                                }
                            };

                        let track_id = track.id;
                        let track_rate = track
                            .codec_params
                            .sample_rate
                            .filter(|r| *r > 0)
                            .unwrap_or(SAMPLE_RATE);
                        let codec = track.codec_params.codec;
                        let mut frames_seen = 0u64;
                        let mut bytes_seen = 0u64;
                        let mut measured = false;
                        let mut stereo = Vec::new();

                        if let Some(n_frames) = track.codec_params.n_frames {
                            let dur_ms = ((n_frames as f64 / track_rate as f64) * 1000.0) as u32;
                            if dur_ms > 0 {
                                let mut s = worker_state.lock().unwrap();
                                if worker_generation.load(Ordering::SeqCst) != generation {
                                    continue;
                                }
                                let mut changed = false;
                                let has_source = s.source.is_some();
                                if let Some(source) = &mut s.source {
                                    changed |= source.duration_ms != dur_ms;
                                    source.duration_ms = dur_ms;
                                }
                                if let Some(t) = &mut s.track {
                                    if t.duration_ms != dur_ms && !has_source {
                                        t.duration_ms = dur_ms;
                                        changed = true;
                                    }
                                }
                                if changed {
                                    worker_notify(EngineEvent::State(s.clone()));
                                }
                            }
                        }
                        let mut resampler = crate::resample::Resampler::new(
                            track_rate,
                            SAMPLE_RATE,
                            NUM_CHANNELS as usize,
                        );

                        let length_ms = track
                            .codec_params
                            .n_frames
                            .filter(|_| track_rate > 0)
                            .map(|n| n.saturating_mul(1000) / u64::from(track_rate))
                            .unwrap_or_default();
                        let actual_start_ms = if start_pos_ms > 0 {
                            crate::audio_match::seek_recording(&mut *format, track_id, start_pos_ms)
                                .unwrap_or(0)
                        } else {
                            0
                        };

                        if !tail.waiting() {
                            let _ = sink.start();
                        }

                        let mut level = crate::audio_health::Level::default();
                        let mut sample_buf = None;

                        let mut sample_clock =
                            crate::audio_match::SampleClock::new(actual_start_ms, SAMPLE_RATE);
                        let overlap = u64::from(fade_ms).min(length_ms / 3);
                        let mut capture_at = if overlap > 0 {
                            length_ms - overlap
                        } else {
                            u64::MAX
                        };
                        let mut last_notify = Instant::now();
                        let mut paused = false;
                        let mut playback_aborted = false;

                        'decode_loop: loop {
                            if worker_generation.load(Ordering::SeqCst) != generation {
                                playback_aborted = true;
                                break;
                            }
                            while let Ok(incoming) = cmd_rx.try_recv() {
                                match incoming {
                                    AudioWorkerCmd::Stop => {
                                        let _ = sink.stop();
                                        playback_aborted = true;
                                        break 'decode_loop;
                                    }
                                    AudioWorkerCmd::Pause => {
                                        let _ = sink.stop();
                                        paused = true;
                                    }
                                    AudioWorkerCmd::Resume => {
                                        let _ = sink.start();
                                        paused = false;
                                    }
                                    AudioWorkerCmd::Seek(pos) => {
                                        if let Ok(actual_ms) = crate::audio_match::seek_recording(
                                            &mut *format,
                                            track_id,
                                            pos,
                                        ) {
                                            tail = Default::default();
                                            capture_at = u64::MAX;
                                            sample_clock.seek(actual_ms);
                                            level.seek();
                                            worker_silent.store(u64::MAX, Ordering::Relaxed);
                                            decoder.reset();
                                            equalizer.reset();
                                            resampler = crate::resample::Resampler::new(
                                                track_rate,
                                                SAMPLE_RATE,
                                                NUM_CHANNELS as usize,
                                            );
                                        }
                                    }
                                    incoming @ AudioWorkerCmd::Play { .. } => {
                                        pending = Some(incoming);
                                        let _ = sink.stop();
                                        playback_aborted = true;
                                        break 'decode_loop;
                                    }
                                }
                            }

                            while paused {
                                match cmd_rx.recv() {
                                    Ok(AudioWorkerCmd::Resume) => {
                                        let _ = sink.start();
                                        paused = false;
                                    }
                                    Ok(AudioWorkerCmd::Stop) => {
                                        playback_aborted = true;
                                        break 'decode_loop;
                                    }
                                    Ok(AudioWorkerCmd::Seek(pos)) => {
                                        if let Ok(actual_ms) = crate::audio_match::seek_recording(
                                            &mut *format,
                                            track_id,
                                            pos,
                                        ) {
                                            tail = Default::default();
                                            capture_at = u64::MAX;
                                            sample_clock.seek(actual_ms);
                                            level.seek();
                                            worker_silent.store(u64::MAX, Ordering::Relaxed);
                                            decoder.reset();
                                            equalizer.reset();
                                            resampler = crate::resample::Resampler::new(
                                                track_rate,
                                                SAMPLE_RATE,
                                                NUM_CHANNELS as usize,
                                            );
                                        }
                                    }
                                    Ok(incoming @ AudioWorkerCmd::Play { .. }) => {
                                        pending = Some(incoming);
                                        playback_aborted = true;
                                        break 'decode_loop;
                                    }
                                    Err(_) => {
                                        playback_aborted = true;
                                        break 'decode_loop;
                                    }
                                    _ => {}
                                }
                            }

                            // Read after handling commands: a seek invalidates the old packet.
                            let packet = match format.next_packet() {
                                Ok(packet) => packet,
                                Err(symphonia::core::errors::Error::IoError(error))
                                    if error.kind() == std::io::ErrorKind::ConnectionAborted =>
                                {
                                    playback_aborted = true;
                                    break;
                                }
                                Err(_) => break,
                            };
                            if packet.track_id() != track_id {
                                continue;
                            }

                            match decoder.decode(&packet) {
                                Ok(decoded) => {
                                    let spec = *decoded.spec();
                                    let channels = spec.channels.count();
                                    if channels == 0 {
                                        continue;
                                    }
                                    if !measured && decoded.frames() > 0 {
                                        let first = frames_seen == 0;
                                        frames_seen += decoded.frames() as u64;
                                        bytes_seen += packet.buf().len() as u64;
                                        measured = frames_seen >= u64::from(track_rate) * 3;
                                        if first || measured {
                                            let mut s = worker_state.lock().unwrap();
                                            if worker_generation.load(Ordering::SeqCst)
                                                != generation
                                            {
                                                break 'decode_loop;
                                            }
                                            let uri = s
                                                .track
                                                .as_ref()
                                                .map(|t| t.uri.as_str())
                                                .unwrap_or_default();
                                            s.quality = Some(audio_label(
                                                uri,
                                                codec,
                                                track_rate,
                                                channels,
                                                measured.then_some((bytes_seen, frames_seen)),
                                            ));
                                            worker_notify(EngineEvent::State(s.clone()));
                                        }
                                    }
                                    if sample_buf.as_ref().is_none_or(|b: &SampleBuffer<f32>| {
                                        b.capacity() < decoded.capacity() * channels
                                    }) {
                                        sample_buf = Some(SampleBuffer::<f32>::new(
                                            decoded.capacity() as u64,
                                            spec,
                                        ));
                                    }

                                    if let Some(buf) = &mut sample_buf {
                                        buf.copy_interleaved_ref(decoded);
                                        let f32_samples =
                                            stereo_frames(buf.samples(), channels, &mut stereo);

                                        let samples_44k: std::borrow::Cow<[f32]> =
                                            if let Some(r) = &mut resampler {
                                                std::borrow::Cow::Owned(r.process(f32_samples))
                                            } else {
                                                std::borrow::Cow::Borrowed(f32_samples)
                                            };

                                        f64_samples.clear();
                                        f64_samples.extend(samples_44k.iter().map(|&s| s as f64));
                                        let quiet = level.process(
                                            &mut f64_samples,
                                            SAMPLE_RATE as usize * NUM_CHANNELS as usize,
                                            normalize,
                                        );
                                        worker_silent.store(
                                            if quiet { generation } else { u64::MAX },
                                            Ordering::Relaxed,
                                        );
                                        equalizer.process_live(&mut f64_samples);

                                        // Decode the final packets in advance only when the scheduled
                                        // successor is already on disk. Manual transitions never reuse them.
                                        if u64::from(sample_clock.advance(0)) >= capture_at {
                                            capture_at = u64::MAX;
                                            let next = {
                                                let s = worker_state.lock().unwrap();
                                                if s.repeat == RepeatMode::Track {
                                                    None
                                                } else {
                                                    s.next_track().cloned()
                                                }
                                            };
                                            if let Some(next) = next
                                                && next.duration_ms > fade_ms
                                                && let Some(m) = worker_cache.reusable_match(&next)
                                                && worker_cache.has_cached_audio(&m.youtube_id)
                                            {
                                                tail.capture(next.uri, generation);
                                            }
                                        }
                                        if tail.collecting() {
                                            if u64::from(sample_clock.advance(0)) <= length_ms + 100
                                            {
                                                tail.append(&f64_samples);
                                                sample_clock.advance(
                                                    samples_44k.len() / NUM_CHANNELS as usize,
                                                );
                                                continue;
                                            }
                                            // Broken frame counts must not swallow the rest of the track.
                                            let mut restored = tail.restore();
                                            restored.extend_from_slice(&f64_samples);
                                            f64_samples = restored;
                                        } else {
                                            tail.mix(&mut f64_samples);
                                        }
                                        // Push samples to visualizer
                                        worker_tap.push(&f64_samples, 1.0);

                                        // Push samples to audio output device
                                        if let Err(error) =
                                            sink.write_samples(&f64_samples, &mut converter)
                                        {
                                            log::error!("Audio output failed: {error}");
                                            audio_failed(
                                                &worker_state,
                                                &worker_notify,
                                                &worker_generation,
                                                generation,
                                                "The audio output stopped responding. Check your audio device, then press play again.",
                                            );
                                            sink.reset_after_error();
                                            playback_aborted = true;
                                            break 'decode_loop;
                                        }

                                        let frames = samples_44k.len() / NUM_CHANNELS as usize;
                                        let current_pos_ms = crate::audio_match::audible_position(
                                            sample_clock.advance(frames),
                                            sink.queued_ms(),
                                        );

                                        if last_notify.elapsed() >= Duration::from_millis(250) {
                                            last_notify = Instant::now();
                                            let mut s = worker_state.lock().unwrap();
                                            if publish_audio_position(
                                                &mut s,
                                                worker_generation.load(Ordering::SeqCst),
                                                generation,
                                                current_pos_ms,
                                            ) {
                                                worker_notify(EngineEvent::Progress(
                                                    LocalProgress {
                                                        track_sequence: s.track_sequence,
                                                        seek_sequence: s.seek_sequence,
                                                        position_ms: s.position_ms,
                                                        at: s.position_at.unwrap(),
                                                    },
                                                ));
                                            }
                                        }
                                    }
                                }
                                Err(symphonia::core::errors::Error::DecodeError(e)) => {
                                    log::trace!("Symphonia decode warning: {e}");
                                    continue;
                                }
                                Err(error) => {
                                    log::error!("Audio decoder stopped: {error}");
                                    audio_failed(
                                        &worker_state,
                                        &worker_notify,
                                        &worker_generation,
                                        generation,
                                        "Audio decoding stopped unexpectedly. Try playing this recording again.",
                                    );
                                    playback_aborted = true;
                                    break 'decode_loop;
                                }
                            }
                        }

                        if !playback_aborted && tail.collecting() {
                            tail.finish();
                        } else {
                            tail = Default::default();
                            let _ = sink.stop();
                        }
                        if f64_samples.capacity() > 65536 {
                            f64_samples = Vec::new();
                        }

                        if !playback_aborted {
                            let _ = event_tx.send(WorkerEvent::TrackEnded { generation });
                        }
                    }
                    AudioWorkerCmd::Pause => {
                        let _ = sink.stop();
                    }
                    AudioWorkerCmd::Resume => {
                        let _ = sink.start();
                    }
                    AudioWorkerCmd::Seek(_) | AudioWorkerCmd::Stop => {
                        tail = Default::default();
                        let _ = sink.stop();
                    }
                }
            }
        });

        // Spawn background listener for track completion (auto-advance / next track)
        let state_ev = Arc::clone(&state);
        let notify_ev = Arc::clone(&notify);
        let cmd_tx_ev = cmd_tx.clone();
        let yt_dlp_ev = yt_dlp_path.clone();
        let gen_ev = Arc::clone(&generation);
        let cache_ev = cache.clone();
        let queue_ev = Arc::clone(&queue);
        let proxy_ev = Arc::clone(&proxy);

        let listener_active = Arc::clone(&active);
        tokio::spawn(async move {
            let mut shutdown_check = tokio::time::interval(Duration::from_millis(250));
            let mut recovery = UnavailableRecovery::default();
            let mut progress = crate::audio_health::Progress::default();
            let mut recovered_generation = None;
            loop {
                let event = tokio::select! {
                    event = event_rx.recv() => event,
                    _ = shutdown_check.tick() => {
                        if !listener_active.load(Ordering::Relaxed) { break; }
                        let generation = gen_ev.load(Ordering::SeqCst);
                        let retry = {
                            let s = state_ev.lock().unwrap();
                            let active = s.playback == Playback::Playing && !s.loading && s.connected;
                            let stalled = progress.stalled(active.then_some((generation,s.seek_sequence,s.position_ms)),Instant::now());
                            let silent_track = silent.load(Ordering::Relaxed) == generation
                                && s.track.as_ref().is_some_and(|t| t.duration_ms.saturating_sub(s.position_ms) > 15_000);
                            let interrupted = cache_ev.interrupted_stream.load(Ordering::Acquire) == generation;
                            if active && (stalled || silent_track || interrupted) && recovered_generation != Some(generation) {
                                s.track.clone().map(|t| (t,s.position_ms,s.seek_sequence,s.source.as_ref().map(|a|a.youtube_id.clone())))
                            } else { None }
                        };
                        if let Some((track,position,seek,failed)) = retry {
                            log::warn!("Playback watchdog: retrying the active recording once");
                            if Engine::start_track_checked(state_ev.clone(),notify_ev.clone(),cmd_tx_ev.clone(),
                                yt_dlp_ev.clone(),gen_ev.clone(),cache_ev.clone(),proxy_ev.clone(),track,position,true,false,
                                Some((generation,seek,failed))) {
                                recovered_generation = Some(generation.wrapping_add(1));
                            }
                            continue;
                        }
                        let advance = {
                            let current = state_ev.lock().unwrap();
                            recovery.should_advance(generation, current.playback, current.error.as_deref())
                        };
                        if advance && gen_ev.load(Ordering::SeqCst) == generation {
                            log::info!("Skipping an unavailable recording in the playback queue");
                            Engine::advance_next(
                                &state_ev, &notify_ev, &cmd_tx_ev, &yt_dlp_ev, &gen_ev, &cache_ev,
                                &proxy_ev, &queue_ev, false,
                            );
                        }
                        continue;
                    }
                };
                let Some(WorkerEvent::TrackEnded {
                    generation: end_gen,
                }) = event
                else {
                    break;
                };
                if !listener_active.load(Ordering::Relaxed) {
                    break;
                }
                let advance = {
                    let mut current = state_ev.lock().unwrap();
                    let generation = gen_ev.load(Ordering::SeqCst);
                    let advance = audio_ended(&mut current, generation, end_gen);
                    if generation == end_gen && current.playback == Playback::Paused {
                        notify_ev(EngineEvent::State(current.clone()));
                    }
                    advance
                };
                if advance {
                    log::info!("Track completed naturally, auto-advancing to next track");
                    Engine::advance_next(
                        &state_ev, &notify_ev, &cmd_tx_ev, &yt_dlp_ev, &gen_ev, &cache_ev,
                        &proxy_ev, &queue_ev, true,
                    );
                }
            }
        });

        Ok(Self {
            state,
            notify,
            device_id,
            device_name,
            audio,
            active,
            yt_dlp_path,
            cmd_tx,
            volume,
            generation,
            queue,
            #[cfg(windows)]
            radio_return: Mutex::default(),
            cache,
            proxy,
        })
    }

    pub fn credentials(&self) -> Option<crate::credentials::Credentials> {
        None
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn shutdown(&self) {
        self.active.store(false, Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::SeqCst);
        let _ = self.cmd_tx.send(AudioWorkerCmd::Stop);
        let mut state = self.state.lock().unwrap();
        state.position_ms = state.position_now();
        state.position_at = None;
        state.connected = false;
        state.playback = Playback::Stopped;
        (self.notify)(EngineEvent::State(state.clone()));
    }

    pub fn close_session(&self) {
        self.shutdown();
    }

    /// Path construction only; the auto-sync worker opens this file off-thread.
    pub fn cached_recording(&self, youtube_id: &str) -> Option<PathBuf> {
        if youtube_id.is_empty()
            || !youtube_id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return None;
        }
        Some(self.cache.audio_dir.join(format!("{youtube_id}.m4a")))
    }

    /// Runs on a backend blocking worker: cache IO never blocks drawing.
    pub async fn reload_song(&self, track: LocalTrack, video: Option<String>) {
        self.cache.forget_quick(&track);
        let key = extract_spotify_id(&track.uri);
        let lock = self.cache.resolution_lock(&track);
        {
            let _guard = lock.lock.lock().await;
            if let Some(id) = video.filter(|id| crate::addons::valid_video_id(id)) {
                let entry = CachedMatch {
                    youtube_id: id.clone(),
                    title: track.title.clone(),
                    duration_secs: track.duration_ms / 1000,
                    matcher_version: crate::audio_match::MATCHER_VERSION,
                    reference_key: recording_reference_key(&track),
                    source_kind: Some(SourceKind::MetadataMatch),
                    channel: track.artist_names(),
                    channel_id: String::new(),
                };
                if self.cache.persist_match(&key, entry).await.is_err() {
                    return;
                }
                let _ =
                    tokio::fs::remove_file(self.cache.audio_dir.join(format!("{id}.m4a"))).await;
            }
            let digest = hex(&Sha1::digest(track.uri.as_bytes()));
            let _ =
                tokio::fs::remove_file(self.cache.audio_dir.join(format!("{digest}.m4a"))).await;
        }
        drop(lock);
        for item in &mut self.queue.lock().unwrap().tracks {
            if item.uri == track.uri {
                *item = track.clone();
            }
        }
        let position = {
            let mut s = self.state.lock().unwrap();
            for item in &mut s.queue_tracks {
                if item.uri == track.uri {
                    *item = track.clone();
                }
            }
            if s.track.as_ref().is_none_or(|t| t.uri != track.uri) {
                return;
            }
            s.track = Some(track.clone());
            if s.playback != Playback::Playing {
                (self.notify)(EngineEvent::State(s.clone()));
                return;
            }
            s.position_now()
        };
        Self::start_track_checked(
            self.state.clone(),
            self.notify.clone(),
            self.cmd_tx.clone(),
            self.yt_dlp_path.clone(),
            self.generation.clone(),
            self.cache.clone(),
            self.proxy.clone(),
            track,
            position,
            true,
            false,
            None,
        );
    }

    pub fn rematch_current_audio(&self) {
        let track = self.state.lock().unwrap().track.clone();
        if let Some(track) = track {
            self.cache.forget_quick(&track);
            self.cache.remove_match(&extract_spotify_id(&track.uri));
            Self::start_track(
                Arc::clone(&self.state),
                Arc::clone(&self.notify),
                self.cmd_tx.clone(),
                self.yt_dlp_path.clone(),
                Arc::clone(&self.generation),
                self.cache.clone(),
                Arc::clone(&self.proxy),
                track,
                0,
            );
        }
    }

    pub fn keep_player(&self) -> KeptPlayer {
        KeptPlayer {
            state: Arc::clone(&self.state),
        }
    }

    pub fn carrying(&self) -> bool {
        false
    }

    pub fn interrupted(&self) -> Option<Interrupted> {
        self.state.lock().unwrap().interrupted()
    }

    pub fn resume_point(&self) -> Option<PlaybackResume> {
        let state = self.state.lock().unwrap();
        state.track.as_ref().map(|track| PlaybackResume::Track {
            uri: track.uri.clone(),
            position_ms: state.position_now(),
        })
    }

    pub fn resume(&self, resume: PlaybackResume) -> Result<()> {
        log::info!("YoutubePlayer: resume {resume:?}");
        Ok(())
    }

    fn start_track(
        state: Arc<Mutex<LocalState>>,
        notify: Notify,
        cmd_tx: mpsc::Sender<AudioWorkerCmd>,
        yt_dlp_path: Option<PathBuf>,
        generation_atomic: Arc<AtomicU64>,
        cache: MatchCache,
        proxy: Arc<Mutex<crate::settings::ProxyConfig>>,
        track: LocalTrack,
        start_pos_ms: u32,
    ) {
        Self::start_track_checked(
            state,
            notify,
            cmd_tx,
            yt_dlp_path,
            generation_atomic,
            cache,
            proxy,
            track,
            start_pos_ms,
            false,
            false,
            None,
        );
    }

    fn start_track_checked(
        state: Arc<Mutex<LocalState>>,
        notify: Notify,
        cmd_tx: mpsc::Sender<AudioWorkerCmd>,
        yt_dlp_path: Option<PathBuf>,
        generation_atomic: Arc<AtomicU64>,
        cache: MatchCache,
        proxy: Arc<Mutex<crate::settings::ProxyConfig>>,
        track: LocalTrack,
        start_pos_ms: u32,
        reload: bool,
        automatic: bool,
        retry: Option<(u64, u64, Option<String>)>,
    ) -> bool {
        let generation;

        let artist_name = track.artist_names();
        let track_title = track.title.clone();
        let spotify_id = extract_spotify_id(&track.uri);

        {
            let mut s = state.lock().unwrap();
            if reload
                && (s.playback != Playback::Playing
                    || s.track.as_ref().is_none_or(|t| t.uri != track.uri))
            {
                return false;
            }
            if retry.as_ref().is_some_and(|(g, seek, _)| {
                generation_atomic.load(Ordering::SeqCst) != *g
                    || s.seek_sequence != *seek
                    || s.position_ms != start_pos_ms
            }) {
                return false;
            }
            generation = generation_atomic.fetch_add(1, Ordering::SeqCst) + 1;
            // The decoder already stopped ordinary transitions at EOF.
            // Draining a prepared overlap here creates an audible second fade.
            if !automatic {
                let _ = cmd_tx.send(AudioWorkerCmd::Stop);
            }
            s.source = None;
            s.quality = None;
            if s.track.as_ref().is_some_and(|old| old.uri != track.uri) {
                s.previous_track = s.track.clone();
            }
            s.track = Some(track.clone());
            s.playback = Playback::Loading;
            s.loading = true;
            s.error = None;
            s.position_ms = start_pos_ms;
            s.position_at = None;
            s.plan_shuffle_next();
            s.track_sequence += 1;
            notify(EngineEvent::State(s.clone()));
        }

        if !track.has_recording_metadata() && !radio_direct_id(&track) {
            if standalone_radio() {
                audio_failed(
                    &state,
                    &notify,
                    &generation_atomic,
                    generation,
                    "Radio: missing recording details",
                );
                return true;
            }
            // MetadataFailed may never arrive when the provider disconnects.
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    let mut s = state.lock().unwrap();
                    if generation_atomic.load(Ordering::SeqCst) == generation
                        && s.playback == Playback::Loading
                        && s.track
                            .as_ref()
                            .is_some_and(|t| !t.has_recording_metadata())
                    {
                        s.loading = false;
                        s.playback = Playback::Stopped;
                        playback_report::Attempt::begin(track.uri.starts_with("spotify:track:"))
                            .mark(Diagnostic::MissingMetadata);
                        s.error = Some("Track details timed out. Try reloading this song.".into());
                        notify(EngineEvent::State(s.clone()));
                    }
                });
            }
            return true;
        }

        let state_clone = Arc::clone(&state);
        let notify_clone = Arc::clone(&notify);
        let cmd_tx_clone = cmd_tx.clone();
        let current_gen = Arc::clone(&generation_atomic);
        let proxy_cfg = proxy.lock().unwrap().clone();

        tokio::spawn(async move {
            if current_gen.load(Ordering::SeqCst) != generation {
                return;
            }

            let report = playback_report::Attempt::begin(track.uri.starts_with("spotify:track:"));
            if retry.is_some() {
                report.mark(Diagnostic::Retry);
            }
            let yt_dlp = match yt_dlp_path {
                Some(path) => path,
                None => {
                    report.mark(Diagnostic::MissingHelper);
                    audio_failed(
                        &state_clone,
                        &notify_clone,
                        &current_gen,
                        generation,
                        "yt-dlp is not available. Install yt-dlp for audio playback.",
                    );
                    return;
                }
            };

            let audio_started = Instant::now();
            let began = std::sync::atomic::AtomicBool::new(false);
            let mut publish = |input: Box<dyn MediaSource>, verified: Option<PlaybackSource>| {
                began.store(true, Ordering::Relaxed);
                log::info!(
                    "Playback audio preparation: {} ms",
                    audio_started.elapsed().as_millis()
                );
                let source = verified.or_else(|| {
                    cache.get_match(&spotify_id).map(|matched| PlaybackSource {
                        youtube_id: matched.youtube_id,
                        title: matched.title,
                        duration_ms: matched.duration_secs.saturating_mul(1000),
                    })
                });

                {
                    let mut s = state_clone.lock().unwrap();
                    if current_gen.load(Ordering::SeqCst) != generation {
                        report.mark(Diagnostic::Cancelled);
                        return;
                    }
                    s.source = source;
                    s.playback = Playback::Playing;
                    s.loading = false;
                    s.position_at = Some(Instant::now());
                    // Order Play before a concurrent Pause/Stop. The command and
                    // published state must describe the same playback generation.
                    if cmd_tx_clone
                        .send(AudioWorkerCmd::Play {
                            input,
                            start_pos_ms,
                            generation,
                        })
                        .is_err()
                    {
                        s.playback = Playback::Stopped;
                        s.position_at = None;
                        s.source = None;
                        s.error = Some("The audio worker stopped. Restart local playback.".into());
                        report.mark(Diagnostic::Failed);
                    } else {
                        report.mark(Diagnostic::Ready);
                    }
                    notify_clone(EngineEvent::State(s.clone()));
                }
            };
            // If Next catches a prefetch, take its already signal-checked reader instead
            // of waiting for the whole download or launching a second resolver.
            let resolution = cache.resolution_lock(&track);
            if retry.is_none()
                && let Some(bytes) = cache.take_ready(&track)
            {
                report.mark(Diagnostic::Prefetch);
                publish(Box::new(Cursor::new(Arc::unwrap_or_clone(bytes))), None);
                return;
            }
            let mut retried = retry.is_some();
            let result = loop {
                let progress = || {
                    (
                        resolution.incoming.load(Ordering::Relaxed),
                        resolution.attempts.load(Ordering::Relaxed),
                    )
                };
                let mut last = progress();
                let mut changed = Instant::now();
                let action = tokio::select! {
                    biased;
                    stream = resolution.take(), if retry.is_none() => {
                        report.mark(Diagnostic::Prefetch);
                        publish(stream.0, stream.1);
                        return;
                    }
                    result = report.observe(prepare_track_audio(
                        &yt_dlp, &cache, &track, &proxy_cfg, Some(&mut publish),
                        retry.as_ref().and_then(|v|v.2.as_deref()),
                    )) => break result,
                    action = async {
                        loop {
                            if current_gen.load(Ordering::SeqCst) != generation {return None;}
                            let received = progress();
                            if received != last {
                                last = received;
                                changed = Instant::now();
                            }
                            let action = startup_action(audio_started.elapsed(),changed.elapsed(),retried,standalone_radio(),began.load(Ordering::Acquire));
                            if action == StartupAction::Retry
                                && resolution.defer_import_retry(&cache, &track, changed.elapsed())
                            {
                                tokio::time::sleep(Duration::from_millis(100)).await;
                                continue;
                            }
                            if action != StartupAction::Wait {return Some(action);}
                            tokio::time::sleep(Duration::from_millis(100)).await;
                        }
                    } => action,
                };
                if current_gen.load(Ordering::SeqCst) != generation {
                    if !began.load(Ordering::Acquire) {
                        report.mark(Diagnostic::Cancelled);
                    }
                    return;
                }
                match action {
                    Some(StartupAction::Retry) => {
                        // Dropping the first future stops its child process. Wake a blocked
                        // speculative owner too, so retrying does not queue behind it.
                        resolution.cancel_prefetch.notify_waiters();
                        if track.has_recording_metadata() && !resolution.lone_import_source(&cache, &track) {
                            resolution.reject_stalled();
                        }
                        retried = true;
                        report.mark(Diagnostic::Retry);
                        log::warn!(
                            "Playback startup stalled; retrying once with {} unavailable sources excluded",
                            resolution.exclusions(None).len()
                        );
                    }
                    Some(StartupAction::Fail) => {
                        resolution.cancel_prefetch.notify_waiters();
                        report.mark(Diagnostic::Timeout);
                        break Err(anyhow::anyhow!("Recording start timed out"));
                    }
                    _ => return,
                }
            };
            match result {
                Ok(bytes) if !began.load(Ordering::Relaxed) => {
                    publish(Box::new(Cursor::new(Arc::unwrap_or_clone(bytes))), None)
                }
                Ok(_) => {}
                Err(err) => {
                    if began.load(Ordering::Relaxed) {
                        report.mark(Diagnostic::Interrupted);
                    } else {
                        report.mark(Diagnostic::Failed);
                    }
                    if retry.is_none() && began.load(Ordering::Relaxed) {
                        // Defer recovery to the generation-checked watchdog. A user pause
                        // or a device handoff takes precedence over this failed transfer.
                        cache
                            .interrupted_stream
                            .store(generation, Ordering::Release);
                        return;
                    }
                    log::error!("Failed to fetch audio for '{artist_name} - {track_title}': {err}");
                    audio_failed(
                        &state_clone,
                        &notify_clone,
                        &current_gen,
                        generation,
                        &format!("Playback failed: {err}"),
                    );
                }
            }
        });
        true
    }

    fn prefetch_upcoming_tracks(
        state: Arc<Mutex<LocalState>>,
        queue: Arc<Mutex<QueueState>>,
        cache: MatchCache,
        yt_dlp_path: Option<PathBuf>,
        proxy: Arc<Mutex<crate::settings::ProxyConfig>>,
        count: usize,
    ) {
        let Some(yt_dlp) = yt_dlp_path else { return };
        let proxy_cfg = proxy.lock().unwrap().clone();
        let expected = state.lock().unwrap().track_sequence;
        tokio::spawn(async move {
            // Give the requested song priority over speculative downloads.
            loop {
                let (sequence, playback) = {
                    let current = state.lock().unwrap();
                    (current.track_sequence, current.playback)
                };
                if sequence != expected || matches!(playback, Playback::Stopped | Playback::Paused)
                {
                    return;
                }
                if playback == Playback::Playing {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let fetch_ms = cache.last_fetch_ms.load(Ordering::Relaxed);
            let (planned, limit) = {
                let current = state.lock().unwrap();
                if current.track_sequence != expected || current.playback != Playback::Playing {
                    return;
                }
                let room = current
                    .playback_duration_ms()
                    .saturating_sub(current.position_ms)
                    > 90_000;
                (
                    current.shuffle_next.clone(),
                    if room && count == 2 && (1..=4500).contains(&fetch_ms) {
                        3
                    } else {
                        count
                    },
                )
            };
            let tracks: Vec<LocalTrack> = {
                let q = queue.lock().unwrap();
                prefetch_order(&q, planned.as_ref(), limit)
            };

            // Resolve the second song's metadata while preparing the first. Audio
            // downloads stay sequential and an early Next shares the pending lookup.
            if fetch_ms < 8500
                && count >= 2
                && let Some(second) = tracks.get(1)
                && second.uri.starts_with("spotify:track:")
                && second.has_recording_metadata()
                && cache.reusable_match(second).is_none()
            {
                let (cache, second, proxy) = (cache.clone(), second.clone(), proxy_cfg.clone());
                tokio::spawn(async move {
                    quick_catalogue_lookup(&cache, &second, &proxy).await;
                });
            }
            let mut uncached = 0;
            for (slot, track) in tracks.into_iter().enumerate() {
                // SoundCloud playback is on demand. Do not warm other search hits.
                if track.uri.starts_with("vibefy:soundcloud:") {
                    continue;
                }
                if state.lock().unwrap().track_sequence != expected {
                    return;
                }
                let known = cache.reusable_match(&track);
                let needs_download = known
                    .as_ref()
                    .is_none_or(|matched| !cache.has_cached_audio(&matched.youtube_id));
                if !needs_download
                    && slot == 0
                    && let Some(m) = known.as_ref()
                    && crate::addons::valid_video_id(&m.youtube_id)
                    && tokio::fs::metadata(cache.audio_dir.join(format!("{}.m4a", m.youtube_id)))
                        .await
                        .is_ok_and(|info| info.len() <= 8 * 1024 * 1024)
                    && let Some(bytes) = cache.read_audio(std::slice::from_ref(&m.youtube_id)).await
                    && let Ok(bytes) = crate::recording_signal::audible(Arc::new(bytes)).await
                    && state.lock().unwrap().track_sequence == expected
                {
                    cache.stage_ready(&track, m.youtube_id.clone(), bytes);
                }
                if needs_download {
                    // A third slot may reuse a known source; never add a third cold search.
                    if slot >= count
                        && (uncached >= count
                            || known.is_none()
                            || cache.last_fetch_ms.load(Ordering::Relaxed) > 4500)
                    {
                        break;
                    }
                    uncached += 1;
                    log::info!("Preparing upcoming recording in slot {}", slot + 1);
                    let resolution = cache.resolution_lock(&track);
                    let mut offer = |reader, source| resolution.offer(reader, source);
                    tokio::select! {
                        result = prepare_track_audio(&yt_dlp, &cache, &track, &proxy_cfg, Some(&mut offer), None) => {
                            if slot == 0 && !resolution.claimed.load(Ordering::Acquire)
                                && let Ok(bytes) = result
                                && state.lock().unwrap().track_sequence == expected
                                && let Some(m) = cache.reusable_match(&track)
                            {
                                cache.stage_ready(&track, m.youtube_id, bytes);
                            }
                        },
                        _ = resolution.cancel_prefetch.notified() => return,
                        _ = async {
                            loop {
                                {
                                    let current = state.lock().unwrap();
                                    if current.playback == Playback::Stopped
                                        || (current.playback == Playback::Paused && !resolution.claimed.load(Ordering::Acquire))
                                        || (current.track_sequence != expected
                                        && current.track.as_ref().is_none_or(|selected| selected.uri != track.uri)
                                    ) {
                                        return;
                                    }
                                }
                                tokio::time::sleep(Duration::from_millis(100)).await;
                            }
                        } => return,
                    }
                }
            }
        });
    }

    fn advance_next(
        state: &Arc<Mutex<LocalState>>,
        notify: &Notify,
        cmd_tx: &mpsc::Sender<AudioWorkerCmd>,
        yt_dlp_path: &Option<PathBuf>,
        generation_atomic: &Arc<AtomicU64>,
        cache: &MatchCache,
        proxy: &Arc<Mutex<crate::settings::ProxyConfig>>,
        queue: &Arc<Mutex<QueueState>>,
        autoplay: bool,
    ) {
        let planned = state
            .lock()
            .unwrap()
            .shuffle_next
            .as_ref()
            .map(|t| t.uri.clone());
        let next_track = {
            let mut q = queue.lock().unwrap();
            q.next_index(autoplay, planned.as_deref())
                .and_then(|index| {
                    let consumes_manual = q.manual_queue_count > 0
                        && !(q.repeat == RepeatMode::Track && autoplay)
                        && index == q.current_index + 1;
                    if consumes_manual {
                        q.manual_queue_count -= 1;
                    }
                    q.select_shuffle_row(index);
                    q.current_index = index;
                    if q.repeat == RepeatMode::Context
                        && q.shuffle_order.as_ref().is_some_and(Vec::is_empty)
                    {
                        q.shuffle_history.clear();
                        q.refill_shuffle();
                    }
                    q.tracks.get(index).cloned()
                })
        };

        if let Some(track) = next_track {
            {
                let q = queue.lock().unwrap();
                let mut s = state.lock().unwrap();
                q.sync_local(&mut s);
            }
            Self::start_track_checked(
                Arc::clone(state),
                Arc::clone(notify),
                cmd_tx.clone(),
                yt_dlp_path.clone(),
                Arc::clone(generation_atomic),
                cache.clone(),
                Arc::clone(proxy),
                track,
                0,
                false,
                autoplay,
                None,
            );

            // Proactively prefetch next 2 tracks in background
            Self::prefetch_upcoming_tracks(
                Arc::clone(state),
                Arc::clone(queue),
                cache.clone(),
                yt_dlp_path.clone(),
                Arc::clone(proxy),
                2,
            );
        } else {
            let mut s = state.lock().unwrap();
            // Cancel a pending resolver as well as a running decoder at queue end.
            generation_atomic.fetch_add(1, Ordering::SeqCst);
            let _ = cmd_tx.send(AudioWorkerCmd::Stop);
            s.loading = false;
            s.source = None;
            s.error = None;
            s.playback = Playback::Stopped;
            s.position_ms = 0;
            s.position_at = None;
            s.track_sequence += 1;
            let mut snapshot = s.clone();
            snapshot.natural_end = autoplay;
            notify(EngineEvent::State(snapshot));
        }
    }

    fn advance_previous(
        state: &Arc<Mutex<LocalState>>,
        notify: &Notify,
        cmd_tx: &mpsc::Sender<AudioWorkerCmd>,
        yt_dlp_path: &Option<PathBuf>,
        generation_atomic: &Arc<AtomicU64>,
        cache: &MatchCache,
        proxy: &Arc<Mutex<crate::settings::ProxyConfig>>,
        queue: &Arc<Mutex<QueueState>>,
    ) {
        let current_pos = state.lock().unwrap().position_now();
        if current_pos > 3000 && !standalone_radio() {
            let _ = cmd_tx.send(AudioWorkerCmd::Seek(0));
            let mut s = state.lock().unwrap();
            s.position_ms = 0;
            s.position_at = if s.playback == Playback::Playing {
                Some(Instant::now())
            } else {
                None
            };
            s.seek_sequence += 1;
            notify(EngineEvent::State(s.clone()));
        } else {
            let prev_track = {
                let mut q = queue.lock().unwrap();
                if q.shuffle_order.is_some() {
                    if q.manual_queue_count == 0
                        && let Some(index) = q.shuffle_history.pop()
                    {
                        let current = q.current_index;
                        if let Some(order) = &mut q.shuffle_order {
                            order.insert(0, current);
                        }
                        q.current_index = index;
                    }
                    q.tracks.get(q.current_index).cloned()
                } else if q.current_index > 0 {
                    q.current_index -= 1;
                    q.tracks.get(q.current_index).cloned()
                } else {
                    q.tracks.first().cloned()
                }
            };

            if let Some(track) = prev_track {
                {
                    let q = queue.lock().unwrap();
                    let mut s = state.lock().unwrap();
                    q.sync_local(&mut s);
                }
                Self::start_track(
                    Arc::clone(state),
                    Arc::clone(notify),
                    cmd_tx.clone(),
                    yt_dlp_path.clone(),
                    Arc::clone(generation_atomic),
                    cache.clone(),
                    Arc::clone(proxy),
                    track,
                    0,
                );
            } else {
                let _ = cmd_tx.send(AudioWorkerCmd::Stop);
                let mut s = state.lock().unwrap();
                s.position_ms = 0;
                s.position_at = None;
                s.playback = Playback::Stopped;
                s.track_sequence += 1;
                notify(EngineEvent::State(s.clone()));
            }
        }
    }

    fn enqueue_track(&self, new_track: LocalTrack) {
        let mut q = self.queue.lock().unwrap();
        let insert_idx = (q.current_index + 1 + q.manual_queue_count).min(q.tracks.len());
        q.adjust_shuffle_indexes(insert_idx, 0, 1);
        q.tracks.insert(insert_idx, new_track);
        q.manual_positions.push(insert_idx);
        q.manual_queue_count += 1;
        let mut state = self.state.lock().unwrap();
        q.sync_local(&mut state);
        (self.notify)(EngineEvent::State(state.clone()));
    }
    pub fn command(&self, command: PlayerCommand) -> Result<()> {
        log::debug!(
            "Player command received: {:?}",
            std::mem::discriminant(&command)
        );
        // Keep the entire queue (including reserved shuffle order and manual
        // positions) in the engine, where the transition is serialized.
        #[cfg(windows)]
        let jump_position = match &command {
            PlayerCommand::RadioJump(_, pos, _) => *pos,
            _ => 0,
        };
        #[cfg(not(windows))]
        let jump_position = 0;
        #[cfg(windows)]
        let command = match command {
            PlayerCommand::RadioJump(index, _, uri) => {
                if self
                    .queue
                    .lock()
                    .unwrap()
                    .tracks
                    .get(index)
                    .is_none_or(|t| t.uri != uri)
                {
                    return Ok(());
                }
                PlayerCommand::SkipTo(index)
            }
            PlayerCommand::RadioNext(index, uri) => {
                let mut q = self.queue.lock().unwrap();
                if q.radio_next(index, &uri) {
                    let mut state = self.state.lock().unwrap();
                    q.sync_local(&mut state);
                    (self.notify)(EngineEvent::State(state.clone()));
                }
                return Ok(());
            }
            PlayerCommand::StartCuts(tracks) => {
                if tracks.is_empty()
                    || tracks
                        .iter()
                        .any(|t| !t.uri.starts_with("vibefy:juicevault:"))
                {
                    anyhow::bail!("No playable JuiceVault cuts");
                }
                let mut saved = self.radio_return.lock().unwrap();
                if saved.is_some() {
                    return Ok(());
                }
                let mut queue = self.queue.lock().unwrap();
                let state = self.state.lock().unwrap();
                *saved = Some((
                    std::mem::take(&mut *queue),
                    state.track.clone(),
                    state.position_now(),
                ));
                PlayerCommand::Load(LoadSpec {
                    offset_index: Some(rand::random_range(0..tracks.len()) as u32),
                    queue_tracks: tracks,
                    play: true,
                    shuffle: Some(true),
                    repeat: Some(RepeatMode::Context),
                    ..Default::default()
                })
            }
            PlayerCommand::LeaveCuts { play } => {
                let Some((original, track, position)) = self.radio_return.lock().unwrap().take()
                else {
                    return Ok(());
                };
                {
                    let mut queue = self.queue.lock().unwrap();
                    let mut state = self.state.lock().unwrap();
                    self.generation.fetch_add(1, Ordering::SeqCst);
                    let _ = self.cmd_tx.send(AudioWorkerCmd::Stop);
                    *queue = original;
                    state.track = track;
                    state.previous_track = None;
                    state.source = None;
                    state.playback = if state.track.is_some() {
                        Playback::Paused
                    } else {
                        Playback::Stopped
                    };
                    state.position_ms = position;
                    state.position_at = None;
                    state.error = None;
                    state.loading = false;
                    state.track_sequence = state.track_sequence.wrapping_add(1);
                    queue.sync_local(&mut state);
                    (self.notify)(EngineEvent::State(state.clone()));
                    if !play || state.track.is_none() {
                        return Ok(());
                    }
                }
                PlayerCommand::SetPlaying(true)
            }
            other => other,
        };
        match command {
            #[cfg(windows)]
            PlayerCommand::RadioJump(..)
            | PlayerCommand::RadioNext(..)
            | PlayerCommand::StartCuts(_)
            | PlayerCommand::LeaveCuts { .. } => unreachable!(),
            PlayerCommand::UpdateMetadata(track) => {
                let (restart, position) = {
                    let mut queue = self.queue.lock().unwrap();
                    let mut state = self.state.lock().unwrap();
                    let restart = receive_track_metadata(&mut state, &mut queue, &track);
                    (self.notify)(EngineEvent::State(state.clone()));
                    (restart, state.position_ms)
                };
                if let Some(track) = restart {
                    Self::start_track(
                        Arc::clone(&self.state),
                        Arc::clone(&self.notify),
                        self.cmd_tx.clone(),
                        self.yt_dlp_path.clone(),
                        Arc::clone(&self.generation),
                        self.cache.clone(),
                        Arc::clone(&self.proxy),
                        track,
                        position,
                    );
                }
            }
            PlayerCommand::MetadataFailed(uri) => {
                let mut state = self.state.lock().unwrap();
                if state
                    .track
                    .as_ref()
                    .is_some_and(|track| track.uri == uri && !track.has_recording_metadata())
                {
                    state.playback = Playback::Stopped;
                    state.loading = false;
                    state.error = Some("Cannot load Spotify track details yet. Try again after the network or Spotify rate limit recovers.".into());
                    (self.notify)(EngineEvent::State(state.clone()));
                }
            }
            PlayerCommand::Load(spec) => {
                let mut q = self.queue.lock().unwrap();
                q.shuffle = spec.shuffle.unwrap_or(q.shuffle);
                q.repeat = spec.repeat.unwrap_or(q.repeat);
                q.manual_queue_count = 0;
                q.manual_positions.clear();

                if !spec.queue_tracks.is_empty() {
                    q.tracks = spec.queue_tracks;
                    if let Some(offset) = &spec.offset_uri {
                        q.current_index =
                            q.tracks.iter().position(|t| t.uri == *offset).unwrap_or(0);
                    } else if let Some(idx) = spec.offset_index {
                        q.current_index = (idx as usize).min(q.tracks.len().saturating_sub(1));
                    } else {
                        q.current_index = 0;
                    }
                } else if let Some(t) = &spec.track {
                    q.tracks = vec![t.clone()];
                    q.current_index = 0;
                }
                q.reset_shuffle();

                let track = q
                    .tracks
                    .get(q.current_index)
                    .cloned()
                    .or(spec.track)
                    .unwrap_or_else(|| {
                        let track_uri = spec
                            .offset_uri
                            .or_else(|| spec.uris.first().cloned())
                            .unwrap_or_else(|| "spotify:track:placeholder".to_string());
                        LocalTrack {
                            uri: track_uri,
                            name: "Loading from YouTube...".into(),
                            title: "Loading from YouTube...".into(),
                            album: "YouTube Audio".into(),
                            album_name: "YouTube Audio".into(),
                            artists: vec![ArtistRef {
                                name: "Unknown Artist".into(),
                                id: None,
                                uri: None,
                            }],
                            duration_ms: 0,
                            cover_url: None,
                            art_url: None,
                            art_small_url: None,
                            is_episode: false,
                        }
                    });
                {
                    let mut s = self.state.lock().unwrap();
                    q.sync_local(&mut s);
                    if loading_same_track(&s, &track, spec.position_ms) {
                        drop(q);
                        let snapshot = s.clone();
                        drop(s);
                        (self.notify)(EngineEvent::State(snapshot));
                        return Ok(());
                    }
                }
                drop(q);

                Self::start_track(
                    Arc::clone(&self.state),
                    Arc::clone(&self.notify),
                    self.cmd_tx.clone(),
                    self.yt_dlp_path.clone(),
                    Arc::clone(&self.generation),
                    self.cache.clone(),
                    Arc::clone(&self.proxy),
                    track,
                    spec.position_ms,
                );

                // Proactively prefetch next 2 tracks in background
                Self::prefetch_upcoming_tracks(
                    Arc::clone(&self.state),
                    Arc::clone(&self.queue),
                    self.cache.clone(),
                    self.yt_dlp_path.clone(),
                    Arc::clone(&self.proxy),
                    2,
                );
            }
            PlayerCommand::Toggle | PlayerCommand::SetPlaying(_) => {
                let mut state = self.state.lock().unwrap();
                if let PlayerCommand::SetPlaying(playing) = command {
                    if (playing && matches!(state.playback, Playback::Playing | Playback::Loading))
                        || (!playing
                            && matches!(state.playback, Playback::Paused | Playback::Stopped))
                    {
                        return Ok(());
                    }
                }
                if state.playback == Playback::Loading {
                    self.generation.fetch_add(1, Ordering::SeqCst);
                    state.playback = Playback::Paused;
                    state.loading = false;
                    (self.notify)(EngineEvent::State(state.clone()));
                    return Ok(());
                } else if state.playback == Playback::Playing {
                    state.position_ms = state.position_now();
                    state.playback = Playback::Paused;
                    state.position_at = None;
                    if self.cmd_tx.send(AudioWorkerCmd::Pause).is_err() {
                        state.playback = Playback::Stopped;
                        state.source = None;
                        state.error =
                            Some("The audio worker stopped. Restart local playback.".into());
                    }
                } else if state.playback == Playback::Paused || state.playback == Playback::Stopped
                {
                    if state.source.is_none()
                        && let Some(track) = state.track.clone()
                    {
                        let position = state.position_ms;
                        drop(state);
                        Self::start_track(
                            Arc::clone(&self.state),
                            Arc::clone(&self.notify),
                            self.cmd_tx.clone(),
                            self.yt_dlp_path.clone(),
                            Arc::clone(&self.generation),
                            self.cache.clone(),
                            Arc::clone(&self.proxy),
                            track,
                            position,
                        );
                        return Ok(());
                    }
                    state.playback = Playback::Playing;
                    state.position_at = Some(Instant::now());
                    if self.cmd_tx.send(AudioWorkerCmd::Resume).is_err() {
                        state.playback = Playback::Stopped;
                        state.position_at = None;
                        state.source = None;
                        state.error =
                            Some("The audio worker stopped. Restart local playback.".into());
                    }
                }
                (self.notify)(EngineEvent::State(state.clone()));
            }
            PlayerCommand::Next => {
                log::info!("YoutubePlayer: Next track requested");
                Self::advance_next(
                    &self.state,
                    &self.notify,
                    &self.cmd_tx,
                    &self.yt_dlp_path,
                    &self.generation,
                    &self.cache,
                    &self.proxy,
                    &self.queue,
                    false,
                );
            }
            PlayerCommand::Previous => {
                log::info!("YoutubePlayer: Previous track requested");
                Self::advance_previous(
                    &self.state,
                    &self.notify,
                    &self.cmd_tx,
                    &self.yt_dlp_path,
                    &self.generation,
                    &self.cache,
                    &self.proxy,
                    &self.queue,
                );
            }
            PlayerCommand::Seek(pos) => {
                let _ = self.cmd_tx.send(AudioWorkerCmd::Seek(pos));
                let mut state = self.state.lock().unwrap();
                state.position_ms = pos;
                state.position_at = if state.playback == Playback::Playing {
                    Some(Instant::now())
                } else {
                    None
                };
                state.seek_sequence += 1;
                (self.notify)(EngineEvent::State(state.clone()));
            }
            PlayerCommand::Volume(vol) | PlayerCommand::VolumePreview(vol) => {
                self.volume.store(vol as u32, Ordering::Relaxed);
                let mut state = self.state.lock().unwrap();
                state.volume = vol;
                (self.notify)(EngineEvent::State(state.clone()));
            }
            PlayerCommand::Shuffle(enabled) => {
                let mut q = self.queue.lock().unwrap();
                if q.shuffle != enabled {
                    q.shuffle = enabled;
                    q.reset_shuffle();
                }
                let mut state = self.state.lock().unwrap();
                q.sync_local(&mut state);
                (self.notify)(EngineEvent::State(state.clone()));
            }
            PlayerCommand::MoveContextQueueRow { from, to, uri } => {
                let mut q = self.queue.lock().unwrap();
                if q.move_context_row(from, to, &uri) {
                    let mut state = self.state.lock().unwrap();
                    q.sync_local(&mut state);
                    (self.notify)(EngineEvent::State(state.clone()));
                }
            }
            PlayerCommand::Repeat(mode) => {
                let mut q = self.queue.lock().unwrap();
                q.repeat = mode;
                if mode == RepeatMode::Context
                    && q.shuffle_order.as_ref().is_some_and(Vec::is_empty)
                {
                    q.shuffle_history.clear();
                    q.refill_shuffle();
                }
                let mut state = self.state.lock().unwrap();
                q.sync_local(&mut state);
                (self.notify)(EngineEvent::State(state.clone()));
            }
            PlayerCommand::ClearQueue => {
                let mut q = self.queue.lock().unwrap();
                if q.manual_queue_count > 0 {
                    let start = (q.current_index + 1).min(q.tracks.len());
                    let end = (start + q.manual_queue_count).min(q.tracks.len());
                    q.adjust_shuffle_indexes(start, end - start, 0);
                    q.tracks.drain(start..end);
                    q.manual_queue_count = 0;
                }
                let mut state = self.state.lock().unwrap();
                q.sync_local(&mut state);
                (self.notify)(EngineEvent::State(state.clone()));
            }
            PlayerCommand::AddToQueue(uri) => self.enqueue_track(LocalTrack {
                uri,
                name: "Queued track".into(),
                title: "Queued track".into(),
                ..Default::default()
            }),
            PlayerCommand::AddResolvedToQueue(track) => self.enqueue_track(track),
            PlayerCommand::SkipTo(target_idx) => {
                let mut q = self.queue.lock().unwrap();
                if target_idx < q.tracks.len() {
                    q.skip_to(target_idx);
                    let track = q.tracks[target_idx].clone();
                    {
                        let mut state = self.state.lock().unwrap();
                        q.sync_local(&mut state);
                    }
                    drop(q);
                    Self::start_track(
                        Arc::clone(&self.state),
                        Arc::clone(&self.notify),
                        self.cmd_tx.clone(),
                        self.yt_dlp_path.clone(),
                        Arc::clone(&self.generation),
                        self.cache.clone(),
                        Arc::clone(&self.proxy),
                        track,
                        jump_position,
                    );
                    Self::prefetch_upcoming_tracks(
                        Arc::clone(&self.state),
                        Arc::clone(&self.queue),
                        self.cache.clone(),
                        self.yt_dlp_path.clone(),
                        Arc::clone(&self.proxy),
                        2,
                    );
                }
            }
            PlayerCommand::SkipToUri(uri) => {
                let mut q = self.queue.lock().unwrap();
                let manual = q.current_index + 1..=q.current_index + q.manual_queue_count;
                let shuffled = q.shuffle_order.as_ref().and_then(|order| {
                    manual
                        .clone()
                        .chain(order.iter().copied())
                        .find(|&index| q.tracks[index].uri == uri)
                });
                let found = shuffled.or_else(|| {
                    q.tracks
                        .iter()
                        .enumerate()
                        .skip(q.current_index + 1)
                        .find(|(_, t)| t.uri == uri)
                        .or_else(|| q.tracks.iter().enumerate().find(|(_, t)| t.uri == uri))
                        .map(|(i, _)| i)
                });
                if let Some(target_idx) = found {
                    q.skip_to(target_idx);
                    let track = q.tracks[target_idx].clone();
                    {
                        let mut state = self.state.lock().unwrap();
                        q.sync_local(&mut state);
                    }
                    drop(q);
                    Self::start_track(
                        Arc::clone(&self.state),
                        Arc::clone(&self.notify),
                        self.cmd_tx.clone(),
                        self.yt_dlp_path.clone(),
                        Arc::clone(&self.generation),
                        self.cache.clone(),
                        Arc::clone(&self.proxy),
                        track,
                        0,
                    );
                    Self::prefetch_upcoming_tracks(
                        Arc::clone(&self.state),
                        Arc::clone(&self.queue),
                        self.cache.clone(),
                        self.yt_dlp_path.clone(),
                        Arc::clone(&self.proxy),
                        2,
                    );
                }
            }
            PlayerCommand::Transfer => {}
        }

        Ok(())
    }
}

pub struct Rootlist {
    pub uris: Vec<String>,
    pub entries: Vec<RootlistEntry>,
    pub editable: BTreeSet<String>,
}

pub fn editable_uris<'a>(uris: impl IntoIterator<Item = &'a String>) -> BTreeSet<String> {
    uris.into_iter().cloned().collect()
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RootlistEntry {
    Playlist(String),
    FolderStart { id: String, name: String },
    FolderEnd,
}

pub fn parse_rootlist(uris: &[String]) -> Vec<RootlistEntry> {
    uris.iter()
        .map(|u| RootlistEntry::Playlist(u.clone()))
        .collect()
}

pub const AUDIO_KEY_REFUSED: &str = "Spotify refused an audio key";
#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    #[cfg(windows)]
    #[tokio::test]
    async fn game_radio_restores_position_shuffle_and_manual_queue() {
        let root =
            std::env::temp_dir().join(format!("vibefy-radio-test-{}", rand::random::<u64>()));
        let dirs = crate::paths::AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let config = crate::app::engine_config(
            &dirs,
            &crate::settings::Settings::default(),
            crate::settings::ProxyConfig::Off,
            AudioTap::new(),
            crate::eq::shared(),
        );
        let engine = Engine::connect(
            &config,
            None,
            Default::default(),
            (),
            Arc::new(|_| {}),
            None,
        )
        .await
        .unwrap();
        let rows: Vec<_> = (0..5)
            .map(|i| LocalTrack {
                uri: format!("local-{i}"),
                ..Default::default()
            })
            .collect();
        let original = QueueState {
            tracks: rows.clone(),
            current_index: 1,
            shuffle: true,
            shuffle_order: Some(vec![4, 3]),
            manual_queue_count: 1,
            ..Default::default()
        };
        *engine.radio_return.lock().unwrap() = Some((original, Some(rows[1].clone()), 42_019));
        engine
            .command(PlayerCommand::LeaveCuts { play: false })
            .unwrap();
        let state = engine.state.lock().unwrap();
        assert_eq!(state.playback, Playback::Paused);
        assert_eq!(state.position_ms, 42_019);
        assert_eq!(state.track.as_ref(), Some(&rows[1]));
        assert_eq!(state.upcoming_indices().collect::<Vec<_>>(), [2, 4, 3]);
        drop(state);
        drop(engine);
    }

    #[test]
    fn idle_engine_does_not_hold_runtime_shutdown_open() {
        let (finished, result) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let root = std::env::temp_dir()
                .join(format!("vibefy-engine-shutdown-{}", rand::random::<u64>()));
            let dirs = crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            };
            let config = crate::app::engine_config(
                &dirs,
                &crate::settings::Settings::default(),
                crate::settings::ProxyConfig::Off,
                AudioTap::new(),
                crate::eq::shared(),
            );
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let engine = Engine::connect(
                    &config,
                    None,
                    Default::default(),
                    (),
                    Arc::new(|_| {}),
                    None,
                )
                .await
                .unwrap();
                tokio::task::yield_now().await;
                engine.shutdown();
            });
            drop(runtime);
            let _ = std::fs::remove_dir_all(root);
            finished.send(()).unwrap();
        });
        result
            .recv_timeout(Duration::from_secs(5))
            .expect("idle engine must not keep a blocking receiver alive during runtime shutdown");
        thread.join().unwrap();
    }
}

#[cfg(test)]
mod unavailable_recovery_tests {
    use super::*;
    const MISSING: &str = "Playback failed: No matching YouTube recording found after comparing the track title, artist and version.";
    const RESTRICTED: &str = "Playback failed: This source is unavailable or restricted. Try another public, unprotected track.";

    #[tokio::test]
    async fn recovery_advances_manual_queue_even_with_repeat_track() {
        let first = LocalTrack {
            uri: "spotify:track:first".into(),
            ..Default::default()
        };
        let next = LocalTrack {
            uri: "spotify:track:next".into(),
            ..Default::default()
        };
        let state = Arc::new(Mutex::new(LocalState {
            track: Some(first.clone()),
            playback: Playback::Stopped,
            error: Some(MISSING.into()),
            ..Default::default()
        }));
        let queue = Arc::new(Mutex::new(QueueState {
            tracks: vec![first, next.clone()],
            manual_queue_count: 1,
            repeat: RepeatMode::Track,
            ..Default::default()
        }));
        let (tx, _rx) = mpsc::channel();
        let notify: Notify = Arc::new(|_| {});
        let generation = Arc::new(AtomicU64::new(1));
        let root = std::env::temp_dir().join(format!("vibefy-recovery-{}", rand::random::<u64>()));
        let cache = MatchCache::new(&root);
        let proxy = Arc::new(Mutex::new(crate::settings::ProxyConfig::Off));
        let mut recovery = UnavailableRecovery::default();
        assert!(recovery.should_advance(1, Playback::Stopped, Some(MISSING)));
        Engine::advance_next(
            &state,
            &notify,
            &tx,
            &None,
            &generation,
            &cache,
            &proxy,
            &queue,
            false,
        );
        assert_eq!(queue.lock().unwrap().current_index, 1);
        assert_eq!(queue.lock().unwrap().manual_queue_count, 0);
        assert_eq!(state.lock().unwrap().track.as_ref(), Some(&next));
        assert_eq!(state.lock().unwrap().playback, Playback::Loading);
        assert!(state.lock().unwrap().error.is_none());
        assert_eq!(generation.load(Ordering::SeqCst), 2);
        drop(cache);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn unavailable_tracks_advance_once_and_stop_after_three_failures() {
        let mut recovery = UnavailableRecovery::default();
        assert!(recovery.should_advance(1, Playback::Stopped, Some(MISSING)));
        assert!(!recovery.should_advance(1, Playback::Stopped, Some(MISSING)));
        assert!(recovery.should_advance(2, Playback::Stopped, Some(RESTRICTED)));
        assert!(!recovery.should_advance(3, Playback::Stopped, Some(MISSING)));
        assert!(!recovery.should_advance(4, Playback::Stopped, Some(MISSING)));
    }

    #[test]
    fn successful_playback_resets_the_failure_limit() {
        let mut recovery = UnavailableRecovery::default();
        for generation in 1..=3 {
            recovery.should_advance(generation, Playback::Stopped, Some(MISSING));
        }
        assert!(!recovery.should_advance(4, Playback::Playing, None));
        assert!(recovery.should_advance(5, Playback::Stopped, Some(MISSING)));
    }

    #[test]
    fn source_network_and_quota_errors_are_not_recording_failures() {
        let mut recovery = UnavailableRecovery::default();
        for message in [
            "HTTP Error 429: Too Many Requests",
            "Unable to download: connection timed out",
            "Temporary failure in name resolution",
        ] {
            let error = crate::addons::source_error(message.as_bytes());
            assert!(!recovery.should_advance(1, Playback::Stopped, Some(error)));
        }
    }

    #[test]
    fn pause_loading_network_errors_and_normal_end_never_skip() {
        let mut recovery = UnavailableRecovery::default();
        for playback in [Playback::Paused, Playback::Loading, Playback::Playing] {
            assert!(!recovery.should_advance(1, playback, Some(MISSING)));
        }
        for error in [
            None,
            Some("Playback failed: network timeout"),
            Some("yt-dlp is not available"),
        ] {
            assert!(!recovery.should_advance(2, Playback::Stopped, error));
        }
    }
}

#[cfg(test)]
mod playback_regression_tests {
    use super::*;
    #[tokio::test]
    async fn playback_regression_slow_import_and_excluded_first_result() {
        let track = LocalTrack { uri: "spotify:track:fixture".into(), ..Default::default() };
        let row = |id: &str| Recording { id: id.into(), ..Default::default() };
        let excluded = std::collections::HashSet::from(["old".to_owned()]);
        let first = async { remaining_recordings(vec![row("old")], &excluded) };
        let second = async {
            tokio::time::sleep(Duration::from_millis(1250)).await;
            remaining_recordings(vec![row("old"), row("new")], &excluded)
        };
        let rows = tokio::time::timeout(catalogue_budget(&track), first_catalogue_hit(first, second))
            .await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "new");
    }

    #[tokio::test]
    async fn playback_regression_lone_import_survives_slow_start() {
        let root = std::env::temp_dir().join(format!("vibefy-lone-{}", rand::random::<u64>()));
        let cache = MatchCache::new(&root);
        let track = LocalTrack {
            uri: "spotify:track:fixture".into(),
            title: "Test".into(),
            duration_ms: 90000,
            ..Default::default()
        };
        let progress = cache.resolution_lock(&track);
        assert!(!progress.lone_import_source(&cache, &track));
        *progress.pending_id.lock().unwrap() = Some("old".into());
        assert!(progress.defer_import_retry(&cache, &track, Duration::from_secs(3)));
        assert!(!progress.defer_import_retry(&cache, &track, Duration::from_secs(6)));
        let rows = vec!["old", "new"].into_iter().map(|id| Recording {
            id: id.into(), ..Default::default()
        }).collect();
        cache.quick_slot(&track).set(rows).unwrap();
        assert!(!progress.lone_import_source(&cache, &track));
        progress.reject_stalled();
        let other = catalogue_excluding(&cache, &track, &crate::settings::ProxyConfig::Off,
            &progress.exclusions(None)).await;
        assert_eq!(other.len(), 1);
        assert_eq!(other[0].id, "new");
        *progress.pending_id.lock().unwrap() = Some("new".into());
        assert!(progress.lone_import_source(&cache, &track));
        assert_eq!(cache.quick_slot(&track).get().unwrap().len(), 2);
        if root.exists() { std::fs::remove_dir_all(root).unwrap(); }
    }

    fn state() -> LocalState {
        LocalState {
            connected: true,
            playback: Playback::Playing,
            position_ms: 1000,
            position_at: Some(Instant::now() - Duration::from_secs(2)),
            ..Default::default()
        }
    }
    #[test]
    fn playback_regression_progress_is_coalesced_and_rejects_old_track_seek_or_pause() {
        let slot = Mutex::new(None);
        let at = Instant::now();
        for i in 0..10000 {
            assert_eq!(
                replace_progress(
                    &slot,
                    LocalProgress {
                        track_sequence: 4,
                        seek_sequence: 2,
                        position_ms: i,
                        at
                    }
                ),
                i == 0
            );
        }
        let last = slot.lock().unwrap().take().unwrap();
        assert_eq!(last.position_ms, 9999);
        let mut s = state();
        s.track_sequence = 4;
        s.seek_sequence = 2;
        s.position_at = None;
        assert!(last.apply(&mut s));
        assert_eq!(s.position_ms, 9999);
        s.playback = Playback::Paused;
        assert!(!last.apply(&mut s));
        s.playback = Playback::Playing;
        s.seek_sequence = 3;
        assert!(!last.apply(&mut s));
        s.seek_sequence = 2;
        s.track_sequence = 5;
        assert!(!last.apply(&mut s));
        s.track_sequence = 4;
        s.position_at = Some(at + Duration::from_secs(1));
        assert!(!last.apply(&mut s));
        assert!(std::mem::size_of::<LocalProgress>() < 128);
        assert!(replace_progress(&slot, last));
    }
    #[test]
    fn playback_regression_measured_length_controls_clock() {
        let mut s = state();
        s.track = Some(LocalTrack {
            duration_ms: 210_000,
            ..Default::default()
        });
        s.source = Some(PlaybackSource {
            youtube_id: "id".into(),
            title: "title".into(),
            duration_ms: 0,
        });
        assert_eq!(s.playback_duration_ms(), 210_000);
        s.position_ms = 250_000;
        for duration in [240_000, 180_000] {
            s.source.as_mut().unwrap().duration_ms = duration;
            assert_eq!(s.playback_duration_ms(), duration);
            assert_eq!(s.position_now(), duration);
        }
        assert_eq!(s.track.unwrap().duration_ms, 210_000);
    }
    #[test]
    fn playback_regression_pause_stop_and_loading_freeze_the_clock() {
        let mut s = state();
        assert!(s.position_now() >= 3000);
        for playback in [Playback::Paused, Playback::Stopped, Playback::Loading] {
            s.playback = playback;
            assert_eq!(s.position_now(), 1000);
        }
        s.playback = Playback::Playing;
        s.loading = true;
        assert_eq!(s.position_now(), 1000);
        s.loading = false;
        s.position_ms = u32::MAX - 10;
        assert_eq!(s.position_now(), u32::MAX);
    }
    #[test]
    fn playback_regression_late_decoder_ticks_cannot_resume_a_paused_clock() {
        let mut s = state();
        s.playback = Playback::Paused;
        s.position_at = None;
        assert!(!publish_audio_position(&mut s, 1, 1, 5000));
        assert_eq!(s.position_ms, 1000);
        assert!(s.position_at.is_none());
        s.playback = Playback::Playing;
        assert!(!publish_audio_position(&mut s, 2, 1, 5000));
        assert_eq!(s.position_ms, 1000);
        assert!(publish_audio_position(&mut s, 2, 2, 5000));
        assert_eq!(s.position_ms, 5000);
    }
    #[test]
    fn playback_regression_errors_stop_the_current_generation_only() {
        let data = Mutex::new(state());
        let generation = AtomicU64::new(2);
        let notify: Notify = Arc::new(|_| {});
        audio_failed(&data, &notify, &generation, 1, "old failure");
        assert_eq!(data.lock().unwrap().playback, Playback::Playing);
        audio_failed(&data, &notify, &generation, 2, "device failed");
        let s = data.lock().unwrap();
        assert_eq!(s.playback, Playback::Stopped);
        assert!(s.position_at.is_none());
        assert_eq!(s.error.as_deref(), Some("device failed"));
        assert!(!s.loading);
    }
    #[test]
    fn playback_regression_natural_end_does_not_advance_after_pause() {
        let mut s = state();
        s.playback = Playback::Paused;
        s.source = Some(PlaybackSource {
            youtube_id: "example".into(),
            title: "example".into(),
            duration_ms: 10000,
        });
        assert!(!audio_ended(&mut s, 2, 1));
        assert!(s.source.is_some());
        assert!(!audio_ended(&mut s, 2, 2));
        assert!(s.source.is_none());
        assert!(s.position_at.is_none());
        assert_eq!(s.playback, Playback::Paused);
        s.playback = Playback::Playing;
        assert!(audio_ended(&mut s, 2, 2));
    }
    #[test]
    fn playback_regression_prefetch_follows_shuffle_manual_queue_and_repeat() {
        let songs: Vec<_> = ["a", "b", "c", "d"]
            .into_iter()
            .map(|id| LocalTrack {
                uri: id.into(),
                ..Default::default()
            })
            .collect();
        let mut q = QueueState {
            tracks: songs.clone(),
            shuffle: true,
            ..Default::default()
        };
        assert_eq!(
            prefetch_order(&q, Some(&songs[3]), 2),
            vec![songs[3].clone()]
        );
        q.manual_queue_count = 1;
        assert_eq!(
            prefetch_order(&q, Some(&songs[3]), 2),
            vec![songs[1].clone()]
        );
        q.shuffle = false;
        q.manual_queue_count = 0;
        q.current_index = 3;
        q.repeat = RepeatMode::Context;
        assert_eq!(prefetch_order(&q, None, 2), songs[..2]);
        q.repeat = RepeatMode::Track;
        assert!(prefetch_order(&q, None, 2).is_empty());
    }
    #[test]
    fn playback_regression_startup_limits_respect_live_streams() {
        let decide = |age, idle, retry, playing| {
            startup_action(
                Duration::from_secs(age),
                Duration::from_secs(idle),
                retry,
                false,
                playing,
            )
        };
        assert_eq!(decide(2, 2, false, false), StartupAction::Wait);
        assert_eq!(decide(3, 3, false, false), StartupAction::Retry);
        assert_eq!(decide(8, 1, false, false), StartupAction::Wait);
        assert_eq!(decide(12, 6, true, false), StartupAction::Wait);
        assert_eq!(decide(18, 12, true, false), StartupAction::Fail);
        assert_eq!(decide(35, 0, true, false), StartupAction::Fail);
        assert_eq!(decide(90, 90, true, true), StartupAction::Wait);
    }

    #[test]
    fn playback_regression_rejections_are_scoped_and_errors_are_redacted() {
        let session = Resolution::default();
        session.reject("first");
        *session.pending_id.lock().unwrap() = Some("second".into());
        session.reject_stalled();
        let failed = session.exclusions(Some("decoder"));
        assert_eq!(failed.len(), 3);
        assert!(failed.contains("first") && failed.contains("second"));
        assert!(Resolution::default().exclusions(None).is_empty());
        assert_eq!(
            source_failure_kind(b"Unable to download: HTTP Error 403: Forbidden"),
            "http-403"
        );
        assert_eq!(
            source_failure_kind(b"connection: getaddrinfo failed"),
            "dns"
        );
        assert_eq!(source_failure_kind(b"read timed out"), "timeout");
        assert_eq!(
            source_failure_kind(b"https://example.invalid/?token=private"),
            "other"
        );
    }

    #[tokio::test]
    async fn playback_regression_parallel_alternative_never_interrupts_data() {
        let progress = Resolution::default();
        let other = || async {
            vec![Recording {
                id: "other".into(),
                ..Default::default()
            }]
        };
        let grace = Duration::from_millis(1);
        let limit = Duration::from_millis(25);
        let (stalled, rows) = prepare_alternatives(
            std::future::pending::<Result<()>>(),
            other(),
            &progress,
            "first",
            grace,
            limit,
        )
        .await;
        assert!(stalled.is_err());
        assert_eq!(rows.unwrap()[0].id, "other");
        let active = async {
            progress.incoming.fetch_add(10, Ordering::Relaxed);
            tokio::time::sleep(Duration::from_millis(40)).await;
            Ok(42)
        };
        let (result, rows) =
            prepare_alternatives(active, other(), &progress, "first", grace, limit).await;
        assert_eq!(result.unwrap(), 42);
        assert!(rows.is_none());
        let fast = async { Ok(9) };
        let (result, _) = prepare_alternatives(
            fast,
            async { panic!("fast hit queried alternatives") },
            &progress,
            "first",
            grace,
            limit,
        )
        .await;
        assert_eq!(result.unwrap(), 9);
    }

    #[test]
    fn playback_regression_duplicate_load_keeps_worker() {
        let track = LocalTrack {
            title: "Fixture".into(),
            uri: "vibefy:youtube:abcdefghijk".into(),
            ..Default::default()
        };
        let mut state = LocalState {
            playback: Playback::Loading,
            loading: true,
            track: Some(track.clone()),
            ..Default::default()
        };
        assert!(loading_same_track(&state, &track, 0));
        assert!(!loading_same_track(&state, &track, 3000));
        assert!(!loading_same_track(&state, &LocalTrack::default(), 0));
        state.playback = Playback::Paused;
        assert!(!loading_same_track(&state, &track, 0));
    }

    #[tokio::test]
    async fn playback_regression_search_batch() {
        let queries = ["one".to_owned(), "two".to_owned()];
        let cmd = search_command(
            Path::new("fixture"),
            &queries,
            &crate::settings::ProxyConfig::Off,
        );
        assert_eq!(
            cmd.as_std()
                .get_args()
                .filter_map(|a| a.to_str())
                .filter(|a| a.starts_with("ytsearch20:"))
                .collect::<Vec<_>>(),
            ["ytsearch20:one", "ytsearch20:two"]
        );
        let (tx, mut rx) = tokio::sync::mpsc::channel(2);
        let fixture = br#"null
{"entries":[{"id":"abcdefghijk"}]}
"#;
        read_search_batch(&fixture[..], 2, &tx).await.unwrap();
        assert!(rx.recv().await.unwrap().is_err());
        assert_eq!(rx.recv().await.unwrap().unwrap()[0].id, "abcdefghijk");
        assert!(read_search_batch(&b""[..], 1, &tx).await.is_err());
    }

    #[tokio::test]
    async fn staged_audio_is_single_use_and_rechecks_the_match() {
        let root = std::env::temp_dir().join(format!("vibefy-staged-{}", rand::random::<u64>()));
        let cache = MatchCache::new(&root);
        let id = "abcdefghijk";
        let track = LocalTrack {
            title: "Local fixture".into(),
            uri: format!("vibefy:youtube:{id}"),
            duration_ms: 120000,
            ..Default::default()
        };
        let bytes = Arc::new(include_bytes!("../tests/fixtures/quiet-intro.flac").to_vec());
        cache.save_audio(id, &bytes);
        let key = extract_spotify_id(&track.uri);
        cache.store_match(
            &key,
            CachedMatch {
                youtube_id: id.into(),
                title: track.title.clone(),
                duration_secs: 120,
                matcher_version: crate::audio_match::MATCHER_VERSION,
                reference_key: recording_reference_key(&track),
                source_kind: Some(SourceKind::MetadataMatch),
                channel: String::new(),
                channel_id: String::new(),
            },
        );
        cache.stage_ready(&track, id.into(), bytes.clone());
        assert!(Arc::ptr_eq(&cache.take_ready(&track).unwrap(), &bytes));
        assert!(cache.take_ready(&track).is_none());
        cache.stage_ready(&track, id.into(), bytes);
        cache.remove_match(&key);
        assert!(cache.take_ready(&track).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn playback_regression_stalled_prefetch_releases_current_track() {
        let root = std::env::temp_dir().join(format!("vibefy-start-{}", rand::random::<u64>()));
        let cache = MatchCache::new(&root);
        let id = "abcdefghijk";
        let track = LocalTrack {
            title: "Local fixture".into(),
            uri: format!("vibefy:youtube:{id}"),
            ..Default::default()
        };
        cache.save_audio(id, include_bytes!("../tests/fixtures/quiet-intro.flac"));
        let pending = cache.resolution_lock(&track);
        let guard = pending.lock.lock().await;
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(LocalState::default()));
        let generation = Arc::new(AtomicU64::new(0));
        let began = Instant::now();
        Engine::start_track(
            state.clone(),
            Arc::new(|_| {}),
            tx,
            Some(root.join("no-network")),
            generation.clone(),
            cache,
            Arc::new(Mutex::new(crate::settings::ProxyConfig::Off)),
            track,
            0,
        );
        tokio::time::timeout(Duration::from_secs(8), pending.cancel_prefetch.notified())
            .await
            .unwrap();
        drop(guard);
        tokio::time::timeout(Duration::from_secs(2), async {
            while state.lock().unwrap().loading {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(state.lock().unwrap().playback, Playback::Playing);
        assert_eq!(generation.load(Ordering::Acquire), 1);
        assert_eq!(
            rx.try_iter()
                .filter(|cmd| matches!(cmd, AudioWorkerCmd::Play { .. }))
                .count(),
            1
        );
        println!("Blocked prefetch recovered once in {:?}", began.elapsed());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn playback_regression_local_signal_latency() {
        let Some(dir) = std::env::var_os("VIBEFY_BENCH_LOCAL_CACHE") else {
            return;
        };
        let mut elapsed = Vec::new();
        let mut ready = [0; 4];
        let mut failed = 0;
        for file in std::fs::read_dir(dir).unwrap().flatten().take(50) {
            if !file.file_type().unwrap().is_file()
                || file.metadata().unwrap().len() > 64 * 1024 * 1024
            {
                continue;
            }
            let start = Instant::now();
            let bytes = Arc::new(tokio::fs::read(file.path()).await.unwrap());
            if crate::recording_signal::audible(bytes.clone())
                .await
                .is_ok()
            {
                elapsed.push(start.elapsed().as_micros());
                for (i, kib) in [32, 64, 128, 256].into_iter().enumerate() {
                    if let Some(prefix) = bytes.get(..kib * 1024)
                        && prefix.get(4..8) == Some(b"ftyp")
                        && crate::recording_signal::audible_prefix(prefix.to_vec()).await
                    {
                        ready[i] += 1;
                        break;
                    }
                }
            } else {
                failed += 1
            }
        }
        elapsed.sort_unstable();
        println!(
            "Local read and signal check (us) {elapsed:?}; rejected {failed}; prefix 32/64/128/256 {ready:?}"
        );
    }

    #[tokio::test]
    async fn playback_regression_take_prefetch_before_download_finishes() {
        let pending = Resolution::default();
        let _downloading = pending.lock.lock().await;
        pending.offer(Box::new(Cursor::new(vec![1u8, 2, 3])), None);
        let (mut reader, _) = tokio::time::timeout(Duration::from_secs(1), pending.take())
            .await
            .unwrap();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut reader, &mut bytes).unwrap();
        assert_eq!(bytes, [1, 2, 3]);
        assert!(pending.claimed.load(Ordering::Acquire));
        assert!(pending.stream.lock().unwrap().is_none());
    }

    #[test]
    fn import_match_survives_restart_and_rejects_wrong_recordings() {
        let root =
            std::env::temp_dir().join(format!("vibefy-import-match-{}", rand::random::<u64>()));
        let cache = MatchCache::new(&root);
        let id = "abcdefghijklmnopqrstuv";
        let original = LocalTrack {
            uri: format!("spotify:track:{id}"),
            title: "Inside the Fire".into(),
            duration_ms: 232000,
            artists: vec![crate::api::models::ArtistRef {
                name: "Disturbed".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut candidate = original.clone();
        candidate.uri = "vibefy:youtube:abcdefghijk".into();
        candidate.title = "Inside Fire".into();
        let pending = cache.quick_slot(&original);
        assert!(Arc::ptr_eq(&pending, &cache.quick_slot(&original)));
        let mut other = original.clone();
        other.duration_ms += 1;
        assert!(!Arc::ptr_eq(&pending, &cache.quick_slot(&other)));
        cache.forget_quick(&original);
        assert!(!Arc::ptr_eq(&pending, &cache.quick_slot(&original)));
        assert_eq!(
            quick_recording(&original, std::slice::from_ref(&candidate))
                .unwrap()
                .id,
            "abcdefghijk"
        );
        let pool = pool_recordings(
            &original,
            &serde_json::json!({
                "id":"abcdefghijk","title":original.title,"artist":original.artist_names(),"duration":original.duration_ms/1000,
                "options":[
                    {"id":"lmnopqrstuv","title":original.title,"artist":"Wrong Band","duration":original.duration_ms/1000},
                    {"id":"mnopqrstuvw","title":original.title,"artist":original.artist_names(),"duration":original.duration_ms/1000+10}
                ]
            }),
        );
        assert_eq!(
            pool.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["abcdefghijk", "mnopqrstuvw"]
        );
        let mut backup = candidate.clone();
        backup.uri = "vibefy:youtube:zyxwvutsrqp".into();
        let options = quick_recordings(
            &original,
            vec![candidate.clone(), candidate.clone(), backup],
        );
        assert_eq!(options.len(), 2);
        assert_ne!(options[0].id, options[1].id);
        let mut reissue = candidate.clone();
        reissue.title = "Inside the Fire (2015 Remaster)".into();
        reissue.duration_ms += 6000;
        assert!(quick_recording(&original, &[reissue]).is_some());
        let mut too_long = candidate.clone();
        too_long.duration_ms += 4000;
        assert!(quick_recording(&original, &[too_long]).is_none());
        for wrong in [
            LocalTrack {
                title: "Inside Fire (Live)".into(),
                ..candidate.clone()
            },
            LocalTrack {
                duration_ms: 320000,
                ..candidate.clone()
            },
            LocalTrack {
                artists: vec![crate::api::models::ArtistRef {
                    name: "Other".into(),
                    ..Default::default()
                }],
                ..candidate.clone()
            },
        ] {
            cache.import_matches(std::iter::once((&original, &wrong)));
            assert!(cache.get_match(id).is_none());
        }
        cache.import_matches(std::iter::once((&original, &candidate)));
        let loaded = MatchCache::new(&root);
        let mut alias = original.clone();
        alias.uri = "spotify:track:ZYXWVUTSRQPONMLKJIHGFE".into();
        assert_eq!(
            loaded.reusable_match(&alias).unwrap().youtube_id,
            "abcdefghijk"
        );
        alias.title.push_str(" (Live)");
        assert!(loaded.reusable_match(&alias).is_none());
        let restored = loaded.get_match(id).unwrap();
        assert_eq!(restored.youtube_id, "abcdefghijk");
        assert!(restored.matches_track(&original));
        candidate.uri = "vibefy:youtube:lmnopqrstuv".into();
        cache.import_matches(std::iter::once((&original, &candidate)));
        assert_eq!(cache.get_match(id).unwrap(), restored);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn playback_regression_cache_io_keeps_bytes_and_metadata() {
        let root = std::env::temp_dir().join(format!("vibefy-cache-057-{}", rand::random::<u64>()));
        let cache = MatchCache::new(&root);
        let bytes = vec![1, 2, 3, 4];
        assert_eq!(
            cache.persist_audio("example", bytes.clone()).await.unwrap(),
            bytes
        );
        assert_eq!(
            cache
                .read_audio(&["missing".into(), "example".into()])
                .await,
            Some(bytes)
        );
        let matched = CachedMatch {
            youtube_id: "example".into(),
            title: "Example".into(),
            duration_secs: 4,
            matcher_version: 0,
            reference_key: String::new(),
            source_kind: None,
            channel: String::new(),
            channel_id: String::new(),
        };
        cache
            .persist_match("source", matched.clone())
            .await
            .unwrap();
        assert_eq!(cache.get_match("source"), Some(matched.clone()));
        assert_eq!(MatchCache::new(&root).get_match("source"), Some(matched));
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[tokio::test]
async fn matching_hedge_preserves_second_result_and_cancels_stalls() {
    let hit = || async {
        vec![Recording {
            id: "abcdefghijk".into(),
            ..Default::default()
        }]
    };
    assert_eq!(
        first_catalogue_hit(async { Vec::new() }, hit()).await.len(),
        1
    );
    let stalled = std::future::pending::<Vec<Recording>>();
    let started = Instant::now();
    let result = tokio::time::timeout(Duration::from_secs(1), first_catalogue_hit(stalled, hit()))
        .await
        .unwrap();
    assert_eq!(result.len(), 1);
    println!(
        "Synthetic stalled first query, second ready: {:?}",
        started.elapsed()
    );
}
