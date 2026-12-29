//! Dedicated radio process. Only the installed playlist catalogue is shared, read-only.
use crate::radio_protocol as protocol;
use crate::{
    addons::Collection,
    paths::AppDirs,
    player::{
        Engine, LoadSpec, LocalState, LocalTrack, Playback, PlayerCommand as Player, RepeatMode,
    },
};
#[path = "../mods/vibefy-radio/tablet_bus.rs"]
mod tablet_bus;
use egui::{Color32 as C, FontId, Rect, pos2, vec2};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    Search,
    Settings,
    #[default]
    Main,
    Lists,
    Tracks,
    Queue,
    Next,
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Memory {
    unlinked: bool,
    source: String,
    uri: String,
    offset: u32,
    likes: Vec<LocalTrack>,
    live: bool,
    shuffle: bool,
    repeat: String,
}
#[path = "radio_panel.rs"]
mod panel;
struct Tablet {
    panel: panel::Panel,
    selected_song: Option<(Page, usize)>,
    engine: Engine,
    local: LocalState,
    session: u64,
    seq: u64,
    last_game: Instant,
    last: Instant,
    refresh: bool,
    bus: Option<tablet_bus::Bus>,
    clicks: u32,
    last_pointer: Option<egui::Pos2>,
    down: bool,
    pixels: Vec<u32>,
    last_render: Instant,
    shown: bool,
    tuned: bool,
    volume: u8,
    page: Page,
    lists: Vec<Collection>,
    memory: Memory,
    root: PathBuf,
    pending: Option<mpsc::Receiver<Option<Collection>>>,
    cuts: bool,
    failed: bool,
    message: Option<(Instant, String)>,
    checkpoint: Instant,
    away: Option<Instant>,
    surface: Option<bool>,
    brand: egui::TextureHandle,
    badge: egui::TextureHandle,
    recent: std::cell::RefCell<std::collections::VecDeque<String>>,
    wheel_station: Option<bool>,
    selected_cuts: bool,
    browse: Option<String>,
    wheel_art: std::collections::BTreeMap<String, Vec<u8>>,
    published: Option<(u64, String, String, bool)>,
    covers: std::collections::BTreeMap<String, egui::TextureHandle>,
    requests: std::cell::RefCell<Vec<String>>,
    fetching: std::collections::BTreeMap<String, Instant>,
    art_client: Option<reqwest::Client>,
    slots: Arc<tokio::sync::Semaphore>,
    images: mpsc::Receiver<(String, egui::ColorImage)>,
    send: mpsc::Sender<(String, egui::ColorImage)>,
}
fn brand_image(size: u32) -> egui::ColorImage {
    let mark = image::load_from_memory(include_bytes!("../web/public/assets/icon.png"))
        .expect("Vibefy icon")
        .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    egui::ColorImage::from_rgba_unmultiplied(
        [mark.width() as usize, mark.height() as usize],
        mark.as_raw(),
    )
}
fn clock(ms: u32) -> String {
    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
}
#[path="../mods/vibefy-radio/cut_title.rs"]
mod cut_title;
fn title(t: &LocalTrack) -> &str {
    if t.title.is_empty() {
        &t.name
    } else {
        &t.title
    }
}
fn lists(t: &Tablet) -> impl Iterator<Item = &Collection> {
    t.lists.iter().filter(|l| {
        !l.tracks.is_empty() && (t.panel.group == 0 || panel::group(l) == t.panel.group)
    })
}
fn liked(t: &Tablet) -> bool {
    t.local
        .track
        .as_ref()
        .is_some_and(|s| t.memory.likes.iter().any(|a| a.uri == s.uri))
}
fn fresh(session: u64) -> Option<protocol::Frame> {
    protocol::read(protocol::GAME).filter(|f| f.session == session)
}
fn config(root: &std::path::Path) -> crate::player::EngineConfig {
    let dirs = AppDirs {
        state: root.into(),
        cache: root.join("cache"),
        config: root.into(),
    };
    let mut c = crate::app::engine_config(
        &dirs,
        &Default::default(),
        crate::settings::ProxyConfig::Off,
        crate::vis::AudioTap::new(),
        crate::eq::shared(),
    );
    c.initial_volume = u16::MAX;
    c.device_name = "Vibefy gta 6 radio".into();
    c.audio_cache_limit = Some(128 * 1024 * 1024);
    c
}
impl Tablet {
    fn cmd(&self, c: Player) {
        if self.engine.command(c).is_err() {
            log::warn!("Radio command failed")
        }
    }
    fn save(&mut self) {
        if !self.cuts
            && let Some(track) = &self.local.track
            && self.local.queue_tracks.iter().any(|s| s.uri == track.uri)
        {
            self.memory.offset = self.local.position_now();
            self.memory.uri.clone_from(&track.uri);
            self.memory.shuffle = self.local.shuffle;
            self.memory.repeat = self.local.repeat.api_name().to_owned();
        }
        let tmp = self.root.join("memory.tmp");
        if let Ok(bytes) = serde_json::to_vec(&self.memory)
            && std::fs::write(&tmp, bytes).is_ok()
        {
            let _ = std::fs::rename(tmp, self.root.join("memory.json"));
        }
        self.checkpoint = Instant::now();
    }
    fn play(&mut self, c: Collection, restore: bool) {
        self.play_from(c, restore, 0)
    }
    fn play_from(&mut self, c: Collection, restore: bool, start: usize) {
        if start >= c.tracks.len() || !self.tuned {
            return;
        }
        let index = if restore {
            c.tracks.iter().position(|t| t.uri == self.memory.uri)
        } else {
            None
        };
        let pos = if index.is_some() {
            self.memory.offset
        } else {
            0
        };
        self.memory.source = c.source;
        self.memory.uri = c.tracks[index.unwrap_or(start)].uri.clone();
        self.memory.offset = pos;
        self.failed = false;
        self.cmd(Player::Load(LoadSpec {
            play: true,
            autoplay: true,
            position_ms: pos,
            offset_index: Some(index.unwrap_or(start) as u32),
            shuffle: Some(self.memory.shuffle),
            repeat: Some(RepeatMode::from_api(&self.memory.repeat)),
            queue_tracks: c.tracks,
            ..Default::default()
        }))
    }
    fn resume(&mut self) {
        if let Some((page, index)) = self.selected_song.take() {
            self.input(Action::Select(page, index));
            return;
        }
        if self.local.track.is_some() {
            if let Some(at) = self.away.take()
                && self.memory.live
                && let Some((i, p)) = crate::game_radio::live_position(
                    &self.local,
                    self.local.position_now() as u64 + at.elapsed().as_millis() as u64,
                )
                && let Some(t) = self.local.queue_tracks.get(i)
            {
                self.cmd(Player::RadioJump(i, p, t.uri.clone()));
                return;
            }
            self.cmd(Player::SetPlaying(true));
        } else if let Some(c) = self
            .lists
            .iter()
            .find(|c| c.source == self.memory.source && !c.tracks.is_empty())
            .or_else(|| self.lists.iter().find(|l| !l.tracks.is_empty()))
            .cloned()
        {
            self.play(c, true)
        } else {
            self.message = Some((Instant::now(), "Choose a playlist".into()));
        }
    }
    fn station(&mut self) {
        if self.cuts {
            self.cmd(Player::LeaveCuts { play: self.tuned });
            self.local = Default::default();
            self.cuts = false;
            self.failed = false;
            return;
        }
        let category = "cut";
        let name = "JuiceWrld_Vault gta 6 radio".to_owned();
        if !self.tuned || self.pending.is_some() {
            return;
        }
        self.save();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        tokio::spawn(async move {
            let data = crate::juice_catalog::fetch(crate::settings::ProxyConfig::Off)
                .await
                .ok();
            let _ = tx.send(data.map(|c| Collection {
                source: "cuts".into(),
                title: name,
                owner: None,
                image: None,
                tracks: c.rows(category).cloned().map(|mut track| {
                    let clean = cut_title::clean(title(&track));
                    track.title = clean.clone();
                    track.name = clean;
                    track
                }).collect(),
            }));
        });
    }
    fn browsing(&self) -> Option<&Collection> {
        let id = self.browse.as_ref()?;
        self.lists.iter().find(|c| &c.source == id)
    }
    fn input(&mut self, action: Action) {
        let mut tap = "stay".to_string();

        match action {
            Action::Link => self.link(),
            Action::Group(i) => self.panel.group = i,
            Action::Clear => {
                self.panel.query.clear();
                self.panel.edit('\x08');
            }
            Action::Tap(s) if self.tuned && matches!(s.as_str(), "prev" | "next") => {
                self.pending = None;
                self.cmd(if s == "next" {
                    Player::Next
                } else {
                    Player::Previous
                });
                self.refresh = true;
                return;
            }
            Action::Tap(s) => {
                if s == "pause" {
                    self.selected_song = None;
                    self.pending = None;
                    self.cmd(Player::SetPlaying(false));
                }
                tap = s;
            }
            Action::Tab(p) => {
                self.page = p;
                if let Some(b) = &self.bus {
                    b.search_focus(p == Page::Search);
                }
                return;
            }
            Action::Seek(p) => self.cmd(Player::Seek(p)),
            Action::Select(Page::Main, 6) => {
                if let Some(t) = self.local.track.clone() {
                    if liked(self) {
                        self.memory.likes.retain(|a| a.uri != t.uri)
                    } else {
                        self.memory.likes.insert(0, t)
                    }
                    self.lists[0].tracks = self.memory.likes.clone();
                    self.save();
                }
            }
            Action::Select(Page::Main, 9) => {
                self.memory.live ^= true;
                self.save();
            }
            Action::Select(Page::Main, 4) if !self.cuts => self.cmd(Player::Shuffle(!self.local.shuffle)),
            Action::Select(Page::Main, 5) => self.cmd(Player::Repeat(self.local.repeat.next())),
            Action::Select(Page::Lists, i) => {
                let key = lists(self).nth(i-1).map(|c| c.source.clone());
                if key.is_some() {
                    self.browse = key;
                    self.page = Page::Tracks;
                    self.refresh = true;
                }
                return;
            }
            Action::Select(Page::Next, i) if !self.tuned => {
                if let Some(n) = self.local.upcoming_indices().nth(i - 1)
                    && let Some(t) = self.local.queue_tracks.get(n)
                {
                    self.cmd(Player::RadioNext(n, t.uri.clone()));
                    self.refresh = true;
                }
            }
            Action::Select(page, i) if !self.tuned => {
                self.selected_song = Some((page, i));
                tap = "play".into();
            }
            Action::Select(Page::Search, i) => {
                if i > 0 && i <= self.panel.results.len() {
                    let c = Collection {
                        source: "radio:search".into(),
                        title: "Search".into(),
                        owner: None,
                        image: None,
                        tracks: self.panel.results.clone(),
                    };
                    self.pending = None;
                    if self.cuts {
                        self.station()
                    }
                    self.play_from(c, false, i - 1)
                }
            }
            Action::Select(Page::Tracks, i) => {
                if let Some(c) = self.browsing().cloned() {
                    self.play_from(c, false, i - 1);
                }
            }
            Action::Select(page @ (Page::Queue | Page::Next), i) => {
                if let Some(n) = self.local.upcoming_indices().nth(i - 1)
                    && let Some(t) = self.local.queue_tracks.get(n)
                {
                    if page == Page::Next {
                        self.cmd(Player::RadioNext(n, t.uri.clone()));
                        self.refresh = true;
                        self.message = Some((Instant::now(), "Playing next".into()))
                    } else {
                        self.cmd(Player::RadioJump(n, 0, t.uri.clone()))
                    }
                }
            }
            _ => {}
        }
        if tap == "stay" {
            return;
        }
        let _ = protocol::write(
            "touch-v1",
            &protocol::Frame {
                session: self.session,
                seq: protocol::now(),
                mode: 1,
                data: tap,
            },
        );
    }
    fn sync(&mut self, ctx: &egui::Context, f: protocol::Frame) {
        if let Some(state) = self.engine.jam_state().upgrade()
            && let Ok(s) = state.try_lock()
        {
            if std::mem::take(&mut self.refresh)
                || s.track_sequence != self.local.track_sequence
                || self.local.queue_index != s.queue_index
                || self.local.queue_tracks.len() != s.queue_tracks.len()
                || s.shuffle != self.local.shuffle
                || self.local.repeat != s.repeat
                || self.local.track != s.track
                || self.local.shuffle_upcoming != s.shuffle_upcoming
                || self.local.manual_queue_count != s.manual_queue_count
                || self.local.error != s.error
                || self.local.source.as_ref().map(|x| x.duration_ms)
                    != s.source.as_ref().map(|x| x.duration_ms)
            {
                self.local = s.clone()
            } else {
                self.local.position_ms = s.position_ms;
                self.local.position_at = s.position_at;
                self.local.playback = s.playback;
                self.local.loading = s.loading;
            }
        }
        let hud = protocol::read("hud-v1")
            .filter(|h| h.session == self.session)
            .unwrap_or_default();
        let visible = hud.mode == 1 && matches!(hud.data.as_str(), "tablet" | "pausedtablet");
        if self.surface.is_none() && tablet_surface(false) {
            self.surface = Some(false);
        }
        if visible != self.shown {
            self.shown = visible;
            if !visible {
                self.selected_song = None;
            }
            if !visible && self.page == Page::Search {
                self.page = Page::Lists;
            }
            if visible {
                self.panel.last_check = None;
            }
            if visible {
                self.message = None;
                self.last_render = Instant::now() - Duration::from_secs(1);
            } else {
                self.down = false;
            }
            ctx.request_repaint();
        }
        if !f.data.starts_with('j') && !self.cuts { self.panel_tick(); }
        self.volume = hud.seq.min(100) as u8;
        if hud.data == "suspended" || hud.data == "pausedtablet" {
            self.away = None;
        }
        // Wheel changes and playback commands travel in the same frame.
        let wheel = f.data.as_bytes().first().and_then(|b| match b {
            b'j' => Some(true), b'v' => Some(false), _ => None,
        });
        self.selected_cuts = wheel.unwrap_or(self.cuts);
        if wheel.is_some() && self.wheel_station != wheel && f.mode == 1 {
            self.page = if wheel == Some(true) { Page::Queue } else { Page::Lists };
            self.browse = None;
            self.message = None;
            self.panel.query.clear();
            if let Some(bus) = &self.bus { bus.search_focus(false); }
            self.refresh = true;
            self.wheel_station = wheel;
            self.published = None;
            self.failed = false;
            self.selected_song = None;
            self.pending = None;
            self.away = None;
            if self.cuts != (wheel == Some(true)) {
                self.tuned = true;
                if !self.cuts { self.cmd(Player::SetPlaying(false)); }
                self.station();
            }
        }
        if self.tuned != (f.mode == 1) {
            self.tuned = f.mode == 1;
            if !self.tuned && self.pending.is_some() { self.wheel_station = None; }
            if self.tuned {
                if wheel == Some(true) && !self.cuts { self.station() } else { self.resume() }
            } else {
                if hud.data == "tablet" && self.local.playback == Playback::Playing {
                    self.away = Some(Instant::now())
                }
                self.cmd(Player::SetPlaying(false));
                self.pending = None;
                self.save();
            }
        }
        if let Some(rx) = &self.pending
            && let Ok(result) = rx.try_recv()
        {
            self.pending = None;
            if let Some(c) = result.filter(|c| !c.tracks.is_empty() && self.tuned) {
                self.local = Default::default();
                self.cuts = true;
                self.failed = false;
                self.cmd(Player::StartCuts(c.tracks));
            } else {
                self.failed = true;
                self.message = Some((Instant::now(), "Cuts unavailable".into()));
            }
        }
        if self.tuned {
            for key in f
                .data
                .bytes()
                .rev()
                .take(f.seq.saturating_sub(self.seq) as usize)
                .rev()
            {
                match key {
                    b'p' if self.pending.is_none() => self.cmd(Player::Previous),
                    b'n' if self.pending.is_none() => self.cmd(Player::Next),
                    b't' if self.failed && self.selected_cuts && !self.cuts => self.station(),
                    b't' if self.pending.is_none() && !self.failed => self.resume(),
                    _ => {}
                }
            }
        }
        let status = if !self.tuned {
            "off"
        } else if self.local.loading || self.pending.is_some() {
            "load"
        } else if self.local.playback == Playback::Playing {
            "play"
        } else if self.local.error.is_some() {
            "error"
        } else {
            "pause"
        };
        if self.seq != f.seq || self.last.elapsed() > Duration::from_millis(500) {
            self.seq = f.seq;
            let _ = protocol::write(
                protocol::APP,
                &protocol::Frame {
                    session: self.session,
                    seq: f.seq,
                    mode: 3,
                    data: format!("{}{}", if self.cuts { "c" } else { "v" }, status),
                },
            );
            self.last = Instant::now();
        }
        if self.tuned && self.checkpoint.elapsed() > Duration::from_secs(12) {
            self.save()
        }
        if self.tuned {
            if let Some(url) = self.local.track.as_ref().and_then(art_url)
                && !self.covers.contains_key(url) && !self.fetching.contains_key(url) {
                self.requests.get_mut().insert(0, url.to_owned());
            }
        }
        if visible || self.tuned { self.art(ctx); }
        if let Some(bus) = &self.bus {
            let track = self.local.track.as_ref().filter(|_| self.pending.is_none() && !self.failed && self.wheel_station == Some(self.cuts));
            let url = track.and_then(art_url).unwrap_or_default();
            let label = track.map(title).unwrap_or_default();
            let image = self.wheel_art.get(url);
            if !self.published.as_ref().is_some_and(|(seq, key, text, ready)|
                *seq == self.local.track_sequence && key == url && text == label && *ready == image.is_some()) {
                bus.publish(label, image.map(Vec::as_slice), self.cuts);
                self.published = Some((self.local.track_sequence, url.into(), label.into(), image.is_some()));
            }
        }
    }
    fn art(&mut self, ctx: &egui::Context) {
        while let Ok((id, image)) = self.images.try_recv() {
            self.fetching.remove(&id);
            if self.covers.len() >= 32 {
                let victim = self.recent.borrow_mut().pop_front();
                if let Some(k) = victim {
                    self.covers.remove(&k);
                    self.wheel_art.remove(&k);
                }
            }
            let side = image.size[0].min(image.size[1]);
            if side > 0 {
                let mut rgba = Vec::with_capacity(256*256*4);
                for y in 0..256 {
                    let row = ((image.size[1]-side)/2 + y*side/256)*image.size[0];
                    for x in 0..256 {
                        rgba.extend_from_slice(&image.pixels[row+(image.size[0]-side)/2+x*side/256].to_array());
                    }
                }
                self.wheel_art.insert(id.clone(), rgba);
            }
            self.recent.borrow_mut().push_back(id.clone());
            self.covers
                .insert(id, ctx.load_texture("radio-art", image, Default::default()));
        }
        self.fetching
            .retain(|_, at| at.elapsed() < Duration::from_secs(300));
        for url in std::mem::take(self.requests.get_mut()) {
            if self.covers.contains_key(&url) || self.fetching.contains_key(&url) {
                continue;
            }
            let Ok(permit) = self.slots.clone().try_acquire_owned() else {
                break;
            };
            self.fetching.insert(url.clone(), Instant::now());
            let Some(client) = self.art_client.clone() else {
                break;
            };
            let tx = self.send.clone();
            tokio::spawn(async move {
                let _slot = permit;
                let Ok(parsed) = reqwest::Url::parse(&url) else {
                    return;
                };
                if parsed.scheme() != "https"
                    || !parsed.host_str().is_some_and(|h| {
                        [
                            "ytimg.com",
                            "googleusercontent.com",
                            "scdn.co",
                            "ggpht.com",
                            "juicevault.xyz",
                            "mzstatic.com",
                        ]
                        .iter()
                        .any(|d| h == *d || h.ends_with(&format!(".{d}")))
                    })
                {
                    return;
                }
                let Ok(mut response) = client.get(parsed).send().await else {
                    return;
                };
                let mut bytes = Vec::new();
                while let Ok(Some(chunk)) = response.chunk().await {
                    if bytes.len() + chunk.len() > 3_000_000 {
                        return;
                    }
                    bytes.extend_from_slice(&chunk)
                }
                if !response.status().is_success() {
                    return;
                }
                let _ = tokio::task::spawn_blocking(move || {
                    let _slot = _slot;
                    let reader = image::ImageReader::new(std::io::Cursor::new(bytes));
                    let Ok(mut reader) = reader.with_guessed_format() else {
                        return;
                    };
                    let mut limits = image::Limits::default();
                    limits.max_image_width = Some(3000);
                    limits.max_image_height = Some(3000);
                    reader.limits(limits);
                    if let Ok(image) = reader.decode() {
                        let im = image.thumbnail(360, 360).into_rgba8();
                        let _ = tx.send((
                            url,
                            egui::ColorImage::from_rgba_unmultiplied(
                                [im.width() as usize, im.height() as usize],
                                im.as_raw(),
                            ),
                        ));
                    }
                })
                .await;
            });
        }
    }
}
use crate::theme::{Icon, paint_icon};

use windows_sys::Win32::UI::WindowsAndMessaging as win;
const WINDOW: &str = "Vibefy • Radio Tablet";
const INK: C = C::from_rgb(12, 16, 24);
const DIM: C = C::from_rgb(160, 177, 193);
const WHITE: C = C::from_rgb(246, 250, 255);
const TILE: C = C::from_rgb(34, 42, 55);
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn text(ui: &egui::Ui, x: f32, y: f32, w: f32, size: f32, c: C, s: &str) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        s.chars().take(120).collect(),
        FontId::proportional(size),
        c,
    );
    job.wrap.max_rows = 1;
    job.wrap.max_width = w;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(pos2(x, y - galley.size().y * 0.5), galley, c);
}
fn button(ui: &mut egui::Ui, id: &str, r: Rect, icon: Icon, c: C, bg: C, size: f32) -> bool {
    let response = ui
        .interact(r, ui.id().with(id), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(
        r,
        24,
        if response.hovered() {
            C::from_rgb(63, 80, 93)
        } else {
            bg
        },
    );
    paint_icon(ui, icon, r, size, c);
    response.clicked()
}
fn art_url(t: &LocalTrack) -> Option<&str> {
    t.art_url
        .as_deref()
        .or(t.cover_url.as_deref())
        .or(t.art_small_url.as_deref())
}
fn cover(app: &Tablet, ui: &mut egui::Ui, t: Option<&LocalTrack>, r: Rect, radius: f32) {
    let url = t.and_then(art_url);
    if let Some(key) = url
        && let Some(image) = app.covers.get(key)
    {
        let mut recent = app.recent.borrow_mut();
        if let Some(i) = recent.iter().position(|k| k == key)
            && let Some(k) = recent.remove(i)
        {
            recent.push_back(k);
        }
        egui::Image::new(image)
            .corner_radius(radius)
            .paint_at(ui, r);
        return;
    }
    if let Some(key) = url {
        let mut requests = app.requests.borrow_mut();
        if requests.len() < 10 && !requests.iter().any(|k| k == key) {
            requests.push(key.into());
        }
    }
    if r.width() < 80. {
        ui.painter().rect_filled(r, radius, TILE);
    }
    if r.width() > 80. {
        let p = ui.painter();
        let center = r.center();
        let glow = if app.cuts {
            C::from_rgb(255, 132, 184)
        } else {
            C::from_rgb(62, 238, 201)
        };
        for i in 0..53 {
            let x = i as f32 - 26.;
            let h = 3. + (x * 0.49).sin().abs() * 14. + (x * 0.87).sin().abs() * 8.;
            p.rect_filled(
                rect(center.x + x * 4.4 - 1., center.y - h, 2., 2. * h),
                1,
                glow.gamma_multiply(0.52),
            );
        }
        p.circle_filled(center, 77., C::from_rgb(7, 11, 18));
        for n in 0..14 {
            p.circle_stroke(
                center,
                36. + n as f32 * 2.9,
                egui::Stroke::new(1., C::from_rgb(25, 34, 44)),
            );
        }
        p.circle_stroke(center, 75., egui::Stroke::new(1., glow.gamma_multiply(0.6)));
        p.circle_filled(center, 32., C::from_rgb(1, 3, 7));
        if app.selected_cuts {
            p.text(center, egui::Align2::CENTER_CENTER, "JV", FontId::proportional(22.), glow);
        } else {
        egui::Image::new(&app.badge)
            .corner_radius(10.)
            .paint_at(ui, Rect::from_center_size(center, vec2(40., 40.)));
        }
    } else {
        let seed = t.map_or(0, |t| t.uri.bytes().fold(0u8, |a, b| a.wrapping_add(b)));
        let color = [
            C::from_rgb(63, 215, 196),
            C::from_rgb(247, 131, 166),
            C::from_rgb(155, 146, 253),
            C::from_rgb(255, 189, 124),
        ][seed as usize % 4];
        ui.painter()
            .rect_filled(r, radius, color.gamma_multiply(0.20));
        paint_icon(ui, Icon::ListMusic, r, 18., color);
    }
}
// Only change our own tablet's activation style. A pointer click must not
// switch the foreground application and suspend the car radio.
// Cloaking removes the entire native surface, including the compositor border,
// while the player continues processing transport commands.
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: windows_sys::Win32::Foundation::HWND,
        attr: u32,
        data: *const u32,
        len: u32,
    ) -> i32;
    fn DwmGetWindowAttribute(
        hwnd: windows_sys::Win32::Foundation::HWND,
        attr: u32,
        data: *mut u32,
        len: u32,
    ) -> i32;
}
fn tablet_surface(show: bool) -> bool {
    const DWMWA_CLOAK: u32 = 13;
    const DWMWA_CLOAKED: u32 = 14;
    const DWMWA_BORDER_COLOR: u32 = 34;
    let name: Vec<u16> = WINDOW.encode_utf16().chain([0]).collect();
    unsafe {
        let hwnd = win::FindWindowW(std::ptr::null(), name.as_ptr());
        let mut pid = 0;
        if hwnd.is_null()
            || win::GetWindowThreadProcessId(hwnd, &mut pid) == 0
            || pid != std::process::id()
        {
            return false;
        }
        let flags = win::GetWindowLongW(hwnd, win::GWL_EXSTYLE);
        if flags & win::WS_EX_NOACTIVATE as i32 == 0 {
            win::SetWindowLongW(hwnd, win::GWL_EXSTYLE, flags | win::WS_EX_NOACTIVATE as i32);
        }
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &0xfffffffe, 4);
        let hide = u32::from(!show);
        let ok = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &hide, 4) >= 0;
        let mut actual = 0;
        let verified = ok
            && DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut actual, 4) >= 0
            && (actual & 1) == hide;
        if !verified {
            win::ShowWindow(
                hwnd,
                if show {
                    win::SW_SHOWNOACTIVATE
                } else {
                    win::SW_HIDE
                },
            );
        }
        if std::env::var_os("VIBEFY_RADIO_TEST_SURFACE").is_some() {
            eprintln!("radio surface show={show} cloak_verified={verified}");
        }
        true
    }
}
enum Action {

    Link,
    Group(usize),
    Clear,
    Tap(String),
    Select(Page, usize),
    Tab(Page),
    Seek(u32),
}
fn draw(app: &Tablet, ui: &mut egui::Ui) -> Option<Action> {
    let r = app;
    let h = app;
    let q = &app.local;
    let cuts = r.selected_cuts;
    let waiting = r.pending.is_some() || cuts != r.cuts || r.failed;
    let t = q.track.as_ref().filter(|_| !waiting);
    let p = ui.painter().clone();
    let accent = if cuts {
        C::from_rgb(255, 132, 184)
    } else {
        C::from_rgb(62, 238, 201)
    };
    let mut action = None;
    // Aluminum rim, recessed glass and a small camera in the side bezel.
    for (inset, round, fill) in [
        (0., 32., C::from_rgb(119, 127, 140)),
        (2., 30., C::from_rgb(34, 38, 47)),
        (4., 28., C::from_rgb(5, 6, 9)),
        (14., 19., INK),
    ] {
        p.rect_filled(
            rect(inset, inset, 686. - 2. * inset, 426. - 2. * inset),
            round,
            fill,
        );
    }
    p.circle_filled(pos2(7.5, 213.), 2.6, TILE);
    p.circle_filled(pos2(7., 212.), 0.9, DIM);
    p.rect_filled(rect(299., 416., 88., 2.), 1, DIM);
    let playing = r.tuned && (q.loading || r.pending.is_some() || q.playback == Playback::Playing);
    if cuts {
        p.rect_filled(rect(29.,24.,36.,36.),9,accent);
        text(ui,35.,42.,30.,17.,INK,"JV");
        text(ui,76.,42.,254.,17.,WHITE,"JuiceWrld_Vault gta 6 radio");
        text(ui,335.,42.,139.,13.,accent,if waiting { "TUNING" } else if playing { "ON AIR" } else { "PAUSED" });
    } else {
    egui::Image::new(&app.brand).corner_radius(9.).paint_at(ui, rect(29., 24., 36., 36.));
    text(ui, 74., 42., 141., 15., WHITE, "Vibefy gta 6 radio");
    let search = rect(259., 25., 207., 34.);
    let editing = h.page == Page::Search;
    p.rect_filled(
        search,
        17,
        if editing {
            C::from_rgb(27, 58, 63)
        } else {
            TILE
        },
    );
    paint_icon(ui, Icon::Search, rect(268., 30., 24., 24.), 16., accent);
    let label = if h.panel.query.is_empty() {
        if editing {
            "Type a song or artist"
        } else {
            "Search music"
        }
    } else {
        h.panel.query.as_str()
    };
    text(
        ui,
        298.,
        42.,
        137.,
        13.,
        if editing { WHITE } else { DIM },
        label,
    );
    if ui
        .interact(
            rect(259., 25., 176., 34.),
            ui.id().with("search"),
            egui::Sense::click(),
        )
        .clicked()
    {
        action = Some(Action::Tab(Page::Search))
    }
    if editing
        && button(
            ui,
            "clear",
            rect(435., 28., 28., 28.),
            Icon::X,
            DIM,
            TILE,
            14.,
        )
    {
        action = Some(Action::Clear)
    }
    if button(
        ui,
        "settings",
        rect(217., 25., 34., 34.),
        Icon::Settings,
        if h.page == Page::Settings {
            accent
        } else {
            WHITE
        },
        TILE,
        17.,
    ) {
        action = Some(Action::Tab(if h.page == Page::Settings {
            Page::Lists
        } else {
            Page::Settings
        }))
    }
    }
    paint_icon(ui, Icon::Volume2, rect(481., 30., 24., 24.), 18., DIM);
    let volume = rect(511., 27., 92., 30.);
    p.rect_filled(rect(511., 40., 92., 4.), 2, TILE);
    p.rect_filled(rect(511., 40., 0.92 * h.volume as f32, 4.), 2, accent);
    p.circle_filled(pos2(511. + 0.92 * h.volume as f32, 42.), 5., WHITE);
    let vol = ui.interact(
        volume,
        ui.id().with("volume"),
        egui::Sense::click_and_drag(),
    );
    if (vol.clicked() || vol.dragged())
        && let Some(pt) = vol.interact_pointer_pos()
    {
        let value = ((pt.x - volume.left()) / volume.width() * 20.)
            .round()
            .clamp(0., 20.) as u8;
        action = Some(Action::Tap(format!("vol{}", (b'a' + value) as char)));
    }
    if button(
        ui,
        "close",
        rect(622., 26., 32., 32.),
        Icon::X,
        WHITE,
        TILE,
        17.,
    ) {
        action = Some(Action::Tap("close".into()))
    }
    p.rect_filled(
        rect(27., 69., 268., 330.),
        16,
        if r.cuts {
            C::from_rgb(53, 30, 51)
        } else {
            C::from_rgb(20, 46, 51)
        },
    );
    cover(app, ui, t, rect(78., 82., 166., 166.), 12.);
    text(
        ui,
        43.,
        269.,
        196.,
        18.,
        WHITE,
        if r.failed {
            "Station unavailable"
        } else {
            t.map_or(if cuts { "JuiceWrld_Vault gta 6 radio" } else { "Choose a playlist" }, title)
        },
    );
    text(
        ui,
        43.,
        290.,
        210.,
        13.,
        DIM,
        &t.map(|x| x.artist_names())
            .unwrap_or_else(|| if cuts { "JuiceVault".into() } else { "Vibefy gta 6 radio".into() }),
    );
    let saved = liked(app);
    if !cuts && t.is_some()
        && button(
            ui,
            "like",
            rect(247., 253., 34., 34.),
            if saved {
                Icon::HeartFilled
            } else {
                Icon::Heart
            },
            accent,
            C::TRANSPARENT,
            19.,
        )
    {
        action = Some(Action::Select(Page::Main, 6))
    }
    let len = q.playback_duration_ms();
    let pos = q.position_now();
    let seek = rect(44., 298., 234., 20.);
    p.rect_filled(rect(44., 306., 234., 4.), 2, TILE);
    p.rect_filled(
        rect(
            44.,
            306.,
            234. * (pos as f32 / len.max(1) as f32).min(1.),
            4.,
        ),
        2,
        accent,
    );
    let bar = ui.interact(seek, ui.id().with("seek"), egui::Sense::click_and_drag());
    if len > 0 {
        let x = if bar.dragged() {
            bar.interact_pointer_pos()
                .map_or(44., |pt| pt.x.clamp(44., 278.))
        } else {
            44. + 234. * (pos as f32 / len as f32).min(1.)
        };
        p.circle_filled(
            pos2(x, 308.),
            if bar.hovered() || bar.dragged() {
                5.
            } else {
                3.
            },
            WHITE,
        );
    }
    if (bar.clicked() || bar.drag_stopped())
        && len > 0
        && let Some(pt) = bar.interact_pointer_pos()
    {
        action = Some(Action::Seek(
            (((pt.x - 44.) / 234.).clamp(0., 1.) * len as f32) as u32,
        ))
    }
    text(ui, 44., 325., 66., 11., DIM, &clock(pos));
    text(ui, 241., 325., 49., 11., DIM, &clock(len));
    if !cuts && button(
        ui,
        "shuffle",
        rect(38., 346., 34., 34.),
        Icon::Shuffle,
        if q.shuffle { accent } else { DIM },
        C::TRANSPARENT,
        19.,
    ) {
        action = Some(Action::Select(Page::Main, 4))
    }
    for (id, x, icon) in [
        ("prev", 84., Icon::SkipBackFilled),
        ("next", 202., Icon::SkipForwardFilled),
    ] {
        if button(
            ui,
            id,
            rect(x, 344., 38., 38.),
            icon,
            WHITE,
            C::TRANSPARENT,
            22.,
        ) {
            action = Some(Action::Tap(id.into()))
        }
    }
    if button(
        ui,
        "toggle",
        rect(138., 340., 46., 46.),
        if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        },
        INK,
        accent,
        24.,
    ) {
        action = Some(Action::Tap(if playing { "pause" } else { "play" }.into()))
    }
    if !cuts && button(
        ui,
        "repeat",
        rect(249., 346., 34., 34.),
        if q.repeat == RepeatMode::Track {
            Icon::Repeat1
        } else {
            Icon::Repeat
        },
        if q.repeat != RepeatMode::Off {
            accent
        } else {
            DIM
        },
        C::TRANSPARENT,
        19.,
    ) {
        action = Some(Action::Select(Page::Main, 5))
    }
    let page = if cuts { Page::Queue } else if h.page == Page::Main {
        Page::Lists
    } else {
        h.page
    };
    for (i, (tab, label)) in [(Page::Lists, if page == Page::Tracks { "< Back" } else { "Playlists" }), (Page::Queue, "Queue")]
        .into_iter()
        .enumerate()
    {
        if cuts && tab == Page::Lists {continue;}
        let x = if cuts {311.} else {311. + i as f32 * 110.};
        let sel = tab == page;
        let tab_rect = rect(x, 74., 102., 34.);
        if sel {
            p.rect_filled(tab_rect, 17, accent);
        }
        text(
            ui,
            x + 19.,
            91.,
            86.,
            15.,
            if sel { INK } else { WHITE },
            label,
        );
        if ui
            .interact(tab_rect, ui.id().with(i), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            action = Some(Action::Tab(tab))
        }
    }
    text(ui, 533., 91., 132., 13., DIM, "-  Prev    =  Next");
    if page == Page::Settings {
        return panel::settings(app, ui, accent).or(action);
    }
    let search_page = page == Page::Search;
    let (top, height) = if page == Page::Lists {
        let mut left = 310.;
        for (i, name) in panel::GROUPS.iter().enumerate() {
            if i > 0
                && !app
                    .lists
                    .iter()
                    .any(|c| !c.tracks.is_empty() && panel::group(c) == i)
            {
                continue;
            }
            let width = [35., 61., 74., 62., 83.][i];
            let area = rect(left, 116., width, 26.);
            let active = i == app.panel.group;
            p.rect_filled(
                area,
                13,
                if active {
                    C::from_rgb(29, 65, 68)
                } else {
                    TILE
                },
            );
            text(
                ui,
                left + 8.,
                129.,
                width - 10.,
                12.,
                if active { accent } else { DIM },
                name,
            );
            if ui
                .interact(area, ui.id().with(("group", i)), egui::Sense::click())
                .clicked()
            {
                action = Some(Action::Group(i))
            }
            left += width + 5.;
        }
        (153., 196.)
    } else {
        (119., 249.)
    };
    let count = if waiting { 0 } else if page == Page::Tracks {app.browsing().map_or(0, |c| c.tracks.len())} else if search_page {
        app.panel.results.len()
    } else if page == Page::Lists {
        lists(app).count()
    } else {
        q.upcoming_indices().count()
    };
    if count == 0 {
        text(
            ui,
            322.,
            167.,
            319.,
            15.,
            DIM,
            if r.failed { "Station unavailable" } else if waiting { "Tuning in…" } else if search_page {
                if app.panel.error {
                    "Search unavailable · Enter to retry"
                } else if app.panel.due.is_some() || app.panel.receive.is_some() {
                    "Searching…"
                } else if app.panel.query.is_empty() {
                    "Type a song or artist"
                } else {
                    "No songs found"
                }
            } else if page == Page::Queue {
                "No more tracks in queue"
            } else {
                "No saved playlists yet"
            },
        );
    }
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(rect(310., top, 348., height)),
        |ui| {
            ui.set_clip_rect(rect(310., top, 348., height));
            ui.spacing_mut().item_spacing.y = 4.;
            egui::ScrollArea::vertical()
                .id_salt(("tablet", page as u8, app.panel.group, &app.browse, cuts))
                .max_height(height)
                .show_rows(ui, 46., count, |ui, range| {
                    let mut collections = lists(app).skip(range.start);
                    let mut tracks = q.upcoming_indices().skip(range.start);
                    for i in range {
                        let (song, name, by) = if page == Page::Tracks {
                            let Some(song) = app.browsing().and_then(|c| c.tracks.get(i)) else {break};
                            (Some(song),title(song),song.artist_names())
                        } else if search_page {
                            let song = &app.panel.results[i];
                            (Some(song), title(song), song.artist_names())
                        } else if page == Page::Lists {
                            let Some(list) = collections.next() else {
                                break;
                            };
                            (
                                list.tracks.first(),
                                list.title.as_str(),
                                format!("{} tracks", list.tracks.len()),
                            )
                        } else {
                            let Some(track) = tracks.next().and_then(|n| q.queue_tracks.get(n))
                            else {
                                break;
                            };
                            (Some(track), title(track), track.artist_names())
                        };
                        let (row, _) =
                            ui.allocate_exact_size(vec2(335., 46.), egui::Sense::hover());
                        let hit = ui
                            .interact(
                                rect(row.left(), row.top(), 292., 46.),
                                ui.id().with(("row", i)),
                                egui::Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let active = if page == Page::Lists {
                            !r.cuts
                                && lists(app)
                                    .nth(i)
                                    .is_some_and(|l| l.source == app.memory.source)
                        } else {
                            false
                        };
                        p.with_clip_rect(ui.clip_rect()).rect_filled(
                            row,
                            9,
                            if active {
                                C::from_rgb(25, 57, 58)
                            } else if hit.hovered() {
                                TILE
                            } else {
                                C::from_rgb(22, 28, 39)
                            },
                        );
                        cover(
                            app,
                            ui,
                            song,
                            rect(row.left() + 5., row.top() + 5., 36., 36.),
                            6.,
                        );
                        text(
                            ui,
                            row.left() + 52.,
                            row.top() + 15.,
                            232.,
                            14.,
                            if active { accent } else { WHITE },
                            name,
                        );
                        text(ui, row.left() + 52., row.top() + 32., 232., 12., DIM, &by);
                        if hit.clicked() {
                            action = Some(Action::Select(page, i + 1))
                        }
                        if button(
                            ui,
                            &format!("row-{i}"),
                            rect(row.right() - 39., row.top() + 6., 34., 34.),
                            if page == Page::Lists { Icon::ListPlus } else if page != Page::Queue {
                                Icon::PlayFilled
                            } else {
                                Icon::ListPlus
                            },
                            accent,
                            C::TRANSPARENT,
                            17.,
                        ) {
                            action = Some(Action::Select(
                                if page == Page::Queue {
                                    Page::Next
                                } else {
                                    page
                                },
                                i + 1,
                            ))
                        }
                    }
                });
        },
    );
    let status = h
        .message
        .as_ref()
        .filter(|(at, _)| at.elapsed() < Duration::from_secs(3))
        .map(|(_, m)| m.clone())
        .unwrap_or_else(|| {
            if app.tuned && app.local.error.is_some() {
                "Recording unavailable · Try Next".into()
            } else if search_page {
                format!("{count} songs")
            } else if page == Page::Queue {
                format!("{count} upcoming   ·   +   Play next")
            } else {
                if page == Page::Tracks { format!("{count} songs") } else { format!("{count} playlists") }
            }
        });
    text(ui, 316., 385., 334., 12., accent, &status);
    action
}

impl eframe::App for Tablet {
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        let Some(bus) = &self.bus else { return };
        let (point, clicks, wheel) = bus.pointer();
        let pressed = clicks != self.clicks;
        self.clicks = clicks;
        if !self.shown {
            return;
        }
        let modifiers = egui::Modifiers::default();
        let Some((x, y, down)) = point else {
            if self.down {
                raw.events.push(egui::Event::PointerButton {
                    pos: pos2(-10., -10.),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers,
                });
                self.down = false;
            }
            if self.last_pointer.take().is_some() {
                raw.events.push(egui::Event::PointerGone);
            }
            return;
        };
        let pos = pos2(x as f32, y as f32);
        if self.last_pointer != Some(pos) {
            self.last_pointer = Some(pos);
            raw.events.push(egui::Event::PointerMoved(pos));
        }
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        if !self.down && pressed && !down {
            raw.events.push(click(true));
            raw.events.push(click(false));
        } else if down != self.down {
            raw.events.push(click(down));
        }
        self.down = down;
        if wheel != 0 {
            raw.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                phase: egui::TouchPhase::Move,
                delta: vec2(0., wheel.clamp(-1200, 1200) as f32 * 0.65),
                modifiers,
            });
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(f) = fresh(self.session) {
            self.last_game = Instant::now();
            self.sync(ctx, f)
        } else if self.last_game.elapsed() > Duration::from_millis(180) {
            self.cmd(Player::SetPlaying(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(if self.shown { 12 } else { 75 }));
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if self.shown {
            // Only our offscreen framebuffer is copied. No desktop capture or image files.
            let frame = ui.ctx().input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let (Some(image), Some(bus)) = (frame, &self.bus) {
                let [width, height] = image.size;
                if width == tablet_bus::W && height == tablet_bus::H {
                    for (dst, pixel) in self.pixels.iter_mut().zip(&image.pixels) {
                        let [r, g, b, a] = pixel.to_array();
                        *dst = u32::from_le_bytes([b, g, r, a]);
                    }
                    bus.send(&self.pixels);
                } else if width > 0 && height > 0 {
                    for (n, dst) in self.pixels.iter_mut().enumerate() {
                        let x = (n % tablet_bus::W) * width / tablet_bus::W;
                        let y = (n / tablet_bus::W) * height / tablet_bus::H;
                        let [r, g, b, a] = image.pixels[y * width + x].to_array();
                        *dst = u32::from_le_bytes([b, g, r, a]);
                    }
                    bus.send(&self.pixels);
                }
            }
            if self.last_render.elapsed()
                >= Duration::from_millis(
                    if ui.ctx().input(|i| {
                        i.pointer.is_moving()
                            || i.pointer.any_down()
                            || i.smooth_scroll_delta != egui::Vec2::ZERO
                    }) {
                        15
                    } else {
                        45
                    },
                )
            {
                self.last_render = Instant::now();
                ui.ctx()
                    .send_viewport_cmd(
                        egui::ViewportCommand::Screenshot(egui::UserData::default()),
                    );
            }
            if let Some(action) = draw(self, ui) {
                self.last_render = Instant::now() - Duration::from_secs(1);
                ui.ctx().request_repaint();
                self.input(action)
            }
        }
    }
}
impl Drop for Tablet {
    fn drop(&mut self) {
        self.save();
        self.engine.shutdown();
    }
}
pub fn run(session: u64) -> eframe::Result<()> {
    if fresh(session).is_none() {
        return Ok(());
    }
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return Ok(());
    };
    let cuts_only = std::env::current_exe().ok().is_some_and(|exe|
        exe.parent().and_then(|d| d.parent()).is_some_and(|dir|
            dir.join(crate::radio_install::CUT_FILE).is_file() && !dir.join(crate::radio_install::MAIN_FILE).is_file()));
    let root = PathBuf::from(local).join("VibefyRadio").join(if cuts_only { "cuts-player" } else { "player" });
    if std::fs::create_dir_all(&root).is_err() {
        return Ok(());
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    let engine = runtime
        .block_on(Engine::connect(
            &config(&root),
            None,
            Default::default(),
            (),
            Arc::new(|_| {}),
            None,
        ))
        .expect("Radio engine");
    let memory: Memory = std::fs::read(root.join("memory.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    crate::player::set_radio_library(!cuts_only && !memory.unlinked);
    let mut panel = panel::Panel::default();
    let mut lists = if cuts_only || memory.unlinked {
        Vec::new()
    } else {
        let path = AppDirs::installed().state.join("library-playlists.json");
        panel.stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        crate::addons::load_collections(&path)
    };
    lists.insert(
        0,
        Collection {
            source: "radio:likes".into(),
            title: "Radio likes".into(),
            owner: None,
            image: None,
            tracks: memory.likes.clone(),
        },
    );
    let (send, images) = mpsc::channel();
    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW)
        .with_position(pos2(-16000., -16000.))
        .with_active(false)
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_mouse_passthrough(true)
        .with_window_level(egui::WindowLevel::AlwaysOnBottom)
        .with_inner_size(vec2(686., 426.));
    eframe::run_native(
        WINDOW,
        eframe::NativeOptions {
            viewport,
            persist_window: false,
            ..Default::default()
        },
        Box::new(move |cc| {
            crate::theme::install(&cc.egui_ctx);
            Ok(Box::new(Tablet {
                engine,
                local: Default::default(),
                session,
                seq: 0,
                last_game: Instant::now(),
                last: Instant::now() - Duration::from_secs(2),
                refresh: false,
                bus: tablet_bus::Bus::open(session),
                clicks: 0,
                last_pointer: None,
                down: false,
                pixels: vec![0; tablet_bus::W * tablet_bus::H],
                last_render: Instant::now() - Duration::from_secs(2),
                shown: false,
                tuned: false,
                volume: 100,
                page: Page::Main,
                panel,
                selected_song: None,
                lists,
                memory,
                root,
                pending: None,
                cuts: false,
                failed: false,
                message: None,
                checkpoint: Instant::now(),
                away: None,
                surface: None,
                brand: cc.egui_ctx.load_texture(
                    "Vibefy",
                    brand_image((36. * cc.egui_ctx.pixels_per_point()).round() as u32),
                    Default::default(),
                ),
                badge: cc.egui_ctx.load_texture(
                    "Vibefy label",
                    brand_image(80),
                    Default::default(),
                ),
                recent: Default::default(),
                wheel_station: None,
                selected_cuts: cuts_only,
                browse: None,
                wheel_art: Default::default(),
                published: None,
                covers: Default::default(),
                requests: Default::default(),
                fetching: Default::default(),
                art_client: reqwest::Client::builder()
                    .timeout(Duration::from_secs(6))
                    .redirect(reqwest::redirect::Policy::none())
                    .build()
                    .ok(),
                slots: Arc::new(tokio::sync::Semaphore::new(3)),
                images,
                send,
            }))
        }),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn game_radio_has_private_full_level() {
        let root = std::env::temp_dir().join("radio-config-test");
        let c = config(&root);
        assert_eq!(c.initial_volume, u16::MAX);
        assert!(c.volume_dir.starts_with(root));
    }
}
