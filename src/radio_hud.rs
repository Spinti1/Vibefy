use super::{App, Player, Radio, mask, protocol};
use crate::player::{LocalState, RepeatMode};
use egui::{Align2, Color32 as C, FontId, Rect, pos2, vec2};
use std::time::{Duration, Instant};
#[derive(Default, Clone, Copy, PartialEq)]
enum Page {
    #[default]
    Main,
    Lists,
    Queue,
    Next,
}
#[derive(Default)]
pub(super) struct Hud {
    mode: u8,
    volume: u8,
    page: Page,
    index: usize,
    message: Option<(Instant, String)>,
    away: Option<(Instant, u64, u32)>,
}
fn clock(ms: u32) -> String {
    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
}
fn title(t: &crate::player::LocalTrack) -> &str {
    if t.title.is_empty() {
        &t.name
    } else {
        &t.title
    }
}
fn lists(app: &App) -> impl Iterator<Item = &crate::addons::Collection> {
    app.addons
        .collections
        .iter()
        .chain(app.personal.recommendations.radio_lists())
        .filter(|c| !c.tracks.is_empty())
}
fn liked(app: &App) -> bool {
    app.local.track.as_ref().is_some_and(|t| {
        app.source_collection(&app.liked_playlist_source())
            .is_some_and(|c| c.tracks.iter().any(|r| r.uri == t.uri))
    })
}
pub(crate) fn resume(q: &LocalState, mut ms: u64) -> Option<(usize, u32)> {
    let duration = q.playback_duration_ms() as u64;
    if duration == 0 {
        return None;
    }
    if q.repeat == RepeatMode::Track {
        return Some((q.queue_index, (ms % duration) as u32));
    }
    if ms < duration {
        return Some((q.queue_index, ms as u32));
    }
    ms -= duration;
    for i in q.upcoming_indices() {
        let len = q.queue_tracks.get(i)?.duration_ms as u64;
        if ms < len || len == 0 {
            return Some((i, if len == 0 { 0 } else { ms as u32 }));
        }
        ms -= len;
    }
    if q.repeat == RepeatMode::Context {
        let cycle = q
            .queue_tracks
            .iter()
            .map(|t| t.duration_ms as u64)
            .sum::<u64>();
        ms = ms.checked_rem(cycle)?;
        for (i, t) in q.queue_tracks.iter().enumerate() {
            if ms < t.duration_ms as u64 {
                return Some((i, ms as u32));
            }
            ms -= t.duration_ms as u64;
        }
    }
    None
}
impl Radio {
    pub(super) fn hud_open(&self) -> bool {
        self.hud.mode == 2
    }
    pub(super) fn observe(&mut self, app: &App, selected: bool) {
        let f = if cfg!(test) {
            None
        } else {
            protocol::read("hud-v1").filter(|h| h.session == self.session)
        };
        let mode = f.as_ref().map_or(0, |h| h.mode);
        if self.hud.mode != mode {
            self.hud.index = 0;
            self.hud.page = Page::Main;
            self.hud.message = None;
        }
        self.hud.mode = mode;
        self.hud.volume = f.as_ref().map_or(100, |h| h.seq.min(100) as u8);
        let live = app.settings.addons.radio_clock && f.is_some_and(|h| h.data == "radio");
        if !live {
            self.hud.away = None;
        }
        if self.tuned
            && !selected
            && live
            && self.intent
            && app.local.playback == crate::player::Playback::Playing
        {
            self.hud.away = Some((
                Instant::now(),
                app.local.track_sequence,
                app.local.position_now(),
            ));
        }
    }
    pub(super) fn return_live(&mut self, app: &App) -> bool {
        let Some((at, id, pos)) = self.hud.away.take() else {
            return false;
        };
        if id != app.local.track_sequence || at.elapsed() < Duration::from_secs(1) {
            return false;
        }
        let Some((index, position)) =
            resume(&app.local, pos as u64 + at.elapsed().as_millis() as u64)
        else {
            return false;
        };
        let Some(t) = app.local.queue_tracks.get(index) else {
            return false;
        };
        self.intent = true;
        self.failed = false;
        app.backend
            .player(Player::RadioJump(index, position, t.uri.clone()));
        true
    }
    pub(super) fn menu_key(&mut self, app: &mut App, key: u8) {
        if self.hud.mode != 2 {
            return;
        }
        let count = self.hud.count(app);
        let i = self.hud.index.min(count - 1);
        self.hud.message = None;
        if key != b'e' {
            self.hud.index = (i + if key == b'r' { 1 } else { count - 1 }) % count;
            return;
        }
        let q = &app.local;
        if self.hud.page != Page::Main && i == 0 {
            self.hud.open(Page::Main);
            return;
        }
        match self.hud.page {
            Page::Main => match i {
                0 if mask(app) & 1 != 0 => self.hud.open(Page::Lists),
                1 => self.hud.open(Page::Queue),
                2 => self.hud.open(Page::Next),
                3 if mask(app) == 3 && self.tuned => {
                    self.cuts = !self.cuts;
                    self.request(app, true);
                }
                4 => app.backend.player(Player::Shuffle(!q.shuffle)),
                5 => app.backend.player(Player::Repeat(q.repeat.next())),
                6 => {
                    let save = !liked(app);
                    let uri = q.track.as_ref().map(|t| t.uri.clone());
                    let done = uri.is_some_and(|u| app.set_personal_like(&u, save));
                    self.hud.note(if !done {
                        "Unavailable for this song"
                    } else if save {
                        "Liked"
                    } else {
                        "Removed from likes"
                    });
                }
                7 | 8 if q.track.is_some() && self.tuned => {
                    let now = q.position_now();
                    let pos = if i == 7 {
                        now.saturating_sub(10000)
                    } else {
                        now.saturating_add(10000)
                            .min(q.playback_duration_ms().saturating_sub(1))
                    };
                    app.backend.player(Player::Seek(pos));
                    self.hud.note(&clock(pos));
                }
                9 => {
                    app.settings.addons.radio_clock ^= true;
                    app.mark_settings_dirty();
                }
                _ => self.hud.note(if !self.tuned {
                    "Close menu and tap 8 to resume"
                } else {
                    "Enable station in Mods"
                }),
            },
            Page::Lists => {
                if !self.tuned {
                    self.hud.note("Close menu and tap 8 to resume");
                    return;
                }
                let entry = lists(app).nth(i - 1).cloned();
                if let Some(c) = entry {
                    if self.in_cuts {
                        app.backend.player(Player::LeaveCuts { play: false });
                    }
                    self.in_cuts = false;
                    self.cuts = false;
                    self.waiting = false;
                    self.intent = app.load_addon_tracks(c.tracks, 0, 0, true, Some(c.source));
                    self.failed = !self.intent;
                    self.hud.open(Page::Main);
                    self.hud.note(if self.failed {
                        "Playlist unavailable"
                    } else {
                        "Tuning in"
                    });
                }
            }
            Page::Queue | Page::Next => {
                if !self.tuned || self.waiting {
                    self.hud.note("Resume playback first");
                    return;
                }
                if let Some(index) = q.upcoming_indices().nth(i - 1)
                    && let Some(t) = q.queue_tracks.get(index)
                {
                    if self.hud.page == Page::Queue {
                        app.backend.player(Player::SkipTo(index));
                        self.failed = false;
                        self.intent = true;
                        self.hud.note("Playing selection");
                    } else {
                        app.backend.player(Player::RadioNext(index, t.uri.clone()));
                        self.hud.note("Moved to next");
                    }
                    self.hud.index = 0;
                }
            }
        }
    }
}
impl Hud {
    fn note(&mut self, s: &str) {
        self.message = Some((Instant::now(), s.to_owned()))
    }
    fn open(&mut self, page: Page) {
        self.page = page;
        self.index = 0;
    }
    fn count(&self, app: &App) -> usize {
        match self.page {
            Page::Main => 10,
            Page::Lists => 1 + lists(app).count(),
            _ => 1 + app.local.upcoming_indices().count(),
        }
    }
    fn label(&self, app: &App, i: usize) -> String {
        let q = &app.local;
        let on = |b| if b { "On" } else { "Off" };
        if self.page != Page::Main && i == 0 {
            return if self.count(app) == 1 {
                "Back   /   Nothing here yet"
            } else {
                "<   Back"
            }
            .into();
        }
        match self.page {
            Page::Lists => lists(app)
                .nth(i - 1)
                .map(|c| format!("{}   /   {}", c.title, c.tracks.len()))
                .unwrap_or_default(),
            Page::Queue | Page::Next => q
                .upcoming_indices()
                .nth(i - 1)
                .and_then(|n| q.queue_tracks.get(n))
                .map(|t| format!("{}   /   {}", title(t), t.artist_names()))
                .unwrap_or_default(),
            Page::Main => match i {
                0 => format!("Playlists    /    {}", lists(app).count()),
                1 => "Queue    /    Play now".into(),
                2 => "Choose next".into(),
                3 => if mask(app) != 3 {
                    "Station locked in Mods"
                } else if app.addons.radio.cuts {
                    "Switch to Vibefy"
                } else {
                    "Switch to JuiceWrld_Vault"
                }
                .into(),
                4 => format!("Shuffle    /    {}", on(q.shuffle)),
                5 => format!(
                    "Repeat    /    {}",
                    match q.repeat {
                        RepeatMode::Context => "All",
                        RepeatMode::Track => "One",
                        _ => "Off",
                    }
                ),
                6 => if liked(app) {
                    "Remove from Liked Songs"
                } else {
                    "Add to Liked Songs"
                }
                .into(),
                7 => "Rewind    /    10 sec".into(),
                8 => "Forward    /    10 sec".into(),
                _ => format!(
                    "While away    /    {}",
                    if app.settings.addons.radio_clock {
                        "Live clock"
                    } else {
                        "Pause"
                    }
                ),
            },
        }
    }
}

pub(super) fn show(app: &App, ctx: &egui::Context) {
    let r = &app.addons.radio;
    let h = &r.hud;
    if h.mode == 0 || ctx.embed_viewports() {
        return;
    }
    let expanded = h.mode == 2;
    let height = if expanded { 408. } else { 184. };
    let builder = egui::ViewportBuilder::default()
        .with_title("Vibefy gta 6 radio")
        .with_active(false)
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_mouse_passthrough(true)
        .with_window_level(egui::WindowLevel::AlwaysOnTop)
        .with_position(pos2(24., 72.))
        .with_inner_size(vec2(354., height));
    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of(("vi-radio", expanded)),
        builder,
        |ui, _| {
            use crate::ui::widgets;
            let p = ui.painter().clone();
            let ink = C::from_rgb(15, 13, 31);
            let pink = C::from_rgb(255, 98, 154);
            let mint = C::from_rgb(71, 246, 218);
            let white = C::WHITE;
            let muted = C::from_rgb(197, 191, 218);
            let accent = if r.cuts { pink } else { mint };
            let rect = |x, y, w, h| Rect::from_min_size(pos2(x, y), vec2(w, h));
            p.rect_filled(rect(0., 0., 354., height), 18, ink);
            p.rect_filled(rect(14., 16., 6., 14.), 3, accent);
            let text = |x, y, w: f32, size, color, s: &str| {
                let f = FontId::proportional(size);
                let mut line = s.chars().take(90).collect::<String>();
                while line.len() > 1
                    && p.layout_no_wrap(line.clone(), f.clone(), color).size().x > w - 14.
                {
                    line.pop();
                }
                if line.len() < s.len() {
                    line.push('…');
                }
                p.text(pos2(x, y), Align2::LEFT_CENTER, line, f, color);
            };
            text(
                28.,
                23.,
                220.,
                14.,
                accent,
                if r.cuts {
                    "JUICEVAULT   /   CUTS"
                } else {
                    "VIBEFY   /   RADIO"
                },
            );
            text(254., 23., 102., 13., white, &format!("VOL   {}%", h.volume));
            let q = &app.local;
            let t = q.track.as_ref();
            let cover = rect(14., 44., 62., 62.);
            p.rect_filled(cover, 9, C::from_rgb(48, 42, 70));
            widgets::paint_cover_with_thumbnail(
                ui,
                &app.palette,
                widgets::CoverSources {
                    requested: t.and_then(|t| t.art_url.as_deref().or(t.cover_url.as_deref())),
                    thumbnail: t.and_then(|t| t.art_small_url.as_deref()),
                    ..Default::default()
                },
                cover,
                9.,
                crate::theme::Icon::Music,
                Some(app.backend.art()),
            );
            text(
                89.,
                60.,
                263.,
                19.,
                white,
                if r.waiting {
                    "Tuning in…"
                } else if r.failed {
                    "Station unavailable"
                } else {
                    t.map_or("Choose a playlist", title)
                },
            );
            text(
                89.,
                89.,
                263.,
                14.,
                muted,
                &t.map(|t| t.artist_names()).unwrap_or_default(),
            );
            let pos = q.position_now();
            let len = q.playback_duration_ms();
            p.rect_filled(rect(15., 120., 324., 4.), 2, C::from_rgb(64, 57, 88));
            p.rect_filled(
                rect(
                    15.,
                    120.,
                    324. * (pos as f32 / len.max(1) as f32).min(1.),
                    4.,
                ),
                2,
                accent,
            );
            text(
                15.,
                140.,
                155.,
                12.,
                muted,
                &format!("{}   /   {}", clock(pos), clock(len)),
            );
            let status = if q.loading {
                "LOADING"
            } else if !r.tuned {
                "PAUSED"
            } else if q.playback == crate::player::Playback::Playing {
                "ON AIR"
            } else {
                "STANDBY"
            };
            text(261., 140., 98., 12., accent, status);
            if expanded {
                let n = h.count(app);
                let cursor = h.index.min(n - 1);
                let top = cursor.saturating_sub(2).min(n.saturating_sub(5));
                let section = match h.page {
                    Page::Main => "RADIO MENU",
                    Page::Lists => "PLAYLISTS",
                    Page::Queue => "PLAY NOW",
                    Page::Next => "PLAY NEXT",
                };
                let heading = format!("{}    /    {} of {}", section, cursor + 1, n);
                text(
                    15.,
                    169.,
                    330.,
                    13.,
                    accent,
                    h.message
                        .as_ref()
                        .filter(|(at, _)| at.elapsed() < Duration::from_secs(2))
                        .map_or(&heading, |(_, m)| m),
                );
                for i in top..n.min(top + 5) {
                    let y = 201. + (i - top) as f32 * 36.;
                    if i == cursor {
                        p.rect_filled(rect(12., y - 16., 330., 32.), 9, accent);
                    }
                    text(
                        23.,
                        y,
                        318.,
                        15.,
                        if i == cursor { ink } else { white },
                        &h.label(app, i),
                    );
                }
            }
            text(
                15.,
                height - 20.,
                336.,
                13.,
                muted,
                if expanded {
                    "7 / 9   Move     8   Select     Hold 8   Close     - / =   Vol"
                } else {
                    "7   Prev     8   Play / Pause     9   Next     Hold 8   Menu"
                },
            );
        },
    );
}
#[cfg(test)]
pub(super) fn exercise_menu(r: &mut Radio, app: &mut App) {
    r.hud.mode = 2;
    r.menu_key(app, b'l');
    assert_eq!(r.hud.index, 9);
    r.menu_key(app, b'r');
    r.menu_key(app, b'e');
    assert!(r.hud.page == Page::Lists);
    r.menu_key(app, b'e');
    assert!(r.hud.page == Page::Main);
    assert!(app.backend.take_player_commands().is_empty());
    for _ in 0..4 {
        r.menu_key(app, b'r');
    }
    r.menu_key(app, b'e');
    assert_eq!(
        app.backend.take_player_commands(),
        [Player::Shuffle(!app.local.shuffle)]
    );
    r.hud.mode = 0;
    r.menu_key(app, b'e');
    assert!(app.backend.take_player_commands().is_empty());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radio_hud_clock_uses_real_queue() {
        let mut q = LocalState::default();
        let t = crate::player::LocalTrack {
            duration_ms: 60000,
            ..Default::default()
        };
        q.track = Some(t.clone());
        q.queue_tracks = vec![t; 4];
        q.shuffle = true;
        q.shuffle_upcoming = Some(vec![3, 1, 2]);
        assert_eq!(resume(&q, 65000), Some((3, 5000)));
        assert_eq!(resume(&q, 240000), None);
        q.repeat = RepeatMode::Track;
        assert_eq!(resume(&q, 125000), Some((0, 5000)));
        q.repeat = RepeatMode::Context;
        assert_eq!(resume(&q, 245000), Some((0, 5000)));
    }
}
