//! YouTube Music sessions: dedicated first-party window and legacy connections.
//! Protocol reference: sigma67/ytmusicapi (see CREDITS.md); no Python runtime.
use crate::{addons::Collection, music_accounts::LibraryPlaylist, settings::ProxyConfig};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::{collections::HashSet, path::Path, time::Duration};

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("YouTube Music is limiting requests; sync will retry later")]
    RateLimited(u64),
    #[error("Cannot connect to YouTube Music; nothing was sent")]
    NotSent,
    #[error("YouTube Music rejected the request (HTTP {0}); reconnect or check permissions")]
    Rejected(u16),
    #[error("YouTube Music did not confirm the change; verify the playlist before retrying")]
    Unconfirmed,
    #[error("The YouTube copy is no longer available. Click Save to YouTube to create it again.")]
    PlaylistMissing,
}

const ORIGIN: &str = "https://music.youtube.com";
const MAX_SESSION: usize = 64 * 1024;

pub fn pending_playlist_additions(current: &[(String, String)], desired: &[String]) -> Vec<String> {
    let present: HashSet<_> = current.iter().map(|(video, _)| video).collect();
    let mut unique = HashSet::new();
    desired
        .iter()
        .filter(|video| !present.contains(video) && unique.insert(*video))
        .cloned()
        .collect()
}

/// Music may display an audio counterpart while the playlist still stores the
/// requested video. Trust only an explicit same-row like target as that alias.
pub fn playlist_row_video<'a>(row: &'a Value, desired: &HashSet<&str>) -> Option<&'a str> {
    let video = row.pointer("/playlistItemData/videoId")?.as_str()?;
    if desired.contains(video) {
        return Some(video);
    }
    if let Some(buttons) = row
        .pointer("/menu/menuRenderer/topLevelButtons")
        .and_then(Value::as_array)
    {
        for button in buttons {
            if let Some(original) = button
                .pointer("/likeButtonRenderer/target/videoId")
                .and_then(Value::as_str)
            {
                if crate::addons::valid_video_id(original) && desired.contains(original) {
                    return Some(original);
                }
            }
        }
    }
    Some(video)
}

fn find_section<'a>(value: &'a Value, key: &str, depth: usize) -> Option<&'a Value> {
    if depth > 60 {
        return None;
    }
    if let Some(section) = value.get(key) {
        return Some(section);
    }
    match value {
        Value::Object(map) => map.values().find_map(|v| find_section(v, key, depth + 1)),
        Value::Array(list) => list.iter().find_map(|v| find_section(v, key, depth + 1)),
        _ => None,
    }
}

/// A deleted browse ID can return HTTP 200 with response context only.
/// Other unsupported pages must not be mistaken for a deleted playlist.
pub fn missing_playlist_response(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("responseContext").is_some_and(Value::is_object)
            && object.keys().all(|key| {
                matches!(
                    key.as_str(),
                    "responseContext" | "trackingParams" | "microformat"
                )
            })
    })
}

fn playlist_section(value: &Value) -> Result<&Value> {
    // A page also contains related playlists and suggested songs. Import only
    // the actual playlist shelf (or its append continuation), never those extras.
    let section = value
        .pointer("/continuationContents/musicPlaylistShelfContinuation")
        .or_else(|| {
            value.pointer(
                "/onResponseReceivedActions/0/appendContinuationItemsAction/continuationItems",
            )
        })
        .or_else(|| find_section(value, "musicPlaylistShelfRenderer", 0))
        .ok_or_else(|| anyhow::anyhow!("YouTube Music returned an unsupported playlist page"))?;
    Ok(section)
}
pub fn parse_playlist_page(value: &Value) -> Result<crate::music::Results> {
    crate::music::parse_library_browse(&json!({"contents":playlist_section(value)?}))
}
pub fn playlist_details(value: &Value) -> (bool, String) {
    let Some(header) = find_section(value, "musicEditablePlaylistDetailHeaderRenderer", 0) else {
        return (false, String::new());
    };
    let editor = header
        .pointer("/editHeader/musicPlaylistEditHeaderRenderer")
        .or_else(|| find_section(header, "musicPlaylistEditHeaderRenderer", 0));
    // Existing private copies stay private; newly created copies are unlisted.
    let allowed_visibility = matches!(
        editor.and_then(|v| v["privacy"].as_str()),
        Some("PRIVATE" | "UNLISTED")
    );
    let description = editor
        .and_then(|v| v.pointer("/description/runs"))
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter_map(|r| r["text"].as_str())
                .collect::<String>()
        })
        .or_else(|| {
            find_section(header, "musicDescriptionShelfRenderer", 0)
                .and_then(|v| v.pointer("/description/runs"))
                .and_then(Value::as_array)
                .map(|runs| {
                    runs.iter()
                        .filter_map(|r| r["text"].as_str())
                        .collect::<String>()
                })
        })
        .unwrap_or_default();
    (allowed_visibility, description)
}
pub fn retry_after(value: Option<&str>, now: u64) -> u64 {
    value
        .and_then(|value| {
            value.parse::<u64>().ok().or_else(|| {
                jiff::fmt::rfc2822::parse(value)
                    .ok()
                    .map(|date| date.timestamp().as_second().max(0) as u64)
                    .map(|date| date.saturating_sub(now))
            })
        })
        .unwrap_or(60)
        .max(1)
}
pub fn unlisted_playlist_body(title: &str, marker: &str) -> Result<Value> {
    let title: String = title
        .chars()
        .filter(|c| !matches!(c, '<' | '>'))
        .take(150)
        .collect();
    ensure!(
        !title.trim().is_empty() && marker.len() <= 1000,
        "The playlist needs a valid title and marker"
    );
    Ok(json!({"title":title,"description":marker,"privacyStatus":"UNLISTED"}))
}
pub fn append_confirmed(value: &Value, expected: &[String]) -> bool {
    if value["status"].as_str() != Some("STATUS_SUCCEEDED") {
        return false;
    }
    let Some(results) = value["playlistEditResults"].as_array() else {
        return false;
    };
    let ids: Vec<_> = results
        .iter()
        .filter_map(|r| {
            r.pointer("/playlistEditVideoAddedResultData/videoId")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect();
    ids.len() == expected.len()
        && crate::playlist_tools::counts(ids)
            == crate::playlist_tools::counts(expected.iter().cloned())
}

pub fn parse_saved_playlists_page(value: &Value) -> Result<crate::music::Results> {
    let section = value
        .pointer("/continuationContents/gridContinuation")
        .or_else(|| {
            value.pointer(
                "/onResponseReceivedActions/0/appendContinuationItemsAction/continuationItems",
            )
        })
        .or_else(|| find_section(value, "gridRenderer", 0))
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Cannot open the signed-in Music playlist library; reconnect the session"
            )
        })?;
    let mut results = crate::music::parse_library_browse(&json!({"contents": section}))?;
    results
        .entries
        .retain(|e| !crate::music_accounts::excluded_youtube_playlist(&e.id));
    Ok(results)
}

// Deliberately no Debug: these fields authorize a browser session.
#[derive(Serialize, Deserialize)]
pub struct Session {
    #[serde(default)]
    cookie: String,
    #[serde(default)]
    account: String,
    page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    google: Option<crate::google_youtube::Session>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    browser: Option<crate::youtube_browser::Profile>,
    #[serde(skip)]
    browser_proxy: ProxyConfig,
}
impl Session {
    pub fn bind(&mut self, config: &Path, proxy: &ProxyConfig) -> Result<()> {
        if let Some(profile) = &mut self.browser {
            profile.bind(config)?;
        }
        self.browser_proxy = proxy.clone();
        Ok(())
    }
    pub async fn connect_browser(config: &Path, proxy: &ProxyConfig) -> Result<Self> {
        let connection = crate::youtube_browser::connect(config, proxy).await?;
        Ok(Self {
            cookie: String::new(),
            account: connection.account,
            page: connection.page,
            google: None,
            browser: Some(connection.profile),
            browser_proxy: proxy.clone(),
        })
    }
    pub async fn disconnect_browser(&self) -> Result<()> {
        if let Some(profile) = &self.browser {
            crate::youtube_browser::forget(profile).await?;
        }
        Ok(())
    }
    pub async fn connect_google(proxy: &ProxyConfig) -> Result<Self> {
        Ok(Self {
            cookie: String::new(),
            account: String::new(),
            page: None,
            google: Some(crate::google_youtube::Session::connect(proxy).await?),
            browser: None,
            browser_proxy: proxy.clone(),
        })
    }
    pub async fn connect_hosted_google(proxy: &ProxyConfig, account: Option<&str>) -> Result<Self> {
        let google = crate::google_youtube::Session::connect_hosted(proxy, account).await?;
        Ok(Self {
            cookie: String::new(),
            account: account.unwrap_or_default().to_owned(),
            page: None,
            google: Some(google),
            browser: None,
            browser_proxy: proxy.clone(),
        })
    }

    pub(crate) fn stats_google_ready(&self) -> bool {
        self.google
            .as_ref()
            .is_some_and(crate::google_youtube::Session::stats_google_ready)
    }

    pub(crate) async fn stats_token(&self, proxy: &ProxyConfig) -> Result<Option<(&str, String)>> {
        match &self.google {
            Some(google) => google.stats_token(proxy).await,
            None => Ok(None),
        }
    }
    pub fn append_batch_size(&self) -> usize {
        // Individual writes preserve ordering if YouTube partially accepts a
        // request. Confirmed replies avoid extra reads between songs.
        1
    }
    pub async fn display_name(&self, proxy: &ProxyConfig) -> Result<String> {
        if let Some(google) = &self.google {
            return Ok(google.identity(proxy).await?.1);
        }
        if self.browser.is_some() {
            return Ok(self.identity(proxy).await?.1);
        }
        Ok("YouTube Music".into())
    }
    /// Accept ytmusicapi browser.json or request headers copied from DevTools.
    /// Ignore Authorization, Host, URL and other caller-controlled destinations.
    pub fn parse(input: &str) -> Result<Self> {
        ensure!(
            input.len() <= MAX_SESSION,
            "The session import is too large"
        );
        let mut headers = std::collections::HashMap::new();
        if input.trim_start().starts_with('{') {
            let value: Value = serde_json::from_str(input)
                .map_err(|_| anyhow::anyhow!("Invalid browser session JSON"))?;
            for (key, value) in value
                .as_object()
                .ok_or_else(|| anyhow::anyhow!("Expected a browser header object"))?
            {
                if let Some(value) = value.as_str() {
                    headers.insert(key.to_ascii_lowercase(), value.trim().to_owned());
                }
            }
        } else {
            let mut lines = input.lines();
            while let Some(line) = lines.next() {
                let line = line.trim();
                if line.is_empty() || line.starts_with(':') {
                    continue;
                }
                if let Some((key, value)) = line.split_once(':') {
                    headers.insert(key.to_ascii_lowercase(), value.trim().to_owned());
                } else if let Some(value) = lines.next() {
                    // Chromium's two-line header display.
                    headers.insert(line.to_ascii_lowercase(), value.trim().to_owned());
                }
            }
        }
        for key in ["origin", "x-origin"] {
            ensure!(
                headers.get(key).is_none_or(|value| value == ORIGIN),
                "Copy headers from music.youtube.com only"
            );
        }
        let cookie = headers.remove("cookie").ok_or_else(|| {
            anyhow::anyhow!("Missing Cookie header; copy a signed-in YouTube Music request")
        })?;
        ensure!(
            !cookie.is_empty() && cookie.is_ascii() && !cookie.bytes().any(|b| b < 32 || b == 127),
            "Invalid session cookie header"
        );
        let account = headers
            .remove("x-goog-authuser")
            .unwrap_or_else(|| "0".into());
        ensure!(
            !account.is_empty()
                && account.len() <= 3
                && account.bytes().all(|b| b.is_ascii_digit()),
            "Invalid Music account selector"
        );
        let page = headers.remove("x-goog-pageid");
        ensure!(
            page.as_ref().is_none_or(|s| !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')),
            "Invalid Music channel selector"
        );
        let session = Self {
            cookie,
            account,
            page,
            google: None,
            browser: None,
            browser_proxy: ProxyConfig::default(),
        };
        session.sapisid()?;
        Ok(session)
    }
    fn sapisid(&self) -> Result<&str> {
        ["__Secure-3PAPISID", "SAPISID"]
            .iter()
            .find_map(|name| {
                self.cookie
                    .split(';')
                    .filter_map(|c| c.trim().split_once('='))
                    .find_map(|(key, value)| (key == *name && !value.is_empty()).then_some(value))
            })
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "The Music session has no signing cookie. Sign in and copy a new request."
                )
            })
    }
    pub fn authorization_at(&self, timestamp: u64) -> Result<String> {
        let hash = Sha1::digest(format!("{timestamp} {} {ORIGIN}", self.sapisid()?).as_bytes());
        Ok(format!("SAPISIDHASH {timestamp}_{hash:x}"))
    }
    pub async fn read(path: &Path) -> Result<Self> {
        use tokio::io::AsyncReadExt;
        let file = tokio::fs::File::open(path)
            .await
            .map_err(|_| anyhow::anyhow!("Cannot open the selected session file"))?;
        let mut bytes = Vec::new();
        file.take((MAX_SESSION + 1) as u64)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| anyhow::anyhow!("Cannot read the selected session file"))?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| anyhow::anyhow!("Select a UTF-8 browser header file"))?;
        Self::parse(text)
    }
    async fn request(
        &self,
        client: &reqwest::Client,
        continuation: Option<&str>,
        id: &str,
    ) -> Result<Value> {
        let mut body = json!({"browseId":id});
        let query = if let Some(token) = continuation {
            ensure!(token.len() <= 16384, "Invalid library continuation");
            if id.starts_with("VL") {
                body = json!({"continuation":token});
                None
            } else {
                Some(token)
            }
        } else {
            None
        };
        self.post(client, "browse", body, query).await
    }
    async fn post(
        &self,
        client: &reqwest::Client,
        endpoint: &str,
        mut body: Value,
        continuation: Option<&str>,
    ) -> Result<Value> {
        ensure!(
            matches!(
                endpoint,
                "browse" | "account/account_menu" | "playlist/create" | "browse/edit_playlist"
            ),
            "Unsupported Music operation"
        );
        let date = jiff::Timestamp::now()
            .to_zoned(jiff::tz::TimeZone::UTC)
            .strftime("%Y%m%d")
            .to_string();
        let version = format!("1.{date}.01.00");
        body["context"] = json!({"client":{"clientName":"WEB_REMIX","clientVersion":version,"hl":"en"},"user":{}});
        if let Some(page) = &self.page {
            body["context"]["user"]["onBehalfOfUser"] = page.clone().into();
        }
        if let Some(profile) = &self.browser {
            let response = crate::youtube_browser::post(
                profile,
                &self.browser_proxy,
                endpoint,
                &self.account,
                body,
                continuation,
            )
            .await
            .map_err(|error| {
                if matches!(endpoint, "playlist/create" | "browse/edit_playlist") {
                    error.context(Failure::Unconfirmed)
                } else {
                    error
                }
            })?;
            if response.status == 429 {
                return Err(Failure::RateLimited(retry_after(
                    response.retry_after.as_deref(),
                    crate::playlist_tools::now(),
                ))
                .into());
            }
            if (400..500).contains(&response.status) {
                return Err(Failure::Rejected(response.status).into());
            }
            ensure!((200..300).contains(&response.status), Failure::Unconfirmed);
            ensure!(
                response
                    .body
                    .pointer("/responseContext/mainAppWebResponseContext/loggedOut")
                    != Some(&Value::Bool(true)),
                "Reconnect YouTube to restore your session"
            );
            ensure!(
                response.body.get("error").is_none(),
                "YouTube could not complete this operation"
            );
            return Ok(response.body);
        }
        let sensitive = |value: &str| -> Result<reqwest::header::HeaderValue> {
            let mut header = reqwest::header::HeaderValue::from_str(value)
                .map_err(|_| anyhow::anyhow!("Invalid Music session header"))?;
            header.set_sensitive(true);
            Ok(header)
        };
        let mut request = client
            .post(format!("https://music.youtube.com/youtubei/v1/{endpoint}"))
            .query(&[("alt", "json")])
            .header("Origin", ORIGIN)
            .header("X-Origin", ORIGIN)
            .header("X-Youtube-Client-Name", "67")
            .header("X-Youtube-Client-Version", version)
            .header("X-Goog-AuthUser", &self.account)
            .header("Cookie", sensitive(&self.cookie)?)
            .header(
                "Authorization",
                sensitive(
                    &self.authorization_at(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)?
                            .as_secs(),
                    )?,
                )?,
            )
            .timeout(Duration::from_secs(20));
        if let Some(token) = continuation {
            request = request.query(&[("continuation", token), ("ctoken", token)]);
        }
        if let Some(page) = &self.page {
            request = request.header("X-Goog-PageId", page);
        }
        let response = request.json(&body).send().await.map_err(|error| {
            if error.is_connect() {
                Failure::NotSent
            } else {
                Failure::Unconfirmed
            }
        })?;
        let status = response.status();
        if status.as_u16() == 429 {
            let seconds = retry_after(
                response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok()),
                crate::playlist_tools::now(),
            );
            return Err(Failure::RateLimited(seconds).into());
        }
        if status.is_client_error() {
            return Err(Failure::Rejected(status.as_u16()).into());
        }
        ensure!(status.is_success(), Failure::Unconfirmed);
        let value = crate::music_accounts::json(response).await?;
        ensure!(
            value.pointer("/responseContext/mainAppWebResponseContext/loggedOut")
                != Some(&Value::Bool(true)),
            "YouTube Music is signed out; import a new session"
        );
        ensure!(
            value.get("error").is_none(),
            "YouTube Music could not open this library"
        );
        Ok(value)
    }
    fn client(proxy: &ProxyConfig) -> Result<reqwest::Client> {
        // Cookie is a custom header: never allow redirects to carry it elsewhere.
        crate::http::build_collection_client(proxy).map_err(anyhow::Error::msg)
    }
    pub async fn identity(&self, proxy: &ProxyConfig) -> Result<(String, String)> {
        if let Some(google) = &self.google {
            let (channel, name) = google.identity(proxy).await?;
            return Ok((
                if self.account.is_empty() {
                    channel
                } else {
                    self.account.clone()
                },
                name,
            ));
        }
        let value = self
            .post(
                &Self::client(proxy)?,
                "account/account_menu",
                json!({}),
                None,
            )
            .await?;
        let account = value.pointer("/actions/0/openPopupAction/popup/multiPageMenuRenderer/header/activeAccountHeaderRenderer")
            .ok_or_else(|| anyhow::anyhow!("Music is signed out; reconnect the browser session"))?;
        let name = account
            .pointer("/accountName/runs/0/text")
            .and_then(Value::as_str)
            .unwrap_or("YouTube Music")
            .to_owned();
        let handle = account.pointer("/channelHandle/runs/0/text").and_then(Value::as_str)
            .filter(|s| s.starts_with('@') && s.len() <= 150)
            .ok_or_else(|| anyhow::anyhow!("Open YouTube Music and create/select your channel before enabling playlist sync"))?;
        Ok((
            format!(
                "{}:{}",
                handle.to_lowercase(),
                self.page.as_deref().unwrap_or("")
            ),
            name,
        ))
    }
    pub async fn details(&self, proxy: &ProxyConfig, id: &str) -> Result<(bool, String)> {
        if let Some(google) = &self.google {
            return google.details(proxy, id).await;
        }
        ensure!(valid_playlist_id(id), "Invalid Music playlist identity");
        let value = self
            .request(&Self::client(proxy)?, None, &format!("VL{id}"))
            .await?;
        ensure!(!missing_playlist_response(&value), Failure::PlaylistMissing);
        Ok(playlist_details(&value))
    }
    pub async fn create_unlisted(
        &self,
        proxy: &ProxyConfig,
        title: &str,
        marker: &str,
    ) -> Result<String> {
        if let Some(google) = &self.google {
            return google.create_unlisted(proxy, title, marker).await;
        }
        let value = self
            .post(
                &Self::client(proxy)?,
                "playlist/create",
                unlisted_playlist_body(title, marker)?,
                None,
            )
            .await?;
        value["playlistId"]
            .as_str()
            .filter(|id| valid_playlist_id(id))
            .map(str::to_owned)
            .ok_or_else(|| Failure::Unconfirmed.into())
    }
    /// A user-confirmed deletion. The editable header protects saved playlists
    /// owned by somebody else. The server authorizes the write again.
    pub async fn delete(&self, proxy: &ProxyConfig, id: &str) -> Result<()> {
        ensure!(
            valid_playlist_id(id) && id.starts_with("PL"),
            "Only ordinary owned YouTube playlists can be deleted"
        );
        if let Some(google) = &self.google {
            return google.delete(proxy, id).await;
        }
        let value = match self
            .request(&Self::client(proxy)?, None, &format!("VL{id}"))
            .await
        {
            Ok(value) => value,
            Err(error)
                if matches!(
                    error.downcast_ref::<Failure>(),
                    Some(Failure::Rejected(404))
                ) =>
            {
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        ensure!(
            find_section(&value, "musicEditablePlaylistDetailHeaderRenderer", 0).is_some(),
            "Only the owner can delete this YouTube playlist"
        );
        let response = self
            .post(
                &Self::client(proxy)?,
                "playlist/delete",
                json!({"playlistId": id}),
                None,
            )
            .await?;
        ensure!(
            response["status"].as_str() == Some("STATUS_SUCCEEDED"),
            Failure::Unconfirmed
        );
        Ok(())
    }
    pub async fn rename(&self, proxy: &ProxyConfig, id: &str, title: &str) -> Result<()> {
        ensure!(
            self.google.is_none(),
            "Reconnect YouTube using Connect YouTube before renaming playlists"
        );
        ensure!(
            valid_playlist_id(id) && crate::playlist_tools::valid_title(title),
            "Invalid playlist name"
        );
        let value = self.post(&Self::client(proxy)?, "browse/edit_playlist",
            json!({"playlistId": id, "actions": [{"action": "ACTION_SET_PLAYLIST_NAME", "playlistName": title}]}), None).await?;
        ensure!(
            value["status"].as_str() == Some("STATUS_SUCCEEDED"),
            Failure::Unconfirmed
        );
        Ok(())
    }
    pub async fn move_video(
        &self,
        proxy: &ProxyConfig,
        playlist: &str,
        song: &str,
        anchor: &str,
        down: bool,
    ) -> Result<()> {
        self.google
            .as_ref()
            .context("Connect with Google to change the order on YouTube.")?
            .move_video(proxy, playlist, song, anchor, down)
            .await
    }

    pub async fn remove_video(
        &self,
        proxy: &ProxyConfig,
        playlist: &str,
        video: &str,
    ) -> Result<()> {
        ensure!(
            valid_playlist_id(playlist) && crate::addons::valid_video_id(video),
            "Invalid YouTube playlist item"
        );
        if let Some(google) = &self.google {
            return google.remove_video(proxy, playlist, video).await;
        }
        let rows = self
            .managed_rows(proxy, playlist, &[video.to_owned()])
            .await?;
        let actions: Vec<_> = rows.into_iter().filter(|(id, _)| id == video)
            .map(|(id,set)| json!({"action":"ACTION_REMOVE_VIDEO","removedVideoId":id,"setVideoId":set})).collect();
        let client = Self::client(proxy)?;
        for chunk in actions.chunks(50) {
            let response = self
                .post(
                    &client,
                    "browse/edit_playlist",
                    json!({"playlistId":playlist,"actions":chunk}),
                    None,
                )
                .await?;
            ensure!(
                response["status"].as_str() == Some("STATUS_SUCCEEDED"),
                Failure::Unconfirmed
            );
        }
        Ok(())
    }
    pub async fn append(&self, proxy: &ProxyConfig, id: &str, videos: &[String]) -> Result<bool> {
        if let Some(google) = &self.google {
            return google.append(proxy, id, videos).await;
        }
        ensure!(
            valid_playlist_id(id)
                && !videos.is_empty()
                && videos.len() <= 50
                && videos.iter().all(|id| crate::addons::valid_video_id(id)),
            "Invalid playlist addition"
        );
        // Do not bypass YouTube's duplicate check. DEDUPE_OPTION_SKIP means
        // skip that check, not skip an already-present video.
        let actions: Vec<_> = videos
            .iter()
            .map(|id| json!({"action":"ACTION_ADD_VIDEO","addedVideoId":id}))
            .collect();
        let value = self
            .post(
                &Self::client(proxy)?,
                "browse/edit_playlist",
                json!({"playlistId":id,"actions":actions}),
                None,
            )
            .await?;
        ensure!(
            value["status"].as_str() == Some("STATUS_SUCCEEDED"),
            Failure::Unconfirmed
        );
        Ok(append_confirmed(&value, videos))
    }
    pub async fn playlists(&self, proxy: &ProxyConfig) -> Result<Vec<LibraryPlaylist>> {
        if let Some(google) = &self.google {
            return google.playlists(proxy).await;
        }
        let client = Self::client(proxy)?;
        let mut playlists = Vec::new();
        let mut next = None;
        let mut pages = HashSet::new();
        let mut ids = HashSet::new();
        for _ in 0..200 {
            let value = self
                .request(&client, next.as_deref(), "FEmusic_liked_playlists")
                .await?;
            let parsed = parse_saved_playlists_page(&value)?;
            for entry in parsed.entries {
                if entry.kind == crate::music::Kind::Playlist
                    && entry.id.starts_with("VL")
                    && ids.insert(entry.id.clone())
                {
                    playlists.push(LibraryPlaylist {
                        id: entry.id,
                        title: entry.title,
                        image: entry.image,
                    });
                }
            }
            match parsed.continuation {
                Some(token) => {
                    ensure!(
                        pages.insert(token.clone()),
                        "Music returned a repeated library page; please retry"
                    );
                    next = Some(token);
                }
                None => return Ok(playlists),
            }
        }
        anyhow::bail!(
            "The Music library exceeded the supported page limit; no partial library was saved"
        )
    }
    /// Add missing songs only to a verified Vibefy-created copy.
    /// Every retry reads the current list first, including after an interrupted write.
    pub async fn sync_managed(
        &self,
        proxy: &ProxyConfig,
        id: &str,
        marker: &str,
        desired: &[String],
    ) -> Result<()> {
        ensure!(
            valid_playlist_id(id)
                && desired.len() <= 20_000
                && desired.iter().all(|v| crate::addons::valid_video_id(v)),
            "Invalid backup playlist"
        );
        let (private, description) = self.details(proxy, id).await?;
        ensure!(
            private && description.contains(marker),
            "This playlist is no longer a private or unlisted Vibefy backup"
        );
        let current = self.managed_rows(proxy, id, desired).await?;
        let additions = pending_playlist_additions(&current, desired);
        // Complete additions first. An interrupted save must never shrink a
        // previously usable playlist by deleting its tail before it can refill it.
        for batch in additions.chunks(self.append_batch_size()) {
            // A successful HTTP/status response can still apply only some
            // actions. Re-read before retrying, including after a timeout.
            let mut missing = batch.to_vec();
            for attempt in 0..3 {
                let sent = self.append(proxy, id, &missing).await;
                if matches!(sent, Ok(true)) {
                    break;
                }
                if matches!(
                    sent.as_ref()
                        .err()
                        .and_then(|e| e.downcast_ref::<Failure>()),
                    Some(Failure::RateLimited(_) | Failure::Rejected(_) | Failure::NotSent)
                ) {
                    sent?;
                }
                let mut rows = self.managed_rows(proxy, id, desired).await?;
                for delay in [1, 2] {
                    if batch
                        .iter()
                        .all(|v| rows.iter().any(|(found, _)| found == v))
                    {
                        break;
                    }
                    tokio::time::sleep(Duration::from_secs(delay)).await;
                    rows = self.managed_rows(proxy, id, desired).await?;
                }
                missing = pending_playlist_additions(&rows, batch);
                if missing.is_empty() {
                    break;
                }
                ensure!(attempt < 2, Failure::Unconfirmed);
            }
        }
        let result = self.managed_rows(proxy, id, desired).await?;
        // Copy updates are additions-only. Songs added on YouTube, their order
        // and existing occurrences remain untouched.
        let present: HashSet<_> = result.iter().map(|(video, _)| video.as_str()).collect();
        ensure!(
            desired.iter().all(|video| present.contains(video.as_str())),
            Failure::Unconfirmed
        );
        Ok(())
    }
    async fn managed_rows(
        &self,
        proxy: &ProxyConfig,
        id: &str,
        desired: &[String],
    ) -> Result<Vec<(String, String)>> {
        if let Some(google) = &self.google {
            return google.playlist_rows(proxy, id).await;
        }
        fn rows(
            value: &Value,
            result: &mut Vec<(String, String)>,
            desired: &HashSet<&str>,
            depth: usize,
        ) -> Result<()> {
            ensure!(depth <= 60, "Unsupported playlist response");
            if let Some(row) = value.get("musicResponsiveListItemRenderer") {
                let data = &row["playlistItemData"];
                if let Some(video) = playlist_row_video(row, desired) {
                    let set = data["playlistSetVideoId"].as_str().ok_or_else(|| {
                        anyhow::anyhow!("YouTube did not provide editable song identities")
                    })?;
                    ensure!(
                        crate::addons::valid_video_id(video)
                            && !set.is_empty()
                            && set.len() <= 1024,
                        "Invalid editable song identity"
                    );
                    result.push((video.into(), set.into()));
                }
                return Ok(());
            }
            match value {
                Value::Object(map) => {
                    for child in map.values() {
                        rows(child, result, desired, depth + 1)?;
                    }
                }
                Value::Array(list) => {
                    for child in list {
                        rows(child, result, desired, depth + 1)?;
                    }
                }
                _ => {}
            }
            Ok(())
        }
        let client = Self::client(proxy)?;
        let mut next = None;
        let mut seen = HashSet::new();
        let mut result = Vec::new();
        let desired: HashSet<_> = desired.iter().map(String::as_str).collect();
        for _ in 0..400 {
            let value = self
                .request(&client, next.as_deref(), &format!("VL{id}"))
                .await?;
            rows(playlist_section(&value)?, &mut result, &desired, 0)?;
            ensure!(result.len() <= 20_000, "Playlist exceeds 20,000 songs");
            match parse_playlist_page(&value)?.continuation {
                Some(token) => {
                    ensure!(seen.insert(token.clone()), "Repeated playlist page");
                    next = Some(token);
                }
                None => return Ok(result),
            }
        }
        anyhow::bail!("Playlist exceeded the page limit")
    }
    pub async fn import(
        &self,
        proxy: &ProxyConfig,
        playlist: &LibraryPlaylist,
    ) -> Result<Collection> {
        if let Some(google) = &self.google {
            return google.import(proxy, playlist).await;
        }
        ensure!(
            playlist.id.starts_with("VL")
                && playlist.id.len() <= 130
                && playlist
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "Invalid Music playlist identity"
        );
        let client = Self::client(proxy)?;
        let mut tracks = Vec::new();
        let mut title = playlist.title.clone();
        let mut next = None;
        let mut pages = HashSet::new();
        for _ in 0..400 {
            let value = self.request(&client, next.as_deref(), &playlist.id).await?;
            if next.is_none() {
                for key in ["musicResponsiveHeaderRenderer", "musicDetailHeaderRenderer"] {
                    if let Some(runs) = find_section(&value, key, 0)
                        .and_then(|v| v.pointer("/title/runs"))
                        .and_then(Value::as_array)
                    {
                        let text = runs
                            .iter()
                            .filter_map(|v| v["text"].as_str())
                            .collect::<String>();
                        if !text.trim().is_empty() {
                            title = text;
                            break;
                        }
                    }
                }
            }
            let parsed = parse_playlist_page(&value)?;
            tracks.extend(parsed.entries.into_iter().filter_map(|entry| entry.track));
            ensure!(
                tracks.len() <= 20_000,
                "This Music playlist exceeds 20,000 songs"
            );
            match parsed.continuation {
                Some(token) => {
                    ensure!(
                        pages.insert(token.clone()),
                        "Music returned a repeated playlist page; please retry"
                    );
                    next = Some(token);
                }
                None => {
                    return Ok(Collection {
                        title: title.clone(),
                        source: format!(
                            "https://www.youtube.com/playlist?list={}",
                            &playlist.id[2..]
                        ),
                        tracks,
                        image: playlist.image.clone(),
                        owner: Some("YouTube Music".into()),
                    });
                }
            }
        }
        anyhow::bail!(
            "The Music playlist exceeded the supported page limit; no partial playlist was saved"
        )
    }
}

pub fn valid_playlist_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
