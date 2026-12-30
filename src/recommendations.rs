use crate::{
    app::{App, NowPlaying},
    player::LocalTrack,
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(crate) struct State {
    scope: Option<String>,
    data: Value,
    current: Option<(u64, u64, Value)>,
    pending: VecDeque<Value>,
    request: Option<mpsc::Receiver<Option<Value>>>,
    retry: Option<Instant>,
    refresh: Option<Instant>,
    check_at: Option<Instant>,
    allowed_at: Option<Instant>,
    visible: bool,
    dirty: bool,
    pub(crate) playlists: Vec<crate::addons::Collection>,
    pub(crate) revision: u64,
    options: bool,
    warning: bool,
    confirm: bool,
}

fn entry(uri: &str, title: &str, artist: &str, album: &str, duration: u32) -> Option<Value> {
    let id = if let Some(id) = uri
        .strip_prefix("vibefy:youtube:")
        .filter(|id| crate::addons::valid_video_id(id))
    {
        id.to_string()
    } else if let Some(id) = uri
        .strip_prefix("spotify:track:")
        .filter(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        format!("spotify:{id}")
    } else {
        return None;
    };
    if title.is_empty() {
        return None;
    }
    Some(
        json!({"id":format!("{:032x}",rand::random::<u128>()),"song":id,
    "title":title.chars().take(300).collect::<String>(),"artist":artist.chars().take(300).collect::<String>(),
    "album":album.chars().take(300).collect::<String>(),"duration":duration/1000,"kind":"listen"}),
    )
}

impl State {
    fn active(&self) -> bool {
        self.scope.is_some()
            && self.data.is_object()
            && self.data["prefs"]["disabled"] != true
            && self.data["prefs"]["private"] != true
    }
    fn push(&mut self, e: Value) {
        let editable = self.request.is_none() || self.pending.len() > 1;
        if editable && let Some(last) = self.pending.back_mut().filter(|v| v["cmd"] == "events") {
            if let Some(batch) = last["events"].as_array_mut() {
                if let Some(old) = batch.iter_mut().find(|old| old["id"] == e["id"]) {
                    *old = e;
                    return;
                }
                if batch.len() < 10 {
                    batch.push(e);
                    return;
                }
            }
        }
        if self.pending.len() < 64 {
            self.pending.push_back(json!({"cmd":"events","events":[e]}));
        }
    }
    pub fn signal(&mut self, t: &LocalTrack, kind: &str, value: bool) {
        if !self.active() && kind != "hide" {
            return;
        }
        if let Some(mut e) = entry(
            &t.uri,
            &t.title,
            t.artists.first().map_or("", |a| &a.name),
            &t.album_name,
            t.duration_ms,
        ) {
            e["kind"] = json!(kind);
            e["value"] = json!(value);
            self.push(e);
        }
    }
    pub fn skip(&mut self) {
        if let Some((_, _, mut e)) = self.current.take() {
            e["skip"] = json!(true);
            self.push(e);
        }
    }
    pub fn note(
        &mut self,
        now: &NowPlaying,
        seq: u64,
        elapsed: u64,
        searched: bool,
        recording: Option<&str>,
    ) {
        if !self.active() {
            return;
        }
        if self.current.as_ref().is_none_or(|(s, _, e)| {
            *s != seq
                || !e["song"].as_str().is_some_and(|id| {
                    now.uri.strip_prefix("vibefy:youtube:") == Some(id)
                        || id
                            .strip_prefix("spotify:")
                            .is_some_and(|key| now.uri.strip_prefix("spotify:track:") == Some(key))
                })
        }) {
            if let Some((_, _, e)) = self.current.take() {
                self.push(e)
            }
            let Some(mut e) = entry(
                &now.uri,
                &now.title,
                now.artists.first().map_or("", |a| &a.name),
                &now.album_name,
                now.duration_ms,
            ) else {
                return;
            };
            e["search"] = json!(searched);
            self.current = Some((seq, 0, e));
        }
        let (_, ms, e) = self.current.as_mut().unwrap();
        if let Some(video) = recording.filter(|v| crate::addons::valid_video_id(v)) {
            e["recording"] = json!(video);
        }
        if e.get("image").is_none()
            && let Some(url) = now.art_url.iter().chain(&now.art_small).find(|u| {
                u.len() <= 384
                    && crate::addons::safe_art_url(u)
                    && !u.contains(['?', '#'])
                    && [
                        "https://lh3.googleusercontent.com/",
                        "https://i.scdn.co/image/",
                    ]
                    .iter()
                    .any(|prefix| u.starts_with(prefix))
            })
        {
            e["image"] = json!(url);
        }
        let before = *ms;
        *ms += elapsed;
        e["seconds"] = json!(*ms / 1000);
        e["position"] = json!(now.position_ms / 1000);
        if before / 60000 != *ms / 60000
            || (before < 30000 && *ms >= 30000)
            || (before < 5000 && *ms >= 5000)
        {
            let item = e.clone();
            self.push(item);
        }
    }
    fn schedule(&mut self, body: Value) {
        self.pending.push_back(body);
        self.retry = None;
    }
}

async fn send(config: &std::path::Path, scope: &str, body: &Value) -> anyhow::Result<Value> {
    let proxy = crate::settings::ProxyConfig::Off;
    let session = crate::music_accounts::youtube_session(config, &proxy).await?;
    let (_, token) = session
        .stats_token(&proxy)
        .await?
        .ok_or_else(|| anyhow::anyhow!("No session"))?;
    let (account, _) = session.identity(&proxy).await?;
    anyhow::ensure!(
        crate::listening_stats::fingerprint(&account) == scope,
        "Profile changed"
    );
    Ok(reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .post("https://vibefy-neon.vercel.app/api/for-you")
        .bearer_auth(token)
        .timeout(Duration::from_secs(40))
        .json(body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

pub(crate) fn tick(app: &mut App, focused: bool) {
    let home = focused && matches!(app.page(), crate::model::Page::Home);
    let ready = app.stats_profile_ready() && app.personal.stats_google_ready;
    let scope = app.personal.scope.as_ref().filter(|_| ready);
    let state = &mut app.personal.recommendations;
    if scope != state.scope.as_ref() {
        *state = State {
            scope: scope.cloned(),
            ..Default::default()
        };
    }
    let Some(scope) = scope else { return };
    let now = Instant::now();
    if home && !state.visible {
        state.dirty = true;
    }
    state.visible = home;
    if let Some(rx) = &state.request {
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => None,
        };
        state.request = None;
        if let Some(data) = result.filter(|v| v["limited"] != true) {
            let cmd = state.pending.pop_front().unwrap_or_default();
            let meaningful = cmd["events"].as_array().is_some_and(|events| {
                events.iter().any(|e| {
                    e["kind"] != "listen"
                        || e["skip"] == true
                        || e["seconds"].as_u64().unwrap_or_default() >= 30
                })
            });
            if cmd["cmd"] != "read" && (cmd["cmd"] != "events" || meaningful) {
                if let Some(sync) = &app.device_sync {
                    sync.notify_taste();
                }
                if meaningful {
                    state.dirty = true;
                }
            }
            if cmd["cmd"] != "events" {
                state.check_at = Some(now + Duration::from_secs(300));
                state.allowed_at = Some(
                    now + Duration::from_secs(
                        data["retryAfter"]
                            .as_u64()
                            .unwrap_or_default()
                            .clamp(60, 21600),
                    ),
                );
            }
            if data["retryAfter"].as_u64().unwrap_or_default() > 0 {
                state.refresh = state.refresh.max(state.allowed_at);
            }
            if cmd["cmd"] != "events" && data["unchanged"] != true {
                if data["prefs"]["disabled"] == true || data["prefs"]["private"] == true {
                    state.current = None;
                    state.pending.retain(|entry| entry["cmd"] != "events");
                }
                state.data = data;
                app.addons
                    .artwork_checked
                    .retain(|source| !source.starts_with(PREFIX));
                fill_library_art(&mut state.data, &state.playlists);
                fill_library_art(&mut state.data, &app.addons.collections);
                state.rebuild_playlists();
                let empty = state.data["mixes"].as_array().is_none_or(Vec::is_empty);
                let refresh = state.data["refreshAfter"]
                    .as_u64()
                    .unwrap_or(21600)
                    .clamp(1, 21600);
                state.refresh = Some(now + Duration::from_secs(if empty { 300 } else { refresh }))
                    .max(state.allowed_at);
            }
            state.warning = false;
        } else {
            // A failed automatic probe must not block listening events.
            if state
                .pending
                .front()
                .is_some_and(|entry| entry["known"].is_number())
            {
                state.pending.pop_front();
                state.allowed_at = Some(now + Duration::from_secs(300));
                state.dirty = true;
                return;
            }
            state.warning = true;
            state.retry = Some(now + Duration::from_secs(300));
            return;
        }
    }
    if !app.network_reachable || state.retry.is_some_and(|t| t > now) {
        return;
    }
    if state.pending.is_empty() && (state.refresh.is_none() || (home || state.dirty)) {
        let force = state.refresh.is_none_or(|due| due <= now);
        if force || state.allowed_at.is_none_or(|at| at <= now) {
            state.allowed_at = Some(now + Duration::from_secs(2));
            let hinted = app
                .device_sync
                .as_ref()
                .is_some_and(|s| s.take_taste_change());
            if force || hinted || state.dirty || state.check_at.is_none_or(|at| at <= now) {
                state.dirty = false;
                let mut read = json!({"cmd":"read"});
                if !force
                    && state.data["mixes"]
                        .as_array()
                        .is_some_and(|m| !m.is_empty())
                {
                    read["known"] = json!(state.data["revision"].as_u64().unwrap_or_default());
                }
                state.schedule(read);
            }
        }
    }
    let Some(body) = state.pending.front().cloned() else {
        return;
    };
    let scope = scope.clone();
    let config = app.dirs.config.clone();
    let (tx, rx) = mpsc::channel();
    state.request = Some(rx);
    std::thread::spawn(move || {
        let response = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .and_then(|rt| rt.block_on(send(&config, &scope, &body)).ok());
        let _ = tx.send(response);
    });
}

pub(crate) fn available(app: &App) -> bool {
    app.stats_profile_ready()
        && app.personal.stats_google_ready
        && app.personal.scope == app.personal.recommendations.scope
}

pub(crate) fn home(app: &mut App, ui: &mut egui::Ui) {
    let s = &mut app.personal.recommendations;
    ui.horizontal_wrapped(|ui| {
        if s.request.is_some() {
            ui.spinner();
        }
        if s.warning && ui.button("Offline · Retry").clicked() {
            s.retry = None;
        }
    });
    if s.data["prefs"]["disabled"] == true {
        ui.small("Recommendations paused");
        return;
    }
}

pub(crate) fn privacy(app: &mut App, ui: &mut egui::Ui) {
    let s = &mut app.personal.recommendations;
    if s.data.is_object() && ui.button("Recommendation privacy").clicked() {
        s.options = true;
    }
    if s.options {
        let mut open = true;
        egui::Window::new("Recommendation privacy")
            .open(&mut open)
            .vscroll(true)
            .show(ui.ctx(), |ui| {
                let mut private = s.data["prefs"]["private"] == true;
                let mut disabled = s.data["prefs"]["disabled"] == true;
                let changed = ui.checkbox(&mut private, "Private listening").changed()
                    | ui.checkbox(&mut disabled, "Disable recommendations")
                        .changed();
                if ui.button("Save preferences").clicked() || changed {
                    let prefs = json!({"private":private,"disabled":disabled});
                    s.current = None;
                    s.data["prefs"] = prefs.clone();
                    s.schedule(json!({"cmd":"prefs","prefs":prefs}));
                }
                if ui
                    .button(if s.confirm {
                        "Confirm reset of recommendation history"
                    } else {
                        "Reset profile"
                    })
                    .clicked()
                {
                    if s.confirm {
                        s.current = None;
                        s.schedule(json!({"cmd":"reset"}));
                    }
                    s.confirm = !s.confirm;
                }
                for item in s.data["recent"].as_array().cloned().unwrap_or_default() {
                    ui.horizontal(|ui| {
                        if ui.small_button("Exclude").clicked() {
                            if s.current.as_ref().is_some_and(|(_, _, e)| {
                                e["id"].as_str().map(|x| x.replace("-", ""))
                                    == item["id"].as_str().map(|x| x.replace("-", ""))
                            }) {
                                s.current = None;
                            }
                            s.schedule(json!({"cmd":"exclude","id":item["id"]}));
                        }
                        ui.label(item["title"].as_str().unwrap_or_default());
                    });
                }
            });
        s.options = open;
    }
}

pub(crate) fn paint_mix(ui: &egui::Ui, rect: egui::Rect, name: &str) {
    let seed = name
        .bytes()
        .fold(0usize, |h, c| (h * 31 + c as usize) % 360);
    let color = |h: usize, v: f32| {
        egui::Color32::from(egui::ecolor::Hsva::new(
            (h % 360) as f32 / 360.,
            0.78,
            v,
            1.,
        ))
    };
    let p = ui.painter_at(rect);
    let w = rect.width();
    p.rect_filled(rect, 6., color(seed + 75, 0.42));
    let center = rect.min + egui::vec2(w * 0.76, w * 0.22);
    for i in 0..14 {
        p.circle_stroke(
            center,
            w * (0.1 + i as f32 * 0.043),
            egui::Stroke::new(w * 0.022, color(seed + i * 3, 0.96)),
        );
    }
    let initials: String = name
        .split_whitespace()
        .filter_map(|s| s.chars().next())
        .take(3)
        .collect();
    p.text(
        rect.left_bottom() + egui::vec2(w * 0.06, -w * 0.04),
        egui::Align2::LEFT_BOTTOM,
        initials,
        egui::FontId::proportional(w * 0.32),
        egui::Color32::WHITE,
    );
}

fn fill_library_art(data: &mut Value, library: &[crate::addons::Collection]) {
    let Some(mixes) = data.get_mut("mixes").and_then(Value::as_array_mut) else {
        return;
    };
    let mut missing = std::collections::HashMap::<String, Vec<&mut Value>>::new();
    for mix in mixes {
        if let Some(tracks) = mix["tracks"].as_array_mut() {
            for track in tracks {
                if !track["image"]
                    .as_str()
                    .is_some_and(crate::addons::safe_art_url)
                    && let Some(id) = track["id"].as_str()
                {
                    missing.entry(id.to_owned()).or_default().push(track);
                }
            }
        }
    }
    let norm = crate::audio_match::normalized;
    let key = |artist: &str, title: &str| {
        let artist = artist
            .split(',')
            .next()
            .unwrap_or("")
            .trim()
            .trim_end_matches(" - Topic");
        (norm(artist), norm(title))
    };
    let mut by_name = std::collections::HashMap::new();
    for t in library.iter().flat_map(|list| &list.tracks) {
        if missing.is_empty() {
            break;
        }
        let Some(url) = [&t.cover_url, &t.art_url, &t.art_small_url]
            .into_iter()
            .flatten()
            .find(|url| crate::addons::safe_art_url(url) && crate::music::is_album_art(url))
        else {
            continue;
        };
        if let Some(artist) = t.artists.first() {
            let k = key(&artist.name, &t.title);
            if !k.0.is_empty() && !k.1.is_empty() {
                by_name.entry(k).or_insert((url, t.duration_ms));
            }
        }
        if let Some(id) = t.uri.strip_prefix("vibefy:youtube:")
            && let Some(rows) = missing.remove(id)
        {
            for row in rows {
                row["image"] = json!(url);
            }
        }
    }
    for row in missing.into_values().flatten() {
        let k = key(
            row["artist"].as_str().unwrap_or_default(),
            row["title"].as_str().unwrap_or_default(),
        );
        let duration = (row["duration"].as_f64().unwrap_or_default() * 1000.) as u32;
        if let Some((url, ms)) = by_name.get(&k)
            && (duration == 0 || *ms == 0 || duration.abs_diff(*ms) <= 10000)
        {
            row["image"] = json!(url);
        }
    }
}

pub(crate) const PREFIX: &str = "made-for-you:";

impl State {
    pub(crate) fn restore_art(&mut self, source: &str, uri: &str, image: &str) {
        if self.playlist(source).is_none() || !crate::music::is_album_art(image) {
            return;
        }
        let mut changed = false;
        for list in &mut self.playlists {
            for track in &mut list.tracks {
                if track.uri == uri
                    && !track
                        .cover_url
                        .as_deref()
                        .is_some_and(crate::music::is_album_art)
                {
                    track.cover_url = Some(image.into());
                    track.art_url = Some(image.into());
                    track.art_small_url = Some(image.into());
                    if list.image.is_none() {
                        list.image = Some(image.into());
                    }
                    changed = true;
                }
            }
        }
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    fn rebuild_playlists(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.playlists = self.data["mixes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|mix| {
                let title = mix["name"].as_str().unwrap_or_default().to_owned();
                let key = egui::Id::new((&self.scope, &title)).value();
                let tracks = mix["tracks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| {
                        serde_json::from_value::<crate::device_sync::Track>(v.clone())
                            .ok()?
                            .playback()
                    })
                    .collect();
                crate::addons::Collection {
                    title,
                    tracks,
                    source: format!("{PREFIX}{key:x}"),
                    owner: Some("Made For You".into()),
                    image: mix["tracks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|track| track["image"].as_str())
                        .find(|url| crate::addons::safe_art_url(url))
                        .map(str::to_owned),
                }
            })
            .collect();
    }

    #[cfg(windows)]
    pub(crate) fn radio_lists(&self) -> impl Iterator<Item = &crate::addons::Collection> {
        self.playlists
            .iter()
            .filter(|_| self.data["prefs"]["disabled"] != true)
    }

    pub(crate) fn playlist(&self, source: &str) -> Option<&crate::addons::Collection> {
        if !source.starts_with(PREFIX) || self.data["prefs"]["disabled"] == true {
            return None;
        }
        self.playlists.iter().find(|list| list.source == source)
    }

    pub(crate) fn hide_song(&mut self, song: &LocalTrack) {
        self.signal(song, "hide", true);
        self.schedule(json!({"cmd":"read"}));
    }
}

pub(crate) fn lookup(s: &State, uri: &str) -> Option<LocalTrack> {
    uri.strip_prefix("vibefy:youtube:")?;
    s.playlists.iter().flat_map(|list| &list.tracks)
        .find(|track| track.uri == uri).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mix_pages_follow_names_and_stay_scoped_to_the_account() {
        let mut state = State {
            scope: Some("first".into()),
            ..Default::default()
        };
        state.data = json!({"mixes":[{"name":"On Repeat","tracks":[
            {"id":"abcdefghijk","title":"Title","artist":"Artist","duration":130}
        ]},{"name":"Daily Mix","tracks":[]}]});
        state.rebuild_playlists();
        let source = state.playlists[0].source.clone();
        state.data["mixes"].as_array_mut().unwrap().reverse();
        state.rebuild_playlists();
        assert_eq!(
            state.playlist(&source).unwrap().tracks[0].uri,
            "vibefy:youtube:abcdefghijk"
        );
        state.scope = Some("second".into());
        state.rebuild_playlists();
        assert!(state.playlist(&source).is_none());
    }
    #[test]
    fn never_sends_local_paths() {
        assert!(entry("local:file", "Private", "Artist", "Album", 123).is_none());
        assert!(
            entry(
                "vibefy:youtube:abcdefghijk",
                "Song",
                "Artist",
                "Album",
                120000
            )
            .is_some()
        );
    }
    #[test]
    fn pending_updates_are_absolute_and_do_not_mutate_inflight_batches() {
        let mut s = State::default();
        s.push(json!({"id":"x","seconds":5}));
        s.push(json!({"id":"x","seconds":10}));
        assert_eq!(s.pending[0]["events"][0]["seconds"], 10);
        s.request = Some(mpsc::channel().1);
        s.push(json!({"id":"x","seconds":15}));
        assert_eq!(s.pending.len(), 2);
        assert_eq!(s.pending[0]["events"][0]["seconds"], 10);
    }
    #[test]
    fn account_and_private_mode_guard_collection() {
        let mut s = State::default();
        assert!(!s.active());
        s.scope = Some("test".into());
        s.data = json!({"prefs":{}});
        assert!(s.active());
        s.data["prefs"]["private"] = json!(true);
        assert!(!s.active());
    }
}
