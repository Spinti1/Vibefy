//! Dedicated radio process. Only the installed playlist catalogue is shared, read-only.
use crate::{
    addons::Collection,
    paths::AppDirs,
    player::{
        Engine, LoadSpec, LocalState, LocalTrack, Playback, PlayerCommand as Player, RepeatMode,
    },
};
#[path = "../mods/vibefy-radio/protocol.rs"]
mod protocol;
use egui::{Color32 as C, FontId, Rect, pos2, vec2};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Main,
    Lists,
    Queue,
    Next,
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Memory {
    source: String,
    uri: String,
    offset: u32,
    likes: Vec<LocalTrack>,
    live: bool,
    shuffle: bool,
    repeat: String,
}
struct Tablet {
    engine: Engine,
    local: LocalState,
    session: u64,
    seq: u64,
    last: Instant,
    refresh: bool,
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
    cover: Option<(String, egui::TextureHandle)>,
    loading: String,
    images: mpsc::Receiver<(String, egui::ColorImage)>,
    send: mpsc::Sender<(String, egui::ColorImage)>,
}
fn clock(ms: u32) -> String {
    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
}
fn title(t: &LocalTrack) -> &str {
    if t.title.is_empty() {
        &t.name
    } else {
        &t.title
    }
}
fn lists(t: &Tablet) -> impl Iterator<Item = &Collection> {
    t.lists.iter().filter(|l| !l.tracks.is_empty())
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
    c.device_name = "Vibefy Radio".into();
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
            && self.local.track.is_some()
            && self
                .local
                .queue_tracks
                .iter()
                .any(|s| Some(&s.uri) == self.local.track.as_ref().map(|t| &t.uri))
        {
            self.memory.offset = self.local.position_now();
            self.memory.uri = self.local.track.as_ref().unwrap().uri.clone();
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
        if c.tracks.is_empty() || !self.tuned {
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
        self.memory.uri = c.tracks[index.unwrap_or(0)].uri.clone();
        self.memory.offset = pos;
        self.failed = false;
        self.cmd(Player::Load(LoadSpec {
            play: true,
            autoplay: true,
            position_ms: pos,
            offset_index: Some(index.unwrap_or(0) as u32),
            shuffle: Some(self.memory.shuffle),
            repeat: Some(RepeatMode::from_api(&self.memory.repeat)),
            queue_tracks: c.tracks,
            ..Default::default()
        }))
    }
    fn resume(&mut self) {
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
            self.station()
        }
    }
    fn station(&mut self) {
        if self.cuts {
            self.cmd(Player::LeaveCuts { play: self.tuned });
            self.cuts = false;
            return;
        }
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
                title: "Cuts".into(),
                owner: None,
                image: None,
                tracks: c.rows("cut").cloned().collect(),
            }));
        });
    }
    fn input(&mut self, action: Action) {
        let mut tap = "stay".to_string();

        match action {
            Action::Tap(s) => tap = s,
            Action::Tab(p) => self.page = p,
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
            Action::Select(Page::Main, 4) => self.cmd(Player::Shuffle(!self.local.shuffle)),
            Action::Select(Page::Main, 5) => self.cmd(Player::Repeat(self.local.repeat.next())),
            Action::Select(_, _) if !self.tuned => {
                self.message = Some((Instant::now(), "Resume the radio first".into()))
            }
            Action::Select(Page::Main, 3) => self.station(),
            Action::Select(Page::Lists, i) => {
                let c = lists(self).nth(i - 1).cloned();
                if let Some(c) = c {
                    self.pending = None;
                    if self.cuts {
                        self.station()
                    }
                    self.play(c, false);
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
                        self.cmd(Player::SkipTo(n))
                    }
                }
            }
            _ => {}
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
        if let Some(s) = self.engine.jam_state().upgrade() {
            let s = s.lock().unwrap();
            if std::mem::take(&mut self.refresh)
                || s.track_sequence != self.local.track_sequence
                || self.local.queue_index != s.queue_index
                || self.local.queue_tracks.len() != s.queue_tracks.len()
                || s.shuffle != self.local.shuffle
                || self.seq != f.seq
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
        let visible = hud.mode > 0;
        if visible != self.shown {
            self.shown = visible;
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(!visible));
            if visible {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(anchor(
                    ctx.pixels_per_point(),
                )));
            }
            ctx.request_repaint();
        }
        self.volume = hud.seq.min(100) as u8;
        if hud.data == "suspended" || hud.data == "pausedtablet" {
            self.away = None;
        }
        if self.tuned != (f.mode == 1) {
            self.tuned = f.mode == 1;
            if self.tuned {
                self.resume()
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
                    b'p' => self.cmd(Player::Previous),
                    b'n' => self.cmd(Player::Next),
                    b'c' => self.station(),
                    b't' => self.resume(),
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
        if visible {
            self.art(ctx)
        }
    }
    fn art(&mut self, ctx: &egui::Context) {
        let Some(url) = self.local.track.as_ref().and_then(|t| {
            t.art_url
                .as_ref()
                .or(t.cover_url.as_ref())
                .or(t.art_small_url.as_ref())
        }) else {
            self.cover = None;
            self.loading.clear();
            return;
        };
        while let Ok((id, image)) = self.images.try_recv() {
            if &id == url {
                self.cover = Some((
                    id,
                    ctx.load_texture("radio-cover", image, Default::default()),
                ))
            }
        }
        if self.loading == *url {
            return;
        }
        self.cover = None;
        self.loading = url.clone();
        let url = url.clone();
        let tx = self.send.clone();
        tokio::spawn(async move {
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
            let Ok(client) = reqwest::Client::builder()
                .timeout(Duration::from_secs(6))
                .redirect(reqwest::redirect::Policy::none())
                .build()
            else {
                return;
            };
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
        });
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
fn cover(app: &Tablet, ui: &mut egui::Ui, t: Option<&LocalTrack>, r: Rect, radius: f32) {
    ui.painter().rect_filled(r, radius, TILE);
    if let Some((_, image)) = &app.cover
        && t.is_some()
        && t == app.local.track.as_ref()
    {
        egui::Image::new(image)
            .corner_radius(radius)
            .paint_at(ui, r);
    } else {
        paint_icon(ui, Icon::Radio, r, r.width() * 0.45, DIM);
    }
}
// Only change our own tablet's activation style. A pointer click must not
// switch the foreground application and suspend the car radio.
fn no_activate() {
    let name: Vec<u16> = WINDOW.encode_utf16().chain([0]).collect();
    unsafe {
        let hwnd = win::FindWindowW(std::ptr::null(), name.as_ptr());
        let mut pid = 0;
        if hwnd.is_null()
            || win::GetWindowThreadProcessId(hwnd, &mut pid) == 0
            || pid != std::process::id()
        {
            return;
        }
        let flags = win::GetWindowLongW(hwnd, win::GWL_EXSTYLE);
        if flags & win::WS_EX_NOACTIVATE as i32 == 0 {
            win::SetWindowLongW(hwnd, win::GWL_EXSTYLE, flags | win::WS_EX_NOACTIVATE as i32);
        }
    }
}
fn anchor(scale: f32) -> egui::Pos2 {
    let mut bounds = windows_sys::Win32::Foundation::RECT::default();
    unsafe {
        let hwnd = win::GetForegroundWindow();
        if !hwnd.is_null() && win::GetWindowRect(hwnd, &mut bounds) != 0 {
            return pos2(
                bounds.left as f32 / scale
                    + ((bounds.right - bounds.left) as f32 / scale - 686.).max(0.) * 0.92,
                bounds.top as f32 / scale
                    + ((bounds.bottom - bounds.top) as f32 / scale - 426.).max(0.) * 0.65,
            );
        }
    }
    pos2(24., 72.)
}
enum Action {
    Tap(String),
    Select(Page, usize),
    Tab(Page),
    Seek(u32),
}
fn draw(app: &Tablet, ui: &mut egui::Ui) -> Option<Action> {
    let r = app;
    let h = app;
    let q = &app.local;
    let t = q.track.as_ref();
    let p = ui.painter().clone();
    let accent = if r.cuts {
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
    for (a, b) in [((36., 36.), (44., 50.)), ((44., 50.), (54., 34.))] {
        p.line_segment(
            [pos2(a.0, a.1), pos2(b.0, b.1)],
            egui::Stroke::new(5., accent),
        );
    }
    text(ui, 62., 42., 85., 19., WHITE, "vibefy");
    let playing = r.tuned && q.playback == crate::player::Playback::Playing;
    p.circle_filled(pos2(152., 42.), 3., if playing { accent } else { DIM });
    text(
        ui,
        162.,
        42.,
        100.,
        12.,
        DIM,
        if q.loading || r.pending.is_some() {
            "TUNING"
        } else if playing {
            "ON AIR"
        } else {
            "PAUSED"
        },
    );
    let station = rect(311., 26., 157., 32.);
    p.rect_filled(station, 16, TILE);
    paint_icon(ui, Icon::Radio, rect(320., 30., 24., 24.), 16., accent);
    text(
        ui,
        350.,
        42.,
        114.,
        13.,
        WHITE,
        if r.cuts {
            "JuiceVault Cuts"
        } else {
            "Vibefy Radio"
        },
    );
    if ui
        .interact(station, ui.id().with("station"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        action = Some(Action::Select(Page::Main, 3))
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
            t.map_or("Choose a playlist", title)
        },
    );
    text(
        ui,
        43.,
        290.,
        210.,
        13.,
        DIM,
        &t.map(|x| x.artist_names()).unwrap_or_default(),
    );
    let saved = liked(app);
    if button(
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
    ) {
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
    if button(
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
        action = Some(Action::Tap("toggle".into()))
    }
    if button(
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
    let page = if h.page == Page::Lists || h.page == Page::Main {
        Page::Lists
    } else {
        Page::Queue
    };
    for (i, (tab, label)) in [(Page::Lists, "Playlists"), (Page::Queue, "Up next")]
        .into_iter()
        .enumerate()
    {
        let x = 311. + i as f32 * 110.;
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
    let live = app.memory.live;
    if button(
        ui,
        "live",
        rect(546., 74., 34., 34.),
        Icon::Clock,
        if live { accent } else { DIM },
        TILE,
        16.,
    ) {
        action = Some(Action::Select(Page::Main, 9))
    }
    text(
        ui,
        586.,
        91.,
        79.,
        12.,
        DIM,
        if live { "Live clock" } else { "Pause away" },
    );
    let count = if page == Page::Lists {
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
            if page == Page::Queue {
                "No more tracks in queue"
            } else {
                "No saved playlists yet"
            },
        );
    }
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(rect(310., 119., 348., 249.)),
        |ui| {
            ui.set_clip_rect(rect(310., 119., 348., 249.));
            ui.spacing_mut().item_spacing.y = 4.;
            egui::ScrollArea::vertical()
                .id_salt(("tablet", page == Page::Lists))
                .max_height(249.)
                .show_rows(ui, 46., count, |ui, range| {
                    let mut collections = lists(app).skip(range.start);
                    let mut tracks = q.upcoming_indices().skip(range.start);
                    for i in range {
                        let (song, name, by) = if page == Page::Lists {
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
                        p.with_clip_rect(ui.clip_rect()).rect_filled(
                            row,
                            9,
                            if hit.hovered() {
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
                            WHITE,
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
                            if page == Page::Lists {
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
            if page == Page::Queue {
                format!("{count} upcoming   ·   +   Play next")
            } else {
                format!("{count} playlists")
            }
        });
    text(ui, 316., 385., 334., 12., accent, &status);
    action
}

impl eframe::App for Tablet {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(f) = fresh(self.session) {
            self.sync(ctx, f)
        } else {
            self.cmd(Player::SetPlaying(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(if self.shown { 75 } else { 120 }));
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if self.shown {
            no_activate();
            if let Some(action) = draw(self, ui) {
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
    let root = PathBuf::from(local).join("VibefyRadio").join("player");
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
    let mut lists =
        crate::addons::load_collections(&AppDirs::installed().state.join("library-playlists.json"));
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
        .with_active(false)
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_mouse_passthrough(true)
        .with_window_level(egui::WindowLevel::AlwaysOnTop)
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
                last: Instant::now() - Duration::from_secs(2),
                refresh: false,
                shown: false,
                tuned: false,
                volume: 100,
                page: Page::Main,
                lists,
                memory,
                root,
                pending: None,
                cuts: false,
                failed: false,
                message: None,
                checkpoint: Instant::now(),
                away: None,
                cover: None,
                loading: String::new(),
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
