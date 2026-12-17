//! Controller for the separately installed VIctory radio plugin.
#[path = "../mods/vibefy-radio/protocol.rs"]
mod protocol;

use crate::{
    app::App,
    backend::Command,
    player::{Playback, PlayerCommand as Player},
    theme::{self, Icon},
};
use protocol::{APP, Frame, GAME};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Radio {
    pub locked: bool,
    session: u64,
    ignored: u64,
    seq: u64,
    cuts: bool,
    pub(crate) in_cuts: bool,
    tuned: bool,
    intent: bool,
    waiting: bool,
    failed: bool,
    last_poll: Option<Instant>,
    last_status: Option<(Frame, Instant)>,
}

fn controls(frame: &Frame, seen: u64) -> impl Iterator<Item = u8> + '_ {
    let count = frame.seq.saturating_sub(seen).min(frame.data.len() as u64) as usize;
    frame.data.bytes().skip(frame.data.len() - count)
}

fn mask(app: &App) -> u8 {
    // Installing the native bridge is itself opt-in. User overrides persist.
    let prefs = &app.settings.addons;
    u8::from(prefs.game_radio.unwrap_or(true)) | (u8::from(prefs.cuts_radio.unwrap_or(true)) << 1)
}

impl Radio {
    fn request(&mut self, app: &mut App, play: bool) {
        self.intent = play;
        self.failed = false;
        self.waiting = false;
        if !self.cuts && self.in_cuts {
            app.backend.player(Player::LeaveCuts { play });
            self.in_cuts = false;
        } else if play && self.cuts && !self.in_cuts {
            if !matches!(app.local.playback, Playback::Paused | Playback::Stopped) {
                app.backend.player(Player::SetPlaying(false));
            }
            self.waiting = true;
            let index = &mut app.addons.juice_catalog;
            if !index.pending && index.data.as_ref().is_none_or(|d| d.stale()) {
                index.pending = true;
                index.error = None;
                app.backend.send(Command::LoadJuiceCatalog(index.revision));
            }
        } else if !play || app.local.track.is_some() {
            app.backend.player(Player::SetPlaying(play));
        }
    }

    fn release(&mut self, app: &App) {
        if self.locked {
            if self.in_cuts {
                app.backend.player(Player::LeaveCuts { play: false });
            } else if self.tuned {
                app.backend.player(Player::SetPlaying(false));
            }
        }
        *self = Self {
            ignored: self.ignored,
            last_poll: self.last_poll,
            ..Default::default()
        };
    }

    fn reply(&mut self, frame: Frame) -> bool {
        if self
            .last_status
            .as_ref()
            .is_some_and(|(prev, at)| prev == &frame && at.elapsed() < Duration::from_millis(800))
        {
            return true;
        }
        if !cfg!(test) && protocol::write(APP, &frame).is_err() {
            return false;
        }
        self.last_status = Some((frame, Instant::now()));
        true
    }

    fn step(&mut self, app: &mut App, frame: Frame) {
        if self.session != frame.session {
            self.release(app);
            self.session = frame.session;
            self.seq = frame.seq;
        }
        let enabled = mask(app);
        let remote = app.addons.jam.is_some()
            || app.device_sync.as_ref().is_some_and(|s| {
                s.snapshot()
                    .is_some_and(|snap| snap.state.output.as_ref().is_some_and(|id| id != &s.id))
            });
        if enabled == 0 || self.ignored == frame.session || !app.local_ready || remote {
            self.release(app);
            self.reply(Frame {
                session: frame.session,
                seq: frame.seq,
                mode: 0,
                data: if remote { "remote" } else { "disabled" }.into(),
            });
            return;
        }
        if !self.locked {
            app.save_state();
            self.locked = true;
            // Exit Connect for the local game only. Never send Cuts or game
            // transport to a phone or an active Jam.
            app.device_sync = None;
            self.cuts = enabled == 2 || (enabled == 3 && app.local.track.is_none());
            if frame.mode == 0 {
                self.request(app, false);
            }
        }
        let selected = frame.mode == 1;
        if selected != self.tuned {
            self.tuned = selected;
            self.request(app, selected);
        }
        if selected {
            for button in controls(&frame, self.seq) {
                match button {
                    b'v' | b'j' if enabled & (if button == b'j' { 2 } else { 1 }) != 0 => {
                        self.cuts = button == b'j';
                        self.request(app, true);
                    }
                    b'c' if enabled == 3 => {
                        self.cuts = !self.cuts;
                        self.request(app, true);
                    }
                    b't' => {
                        let playing = self.waiting
                            || (!self.failed
                                && matches!(
                                    app.local.playback,
                                    Playback::Loading | Playback::Playing
                                ));
                        self.request(app, !playing);
                    }
                    b'p' | b'n' if !self.waiting && self.cuts == self.in_cuts => {
                        self.failed = false;
                        self.intent = true;
                        app.backend.player(if button == b'n' {
                            Player::Next
                        } else {
                            Player::Previous
                        });
                    }
                    _ => {}
                }
            }
        }
        self.seq = self.seq.max(frame.seq);
        if self.waiting && self.intent && self.tuned {
            let catalog = &app.addons.juice_catalog;
            if let Some(data) = &catalog.data {
                let mut tracks: Vec<_> = data.rows("cut").cloned().collect();
                self.waiting = false;
                if tracks.is_empty() {
                    self.failed = true;
                } else {
                    use rand::seq::SliceRandom;
                    tracks.shuffle(&mut rand::rng());
                    app.backend.player(Player::StartCuts(tracks));
                    self.in_cuts = true;
                }
            } else if !catalog.pending {
                self.failed = true;
                self.waiting = false;
            }
        }
        let status = if !self.tuned {
            "off"
        } else if self.failed || (self.intent && app.local.error.is_some() && !app.local.loading) {
            "error"
        } else if self.waiting || app.local.loading {
            "load"
        } else if !self.intent {
            "pause"
        } else if app.local.track.is_none() {
            "empty"
        } else if app.local.playback == Playback::Playing {
            "play"
        } else {
            "pause"
        };
        let channel = if self.cuts { 'c' } else { 'v' };
        if !self.reply(Frame {
            session: self.session,
            seq: self.seq,
            mode: enabled,
            data: format!("{channel}{status}"),
        }) {
            self.release(app);
        }
    }
}

pub fn tick(app: &mut App, ctx: &egui::Context) {
    if cfg!(test) {
        return;
    }
    let delay = Duration::from_millis(if app.addons.radio.locked { 100 } else { 900 });
    ctx.request_repaint_after(delay);
    if app
        .addons
        .radio
        .last_poll
        .is_some_and(|at| at.elapsed() < delay)
    {
        return;
    }
    let mut radio = std::mem::take(&mut app.addons.radio);
    radio.last_poll = Some(Instant::now());
    match protocol::read(GAME) {
        Some(frame) => radio.step(app, frame),
        None if radio.locked => radio.release(app),
        None => {}
    }
    app.addons.radio = radio;
}

pub fn connected_panel(app: &mut App, ui: &mut egui::Ui) {
    let p = app.palette;
    ui.add_space((ui.available_height() * 0.22).max(10.));
    ui.vertical_centered(|ui| {
        let r = &app.addons.radio;
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(56.), egui::Sense::hover());
        theme::paint_icon(ui, Icon::Radio, rect, 48., p.accent);
        theme::text(ui, "Connected to VIctory", theme::bold(26.), p.text);
        ui.add_space(6.);
        ui.label("Playback controls are in the game while the radio is connected.");
        ui.add_space(14.);
        let title = if r.cuts {
            "JuiceVault Cuts"
        } else {
            "Vibefy Radio"
        };
        theme::text(ui, title, theme::bold(18.), p.accent);
        ui.label(if !r.tuned {
            "Select Vibefy on the radio wheel."
        } else if r.waiting {
            "Loading Cut Files…"
        } else if r.failed {
            "Cuts unavailable. Press 8 to retry."
        } else {
            app.local
                .track
                .as_ref()
                .map_or("No track selected", |t| t.title.as_str())
        });
        ui.add_space(16.);
        ui.label("7   Previous        8   Play / Pause        9   Next");
        ui.label("Hold 8 for stations. Move with 7 or 9 and select with 8.");
        ui.label(
            "Hold D-pad left   ·   Y  Station     X  Previous     A  Play / Pause     B  Next",
        );
        ui.add_space(24.);
        if theme::soft_button(ui, &p, None, "Disconnect for this game session", false).clicked() {
            let mut r = std::mem::take(&mut app.addons.radio);
            r.ignored = r.session;
            r.release(app);
            app.addons.radio = r;
        }
    });
}

#[cfg(test)]
pub(crate) fn check_controller(app: &mut App) {
    let mut radio = Radio::default();
    app.local_ready = true;
    app.local.track = Some(crate::player::LocalTrack {
        uri: "vibefy:youtube:abcdefghijk".into(),
        ..Default::default()
    });
    app.backend.take_player_commands();
    let mut frame = Frame {
        session: 33,
        mode: 1,
        ..Default::default()
    };
    radio.step(app, frame.clone());
    assert!(radio.locked);
    assert_eq!(
        app.backend.take_player_commands(),
        [Player::SetPlaying(true)]
    );
    app.local.playback = Playback::Loading;
    for _ in 0..50 {
        radio.step(app, frame.clone());
    }
    assert!(app.backend.take_player_commands().is_empty());
    frame.seq = 1;
    frame.data = "t".into();
    radio.step(app, frame.clone());
    radio.step(app, frame.clone());
    assert_eq!(
        app.backend.take_player_commands(),
        [Player::SetPlaying(false)]
    );
    app.local.playback = Playback::Paused;
    frame.seq = 3;
    frame.data = "tnp".into();
    radio.step(app, frame.clone());
    assert_eq!(
        app.backend.take_player_commands(),
        [Player::Next, Player::Previous]
    );
    frame.seq = 4;
    frame.data = "c".into();
    app.addons.juice_catalog.data = Some(
        crate::juice_catalog::Catalog::from_response(&serde_json::json!({"songs":[
            {"id":"aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa","title":"Cut","category":"cut"},
            {"id":"bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb","title":"Stem","category":"stem"}
        ]}))
        .unwrap(),
    );
    radio.step(app, frame.clone());
    assert!(
        matches!(app.backend.take_player_commands().as_slice(),[Player::StartCuts(q)] if q.len()==1 && q[0].title=="Cut")
    );
    radio.step(app, frame.clone());
    assert!(app.backend.take_player_commands().is_empty());
    radio.release(app);
    assert_eq!(
        app.backend.take_player_commands(),
        [Player::LeaveCuts { play: false }]
    );
    assert!(!radio.locked);
    app.settings.addons.game_radio = Some(false);
    app.settings.addons.cuts_radio = Some(false);
    radio.step(app, frame);
    assert!(!radio.locked);
    assert!(app.backend.take_player_commands().is_empty());
}

pub fn cards(app: &mut App, ui: &mut egui::Ui, filter: &str) {
    let p = app.palette;
    for (cuts, title, description, icon) in [
        (
            false,
            "Vibefy Radio",
            "Play your current queue in VIctory.",
            Icon::Radio,
        ),
        (
            true,
            "JuiceVault Cuts Radio",
            "Shuffle Cut Files only. Your main queue is kept.",
            Icon::Disc,
        ),
    ] {
        if !format!("{title} {description} game controller")
            .to_lowercase()
            .contains(filter)
        {
            continue;
        }
        egui::Frame::new()
            .fill(p.surface)
            .stroke(egui::Stroke::new(1., p.outline))
            .corner_radius(14)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(36.), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, 10., p.accent.gamma_multiply(0.13));
                    theme::paint_icon(ui, icon, rect, 22., p.accent);
                    let mut active = mask(app) & (if cuts { 2 } else { 1 }) != 0;
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 110.).max(100.));
                        theme::text(ui, title, theme::bold(17.), p.text);
                        ui.label(egui::RichText::new(description).color(p.secondary));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::soft_button(
                            ui,
                            &p,
                            None,
                            if active { "Enabled" } else { "Enable" },
                            active,
                        )
                        .clicked()
                        {
                            active = !active;
                            if cuts {
                                app.settings.addons.cuts_radio = Some(active);
                            } else {
                                app.settings.addons.game_radio = Some(active);
                            }
                            app.mark_settings_dirty();
                        }
                    });
                });
            });
        ui.add_space(8.);
    }
    if filter.is_empty() || "radio juicevault game victory".contains(filter) {
        ui.horizontal_wrapped(|ui| {
            ui.small("VIctory radio  ·  Hold 8 for stations  ·  7 / 9 to move  ·  8 to select");
            ui.menu_button("Controls", |ui| {
                ui.label("Choose Vibefy on the radio wheel.");
                ui.label("Hold D-pad left and press");
                ui.label("LB / L1             Controller menu");
                ui.label("Y / Triangle    Change station");
                ui.label("A / Cross        Play or pause");
                ui.label("X / Square      Previous");
                ui.label("B / Circle        Next");
                ui.separator();
                ui.label("7  Previous     8  Play / Pause     9  Next");
                ui.label("Number row or NumPad with Num Lock on.");
            });
            if app.addons.radio.ignored != 0 && ui.button("Reconnect").clicked() {
                app.addons.radio.ignored = 0;
            }
        });
    }
}
