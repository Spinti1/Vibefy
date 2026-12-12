use crate::{
    app::{App, NowPlaying},
    model::Action,
    player::LocalTrack,
    theme::Icon,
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
    selected: Option<usize>,
    options: bool,
    artists: String,
    genres: String,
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
    pub fn note(&mut self, now: &NowPlaying, seq: u64, elapsed: u64, searched: bool) {
        if !self.active() {
            return;
        }
        if self.current.as_ref().is_none_or(|(s, _, e)| {
            *s != seq
                || (now.uri.strip_prefix("vibefy:youtube:") != e["song"].as_str()
                    && now.uri.strip_prefix("spotify:track:")
                        != e["song"]
                            .as_str()
                            .and_then(|id| id.strip_prefix("spotify:")))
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
        let before = *ms;
        *ms += elapsed;
        e["seconds"] = json!(*ms / 1000);
        e["position"] = json!(now.position_ms / 1000);
        if before / 60000 != *ms / 60000 || (before < 5000 && *ms >= 5000) {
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

pub(crate) fn tick(app: &mut App) {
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
    if let Some(rx) = &state.request {
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => None,
        };
        state.request = None;
        if let Some(data) = result.filter(|v| v["limited"] != true) {
            let cmd = state.pending.pop_front().unwrap_or_default();
            if cmd["cmd"] != "events" {
                state.artists = names(&data["prefs"]["artists"]);
                state.genres = names(&data["prefs"]["genres"]);
                state.data = data;
                state.selected = None;
                state.refresh = Some(now + Duration::from_secs(21600));
            }
            state.warning = false;
        } else {
            state.warning = true;
            state.retry = Some(now + Duration::from_secs(300));
            return;
        }
    }
    if !app.network_reachable || state.retry.is_some_and(|t| t > now) {
        return;
    }
    if state.pending.is_empty() && state.refresh.is_none_or(|t| t <= now) {
        state.schedule(json!({"cmd":"read"}))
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

fn names(value: &Value) -> String {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}
fn split(s: &str) -> Vec<&str> {
    s.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(6)
        .collect()
}

pub(crate) fn home(app: &mut App, ui: &mut egui::Ui) {
    if !app.stats_profile_ready()
        || !app.personal.stats_google_ready
        || app.personal.scope != app.personal.recommendations.scope
    {
        return;
    }
    let s = &mut app.personal.recommendations;
    ui.horizontal(|ui| {
        ui.heading("Made For You");
        if s.data.is_object() && ui.button("Tune mixes").clicked() {
            s.options = !s.options;
        }
        if s.request.is_some() {
            ui.spinner();
        }
        if s.warning && ui.button("Offline · Retry").clicked() {
            s.retry = None;
        }
    });
    if s.options {
        ui.label("Favourite artists, separated by commas");
        ui.text_edit_singleline(&mut s.artists);
        ui.label("Genres");
        ui.text_edit_singleline(&mut s.genres);
        let mut private = s.data["prefs"]["private"] == true;
        let mut disabled = s.data["prefs"]["disabled"] == true;
        let changed = ui.checkbox(&mut private, "Private listening").changed()
            | ui.checkbox(&mut disabled, "Disable recommendations")
                .changed();
        if ui.button("Save preferences").clicked() || changed {
            let prefs = json!({"artists":split(&s.artists),"genres":split(&s.genres),"private":private,"disabled":disabled});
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
    }
    if s.data["prefs"]["disabled"] == true {
        return;
    }
    let Some(mixes) = s.data["mixes"].as_array().filter(|a| !a.is_empty()) else {
        if s.data.is_object() {
            ui.label("Add favourite artists or listen to music to start your mixes.");
        }
        return;
    };
    egui::ScrollArea::horizontal()
        .id_salt("taste-cards")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, m) in mixes.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.set_width(170.);
                        let rect = crate::ui::widgets::cover(
                            ui,
                            &app.palette,
                            m["tracks"][0]["image"].as_str().filter(|v| !v.is_empty()),
                            138.,
                            12.,
                            Icon::Music,
                        );
                        let click = ui
                            .interact(rect, ui.id().with(i), egui::Sense::click())
                            .clicked();
                        if ui.button(m["name"].as_str().unwrap_or_default()).clicked() || click {
                            s.selected = Some(i);
                        }
                        ui.small(m["description"].as_str().unwrap_or_default());
                        ui.small(format!(
                            "{} songs · {}",
                            m["ids"].as_array().map_or(0, Vec::len),
                            m["updated"].as_str().unwrap_or_default()
                        ));
                    });
                }
            });
        });
    let Some(mix) = s.selected.and_then(|i| mixes.get(i)).cloned() else {
        return;
    };
    let mut tracks: Vec<_> = mix["tracks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            serde_json::from_value::<crate::device_sync::Track>(v.clone())
                .ok()?
                .playback()
        })
        .collect();
    let mut open = true;
    let mut play = None;
    egui::Window::new(mix["name"].as_str().unwrap_or_default())
        .id(egui::Id::new("taste-list"))
        .open(&mut open)
        .vscroll(true)
        .show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                if ui.button("Play").clicked() {
                    play = Some(0)
                }
                if ui.button("Shuffle").clicked() {
                    use rand::seq::SliceRandom;
                    tracks.shuffle(&mut rand::rng());
                    play = Some(0)
                }
                if ui.button("Queue").clicked() {
                    app.actions.push(Action::QueueMany {
                        songs: tracks
                            .iter()
                            .map(|t| (t.uri.clone(), t.title.clone()))
                            .collect(),
                    });
                }
                if ui.button("Save copy").clicked() {
                    app.actions.push(Action::Personal(
                        crate::personal_library::Action::CreateFrom(tracks.clone()),
                    ));
                }
            });
            for (i, t) in tracks.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button("Not interested").clicked() {
                        s.signal(t, "hide", true);
                        s.schedule(json!({"cmd":"read"}));
                        s.selected = None;
                    }
                    if ui
                        .selectable_label(false, format!("{} · {}", t.title, t.artists[0].name))
                        .clicked()
                    {
                        play = Some(i as u32);
                    }
                });
            }
        });
    if !open {
        s.selected = None
    }
    if let Some(index) = play {
        app.actions.push(Action::PlayUris {
            uris: tracks.iter().map(|t| t.uri.clone()).collect(),
            index,
        });
    }
}
pub(crate) fn lookup(s: &State, uri: &str) -> Option<LocalTrack> {
    let id = uri.strip_prefix("vibefy:youtube:")?;
    let v = s.data["mixes"]
        .as_array()?
        .iter()
        .flat_map(|m| m["tracks"].as_array().into_iter().flatten())
        .find(|t| t["id"] == id)?;
    serde_json::from_value::<crate::device_sync::Track>(v.clone())
        .ok()?
        .playback()
}

#[cfg(test)]
mod tests {
    use super::*;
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
