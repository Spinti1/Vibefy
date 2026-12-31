//! Local playlist metadata and account-scoped YouTube backups. No audio is stored here.
use crate::{
    addons::Collection, http::Http, music_accounts, music_session::Session, player::LocalTrack,
    settings::ProxyConfig,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};

pub const MAX_LISTS: usize = 200;
pub fn liked_source(scope: &str) -> String {
    let digest = hash(format!("vibefy-liked:{scope}").as_bytes());
    format!("vibefy:playlist:{}", &digest[..32])
}
pub const MAX_TRACKS: usize = 20_000;
pub fn owned(source: &str) -> bool {
    source
        .strip_prefix("vibefy:playlist:")
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}
pub fn new_source() -> String {
    format!("vibefy:playlist:{:032x}", rand::random::<u128>())
}
pub fn fingerprint(collection: &Collection) -> String {
    // Artwork enrichment does not change remote membership. No temporary JSON allocation.
    let mut digest = Sha256::new();
    for text in std::iter::once(collection.title.as_str())
        .chain(collection.tracks.iter().map(|t| t.uri.as_str()))
    {
        digest.update((text.len() as u64).to_le_bytes());
        digest.update(text.as_bytes());
    }
    format!("{:x}", digest.finalize())
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn valid_track(track: &LocalTrack) -> bool {
    track.title.len() <= 4096
        && track.artists.len() <= 50
        && (crate::addons::direct_url(&track.uri).is_some()
            || track
                .uri
                .strip_prefix("spotify:track:")
                .is_some_and(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())))
}
pub fn validate(collection: &Collection) -> bool {
    !collection.title.trim().is_empty()
        && collection.title.chars().count() <= 150
        && collection.source.len() <= 1000
        && collection.tracks.len() <= MAX_TRACKS
        && collection.tracks.iter().all(valid_track)
}
pub fn spotify_id(text: &str) -> Option<String> {
    let text = text.trim();
    let id = if let Some(id) = text.strip_prefix("spotify:playlist:") {
        id.to_owned()
    } else {
        let url = reqwest::Url::parse(text).ok()?;
        if url.scheme() != "https"
            || url.host_str() != Some("open.spotify.com")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
        {
            return None;
        }
        let parts: Vec<_> = url.path_segments()?.collect();
        match parts.as_slice() {
            ["playlist", id] => (*id).to_owned(),
            [locale, "playlist", id] if locale.starts_with("intl-") => (*id).to_owned(),
            _ => return None,
        }
    };
    (id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(id)
}
pub fn append(collection: &mut Collection, tracks: Vec<LocalTrack>) {
    let mut seen: HashSet<_> = collection.tracks.iter().map(|t| t.uri.clone()).collect();
    for track in tracks {
        if collection.tracks.len() >= MAX_TRACKS {
            break;
        }
        if valid_track(&track) && seen.insert(track.uri.clone()) {
            collection.tracks.push(track);
        }
    }
}

#[derive(Clone, Debug)]
pub enum Dialog {
    SoundCloud(String),
    YouTube,
    New {
        name: String,
        backup: bool,
    },
    Import {
        youtube: bool,
        url: String,
        backup: bool,
    },
    Rename {
        source: String,
        name: String,
        cover: String,
    },
    Delete(String),
}
#[derive(Clone, Debug)]
pub enum Action {
    ImportSoundCloud(String),
    ReportMatch(String, String),
    ReloadSong(String, String),
    Cover(String, bool),
    ShowStats,
    CloseStats,
    OfflineEstimate(String),
    OfflineSave(String),
    OfflineRemove(String),
    OfflineCancel,
    PhoneShare {
        source: String,
        revoke: bool,
    },
    PhoneClose,
    Show(Dialog),
    CreateFrom(Vec<LocalTrack>),
    Close,
    Continue,
    Create {
        name: String,
        backup: bool,
    },
    Rename {
        source: String,
        name: String,
        cover: String,
    },
    Delete(String),
    Add {
        source: String,
        tracks: Vec<LocalTrack>,
    },
    MoveSong {
        source: String,
        uri: String,
        from: usize,
        to: usize,
    },
    Remove {
        source: String,
        uri: String,
        local_only: bool,
    },
    Import {
        youtube: bool,
        url: String,
        backup: bool,
    },
    Backup(String),
    SaveBackup(String),
    StopBackup(String),
    Export,
    Restore,
}
#[derive(Default)]
pub struct State {
    pub reload_lyrics: HashSet<String>,
    pub cover_due: Option<std::time::Instant>,
    pub cover_index: Option<crate::library_covers::Index>,
    pub cover_revision: Option<u64>,
    pub(crate) recommendations: crate::recommendations::State,
    pub(crate) stats_open: bool,
    pub(crate) stats: Option<(String, Result<crate::listening_stats::Stats, String>)>,
    pub(crate) stats_sample: Option<crate::listening_stats::Sample>,
    pub(crate) stats_dirty: bool,
    pub(crate) stats_next_save: Option<std::time::Instant>,
    pub(crate) stats_google_ready: bool,
    pub(crate) stats_cloud: Option<crate::listening_stats::CloudTotals>,
    pub(crate) stats_refreshed: Option<std::time::Instant>,
    pub(crate) stats_sync_due: Option<std::time::Instant>,
    pub(crate) stats_uploaded_ms: Option<u64>,
    pub(crate) stats_status: Option<String>,
    pub phone_dialog: bool,
    pub phone_panel: Option<crate::playlist_share::Panel>,
    pub phone_status: String,
    pub share_keys: std::collections::BTreeMap<String, String>,
    pub phone_revision: Option<u64>,
    pub phone_due: Option<std::time::Instant>,
    pub started: bool,
    pub checked_revision: Option<u64>,
    pub current: BTreeMap<String, String>,
    pub seed_tracks: Vec<LocalTrack>,
    pub dialog: Option<Dialog>,
    pub next: u64,
    pub tasks: BTreeMap<u64, Pending>,
    pub scope: Option<String>,
    pub observed: Option<u64>,
    pub backups: BTreeMap<String, Report>,
    pub message: Option<String>,
    pub offline_plan: Option<crate::offline_audio::Plan>,
}
pub struct Pending {
    pub source: Option<String>,
    pub backup: bool,
    pub fingerprint: String,
    pub epoch: u64,
    pub message: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report {
    #[serde(default)]
    pub retry_at: u64,
    pub remote: String,
    pub fingerprint: String,
    pub missing: usize,
    pub message: Option<String>,
}
pub enum Output {
    MatchFeedback(Option<(Box<LocalTrack>, Option<String>)>, bool),
    Reloaded(Box<LocalTrack>, Option<String>),
    Covers(Option<crate::library_covers::Index>),
    SongRemoved(String),
    SongMoved {
        from: usize,
        to: usize,
        song: String,
        anchor: String,
    },
    OfflineEstimate(crate::offline_audio::Plan),
    OfflineSaved(usize),
    OfflineRemoved,
    PhoneShared(Option<crate::playlist_share::Panel>),
    PhoneSynced(std::collections::BTreeMap<String, String>),
    LegacyRecovered(Vec<Collection>),
    Imported(Collection),
    PublicSpotifyImported(Collection, Vec<String>),
    Recovered {
        collection: Collection,
        scope: String,
        report: Report,
    },
    Restored(Vec<Collection>),
    Exported,
    Backed {
        source: String,
        report: Report,
    },
    Account {
        scope: String,
        liked: Option<Collection>,
        reports: BTreeMap<String, Report>,
        stats: Result<crate::listening_stats::Stats, String>,
        google_ready: bool,
    },
    StatsCloud {
        totals: Option<crate::listening_stats::CloudTotals>,
        uploaded_ms: Option<u64>,
    },
}
#[derive(Clone)]
pub enum Task {
    ImportSoundCloud(String),
    ReportMatch(Box<LocalTrack>, String),
    ReloadSong(Box<LocalTrack>),
    Covers(String, Option<(String, bool)>),
    BindCover(String, String, String),
    MoveSong {
        source: String,
        playlist: String,
        scope: String,
        managed: bool,
        from: usize,
        to: usize,
        song: String,
        anchor: String,
    },
    RemoveSong {
        source: String,
        uri: String,
        youtube: Option<(String, String, bool)>,
    },

    OfflineEstimate(Collection),
    OfflineSave {
        root: PathBuf,
        plan: crate::offline_audio::Plan,
    },
    OfflineRemove {
        root: PathBuf,
        source: String,
    },
    PhoneShare {
        collection: Collection,
        revoke: bool,
    },
    PhoneSync(Vec<Collection>),
    RecoverLegacy,
    Import {
        youtube: bool,
        url: String,
    },
    Backup {
        collection: Collection,
        scope: String,
        recreate_missing: bool,
    },
    Account,
    StatsCloud {
        scope: String,
        snapshot: Option<crate::listening_stats::Stats>,
        linked: bool,
        google_ready: bool,
    },
}
pub struct ContextData {
    pub progress: Box<dyn Fn(String) + Send + Sync>,
    pub root: PathBuf,
    pub config: PathBuf,
    pub proxy: ProxyConfig,
    pub http: Http,
    pub recording_cache: Option<crate::player::MatchCache>,
}

// Keep the playlist identity for remote edits, likes and QR sync.
fn refreshed_song(track: LocalTrack, found: LocalTrack) -> Output {
    let (song, id) = refreshed_pair(track, found);
    Output::Reloaded(song, id)
}
fn refreshed_pair(mut track: LocalTrack, found: LocalTrack) -> (Box<LocalTrack>, Option<String>) {
    let video = found.uri.strip_prefix("vibefy:youtube:").map(str::to_owned);
    if let Some(url) = found
        .cover_url
        .or(found.art_url)
        .or(found.art_small_url)
        .filter(|url| crate::addons::safe_art_url(url))
    {
        track.cover_url = Some(url.clone());
        track.art_url = Some(url.clone());
        track.art_small_url = Some(url);
    }
    if !found.artists.is_empty()
        && track
            .artists
            .iter()
            .all(|a| matches!(a.name.trim(), "" | "YouTube" | "Artist unavailable"))
    {
        track.artists = found.artists;
    }
    if !found.album.is_empty() {
        track.album_name = found.album.clone();
        track.album = found.album;
    }
    (Box::new(track), video)
}

pub async fn execute(task: Task, context: ContextData) -> Result<Output> {
    match task {
        Task::ReportMatch(track, scope) => {
            let video = context
                .recording_cache
                .as_ref()
                .and_then(|cache| {
                    cache.get_video_id(
                        track
                            .uri
                            .strip_prefix("spotify:track:")
                            .unwrap_or(&track.uri),
                    )
                })
                .or_else(|| track.uri.strip_prefix("vibefy:youtube:").map(str::to_owned))
                .filter(|v| crate::addons::valid_video_id(v))
                .context("Play the song once before reporting its match.")?;
            // Keep rejections per account and recording, outside playlist backups.
            let folder = context
                .root
                .join("match-feedback")
                .join(crate::listening_stats::fingerprint(&scope));
            let path = folder.join(crate::listening_stats::fingerprint(&track.uri));
            let mut avoided: Vec<String> = tokio::fs::read(&path)
                .await
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            avoided.retain(|v| crate::addons::valid_video_id(v) && v != &video);
            avoided.insert(0, video.clone());
            avoided.truncate(12);
            if tokio::fs::create_dir_all(&folder).await.is_ok() {
                let _ = tokio::fs::write(path, serde_json::to_vec(&avoided)?).await;
            }
            let report = async {
                let session =
                    crate::music_accounts::youtube_session(&context.config, &context.proxy).await?;
                let (_, token) = session
                    .stats_token(&context.proxy)
                    .await?
                    .context("Sign in again")?;
                let (owner, _) = session.identity(&context.proxy).await?;
                anyhow::ensure!(
                    crate::listening_stats::fingerprint(&owner) == scope,
                    "Account changed"
                );
                let response=reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build()?
                    .post("https://vibefy-neon.vercel.app/api/match-feedback").bearer_auth(token)
                    .timeout(std::time::Duration::from_secs(8))
                    .json(&serde_json::json!({"title":track.title.chars().take(300).collect::<String>(),
                        "artist":track.artist_names().chars().take(300).collect::<String>(),
                        "video":video,"platform":"windows"})).send().await?.error_for_status()?;
                anyhow::ensure!(
                    response.json::<serde_json::Value>().await?["saved"] == true,
                    "Unconfirmed report"
                );
                Ok::<(), anyhow::Error>(())
            };
            let retry = async {
                let search = crate::music::Client::new(context.http.clone());
                let query = format!("{} {}", track.title, track.artist_names());
                for filter in [crate::music::Filter::Songs, crate::music::Filter::All] {
                    if let Ok(page) = search.search(&query, filter, None).await {
                        let alternatives = page
                            .entries
                            .into_iter()
                            .filter_map(|e| e.track)
                            .filter(|t| {
                                t.uri
                                    .strip_prefix("vibefy:youtube:")
                                    .is_some_and(|id| !avoided.iter().any(|bad| bad == id))
                            })
                            .collect::<Vec<_>>();
                        if let Some(found) =
                            crate::playlist_tools::choose_recording(&track, &alternatives)
                        {
                            return Some(found);
                        }
                    }
                }
                None
            };
            let (sent, found) = tokio::join!(report, retry);
            let replacement = found.map(|song| refreshed_pair(*track, song));
            Ok(Output::MatchFeedback(replacement, sent.is_ok()))
        }
        Task::ReloadSong(track) => {
            if track.uri.starts_with("vibefy:") && !track.uri.starts_with("vibefy:youtube:") {
                return Ok(Output::Reloaded(track, None));
            }
            let search = crate::music::Client::new(context.http);
            let query = format!("{} {}", track.title, track.artist_names());
            let old = context
                .recording_cache
                .as_ref()
                .and_then(|c| {
                    c.get_video_id(
                        track
                            .uri
                            .strip_prefix("spotify:track:")
                            .unwrap_or(&track.uri),
                    )
                })
                .or_else(|| track.uri.strip_prefix("vibefy:youtube:").map(str::to_owned));
            let mut candidates = Vec::new();
            for filter in [crate::music::Filter::Songs, crate::music::Filter::All] {
                if let Ok(page) = search.search(&query, filter, None).await {
                    candidates.extend(page.entries.into_iter().filter_map(|e| e.track));
                    let alternatives = candidates
                        .iter()
                        .filter(|t| t.uri.strip_prefix("vibefy:youtube:") != old.as_deref())
                        .cloned()
                        .collect::<Vec<_>>();
                    if let Some(found) =
                        crate::playlist_tools::choose_recording(&track, &alternatives)
                    {
                        return Ok(refreshed_song(*track, found));
                    }
                }
            }
            let found = candidates
                .iter()
                .find(|t| t.uri == track.uri && t.uri.starts_with("vibefy:youtube:"))
                .cloned()
                .or_else(|| crate::playlist_tools::choose_recording(&track, &candidates))
                .context("No verified recording found. Original song kept.")?;
            Ok(refreshed_song(*track, found))
        }
        Task::Covers(scope, edit) => {
            crate::library_covers::exchange(&context, scope, edit, None).await
        }
        Task::BindCover(scope, key, remote) => {
            crate::library_covers::exchange(&context, scope, None, Some((key, remote))).await
        }
        Task::MoveSong {
            source,
            playlist,
            scope,
            managed,
            from,
            to,
            song,
            anchor,
        } => {
            let _guard = YOUTUBE_BACKUP_LOCK
                .get_or_init(Default::default)
                .lock()
                .await;
            let session = music_accounts::youtube_session(&context.config, &context.proxy).await?;
            let (account, _) = session.identity(&context.proxy).await?;
            ensure!(
                hash(account.as_bytes()) == scope,
                "The connected YouTube account changed."
            );
            let recording_map = if managed {
                let path = context
                    .root
                    .join(scope)
                    .join(format!("{}.json", hash(source.as_bytes())));
                let bytes = read(path)
                    .await?
                    .context("Save this YouTube copy before moving songs.")?;
                let journal: Journal = serde_json::from_slice(&bytes)?;
                ensure!(
                    journal.source == source && journal.remote == playlist,
                    "The YouTube copy changed."
                );
                Some(journal.matches)
            } else {
                None
            };
            let video = |uri: &str| {
                let matched = recording_map
                    .as_ref()
                    .and_then(|map| map.get(uri))
                    .map_or(uri, |track| track.uri.as_str());
                matched.strip_prefix("vibefy:youtube:").or_else(||matched.strip_prefix("youtube:"))
                    .filter(|id|crate::addons::valid_video_id(id)).map(str::to_owned)
                    .context("Both songs must be available in the YouTube playlist to move them together.")
            };
            session
                .move_video(
                    &context.proxy,
                    &playlist,
                    &video(&song)?,
                    &video(&anchor)?,
                    to > from,
                )
                .await?;
            Ok(Output::SongMoved {
                from,
                to,
                song,
                anchor,
            })
        }
        Task::RemoveSong {
            source,
            uri,
            youtube,
        } => {
            let _guard = YOUTUBE_BACKUP_LOCK
                .get_or_init(Default::default)
                .lock()
                .await;
            let prepared =
                if let Some((playlist, scope, managed)) = youtube {
                    let session =
                        music_accounts::youtube_session(&context.config, &context.proxy).await?;
                    let (account, _) = session.identity(&context.proxy).await?;
                    ensure!(
                        hash(account.as_bytes()) == scope,
                        "The connected YouTube account changed."
                    );
                    let video =
                        if managed && !uri.starts_with("vibefy:youtube:") {
                            let path = context
                                .root
                                .join(scope)
                                .join(format!("{}.json", hash(source.as_bytes())));
                            let bytes = read(path)
                                .await?
                                .context("This YouTube copy has no verified recording map.")?;
                            let journal: Journal = serde_json::from_slice(&bytes)?;
                            ensure!(
                                journal.source == source && journal.remote == playlist,
                                "The YouTube copy changed."
                            );
                            journal.matches.get(&uri).map(|track|track.uri.clone())
                        .context("The exact recording in the YouTube copy could not be verified.")?
                        } else {
                            uri.clone()
                        };
                    let video = video
                        .strip_prefix("vibefy:youtube:")
                        .or_else(|| video.strip_prefix("youtube:"))
                        .unwrap_or(&video)
                        .to_owned();
                    ensure!(
                        crate::addons::valid_video_id(&video),
                        "The exact YouTube recording could not be verified."
                    );
                    Some((session, playlist, video))
                } else {
                    None
                };
            if let Some((session, playlist, video)) = prepared {
                session
                    .remove_video(&context.proxy, &playlist, &video)
                    .await?;
            }
            Ok(Output::SongRemoved(uri))
        }
        Task::StatsCloud {
            scope,
            snapshot,
            linked,
            google_ready,
        } => {
            let uploaded_ms = snapshot.as_ref().map(|stats| stats.milliseconds);
            let totals = crate::listening_stats::sync(
                &context.config,
                &scope,
                snapshot,
                linked,
                google_ready,
            )
            .await?;
            Ok(Output::StatsCloud {
                totals,
                uploaded_ms,
            })
        }
        Task::OfflineEstimate(collection) => Ok(Output::OfflineEstimate(
            crate::offline_audio::estimate(collection).await?,
        )),
        Task::OfflineSave { root, plan } => Ok(Output::OfflineSaved(
            crate::offline_audio::save(root, plan, &*context.progress).await?,
        )),
        Task::OfflineRemove { root, source } => {
            crate::offline_audio::remove(root, source).await?;
            Ok(Output::OfflineRemoved)
        }
        Task::PhoneShare { collection, revoke } => {
            crate::playlist_share::publish(collection, true, revoke, context).await
        }
        Task::PhoneSync(collections) => crate::playlist_share::sync(collections, context).await,
        Task::RecoverLegacy => {
            let root = context.root;
            Ok(Output::LegacyRecovered(
                tokio::task::spawn_blocking(move || crate::playlist_recovery::read(&root))
                    .await??,
            ))
        }
        Task::ImportSoundCloud(url) => {
            let list = crate::addons::fetch(
                crate::addons::Request::SoundCloudPlaylist(url),
                context.proxy,
            )
            .await?;
            anyhow::ensure!(validate(&list), "Invalid SoundCloud playlist");
            Ok(Output::Imported(list))
        }
        Task::Import { youtube: true, url } => {
            let normalized = crate::addons::playlist_url(&url)?;
            let id = normalized.split("list=").nth(1).unwrap_or_default();
            if let Ok(session) =
                music_accounts::youtube_session(&context.config, &context.proxy).await
            {
                let list = music_accounts::LibraryPlaylist {
                    id: format!("VL{id}"),
                    title: "YouTube playlist".into(),
                    image: None,
                };
                // Public imports obtain the source title/artwork; authenticated import also supports private lists.
                let mut collection = session.import(&context.proxy, &list).await?;
                if let Ok(public) = crate::addons::fetch(
                    crate::addons::Request::YouTube(url),
                    context.proxy.clone(),
                )
                .await
                {
                    collection.title = public.title;
                    collection.image = public.image;
                }
                let (private, description) = session.details(&context.proxy, id).await?;
                if private
                    && let Some(source) = description
                        .lines()
                        .find_map(|line| line.strip_prefix("Vibefy source: "))
                        .filter(|source| owned(source))
                {
                    let marker = format!("Vibefy playlist: {}", hash(source.as_bytes()));
                    if description.contains(&marker) {
                        collection.source = source.into();
                        collection.owner = Some("Your Vibefy playlist".into());
                        let (account, _) = session.identity(&context.proxy).await?;
                        let scope = hash(account.as_bytes());
                        let report = Report {
                            remote: id.into(),
                            fingerprint: fingerprint(&collection),
                            ..Default::default()
                        };
                        let journal = Journal {
                            source: source.into(),
                            remote: id.into(),
                            title: collection.title.clone(),
                            report: report.clone(),
                            ..Default::default()
                        };
                        let path = context
                            .root
                            .join(&scope)
                            .join(format!("{}.json", hash(source.as_bytes())));
                        write(&path, &journal).await?;
                        return Ok(Output::Recovered {
                            collection,
                            scope,
                            report,
                        });
                    }
                }
                Ok(Output::Imported(collection))
            } else {
                Ok(Output::Imported(
                    crate::addons::fetch(
                        crate::addons::Request::YouTube(url),
                        context.proxy.clone(),
                    )
                    .await?,
                ))
            }
        }
        Task::Import {
            youtube: false,
            url,
        } => {
            let id =
                spotify_id(&url).ok_or_else(|| anyhow::anyhow!("Paste a Spotify playlist link"))?;
            let (collection, skipped) =
                crate::public_spotify::import(&id, &*context.progress).await?;
            Ok(Output::PublicSpotifyImported(collection, skipped))
        }
        Task::Account => {
            let session = music_accounts::youtube_session(&context.config, &context.proxy).await?;
            let (account, _) = session.identity(&context.proxy).await?;
            let scope = hash(account.as_bytes());
            let reports =
                load_reports(context.root.join(&scope), context.recording_cache.clone()).await?;
            let path = crate::listening_stats::Stats::path(
                context.root.parent().unwrap_or(&context.root),
                &scope,
            );
            let stats = crate::listening_stats::Stats::load(&path).await;
            let google_ready = session.stats_google_ready();
            let liked = async {
                let lists = session.playlists(&context.proxy).await?;
                if let Some(list) = lists.iter().find(|list| list.title == "Vibefy liked songs") {
                    let mut collection = session.import(&context.proxy, list).await?;
                    collection.source = liked_source(&scope);
                    return Ok::<_, anyhow::Error>(Some(collection));
                }
                Ok(None)
            }
            .await
            .ok()
            .flatten();
            Ok(Output::Account {
                scope,
                reports,
                stats,
                google_ready,
                liked,
            })
        }
        Task::Backup {
            collection,
            scope,
            recreate_missing,
        } => backup(collection, &scope, recreate_missing, context).await,
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Journal {
    source: String,
    remote: String,
    creating: bool,
    title: String,
    retry_at: u64,
    matches: BTreeMap<String, LocalTrack>,
    report: Report,
}
async fn read(path: PathBuf) -> Result<Option<Vec<u8>>> {
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        match std::fs::File::open(path) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(20_000_001).read_to_end(&mut bytes)?;
                ensure!(
                    bytes.len() <= 20_000_000,
                    "Playlist backup metadata is too large"
                );
                Ok(Some(bytes))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    })
    .await?
}
async fn write(path: &Path, journal: &Journal) -> Result<()> {
    let bytes = serde_json::to_vec(journal)?;
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || -> Result<()> {
        std::fs::create_dir_all(path.parent().unwrap())?;
        fastframe_file::write_private(&path, bytes)?;
        Ok(())
    })
    .await?
}
async fn load_reports(
    root: PathBuf,
    cache: Option<crate::player::MatchCache>,
) -> Result<BTreeMap<String, Report>> {
    tokio::task::spawn_blocking(move || -> Result<_> {
        let mut result = BTreeMap::new();
        let mut originals = std::collections::HashMap::new();
        let mut restored = Vec::new();
        let Ok(entries) = std::fs::read_dir(&root) else {
            return Ok(result);
        };
        // Load saved playlist metadata only on the background worker, never on the UI thread.
        if cache.is_some()
            && let Some(base) = root.parent().and_then(Path::parent)
        {
            for list in crate::addons::load_collections(&base.join("library-playlists.json")) {
                for track in list
                    .tracks
                    .into_iter()
                    .filter(|t| t.uri.starts_with("spotify:track:"))
                {
                    originals.entry(track.uri.clone()).or_insert(track);
                }
            }
        }
        for entry in entries.take(MAX_LISTS).flatten() {
            if entry.file_type()?.is_symlink() || entry.metadata()?.len() > 20_000_000 {
                continue;
            }
            if let Ok(bytes) = std::fs::read(entry.path())
                && let Ok(saved) = serde_json::from_slice::<Journal>(&bytes)
            {
                if cache.is_some() {
                    for (uri, candidate) in saved.matches {
                        if let Some(track) = originals.remove(&uri) {
                            restored.push((track, candidate));
                        }
                    }
                }
                result.insert(saved.source, saved.report);
            }
        }
        if let Some(cache) = cache {
            cache.import_matches(restored.iter().map(|(a, b)| (a, b)));
        }
        Ok(result)
    })
    .await?
}
static YOUTUBE_BACKUP_LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> =
    std::sync::OnceLock::new();
async fn backup(
    collection: Collection,
    scope: &str,
    recreate_missing: bool,
    context: ContextData,
) -> Result<Output> {
    ensure!(validate(&collection), "Invalid playlist metadata");
    // Serialize remote reconciliation, even when several lists were edited together.
    let _guard = YOUTUBE_BACKUP_LOCK
        .get_or_init(Default::default)
        .lock()
        .await;
    let session = music_accounts::youtube_session(&context.config, &context.proxy).await?;
    let (account, _) = session.identity(&context.proxy).await?;
    ensure!(
        hash(account.as_bytes()) == scope,
        "YouTube account changed; reconnect before saving this playlist"
    );
    let path = context
        .root
        .join(scope)
        .join(format!("{}.json", hash(collection.source.as_bytes())));
    let mut journal: Journal = match read(path.clone()).await? {
        Some(bytes) => serde_json::from_slice(&bytes)?,
        None => Journal {
            source: collection.source.clone(),
            ..Default::default()
        },
    };
    ensure!(
        journal.source == collection.source,
        "Backup identity does not match"
    );
    ensure!(
        crate::playlist_tools::now() >= journal.retry_at,
        "YouTube is limiting requests. Your local playlist is safe; try again later."
    );
    let result = sync(
        &session,
        &context,
        &collection,
        &path,
        &mut journal,
        recreate_missing,
    )
    .await;
    if let Err(error) = result {
        record_failure(&mut journal, &error, crate::playlist_tools::now());
        write(&path, &journal).await?;
    }
    Ok(Output::Backed {
        source: collection.source,
        report: journal.report,
    })
}
fn record_failure(journal: &mut Journal, error: &anyhow::Error, now: u64) {
    use crate::music_session::Failure;
    let failure = error.downcast_ref::<Failure>();
    if let Some(Failure::RateLimited(seconds)) = failure {
        journal.retry_at = now.saturating_add(*seconds);
    }
    let rejected = matches!(failure, Some(Failure::RateLimited(_) | Failure::NotSent))
        || matches!(failure,Some(Failure::Rejected(status)) if (400..500).contains(status) && *status!=408);
    if journal.remote.is_empty() && rejected {
        journal.creating = false;
    }
    journal.report.message = Some(error.to_string());
    journal.report.remote = journal.remote.clone();
    journal.report.retry_at = journal.retry_at;
}
fn forget_deleted_copy(journal: &mut Journal, manual: bool) -> Result<()> {
    ensure!(manual, crate::music_session::Failure::PlaylistMissing);
    journal.remote.clear();
    journal.title.clear();
    journal.creating = false;
    journal.retry_at = 0;
    journal.report = Report::default();
    // Retain matches so recreation does not search for every song again.
    Ok(())
}
// Only retry read-only searches. Never repeat a YouTube mutation blindly.
async fn retry_lookup<T, F: FnMut() -> Fut, Fut: std::future::Future<Output = Result<T>>>(
    mut lookup: F,
) -> Result<T> {
    use std::time::Duration;
    let attempt = || Duration::from_secs(12);
    match tokio::time::timeout(attempt(), lookup()).await {
        Ok(Ok(value)) => return Ok(value),
        Ok(Err(err))
            if matches!(
                err.downcast_ref::<crate::music_session::Failure>(),
                Some(crate::music_session::Failure::RateLimited(_))
            ) =>
        {
            return Err(err);
        }
        _ => {}
    }
    tokio::time::sleep(Duration::from_millis(650)).await;
    tokio::time::timeout(attempt(), lookup()).await?
}

fn keep_lookup(
    journal: &mut Journal,
    result: Result<(String, Option<LocalTrack>)>,
    failed: &mut usize,
) -> bool {
    match result {
        Ok((uri, Some(track))) => {
            journal.matches.insert(uri, track);
            true
        }
        Ok((_, None)) => false,
        Err(_) => {
            *failed += 1;
            false
        }
    }
}

async fn sync(
    session: &Session,
    context: &ContextData,
    collection: &Collection,
    path: &Path,
    journal: &mut Journal,
    recreate_missing: bool,
) -> Result<()> {
    let marker = format!("Vibefy playlist: {}", hash(collection.source.as_bytes()));
    let mut existing_details = None;
    let mut recovery_lists = None;
    if journal.remote.is_empty()
        && collection.title == "Vibefy liked songs"
        && collection.source
            == liked_source(&hash(session.identity(&context.proxy).await?.0.as_bytes()))
    {
        let lists = session.playlists(&context.proxy).await?;
        let mut matches = lists
            .iter()
            .filter(|list| list.title == "Vibefy liked songs");
        if let Some(list) = matches.next() {
            ensure!(
                matches.next().is_none(),
                "Several Vibefy liked songs playlists exist. Choose the copy to keep on YouTube before retrying."
            );
            journal.remote = list.id.strip_prefix("VL").unwrap_or(&list.id).to_owned();
            journal.title = list.title.clone();
            write(path, journal).await?;
        }
    }
    if !journal.remote.is_empty() {
        match session.details(&context.proxy, &journal.remote).await {
            Ok(details) => existing_details = Some(details),
            Err(error)
                if matches!(
                    error.downcast_ref::<crate::music_session::Failure>(),
                    Some(
                        crate::music_session::Failure::PlaylistMissing
                            | crate::music_session::Failure::Rejected(404)
                    )
                ) =>
            {
                ensure!(
                    recreate_missing,
                    crate::music_session::Failure::PlaylistMissing
                );
                (context.progress)(
                    "Checking whether the previous YouTube copy was removed…".into(),
                );
                let mut lists = session.playlists(&context.proxy).await?;
                for seconds in [1, 2] {
                    if !lists.iter().any(|list| {
                        list.id.strip_prefix("VL").unwrap_or(&list.id) == journal.remote
                    }) {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
                    lists = session.playlists(&context.proxy).await?;
                }
                ensure!(
                    !lists.iter().any(
                        |list| list.id.strip_prefix("VL").unwrap_or(&list.id) == journal.remote
                    ),
                    "YouTube still lists this copy but could not open it. Retry later; no new playlist was created."
                );
                forget_deleted_copy(journal, true)?;
                write(path, journal).await?;
                recovery_lists = Some(lists);
                (context.progress)(
                    "The previous YouTube copy was removed. Recreating your copy…".into(),
                );
            }
            Err(error) => return Err(error),
        }
    }
    let creating = journal.remote.is_empty();
    if creating && !journal.creating {
        // Recover an existing same-name copy after restoring local metadata on another device.
        let candidates = match recovery_lists.take() {
            Some(lists) => lists,
            None => session.playlists(&context.proxy).await?,
        }
        .into_iter()
        .filter(|p| p.title == collection.title)
        .collect::<Vec<_>>();
        ensure!(
            candidates.len() <= 20,
            "Several playlists share this name. Open the existing YouTube backup instead."
        );
        for list in candidates {
            let id = list.id.strip_prefix("VL").unwrap_or(&list.id);
            let (private, description) = session.details(&context.proxy, id).await?;
            if private && description.contains(&marker) {
                ensure!(
                    journal.remote.is_empty(),
                    "Multiple backup copies found; check YouTube"
                );
                journal.remote = id.into();
            }
        }
        if !journal.remote.is_empty() {
            journal.title = collection.title.clone();
            write(path, journal).await?;
        }
    }
    if journal.remote.is_empty() {
        if journal.creating {
            for list in session.playlists(&context.proxy).await? {
                let id = list.id.strip_prefix("VL").unwrap_or(&list.id);
                let (private, description) = session.details(&context.proxy, id).await?;
                if private && description.contains(&marker) {
                    ensure!(
                        journal.remote.is_empty(),
                        "Multiple backup copies found; check YouTube"
                    );
                    journal.remote = id.into();
                }
            }
            ensure!(
                !journal.remote.is_empty(),
                "YouTube did not confirm playlist creation. Check your YouTube account before trying another backup."
            );
        } else {
            journal.creating = true;
            write(path, journal).await?;
            journal.remote = session
                .create_unlisted(
                    &context.proxy,
                    &collection.title,
                    &format!(
                        "Playlist saved by Vibefy.\n{marker}\nVibefy source: {}",
                        collection.source
                    ),
                )
                .await?;
        }
        journal.creating = false;
        journal.title = collection.title.clone();
        write(path, journal).await?;
    }
    let (mut private, mut description) = match existing_details {
        Some(details) => details,
        None => session.details(&context.proxy, &journal.remote).await?,
    };
    if creating {
        for seconds in [1, 2, 4] {
            if private && description.contains(&marker) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
            (private, description) = session.details(&context.proxy, &journal.remote).await?;
        }
    }
    ensure!(
        private && description.contains(&marker),
        "The YouTube copy must remain private or unlisted and keep its Vibefy description"
    );
    if journal.title != collection.title {
        session
            .rename(&context.proxy, &journal.remote, &collection.title)
            .await?;
        journal.title = collection.title.clone();
        write(path, journal).await?;
    }
    let mut desired = Vec::new();
    let mut missing = 0;
    let mut checked = HashSet::new();
    let mut failed = 0usize;
    let mut failed_batches = 0usize;
    let mut imported = Vec::new();
    for (batch, tracks) in collection.tracks.chunks(3).enumerate() {
        (context.progress)(format!(
            "Matching {} · {}/{} songs checked",
            collection.title,
            batch * 3,
            collection.tracks.len()
        ));
        let mut jobs = tokio::task::JoinSet::new();
        let mut changed = false;
        for track in tracks {
            if track.uri.starts_with("vibefy:youtube:")
                || journal.matches.contains_key(&track.uri)
                || !checked.insert(track.uri.clone())
            {
                continue;
            }
            if let Some(key) = track.uri.strip_prefix("spotify:track:")
                && let Some(m) = context
                    .recording_cache
                    .as_ref()
                    .and_then(|cache| cache.get_match(key))
                && crate::addons::valid_video_id(&m.youtube_id)
                && m.matches_track(track)
            {
                let mut matched = track.clone();
                matched.uri = format!("vibefy:youtube:{}", m.youtube_id);
                journal.matches.insert(track.uri.clone(), matched);
                changed = true;
                continue;
            }
            if failed_batches >= 3 {
                failed += 1;
                continue;
            }
            let track = track.clone();
            let http = context.http.clone();
            jobs.spawn(async move {
                retry_lookup(|| async {
                    let search = crate::music::Client::new(http.clone());
                    let query = format!("{} {}", track.title, track.artist_names());
                    let orders = crate::recording_match::catalogue_queries(
                        &crate::player::recording_reference(&track),
                    );
                    // The normal Search page also fetches clips and artwork.
                    // Only pay that cost if the songs shelf cannot identify the track.
                    for words in &orders {
                        let Ok(songs) = search.playback_songs(words).await else {
                            break;
                        };
                        if let Some(found) = crate::playlist_tools::choose_recording(&track, &songs)
                        {
                            return Ok((track.uri.clone(), Some(found)));
                        }
                    }
                    let primary_query = orders.last().unwrap_or(&query);
                    let mut matched = None;
                    let mut failure = None;
                    let mut succeeded = false;
                    let mut queries = vec![(&query, crate::music::Filter::All)];
                    if primary_query != &query {
                        queries.push((&query, crate::music::Filter::Songs));
                        queries.push((primary_query, crate::music::Filter::All));
                    }
                    for (words, filter) in queries {
                        let results = match search.search(words, filter, None).await {
                            Ok(results) => results,
                            Err(error) => {
                                failure = Some(error);
                                continue;
                            }
                        };
                        succeeded = true;
                        let candidates = results
                            .entries
                            .into_iter()
                            .filter_map(|e| e.track)
                            .collect::<Vec<_>>();
                        matched = crate::playlist_tools::choose_recording(&track, &candidates);
                        if matched.is_some() {
                            break;
                        }
                    }
                    if !succeeded && let Some(error) = failure {
                        return Err(error);
                    }
                    Ok::<_, anyhow::Error>((track.uri.clone(), matched))
                })
                .await
            });
        }
        let started = jobs.len();
        let before = failed;
        while let Some(result) = jobs.join_next().await {
            changed |= keep_lookup(
                journal,
                result.unwrap_or_else(|e| Err(e.into())),
                &mut failed,
            );
        }
        if started > 0 {
            failed_batches = if failed - before == started {
                failed_batches + 1
            } else {
                0
            };
        }
        if changed {
            write(path, journal).await?;
        }
        for track in tracks {
            let matched = journal.matches.get(&track.uri).unwrap_or(track);
            if let Some(id) = matched.uri.strip_prefix("vibefy:youtube:") {
                if context.recording_cache.is_some() && track.uri.starts_with("spotify:track:") {
                    imported.push((track.clone(), matched.clone()));
                }
                desired.push(id.to_owned());
            } else {
                missing += 1;
            }
        }
        if (imported.len() >= 48 || (batch + 1) * 3 >= collection.tracks.len())
            && !imported.is_empty()
            && let Some(cache) = context.recording_cache.clone()
        {
            let batch = std::mem::take(&mut imported);
            let _ = tokio::task::spawn_blocking(move || {
                cache.import_matches(batch.iter().map(|(a, b)| (a, b)));
            })
            .await;
        }
    }
    let mut unique = HashSet::new();
    desired.retain(|id| unique.insert(id.clone()));
    journal.report.missing = missing;
    journal.report.remote = journal.remote.clone();
    write(path, journal).await?;
    (context.progress)(format!(
        "Updating YouTube copy · {} matched songs",
        desired.len()
    ));
    ensure!(
        !desired.is_empty() || collection.tracks.is_empty(),
        "No confirmed recordings yet. Your YouTube copy was left unchanged. Retry Save to YouTube."
    );
    session
        .sync_managed(&context.proxy, &journal.remote, &marker, &desired)
        .await?;
    journal.report = Report {
        retry_at: 0,
        remote: journal.remote.clone(),
        fingerprint: if failed==0 {fingerprint(collection)}else{String::new()},
        missing,
        message: (failed>0).then(||format!("{} unique songs confirmed on YouTube. {missing} entries pending, including {failed} interrupted searches. Save again to resume.",desired.len())),
    };
    write(path, journal).await
}

pub fn decode_backup(bytes: &[u8]) -> Result<Vec<Collection>> {
    crate::playlist_backup::decode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn interrupted_lookup_keeps_sibling_matches_and_retries_reads_only() {
        let mut calls = 0;
        let found = retry_lookup(|| {
            calls += 1;
            std::future::ready(if calls == 1 {
                Err(anyhow::anyhow!("connection failed"))
            } else {
                Ok(("a".to_owned(), Some(LocalTrack::default())))
            })
        })
        .await;
        assert_eq!(calls, 2);
        let mut journal = Journal::default();
        let mut failed = 0;
        assert!(!keep_lookup(
            &mut journal,
            Err(anyhow::anyhow!("connection failed")),
            &mut failed
        ));
        assert!(keep_lookup(&mut journal, found, &mut failed));
        assert!(!keep_lookup(
            &mut journal,
            Ok(("b".into(), None)),
            &mut failed
        ));
        assert_eq!(failed, 1);
        assert!(journal.matches.contains_key("a"));
    }

    #[tokio::test]
    async fn import_match_restores_an_existing_backup_without_network() {
        let base = std::env::temp_dir().join(format!("vibefy-journal-{}", rand::random::<u64>()));
        let root = base.join("personal-backups").join("scope");
        std::fs::create_dir_all(&root).unwrap();
        let original = LocalTrack {
            uri: "spotify:track:abcdefghijklmnopqrstuv".into(),
            title: "Inside the Fire".into(),
            duration_ms: 232000,
            artists: vec![crate::api::models::ArtistRef {
                name: "Disturbed".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let list = Collection {
            title: "Import".into(),
            image: None,
            owner: None,
            source: new_source(),
            tracks: vec![original.clone()],
        };
        let mut journal = Journal {
            source: list.source.clone(),
            ..Default::default()
        };
        journal.matches.insert(
            original.uri.clone(),
            LocalTrack {
                uri: "vibefy:youtube:abcdefghijk".into(),
                ..original.clone()
            },
        );
        std::fs::write(
            base.join("library-playlists.json"),
            serde_json::to_vec(&[list]).unwrap(),
        )
        .unwrap();
        std::fs::write(
            root.join("previous.json"),
            serde_json::to_vec(&journal).unwrap(),
        )
        .unwrap();
        let cache = crate::player::MatchCache::new(&base);
        let reports = load_reports(root, Some(cache.clone())).await.unwrap();
        assert_eq!(reports.len(), 1);
        let saved = cache.get_match("abcdefghijklmnopqrstuv").unwrap();
        assert!(saved.matches_track(&original));
        assert_eq!(saved.youtube_id, "abcdefghijk");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn reload_song_keeps_playlist_identity_and_valid_art() {
        let old = LocalTrack {
            uri: "spotify:track:abcdefghijklmnopqrstuv".into(),
            cover_url: Some("https://i.scdn.co/old".into()),
            ..Default::default()
        };
        let found = LocalTrack {
            uri: "vibefy:youtube:abcdefghijk".into(),
            cover_url: Some("https://i.ytimg.com/new".into()),
            album: "Studio".into(),
            ..Default::default()
        };
        let Output::Reloaded(song, id) = refreshed_song(old.clone(), found.clone()) else {
            panic!()
        };
        assert_eq!(song.uri, old.uri);
        assert_eq!(song.cover_url, found.cover_url);
        assert_eq!(song.album_name, "Studio");
        assert_eq!(id.as_deref(), Some("abcdefghijk"));
        let Output::Reloaded(song, _) = refreshed_song(
            old.clone(),
            LocalTrack {
                cover_url: Some("file:///bad".into()),
                ..found
            },
        ) else {
            panic!()
        };
        assert_eq!(song.cover_url, old.cover_url);
    }

    #[test]
    fn deleted_copy_reset_is_manual_and_retains_cached_recording_matches() {
        let mut journal = Journal {
            source: "local-source".into(),
            remote: "PLold".into(),
            title: "Example".into(),
            ..Default::default()
        };
        journal.matches.insert(
            "spotify:example".into(),
            LocalTrack {
                uri: "vibefy:youtube:abcdefghijk".into(),
                ..Default::default()
            },
        );
        journal.report.remote = journal.remote.clone();
        journal.report.fingerprint = "old-success".into();
        assert!(forget_deleted_copy(&mut journal, false).is_err());
        assert_eq!(journal.remote, "PLold");
        assert!(forget_deleted_copy(&mut journal, true).is_ok());
        assert!(
            journal.remote.is_empty()
                && journal.report.remote.is_empty()
                && journal.report.fingerprint.is_empty()
        );
        assert_eq!(journal.source, "local-source");
        assert_eq!(journal.matches.len(), 1);
        assert!(!journal.creating);
    }
    #[test]
    fn personal_library_creation_recovery_retains_uncertain_intents_and_cooldowns() {
        use crate::music_session::Failure;
        let mut rejected = Journal {
            source: new_source(),
            creating: true,
            ..Default::default()
        };
        record_failure(&mut rejected, &Failure::RateLimited(120).into(), 1000);
        let recovered: Journal =
            serde_json::from_slice(&serde_json::to_vec(&rejected).unwrap()).unwrap();
        assert!(!recovered.creating);
        assert_eq!(recovered.retry_at, 1120);
        assert_eq!(recovered.report.retry_at, 1120);
        let mut uncertain = Journal {
            creating: true,
            ..Default::default()
        };
        record_failure(&mut uncertain, &Failure::Unconfirmed.into(), 1000);
        assert!(uncertain.creating);
        record_failure(&mut uncertain, &Failure::Rejected(503).into(), 1000);
        assert!(uncertain.creating);
        record_failure(&mut uncertain, &Failure::NotSent.into(), 1000);
        assert!(!uncertain.creating);
    }
    #[test]
    fn personal_library_rejects_foreign_links_and_invalid_backups() {
        assert!(
            spotify_id("https://open.spotify.com/playlist/1234567890123456789012?si=demo")
                .is_some()
        );
        assert!(
            spotify_id("https://open.spotify.com.attacker.test/playlist/1234567890123456789012")
                .is_none()
        );
        assert!(decode_backup(br#"[{"title":"x","source":"vibefy:playlist:bad","tracks":[{"uri":"file:///private"}]}]"#).is_err());
        assert!(owned(&new_source()));
        let mut unsafe_track = LocalTrack {
            uri: "file:///private".into(),
            title: "Song".into(),
            ..Default::default()
        };
        let mut list = Collection {
            source: new_source(),
            title: "Backup".into(),
            tracks: vec![unsafe_track.clone()],
            ..Default::default()
        };
        assert!(decode_backup(&serde_json::to_vec(&vec![list.clone()]).unwrap()).is_err());
        unsafe_track.uri = "vibefy:youtube:abcdefghijk".into();
        unsafe_track.cover_url = Some("file:///private.png".into());
        list.tracks = vec![unsafe_track];
        assert!(
            decode_backup(&serde_json::to_vec(&vec![list]).unwrap()).unwrap()[0].tracks[0]
                .cover_url
                .is_none()
        );
    }
    #[test]
    fn personal_library_backup_round_trip_and_unique_additions() {
        let mut list = Collection {
            title: "My playlist".into(),
            source: new_source(),
            ..Default::default()
        };
        let song = LocalTrack {
            uri: "vibefy:youtube:abcdefghijk".into(),
            title: "Song".into(),
            ..Default::default()
        };
        append(&mut list, vec![song.clone(), song]);
        assert_eq!(list.tracks.len(), 1);
        let before = fingerprint(&list);
        let data = serde_json::to_vec(&vec![list.clone()]).unwrap();
        assert_eq!(decode_backup(&data).unwrap(), vec![list.clone()]);
        list.title = "New name".into();
        assert_ne!(before, fingerprint(&list));
    }
}

/// This owner marker was written exclusively by the retired automatic recovery.
pub fn legacy_recovered(collection: &Collection) -> bool {
    collection.owner.as_deref() == Some("Imported playlist")
}
