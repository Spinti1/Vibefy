//! Public YouTube Music catalogue metadata. No Spotify grants or user cookies.
use crate::{api::models::ArtistRef, http::Http, player::LocalTrack};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Filter {
    #[default]
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
    Channels,
}
impl Filter {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Songs,
        Self::Albums,
        Self::Artists,
        Self::Playlists,
        Self::Channels,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Songs => "Songs",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
            Self::Playlists => "Playlists",
            Self::Channels => "YouTube channels",
        }
    }
    fn params(self) -> Option<String> {
        // Public category parameters, documented by sigma67/ytmusicapi (MIT).
        match self {
            Self::All | Self::Channels => None,
            Self::Playlists => Some("Eg-KAQwIABAAGAAgACgBMABqChAEEAMQCRAFEAo%3D".into()),
            other => Some(format!(
                "EgWKAQ{}AWoMEA4QChADEAQQCRAF",
                match other {
                    Self::Songs => "II",
                    Self::Albums => "IY",
                    Self::Artists => "Ig",
                    _ => unreachable!(),
                }
            )),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Song,
    Album,
    Artist,
    Playlist,
    Channel,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Song => "Song",
            Self::Album => "Album",
            Self::Artist => "Artist",
            Self::Playlist => "Playlist",
            Self::Channel => "YouTube channel",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub subtitle: String,
    pub image: Option<String>,
    pub track: Option<LocalTrack>,
    pub browse_id: Option<String>,
    pub version: Option<&'static str>,
    pub views: Option<u64>,
    /// Existing Spotify data only; never triggers an additional request.
    pub spotify_note: Option<String>,
}
#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub image: Option<String>,
}
#[derive(Clone, Debug, Default)]
pub struct Results {
    pub profile: Option<Profile>,
    pub entries: Vec<Entry>,
    pub continuation: Option<String>,
}

#[derive(Default)]
pub struct State {
    pub lookup_pending: bool,
    pub filter: Filter,
    pub results: Results,
    pub loading: bool,
    pub loading_more: bool,
    pub error: Option<String>,
    pub source_key: String,
    pub page_title: String,
    pub pages: std::collections::HashMap<String, (String, Results)>,
    pub(crate) album_preview: Option<(String, Profile)>,
    cache: VecDeque<(String, Filter, Instant, Results)>,
}
impl State {
    pub fn cached(&mut self, query: &str, filter: Filter) -> Option<Results> {
        self.cache
            .retain(|(_, _, at, _)| at.elapsed() < Duration::from_secs(120));
        let index = self
            .cache
            .iter()
            .position(|(q, f, _, _)| q == query && *f == filter)?;
        let entry = self.cache.remove(index)?;
        let result = entry.3.clone();
        self.cache.push_back(entry);
        Some(result)
    }
    pub fn remember(&mut self, query: &str, filter: Filter, results: &Results) {
        self.cache.retain(|(q, f, _, _)| q != query || *f != filter);
        // A provider timeout must not pin a partial search for two minutes.
        if matches!(filter, Filter::All | Filter::Songs) && query.chars().count() >= 2 {
            let cloud = |e: &Entry| e.id.starts_with("vibefy:soundcloud:");
            if !results.entries.iter().any(cloud) || results.entries.iter().all(cloud) {
                return;
            }
        }
        self.cache
            .push_back((query.into(), filter, Instant::now(), results.clone()));
        while self.cache.len() > 8 {
            self.cache.pop_front();
        }
    }
}

#[derive(Clone)]
pub struct Client {
    http: Http,
    cooldown: Arc<tokio::sync::Mutex<Option<Instant>>>,
    #[cfg(feature = "demo")]
    endpoint: Option<String>,
}
/// Convert the existing public catalogue result without a second provider lookup.
pub(crate) fn soundcloud_results(tracks: Vec<LocalTrack>) -> Results {
    let mut seen = HashSet::new();
    let entries = tracks
        .into_iter()
        .filter(|t| {
            t.uri.starts_with("vibefy:soundcloud:")
                && crate::addons::direct_url(&t.uri).is_some()
                && !t.title.trim().is_empty()
                && seen.insert(t.uri.clone())
        })
        .map(|t| Entry {
            id: t.uri.clone(),
            kind: Kind::Song,
            title: t.title.clone(),
            subtitle: t.artist_names(),
            image: t.cover_url.clone(),
            track: Some(t),
            browse_id: None,
            version: Some("SoundCloud"),
            views: None,
            spotify_note: None,
        })
        .collect();
    Results {
        entries,
        ..Default::default()
    }
}

/// Preserve the provider order and place a SoundCloud song after each YouTube song.
pub(crate) fn blend(results: &mut Results) {
    if !results
        .entries
        .iter()
        .any(|e| e.id.starts_with("vibefy:soundcloud:"))
    {
        return;
    }
    let (cloud, main): (Vec<_>, Vec<_>) = std::mem::take(&mut results.entries)
        .into_iter()
        .partition(|e| e.id.starts_with("vibefy:soundcloud:"));
    let mut cloud = cloud.into_iter();
    for entry in main {
        let song = entry.kind == Kind::Song;
        results.entries.push(entry);
        if song {
            if let Some(next) = cloud.next() {
                results.entries.push(next);
            }
        }
    }
    results.entries.extend(cloud);
}

#[test]
fn mixed_search_preserves_both_sources_and_retries_partial_results() {
    let mut state = State::default();
    let mut rows = soundcloud_results(vec![LocalTrack {
        uri: "vibefy:soundcloud:https://soundcloud.com/test/track".into(),
        title: "Example".into(),
        ..Default::default()
    }]);
    let mut yt = rows.entries[0].clone();
    yt.id = "youtube".into();
    rows.entries.extend([yt.clone(), yt]);
    blend(&mut rows);
    assert_eq!(rows.entries[0].id, "youtube");
    assert_eq!(rows.entries[1].version, Some("SoundCloud"));
    state.remember("artist", Filter::All, &rows);
    assert!(state.cached("artist", Filter::All).is_some());
    rows.entries.remove(1);
    state.remember("artist", Filter::All, &rows);
    assert!(state.cached("artist", Filter::All).is_none());
}

impl Client {
    pub fn new(http: Http) -> Self {
        Self {
            http,
            cooldown: Arc::default(),
            #[cfg(feature = "demo")]
            endpoint: None,
        }
    }
    async fn request(&self, endpoint: &str, body: Value) -> Result<Value> {
        self.request_surface(endpoint, body, false).await
    }
    async fn request_surface(
        &self,
        endpoint: &str,
        mut body: Value,
        youtube: bool,
    ) -> Result<Value> {
        ensure!(
            !self
                .cooldown
                .lock()
                .await
                .is_some_and(|until| until > Instant::now()),
            "Search is temporarily limited. Try again later."
        );
        let date = jiff::Timestamp::now()
            .to_zoned(jiff::tz::TimeZone::UTC)
            .strftime("%Y%m%d")
            .to_string();
        let version = format!("{}.{date}.01.00", if youtube { "2" } else { "1" });
        let origin = if youtube {
            "https://www.youtube.com"
        } else {
            "https://music.youtube.com"
        };
        let client_name = if youtube { "WEB" } else { "WEB_REMIX" };
        body["context"] = json!({"client":{"clientName":client_name,"clientVersion":version,"hl":"en"},"user":{}});
        let client = self.http.client().map_err(anyhow::Error::msg)?;
        let base = format!("{origin}/youtubei/v1");
        #[cfg(feature = "demo")]
        let base = self.endpoint.as_deref().unwrap_or(&base);
        let mut response = client
            .post(format!("{base}/{endpoint}"))
            .header("Origin", origin)
            .header("X-Youtube-Client-Name", if youtube { "1" } else { "67" })
            .header("X-Youtube-Client-Version", &version)
            .timeout(Duration::from_secs(6))
            .json(&body)
            .send()
            .await
            .map_err(|e| anyhow::anyhow!("Search connection failed: {}", e.without_url()))?;
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let seconds = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(30);
            *self.cooldown.lock().await =
                Instant::now().checked_add(Duration::from_secs(seconds.max(1)));
            anyhow::bail!("Search is temporarily limited. Try again later.");
        }
        ensure!(
            response.status().is_success(),
            "Search is unavailable (HTTP {}). Try again later.",
            response.status().as_u16()
        );
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| anyhow::anyhow!("Incomplete search response: {}", e.without_url()))?
        {
            ensure!(
                bytes.len() + chunk.len() <= 8_000_000,
                "Search returned too much data"
            );
            bytes.extend_from_slice(&chunk);
        }
        let value: Value =
            serde_json::from_slice(&bytes).context("Search returned an invalid response")?;
        ensure!(
            value.get("error").is_none(),
            "Search could not complete this request"
        );
        Ok(value)
    }
    /// Exact-video lyrics lookup using the existing anonymous Music client.
    pub async fn lyrics(&self, video: &str) -> Result<Option<crate::lyrics::Lyrics>> {
        ensure!(
            crate::addons::valid_video_id(video),
            "Invalid YouTube recording"
        );
        let lookup = async {
            let page = self.request("next", json!({"videoId":video})).await?;
            // A next response can advance to a different item in a mix.
            if find(&page, "currentVideoEndpoint")
                .and_then(|v| find_str(v, "videoId"))
                .is_some_and(|id| id != video)
            {
                return Ok(None);
            }
            let Some(id) = lyrics_browse_id(&page) else {
                return Ok(None);
            };
            let page = self.request("browse", json!({"browseId":id})).await?;
            Ok(parse_music_lyrics(&page))
        };
        tokio::time::timeout(Duration::from_secs(8), lookup)
            .await
            .context("YouTube Music lyrics timed out")?
    }

    // Only public catalogue metadata goes to the common matcher. No auth, library or device IDs.
    pub(crate) async fn matching_pool(
        &self,
        track: &crate::player::LocalTrack,
    ) -> Option<serde_json::Value> {
        let client = self.http.client().ok()?;
        let response = client
            .post("https://vibefy-neon.vercel.app/api/match/v2")
            .json(&json!({"title":track.title,"artist":track.artist_names(),
                "duration":track.duration_ms/1000}))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let body: serde_json::Value = response.json().await.ok()?;
        body.get("track").filter(|item| item.is_object()).cloned()
    }

    // Playback needs just the songs shelf, not video, channel or artwork enrichment.
    pub(crate) async fn playback_songs(
        &self,
        query: &str,
    ) -> Result<Vec<crate::player::LocalTrack>> {
        ensure!(
            !query.trim().is_empty() && query.len() <= 500,
            "Invalid song query"
        );
        let body = json!({"query":query,"params":Filter::Songs.params()});
        let page = parse(&self.request("search", body).await?, Filter::Songs)?;
        Ok(page
            .entries
            .into_iter()
            .filter_map(|entry| entry.track)
            .collect())
    }

    pub async fn search(
        &self,
        query: &str,
        filter: Filter,
        continuation: Option<&str>,
    ) -> Result<Results> {
        ensure!(
            !query.trim().is_empty() && query.len() <= 500,
            "Enter a search up to 500 characters"
        );
        let mut body = json!({"query":query});
        if let Some(params) = filter.params() {
            body["params"] = params.into();
        }
        if let Some(token) = continuation {
            ensure!(token.len() <= 16384, "Invalid result cursor");
            body["continuation"] = token.into();
        }
        if filter == Filter::Channels {
            return self.channels(query, continuation).await;
        }
        let catalogue = async {
            let primary = async { parse(&self.request("search", body).await?, filter) };
            if continuation.is_some() || !matches!(filter, Filter::All | Filter::Songs) {
                return primary.await;
            }
            // Include recordings published only as clips, without adding a video UI.
            let clips = async {
                let page = self
                    .request(
                        "search",
                        json!({"query":query,"params":"EgWKAQIQAWoMEA4QChADEAQQCRAF"}),
                    )
                    .await?;
                parse(&page, Filter::Songs)
            };
            let (primary, clips) = tokio::join!(
                primary,
                tokio::time::timeout(Duration::from_millis(1800), clips)
            );
            let mut results = match primary {
                Ok(results) => results,
                Err(error) => {
                    return match clips {
                        Ok(Ok(results)) if !results.entries.is_empty() => Ok(results),
                        _ => Err(error),
                    };
                }
            };
            if let Ok(Ok(clips)) = clips {
                let mut seen: HashSet<_> = results.entries.iter().map(|e| e.id.clone()).collect();
                results.entries.extend(
                    clips
                        .entries
                        .into_iter()
                        .filter(|e| e.kind == Kind::Song && seen.insert(e.id.clone())),
                );
            }
            let missing_cover = results
                .entries
                .iter()
                .filter_map(|entry| entry.track.as_ref())
                .take(8)
                .any(|track| track.cover_url.is_none() && !track.artists.is_empty());
            if filter == Filter::All
                && (missing_cover
                    || results
                        .entries
                        .iter()
                        .any(|entry| needs_search_album(entry, query)))
            {
                let albums = async {
                    let page = self
                        .request(
                            "search",
                            json!({
                                "query": query, "params": Filter::Songs.params()
                            }),
                        )
                        .await?;
                    parse(&page, Filter::Songs)
                };
                if let Ok(Ok(albums)) =
                    tokio::time::timeout(Duration::from_millis(1200), albums).await
                {
                    for mut entry in albums.entries.into_iter().filter(|entry| {
                        entry
                            .track
                            .as_ref()
                            .is_some_and(|track| !track.album.is_empty())
                    }) {
                        if let Some(previous) =
                            results.entries.iter_mut().find(|item| item.id == entry.id)
                        {
                            let views = previous.views.or(entry.views);
                            if entry.image.is_none() {
                                entry.set_cover(previous.image.clone());
                            }
                            *previous = Entry { views, ..entry };
                        } else {
                            results.entries.push(entry);
                        }
                    }
                }
            }
            Ok(results)
        };
        if filter == Filter::All && continuation.is_none() {
            // Channel lookup is bounded and independent. It never discards usable catalogue results.
            let (catalogue, channels) = tokio::join!(
                catalogue,
                tokio::time::timeout(Duration::from_millis(1800), self.channels(query, None))
            );
            let mut results = match catalogue {
                Ok(results) => results,
                Err(error) => match channels {
                    Ok(Ok(channels)) if !channels.entries.is_empty() => return Ok(channels),
                    _ => return Err(error),
                },
            };
            if let Ok(Ok(channels)) = channels {
                let mut seen: HashSet<_> = results.entries.iter().map(|e| e.id.clone()).collect();
                results.entries.extend(
                    channels
                        .entries
                        .into_iter()
                        .filter(|e| seen.insert(e.id.clone())),
                );
            }
            rank_results(&mut results, query);
            return Ok(results);
        }
        let mut results = tokio::time::timeout(Duration::from_secs(8), catalogue)
            .await
            .context("Search timed out. Try again.")??;
        rank_results(&mut results, query);
        Ok(results)
    }
    async fn channels(&self, query: &str, continuation: Option<&str>) -> Result<Results> {
        let mut body = json!({"query":query,"params":"EgIQAg%3D%3D"});
        if let Some(token) = continuation {
            body["continuation"] = token.into();
        }
        let page = self.request_surface("search", body, true).await?;
        let mut results = parse_channels(&page);
        let words = crate::audio_match::normalized(query);
        results.entries.retain(|entry| {
            let title = crate::audio_match::normalized(&entry.title);
            words
                .split_whitespace()
                .all(|word| title.split_whitespace().any(|part| part == word))
        });
        rank_results(&mut results, query);
        Ok(results)
    }

    #[cfg(feature = "demo")]
    pub fn demo_at(http: Http, endpoint: String) -> Self {
        let url = reqwest::Url::parse(&endpoint).expect("loopback fixture");
        assert!(url.scheme() == "http" && url.host_str() == Some("127.0.0.1"));
        let mut client = Self::new(http);
        client.endpoint = Some(endpoint);
        client
    }
    pub async fn browse(&self, id: &str) -> Result<Results> {
        self.browse_page(id, None).await
    }
    pub async fn browse_page(&self, id: &str, continuation: Option<&str>) -> Result<Results> {
        ensure!(valid_browse_id(id), "Invalid YouTube Music page");
        if let Some(channel) = id.strip_prefix("YTUC") {
            let mut body =
                json!({"browseId":format!("UC{channel}"),"params":"EgZ2aWRlb3PyBgQKAjoA"});
            if let Some(token) = continuation {
                ensure!(token.len() <= 16384, "Invalid page cursor");
                body = json!({"continuation":token});
            }
            let page = self.request_surface("browse", body, true).await?;
            return Ok(parse_channel_uploads(&page));
        }

        let mut body = json!({"browseId":id});
        if let Some(token) = continuation {
            ensure!(token.len() <= 16384, "Invalid page cursor");
            body["continuation"] = token.into();
        }
        tokio::time::timeout(Duration::from_secs(8), async {
            let page = self.request("browse", body).await?;
            if id.starts_with("VLUU") {
                parse_library_browse(&page)
            } else if id.starts_with("UC") || id.starts_with("MPLA") {
                parse_artist(&page)
            } else if id.starts_with("MPRE") {
                parse_album_browse(&page)
            } else {
                parse_browse(&page)
            }
        })
        .await
        .context("Music page timed out. Try again.")?
    }
}
/// Parse channel-only YouTube search responses without accepting video renderers.
pub fn parse_channels(value: &Value) -> Results {
    fn walk(value: &Value, results: &mut Results, seen: &mut HashSet<String>, depth: usize) {
        if depth > 45 {
            return;
        }
        match value {
            Value::Object(map) => {
                if let Some(row) = map.get("channelRenderer") {
                    if let Some(id) = row["channelId"]
                        .as_str()
                        .filter(|id| id.starts_with("UC") && valid_browse_id(id))
                    {
                        let title = text(&row["title"]);
                        if !title.is_empty() && seen.insert(id.to_owned()) {
                            let image = row["thumbnail"]["thumbnails"]
                                .as_array()
                                .and_then(|v| v.last())
                                .and_then(|v| v["url"].as_str())
                                .map(|url| {
                                    if url.starts_with("//") {
                                        format!("https:{url}")
                                    } else {
                                        url.to_owned()
                                    }
                                });
                            results.entries.push(Entry {
                                id: id.to_owned(),
                                kind: Kind::Channel,
                                title,
                                subtitle: {
                                    let handle = text(&row["subscriberCountText"]);
                                    if handle.is_empty() {
                                        "YouTube channel".into()
                                    } else {
                                        format!("YouTube channel · {handle}")
                                    }
                                },
                                image,
                                track: None,
                                version: None,
                                views: None,
                                browse_id: Some(format!("YTUC{}", &id[2..])),
                                spotify_note: None,
                            });
                        }
                    }
                } else {
                    for value in map.values() {
                        walk(value, results, seen, depth + 1);
                    }
                }
                if let Some(token) = map
                    .get("continuationCommand")
                    .and_then(|v| v["token"].as_str())
                {
                    results.continuation = Some(token.to_owned());
                }
            }
            Value::Array(values) => {
                for value in values {
                    walk(value, results, seen, depth + 1);
                }
            }
            _ => {}
        }
    }
    let mut results = Results::default();
    walk(value, &mut results, &mut HashSet::new(), 0);
    results
}
/// Only the selected channel's uploads grid is read, never recommendation shelves.
pub fn parse_channel_uploads(value: &Value) -> Results {
    let metadata = find(value, "channelMetadataRenderer");
    let name = metadata
        .and_then(|v| v["title"].as_str())
        .unwrap_or("YouTube channel");
    let mut result = Results {
        profile: metadata.map(|v| Profile {
            title: name.to_owned(),
            subtitle: "YouTube channel · Uploads".into(),
            description: v["description"].as_str().unwrap_or_default().to_owned(),
            image: thumbnail(&v["avatar"]),
        }),
        ..Default::default()
    };
    fn walk(
        value: &Value,
        name: &str,
        result: &mut Results,
        seen: &mut HashSet<String>,
        depth: usize,
    ) {
        if depth > 45 {
            return;
        }
        match value {
            Value::Object(map) => {
                if let Some(tab) = map.get("tabRenderer") {
                    if tab["selected"].as_bool() == Some(true) {
                        walk(&tab["content"], name, result, seen, depth + 1);
                    }
                    return;
                }
                if let Some(row) = map
                    .get("lockupViewModel")
                    .or_else(|| map.get("videoRenderer"))
                {
                    let id = row["contentId"]
                        .as_str()
                        .or_else(|| row["videoId"].as_str());
                    if let Some(id) = id.filter(|id| crate::addons::valid_video_id(id)) {
                        let title = row["metadata"]["lockupMetadataViewModel"]["title"]["content"]
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| text(&row["title"]));
                        if !title.is_empty() && seen.insert(id.to_owned()) {
                            let image = thumbnail(&row["contentImage"])
                                .or_else(|| thumbnail(&row["thumbnail"]));
                            let duration = find(row, "thumbnailBadgeViewModel")
                                .and_then(|v| v["text"].as_str())
                                .map(duration_ms)
                                .unwrap_or_else(|| duration_ms(&text(&row["lengthText"])));
                            let track = LocalTrack {
                                uri: format!("vibefy:youtube:{id}"),
                                title: title.clone(),
                                name: title.clone(),
                                artists: vec![ArtistRef {
                                    name: name.to_owned(),
                                    ..Default::default()
                                }],
                                duration_ms: duration,
                                cover_url: image.clone(),
                                art_url: image.clone(),
                                art_small_url: image.clone(),
                                ..Default::default()
                            };
                            result.entries.push(Entry {
                                id: id.to_owned(),
                                kind: Kind::Song,
                                version: search_version(&title, "", "", ""),
                                title,
                                subtitle: name.to_owned(),
                                image,
                                track: Some(track),
                                views: parse_views(&text(&row["viewCountText"])),
                                browse_id: None,
                                spotify_note: None,
                            });
                        }
                    }
                    return;
                }
                if let Some(token) = map
                    .get("continuationCommand")
                    .and_then(|v| v["token"].as_str())
                {
                    result.continuation = Some(token.to_owned());
                }
                for v in map.values() {
                    walk(v, name, result, seen, depth + 1);
                }
            }
            Value::Array(rows) => {
                for row in rows {
                    walk(row, name, result, seen, depth + 1);
                }
            }
            _ => {}
        }
    }
    let contents = value
        .get("contents")
        .or_else(|| value.get("onResponseReceivedActions"))
        .unwrap_or(value);
    walk(contents, name, &mut result, &mut HashSet::new(), 0);
    result
}

const EDITIONS: &[(&str, &[&str])] = &[
    ("Live", &["live", "live version"]),
    ("Remix", &["remix", "remix version"]),
    (
        "Acoustic",
        &["acoustic", "acoustic version", "acoustic session"],
    ),
    ("Lyrics", &["lyrics", "lyric video"]),
    ("Cover", &["cover", "cover version"]),
    ("Instrumental", &["instrumental", "instrumental version"]),
    ("Karaoke", &["karaoke", "karaoke version"]),
    ("Sped up", &["sped up", "nightcore"]),
    ("Slowed", &["slowed", "slowed and reverb", "slowed reverb"]),
    ("Official audio", &["official audio"]),
    (
        "Official music video",
        &["official music video", "official video"],
    ),
];

fn edition(value: &str, suffix_only: bool) -> Option<&'static str> {
    EDITIONS
        .iter()
        .find_map(|&(label, terms)| {
            terms
                .iter()
                .any(|term| {
                    (!suffix_only && value == *term)
                        || value
                            .strip_suffix(*term)
                            .is_some_and(|prefix| prefix.ends_with(' '))
                })
                .then_some(label)
        })
        .or_else(|| {
            ["live at ", "live from ", "live in "]
                .iter()
                .any(|tag| value.starts_with(tag))
                .then_some("Live")
        })
}

fn search_version(title: &str, artist: &str, source: &str, album: &str) -> Option<&'static str> {
    use crate::audio_match::normalized;
    let labels: Vec<_> = title
        .split(['(', ')', '[', ']', '{', '}', '–', '—'])
        .skip(1)
        .filter_map(|suffix| edition(&normalized(suffix), false))
        .chain(edition(&normalized(title), true))
        .collect();
    if let Some(alternate) = labels
        .iter()
        .copied()
        .find(|label| !matches!(*label, "Official audio" | "Official music video"))
    {
        return Some(alternate);
    }
    if [artist, album].iter().any(|credit| {
        normalized(credit)
            .split_whitespace()
            .any(|word| word == "karaoke")
    }) {
        return Some("Karaoke");
    }
    if source == "MUSIC_VIDEO_TYPE_ATV" {
        Some("Official audio")
    } else if source == "MUSIC_VIDEO_TYPE_OMV" || labels.contains(&"Official music video") {
        Some("Official music video")
    } else if !album.is_empty()
        || labels.contains(&"Official audio")
        || artist.to_ascii_lowercase().ends_with(" - topic")
    {
        Some("Audio")
    } else {
        None
    }
}
fn parse_views(value: &str) -> Option<u64> {
    let value = value.trim();
    let number = value
        .strip_suffix(" views")
        .or_else(|| value.strip_suffix(" plays"))
        .unwrap_or(value);
    let number = number
        .strip_suffix(" view")
        .or_else(|| number.strip_suffix(" play"))
        .unwrap_or(number)
        .trim();
    let views = if let Some((number, scale)) =
        [('K', 1_000.), ('M', 1_000_000.), ('B', 1_000_000_000.)]
            .into_iter()
            .find_map(|(unit, scale)| number.strip_suffix(unit).map(|digits| (digits, scale)))
    {
        (number.trim().replace(',', ".").parse::<f64>().ok()? * scale) as u64
    } else {
        number
            .replace([',', '.', ' ', '\u{a0}', '\u{202f}'], "")
            .parse()
            .ok()?
    };
    (views > 0 && views <= 1_000_000_000_000).then_some(views)
}

pub fn rank_results(results: &mut Results, query: &str) {
    fill_search_covers(results);
    rank_with_history(results, query, &HashSet::new());
}

fn fill_search_covers(results: &mut Results) {
    use crate::audio_match::normalized;
    let mut albums = std::collections::HashMap::new();
    let mut songs = std::collections::HashMap::new();
    let key = |track: &LocalTrack| {
        let (artist, title) = artwork_reference(track);
        let artist = normalized(artist.trim_end_matches(" - Topic").trim_end_matches("VEVO"));
        (artist, normalized(&title))
    };
    for entry in &results.entries {
        let (Some(track), Some(image)) = (&entry.track, &entry.image) else {
            continue;
        };
        let (artist, title) = key(track);
        if artist.is_empty() || title.is_empty() || !is_album_art(image) {
            continue;
        }
        let album = normalized(&track.album);
        if !album.is_empty() {
            albums
                .entry((artist.clone(), album.clone()))
                .or_insert_with(|| image.clone());
        }
        songs.entry((artist, title)).or_insert_with(Vec::new).push((
            album,
            entry.version,
            track.duration_ms,
            image.clone(),
        ));
    }
    for entry in &mut results.entries {
        let Some(track) = &mut entry.track else {
            continue;
        };
        if entry.image.is_some() {
            continue;
        }
        let (artist, title) = key(track);
        let album = normalized(&track.album);
        let image = albums.get(&(artist.clone(), album.clone())).or_else(|| {
            songs.get(&(artist, title))?.iter().find_map(
                |(other_album, version, duration, image)| {
                    let edition = |v| match v {
                        Some("Official music video" | "Audio" | "Official audio" | "Lyrics") => {
                            None
                        }
                        other => other,
                    };
                    ((album.is_empty() || album == *other_album)
                        && edition(entry.version) == edition(*version)
                        && (track.duration_ms == 0
                            || *duration == 0
                            || duration.abs_diff(track.duration_ms) <= 30_000))
                        .then_some(image)
                },
            )
        });
        if let Some(image) = image {
            entry.set_cover(Some(image.clone()));
        }
    }
}

impl Entry {
    fn set_cover(&mut self, image: Option<String>) {
        if let Some(track) = &mut self.track {
            track.cover_url = image.clone();
            track.art_url = image.clone();
            track.art_small_url = image.clone();
        }
        self.image = image;
    }

    pub fn recording_detail(&self) -> String {
        let mut detail = self.version.unwrap_or_default().to_owned();
        if let Some(album) = self
            .track
            .as_ref()
            .map(|track| &track.album)
            .filter(|album| !album.is_empty())
        {
            if !detail.is_empty() {
                detail.push_str(" · ");
            }
            detail.push_str(album);
        }
        if let Some(views) = self.views {
            if !detail.is_empty() {
                detail.push_str(" · ");
            }
            let count = if views >= 1_000_000_000 {
                format!("{:.1}B", views as f64 / 1_000_000_000.)
            } else if views >= 1_000_000 {
                format!("{:.1}M", views as f64 / 1_000_000.)
            } else if views >= 1_000 {
                format!("{:.1}K", views as f64 / 1_000.)
            } else {
                views.to_string()
            };
            detail.push_str(&format!("{count} views"));
        }
        detail
    }
}

fn needs_search_album(entry: &Entry, query: &str) -> bool {
    use crate::audio_match::normalized;
    let Some(track) = &entry.track else {
        return false;
    };
    if !track.album.is_empty() || !matches!(entry.version, None | Some("Audio" | "Official audio"))
    {
        return false;
    }
    let (title, artist, query) = (
        normalized(&entry.title),
        normalized(&track.artist_names()),
        normalized(query),
    );
    !artist.is_empty()
        && (query == format!("{title} {artist}") || query == format!("{artist} {title}"))
}

pub(crate) fn rank_with_history(results: &mut Results, query: &str, recent: &HashSet<&str>) {
    use crate::audio_match::normalized;
    use std::cmp::Reverse;
    let query = crate::audio_match::normalized(query);
    if query.is_empty() {
        return;
    }
    let words: HashSet<_> = query.split_whitespace().collect();
    let requested = edition(&query, true);
    results.entries.sort_by_cached_key(|entry| {
        let title = normalized(&entry.title);
        let (artist, album) = entry.track.as_ref().map_or_else(
            || (String::new(), String::new()),
            |track| (normalized(&track.artist_names()), normalized(&track.album)),
        );
        let edition = if requested.is_some() && requested == entry.version {
            entry.version.map(normalized).unwrap_or_default()
        } else {
            String::new()
        };
        let combined: HashSet<_> = title
            .split_whitespace()
            .chain(artist.split_whitespace())
            .chain(edition.split_whitespace())
            .collect();
        let matched = words.intersection(&combined).count();
        let partial = words
            .difference(&combined)
            .filter(|word| {
                word.chars().count() >= 3 && combined.iter().any(|part| part.starts_with(**word))
            })
            .count();
        let album_words: HashSet<_> = album.split_whitespace().collect();
        let album_matches = words
            .difference(&combined)
            .filter(|word| album_words.contains(*word))
            .count();
        let exact = title == query
            || query == format!("{title} {artist}")
            || query == format!("{artist} {title}");
        let relevance = if matched == words.len() {
            3
        } else if matched + partial == words.len() {
            2
        } else {
            1
        };
        let version = match (requested, entry.version) {
            (Some(wanted), Some(label)) if wanted == label => 3,
            (Some("Official audio"), Some("Audio")) => 2,
            (Some(_), _) => 0,
            (None, Some("Official audio")) => 3,
            (None, Some("Audio")) if !album.is_empty() => 3,
            (None, Some("Audio" | "Official music video")) => 2,
            (None, None) => 1,
            _ => 0,
        };
        let popularity = entry.views.map_or(0, |views| views.ilog10() + 1);
        let listened = entry
            .track
            .as_ref()
            .is_some_and(|track| recent.contains(track.uri.as_str()));
        Reverse((
            relevance,
            matched,
            version,
            exact,
            album_matches,
            partial,
            popularity,
            listened,
            entry.views,
        ))
    });
}

pub fn valid_browse_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
pub fn is_album_art(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        matches!(
            u.host_str(),
            Some(
                "lh3.googleusercontent.com"
                    | "yt3.googleusercontent.com"
                    | "yt3.ggpht.com"
                    | "i.scdn.co"
            )
        )
    })
}
pub fn artwork_url(url: &str) -> String {
    if is_album_art(url)
        && !url.contains('?')
        && let Some((base, size)) = url.rsplit_once('=')
        && (size.starts_with('w') || size.starts_with('s'))
    {
        return format!("{base}=w600-h600-l90-rj");
    }
    url.into()
}

fn text(value: &Value) -> String {
    value["simpleText"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            value["runs"]
                .as_array()
                .map(|runs| runs.iter().filter_map(|r| r["text"].as_str()).collect())
                .unwrap_or_default()
        })
}
fn find<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    if let Some(v) = value.get(key) {
        return Some(v);
    }
    match value {
        Value::Object(map) => map.values().find_map(|v| find(v, key)),
        Value::Array(list) => list.iter().find_map(|v| find(v, key)),
        _ => None,
    }
}
fn find_str(value: &Value, key: &str) -> Option<String> {
    find(value, key)?.as_str().map(str::to_owned)
}
fn thumbnail(value: &Value) -> Option<String> {
    pick_thumbnail(value, false)
}

fn pick_thumbnail(value: &Value, cover_only: bool) -> Option<String> {
    let mut candidates = Vec::new();
    fn visit(v: &Value, out: &mut Vec<(u64, String)>) {
        if let Some(url) = v["url"].as_str().filter(|u| crate::addons::safe_art_url(u)) {
            out.push((
                v["width"].as_u64().unwrap_or(0) * v["height"].as_u64().unwrap_or(0),
                url.into(),
            ));
        }
        match v {
            Value::Object(map) => {
                for x in map.values() {
                    visit(x, out)
                }
            }
            Value::Array(list) => {
                for x in list {
                    visit(x, out)
                }
            }
            _ => (),
        }
    }
    visit(value, &mut candidates);
    candidates
        .into_iter()
        .filter(|(_, url)| !cover_only || is_album_art(url))
        .max_by_key(|(size, _)| *size)
        .map(|(_, url)| artwork_url(&url))
}
pub fn duration_ms(value: &str) -> u32 {
    let mut seconds = 0u32;
    let mut count = 0;
    for part in value.split(':') {
        let Ok(n) = part.trim().parse::<u32>() else {
            return 0;
        };
        seconds = seconds.saturating_mul(60).saturating_add(n);
        count += 1;
    }
    if (2..=3).contains(&count) {
        seconds.min(86400) * 1000
    } else {
        0
    }
}
fn row(value: &Value, _filter: Filter, library: bool) -> Option<Entry> {
    if value["musicItemRendererDisplayPolicy"].as_str()
        == Some("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT")
    {
        return None;
    }
    let flex = value["flexColumns"].as_array();
    let first = flex
        .and_then(|x| x.first())
        .and_then(|x| x.get("musicResponsiveListItemFlexColumnRenderer"));
    let title = text(first.map(|x| &x["text"]).unwrap_or(&value["title"]));
    if title.is_empty() {
        return None;
    }
    let details = flex
        .and_then(|x| x.get(1))
        .map(|x| &x["musicResponsiveListItemFlexColumnRenderer"]["text"])
        .unwrap_or(&value["subtitle"]);
    let title_endpoint = first
        .and_then(|x| find(&x["text"], "navigationEndpoint"))
        .or_else(|| find(&value["title"], "navigationEndpoint"))
        .or_else(|| value.get("navigationEndpoint"));
    let browse_id = title_endpoint
        .and_then(|x| find_str(x, "browseId"))
        .or_else(|| {
            value
                .get("navigationEndpoint")
                .and_then(|x| find_str(x, "browseId"))
        });
    let video_id = value["playlistItemData"]["videoId"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| title_endpoint.and_then(|x| find_str(x, "videoId")))
        .or_else(|| find_str(&value["overlay"], "videoId"))
        .or_else(|| find_str(&value["onTap"], "videoId"))
        .filter(|id| crate::addons::valid_video_id(id));
    // A Music video is a playable audio source too. The native player requests
    // only its audio stream; no video widget or separate video category is used.
    let kind = if let Some(id) = &browse_id {
        if id.starts_with("MPRE") {
            Kind::Album
        } else if id.starts_with("UC") || id.starts_with("MPLA") {
            Kind::Artist
        } else if id.starts_with("VL") || id.starts_with("RD") || id.starts_with("VM") {
            Kind::Playlist
        } else {
            return None;
        }
    } else if video_id.is_some() {
        Kind::Song
    } else {
        return None;
    };
    let mut artists = Vec::new();
    let mut album = String::new();
    let mut duration = 0;
    if let Some(runs) = details["runs"].as_array() {
        for run in runs {
            let label = run["text"].as_str().unwrap_or("");
            let id = find_str(run, "browseId").unwrap_or_default();
            if id.starts_with("UC") || id.starts_with("MPLA") {
                artists.push(ArtistRef {
                    name: label.chars().take(300).collect(),
                    id: Some(id.clone()),
                    uri: Some(format!("vibefy:music:{id}")),
                });
            } else if id.starts_with("MPRE") {
                album = label.into();
            }
            let seconds = duration_ms(label);
            if seconds > 0 {
                duration = seconds;
            }
        }
    }
    if duration == 0
        && let Some(cols) = value["fixedColumns"].as_array()
    {
        for col in cols {
            if let Some(t) = find(col, "text") {
                duration = duration.max(duration_ms(&text(t)));
            }
        }
    }
    let subtitle = text(details);
    if artists.is_empty() && video_id.is_some() {
        let name = subtitle.split(['•', '·']).find(|s| {
            !s.trim().is_empty()
                && !matches!(s.trim(), "Video" | "Song" | "Album" | "Single" | "EP")
                && s.trim() != album
                && !s.trim().chars().all(|ch| ch.is_ascii_digit())
                && duration_ms(s.trim()) == 0
                && ![
                    " views",
                    " plays",
                    " monthly audience",
                    " subscribers",
                    " listeners",
                ]
                .iter()
                .any(|suffix| s.trim().to_lowercase().ends_with(suffix))
        });
        if let Some(name) = name {
            artists.push(ArtistRef {
                name: name.trim().chars().take(300).collect(),
                ..Default::default()
            });
        }
    }
    let version = (kind == Kind::Song)
        .then(|| {
            search_version(
                &title,
                artists.first().map_or("", |artist| artist.name.as_str()),
                &title_endpoint
                    .and_then(|endpoint| find_str(endpoint, "musicVideoType"))
                    .or_else(|| find_str(&value["overlay"], "musicVideoType"))
                    .unwrap_or_default(),
                &album,
            )
        })
        .flatten();
    let views = (kind == Kind::Song)
        .then(|| {
            subtitle.split(['•', '·']).find_map(|part| {
                let part = part.trim();
                (part.ends_with(" views") || part.ends_with(" plays") || part.ends_with(" view"))
                    .then(|| parse_views(part))
                    .flatten()
            })
        })
        .flatten();
    let image = pick_thumbnail(
        value
            .get("thumbnail")
            .or_else(|| value.get("thumbnailRenderer"))
            .unwrap_or(&Value::Null),
        kind == Kind::Song && !library,
    );
    let video_id = if kind == Kind::Song { video_id } else { None };
    let track = video_id.as_ref().map(|id| LocalTrack {
        uri: format!("vibefy:youtube:{id}"),
        title: title.chars().take(500).collect(),
        name: title.chars().take(500).collect(),
        artists: artists.into_iter().take(20).collect(),
        album: album.clone(),
        album_name: album,
        duration_ms: duration,
        cover_url: image.clone(),
        art_url: image.clone(),
        art_small_url: image.clone(),
        ..Default::default()
    });
    Some(Entry {
        id: video_id.or(browse_id.clone())?,
        kind,
        title: title.chars().take(500).collect(),
        subtitle: subtitle
            .strip_prefix(&format!("{} • ", kind.label()))
            .or_else(|| subtitle.strip_prefix(&format!("{} · ", kind.label())))
            .unwrap_or(&subtitle)
            .chars()
            .take(500)
            .collect(),
        image,
        track,
        browse_id,
        version,
        views,
        spotify_note: None,
    })
}
pub fn parse(value: &Value, filter: Filter) -> Result<Results> {
    parse_rows(value, filter, true, false, 100)
}
pub fn parse_browse(value: &Value) -> Result<Results> {
    parse_rows(value, Filter::All, false, false, 100)
}
fn parse_album_browse(value: &Value) -> Result<Results> {
    let mut result = parse_rows(value, Filter::All, false, false, 20_000)?;
    let header = [
        "musicResponsiveHeaderRenderer",
        "musicDetailHeaderRenderer",
        "musicAlbumHeaderRenderer",
        "musicImmersiveHeaderRenderer",
        "musicVisualHeaderRenderer",
    ]
    .into_iter()
    .find_map(|key| find(value, key));
    let cover = header.and_then(|header| {
        [
            "thumbnail",
            "thumbnailRenderer",
            "foregroundThumbnail",
            "musicThumbnailRenderer",
            "image",
        ]
        .into_iter()
        .find_map(|field| pick_thumbnail(&header[field], true))
    });
    let mut album_artists = Vec::new();
    let mut title = String::new();
    if let Some(header) = header {
        title = text(&header["title"]).chars().take(500).collect();
        for field in ["straplineTextOne", "subtitle", "secondSubtitle"] {
            if let Some(runs) = header[field]["runs"].as_array() {
                album_artists.extend(runs.iter().filter_map(|run| {
                    let name = run["text"].as_str()?.trim();
                    let id = find_str(&run["navigationEndpoint"], "browseId")?;
                    if name.is_empty() || !(id.starts_with("UC") || id.starts_with("MPLA")) {
                        return None;
                    }
                    Some(ArtistRef {
                        name: name.chars().take(300).collect(),
                        uri: Some(format!("vibefy:music:{id}")),
                        id: Some(id),
                    })
                }));
            }
            if !album_artists.is_empty() {
                break;
            }
        }
        if album_artists.is_empty() {
            let strapline = text(&header["straplineTextOne"]);
            let subtitle = text(&header["subtitle"]);
            let mut fields = subtitle.split(['•', '·']).map(str::trim);
            let legacy_credit = fields
                .next()
                .filter(|kind| matches!(*kind, "Album" | "Single" | "EP"))
                .and_then(|_| fields.next())
                .filter(|name| !name.chars().all(|ch| ch.is_ascii_digit()));
            let artist = if strapline.trim().is_empty() {
                legacy_credit.unwrap_or_default()
            } else {
                strapline.trim()
            };
            if !artist.is_empty() {
                album_artists.push(ArtistRef {
                    name: artist.chars().take(300).collect(),
                    ..Default::default()
                });
            }
        }
        if !title.is_empty() {
            result.profile = Some(Profile {
                title: title.clone(),
                subtitle: album_artists
                    .iter()
                    .map(|artist| artist.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                description: String::new(),
                image: cover.clone(),
            });
        }
    }
    fill_missing_album_art(&mut result, cover.as_deref());
    for entry in &mut result.entries {
        let Some(track) = &mut entry.track else {
            continue;
        };
        if !album_artists.is_empty()
            && track
                .artists
                .iter()
                .all(|artist| artist.name.trim().is_empty())
        {
            track.artists.clone_from(&album_artists);
            entry.subtitle = track.artist_names();
        }
        if track.album_name.is_empty() && !title.is_empty() {
            track.album.clone_from(&title);
            track.album_name.clone_from(&title);
        }
    }
    Ok(result)
}
pub(crate) fn album_credit(subtitle: &str) -> &str {
    let candidate = subtitle
        .split(['•', '·'])
        .map(str::trim)
        .find(|part| {
            !matches!(
                part.to_ascii_lowercase().as_str(),
                "album" | "single" | "ep"
            )
        })
        .unwrap_or_default();
    if candidate.is_empty()
        || candidate.chars().all(|ch| ch.is_ascii_digit())
        || duration_ms(candidate) != 0
    {
        ""
    } else {
        candidate
    }
}

pub(crate) fn fill_missing_album_art(result: &mut Results, cover: Option<&str>) {
    let Some(cover) = cover else { return };
    for entry in &mut result.entries {
        let Some(track) = &mut entry.track else {
            continue;
        };
        let art = entry.image.get_or_insert_with(|| cover.to_owned());
        track.cover_url.get_or_insert_with(|| art.clone());
        track.art_url.get_or_insert_with(|| art.clone());
        track.art_small_url.get_or_insert_with(|| art.clone());
    }
}

/// Artist pages include recommendation carousels. They are not the artist's discography.
pub fn parse_artist(value: &Value) -> Result<Results> {
    fn prune(value: &mut Value) {
        match value {
            Value::Object(map) => {
                if let Some(shelf) = map.get("musicCarouselShelfRenderer") {
                    let heading =
                        text(&shelf["header"]["musicCarouselShelfBasicHeaderRenderer"]["title"])
                            .to_lowercase();
                    if [
                        "fans might also like",
                        "similar artists",
                        "related",
                        "recommended",
                    ]
                    .iter()
                    .any(|s| heading.contains(s))
                    {
                        map.remove("musicCarouselShelfRenderer");
                    }
                }
                for child in map.values_mut() {
                    prune(child);
                }
            }
            Value::Array(items) => items.iter_mut().for_each(prune),
            _ => {}
        }
    }
    let mut page = value.clone();
    prune(&mut page);
    let mut result = parse_rows(&page, Filter::All, true, false, 100)?;
    result
        .entries
        .retain(|entry| matches!(entry.kind, Kind::Song | Kind::Album));
    if let Some(header) = find(value, "musicImmersiveHeaderRenderer")
        .or_else(|| find(value, "musicVisualHeaderRenderer"))
        .or_else(|| find(value, "musicResponsiveHeaderRenderer"))
    {
        let title = text(&header["title"]);
        if !title.is_empty() {
            result.profile = Some(Profile {
                title: title.chars().take(500).collect(),
                subtitle: text(&header["subtitle"]).chars().take(500).collect(),
                description: text(&header["description"]).chars().take(1500).collect(),
                image: thumbnail(&header["thumbnail"]),
            });
        }
    }
    Ok(result)
}
/// Explicit account imports preserve user-added recordings and duplicate rows.
/// Public search and browse retain the catalogue-only policy.
pub fn parse_library_browse(value: &Value) -> Result<Results> {
    parse_rows(value, Filter::All, false, true, 20_000)
}
fn parse_rows(
    value: &Value,
    filter: Filter,
    deduplicate: bool,
    library: bool,
    limit: usize,
) -> Result<Results> {
    ensure!(
        value.get("contents").is_some()
            || value.get("continuationContents").is_some()
            || value.get("onResponseReceivedActions").is_some(),
        "Search returned an unsupported page. Try again later."
    );
    let mut result = Results::default();
    let mut seen = HashSet::new();
    fn walk(
        value: &Value,
        filter: Filter,
        result: &mut Results,
        seen: &mut HashSet<String>,
        depth: usize,
        deduplicate: bool,
        artist: Option<&str>,
        library: bool,
        limit: usize,
    ) {
        if depth > 60 {
            return;
        }
        if let Some(map) = value.as_object() {
            for (key, v) in map {
                let mut card_artist = None;
                if matches!(
                    key.as_str(),
                    "musicResponsiveListItemRenderer"
                        | "musicTwoRowItemRenderer"
                        | "musicCardShelfRenderer"
                ) && let Some(mut entry) = row(v, filter, library)
                {
                    if key == "musicCardShelfRenderer" && entry.kind == Kind::Artist {
                        card_artist = Some(entry.title.clone());
                    }
                    if let Some(track) = &mut entry.track
                        && track.artists.is_empty()
                        && let Some(artist) = artist
                    {
                        track.artists.push(ArtistRef {
                            name: artist.into(),
                            ..Default::default()
                        });
                    }
                    if (!deduplicate || seen.insert(entry.id.clone()))
                        && result.entries.len() < limit
                    {
                        result.entries.push(entry);
                    }
                }
                if key == "nextContinuationData" {
                    result.continuation = v["continuation"]
                        .as_str()
                        .filter(|s| s.len() <= 16384)
                        .map(str::to_owned);
                }
                if key == "continuationCommand" && result.continuation.is_none() {
                    result.continuation = v["token"]
                        .as_str()
                        .filter(|s| s.len() <= 16384)
                        .map(str::to_owned);
                }
                walk(
                    v,
                    filter,
                    result,
                    seen,
                    depth + 1,
                    deduplicate,
                    card_artist.as_deref().or(artist),
                    library,
                    limit,
                );
            }
        } else if let Some(list) = value.as_array() {
            for v in list {
                walk(
                    v,
                    filter,
                    result,
                    seen,
                    depth + 1,
                    deduplicate,
                    artist,
                    library,
                    limit,
                );
            }
        }
    }
    walk(
        value,
        filter,
        &mut result,
        &mut seen,
        0,
        deduplicate,
        None,
        library,
        limit,
    );
    // Bring catalogue songs ahead of release and artist shelves.
    // Preserve the service's top result and every browse page's exact order.
    if deduplicate && filter == Filter::All && result.entries.len() > 1 {
        let first = result.entries.remove(0);
        result.entries.sort_by_key(|e| match e.kind {
            Kind::Song => 0,
            _ => 1,
        });
        result.entries.insert(0, first);
    }
    Ok(result)
}

/// An uploaded video keeps its exact identity. Only a confident music match
/// may supply its album art; duration does not alter playback or lyric timing.
pub fn artwork_reference(track: &LocalTrack) -> (String, String) {
    let mut title = crate::audio_match::clean_title(&track.title);
    let mut artist = track
        .artists
        .first()
        .map(|a| a.name.clone())
        .unwrap_or_default();
    if let Some((left, right)) = title.split_once(" - ") {
        if crate::audio_match::normalized(right) == crate::audio_match::normalized(&artist) {
            title = left.into();
        } else if left.len() <= 100 && !right.to_lowercase().contains("remaster") {
            artist = left.into();
            title = right.into();
        }
    }
    for suffix in [
        " (music video)",
        " [music video]",
        " (video)",
        " [video]",
        " (hd)",
        " (4k)",
        " (audio)",
        " [audio]",
        " (lyrics)",
        " [lyrics]",
        " (lyric video)",
        " (visualizer)",
    ] {
        if title.to_ascii_lowercase().ends_with(suffix) {
            title.truncate(title.len() - suffix.len());
        }
    }
    (artist.trim().into(), title.trim().into())
}
pub fn matching_artwork(track: &LocalTrack, results: &Results) -> Option<String> {
    let (artist, title) = artwork_reference(track);
    let norm = crate::audio_match::normalized;
    if artist.is_empty() || title.is_empty() {
        return None;
    }
    results
        .entries
        .iter()
        .filter(|e| e.kind == Kind::Song)
        .find_map(|entry| {
            let found = entry.track.as_ref()?;
            (norm(&crate::audio_match::clean_title(&found.title)) == norm(&title)
                && (found
                    .artists
                    .iter()
                    .any(|a| norm(&a.name).replace(' ', "") == norm(&artist).replace(' ', ""))
                    || norm(&found.artist_names()).replace(' ', "")
                        == norm(&artist).replace(' ', ""))
                && crate::audio_match::compatible_version(&title, &found.title)
                && (track.duration_ms == 0
                    || found.duration_ms == 0
                    || track.duration_ms.abs_diff(found.duration_ms) <= 30000))
                .then(|| entry.image.clone())
                .flatten()
        })
}

fn lyrics_browse_id(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => {
            if let Some(tab) = map.get("tabRenderer") {
                if tab["unselectable"] == true {
                    return None;
                }
                if let Some(id) = tab
                    .pointer("/endpoint/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                    .filter(|s| s.starts_with("MPLY") && s.len() < 256)
                {
                    return Some(id.into());
                }
            }
            map.values().find_map(lyrics_browse_id)
        }
        Value::Array(rows) => rows.iter().find_map(lyrics_browse_id),
        _ => None,
    }
}
pub fn parse_music_lyrics(value: &Value) -> Option<crate::lyrics::Lyrics> {
    let shelf = find(value, "musicDescriptionShelfRenderer")?;
    let content = text(&shelf["description"]);
    let lines: Vec<_> = content
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(2000)
        .map(|s| crate::lyrics::Line {
            at_ms: None,
            text: s.to_owned(),
        })
        .collect();
    (!lines.is_empty()).then_some(crate::lyrics::Lyrics {
        lines,
        synced: false,
        instrumental: false,
    })
}

#[cfg(test)]
mod album_metadata_tests {
    use super::*;

    #[test]
    fn album_import_preserves_tracks_beyond_search_limit() {
        let songs: Vec<_> = (0..125)
            .map(|i| {
                json!({"musicResponsiveListItemRenderer":{
                    "playlistItemData":{"videoId":format!("{i:011}")},
                    "title":{"simpleText":"Song"},
                    "subtitle":{"simpleText":"4:09"}
                }})
            })
            .collect();
        let page = json!({"contents":songs});
        let album = parse_album_browse(&page).unwrap();
        assert_eq!(album.entries.len(), 125);
        assert_eq!(
            album.entries[124].track.as_ref().unwrap().uri,
            "vibefy:youtube:00000000124"
        );
    }

    #[test]
    fn album_header_supplies_missing_track_metadata_without_replacing_credits() {
        let song = |id: &str, artist: Option<&str>| {
            json!({"musicResponsiveListItemRenderer":{
                "playlistItemData":{"videoId":id},
                "title":{"simpleText":"Song"},
                "subtitle":{"simpleText":artist.unwrap_or("4:09")}
            }})
        };
        let page = json!({
            "header":{"musicResponsiveHeaderRenderer":{
                "title":{"simpleText":"Older Album"},
                "straplineTextOne":{"runs":[{"text":"Album Artist","navigationEndpoint":{
                    "browseEndpoint":{"browseId":"UCAlbumArtist"}
                }}]},
                "thumbnail":{"musicThumbnailRenderer":{"thumbnail":{"thumbnails":[
                    {"url":"https://lh3.googleusercontent.com/cover=w120-h120","width":120,"height":120}
                ]}}}
            }},
            "contents":[song("abcdefghijk", None), song("lmnopqrstuv", Some("Guest Artist"))]
        });
        let result = parse_album_browse(&page).unwrap();
        let profile = result.profile.unwrap();
        assert_eq!(profile.title, "Older Album");
        assert_eq!(profile.subtitle, "Album Artist");
        assert_eq!(
            profile.image.as_deref(),
            Some("https://lh3.googleusercontent.com/cover=w600-h600-l90-rj")
        );
        let first = result.entries[0].track.as_ref().unwrap();
        assert_eq!(first.artist_names(), "Album Artist");
        assert_eq!(first.artists[0].id.as_deref(), Some("UCAlbumArtist"));
        assert_eq!(first.album_name, "Older Album");
        assert_eq!(first.cover_url, profile.image);
        assert_eq!(first.uri, "vibefy:youtube:abcdefghijk");
        let guest = result.entries[1].track.as_ref().unwrap();
        assert_eq!(guest.artist_names(), "Guest Artist");
        assert_eq!(guest.cover_url, profile.image);
    }
}
