//! Controller for the separately installed VIctory radio plugin.
#[path = "radio_hud.rs"]
mod hud;
#[path = "../mods/vibefy-radio/protocol.rs"]
mod protocol;
pub(crate) use hud::resume as live_position;

use crate::{
    app::App,
    backend::Command,
    player::{Playback, PlayerCommand as Player},
    theme::{self, Icon},
};
use protocol::Frame;
const APP: &str = "player-v2";
const GAME: &str = "wheel-v2";
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Radio {
    pub locked: bool,
    hud: hud::Hud,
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
        self.observe(app, selected);
        if selected != self.tuned {
            self.tuned = selected;
            if !selected || !self.return_live(app) {
                self.request(app, selected);
            }
        }
        if selected || self.hud_open() {
            for button in controls(&frame, self.seq) {
                match button {
                    b'l' | b'r' | b'e' => self.menu_key(app, button),
                    _ if !selected => {}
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
    let delay = Duration::from_millis(if app.addons.radio.locked { 80 } else { 900 });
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
    let signal = protocol::read(GAME);
    app.addons.radio_installer.live = signal.is_some() || protocol::read(protocol::GAME).is_some();
    match signal {
        Some(frame) => radio.step(app, frame),
        None if radio.locked => radio.release(app),
        None => {}
    }
    app.addons.radio = radio;
}

pub fn connected_panel(app: &mut App, ui: &mut egui::Ui) {
    hud::show(app, ui.ctx());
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
        ui.label(
            "Hold 8 for playlists and queue. Use - / = for volume. Tap 8 to resume after Esc or Alt+Tab.",
        );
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
    hud::exercise_menu(&mut radio, app);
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

pub fn details(cuts: bool) -> (&'static str, &'static str) {
    if cuts {
        (
            "JuiceVault Cuts Radio",
            "Tap the station name on the radio tablet to switch to Cuts.",
        )
    } else {
        (
            "Vibefy Radio",
            "Standalone player and tablet. Select Vibefy on the radio wheel.",
        )
    }
}

pub fn enabled(app: &App, cuts: bool) -> bool {
    mask(app) & (if cuts { 2 } else { 1 }) != 0
}

#[derive(Default)]
pub(crate) struct Installer {
    picker: Option<std::thread::JoinHandle<std::io::Result<Option<std::path::PathBuf>>>>,
    checked: Option<Instant>,
    copied: bool,
    live: bool,
    chosen: Option<std::path::PathBuf>,
    job: Option<std::thread::JoinHandle<std::io::Result<bool>>>,
    cuts: bool,
    last: Option<std::path::PathBuf>,
}

fn choose(app: &mut App, cuts: bool, manual: bool) {
    let state = &mut app.addons.radio_installer;
    state.cuts = cuts;
    let last = state.last.clone();
    state.picker = Some(std::thread::spawn(move || {
        if !manual
            && let Ok(Some(folder)) = crate::radio_install::default_mods()
            && folder
                .parent()
                .is_some_and(|p| p.join("victory-amd.exe").is_file())
        {
            return Ok(Some(folder));
        }
        let mut picker =
            rfd::FileDialog::new().set_title("Choose VIctory, Vodka, LarpCity or the mods folder");
        if let Some(dir) = last
            .filter(|p| p.is_dir())
            .or_else(crate::radio_install::default_root)
        {
            picker = picker.set_directory(dir);
        }
        picker
            .pick_folder()
            .map(|p| crate::radio_install::destination(&p))
            .transpose()
    }));
}

fn set_enabled(app: &mut App, cuts: bool, value: bool) {
    if cuts {
        app.settings.addons.cuts_radio = Some(value);
    } else {
        app.settings.addons.game_radio = Some(value);
    }
    app.mark_settings_dirty();
}

pub fn status(app: &App, cuts: bool) -> &'static str {
    if !enabled(app, cuts) {
        "Disabled"
    } else if app.addons.radio.locked {
        "Connected to game"
    } else if app.addons.radio_installer.copied {
        "Installed · waiting for game"
    } else {
        "Plugin not verified"
    }
}

pub fn buttons(app: &mut App, ui: &mut egui::Ui, cuts: bool) {
    let p = app.palette;
    let active = enabled(app, cuts);
    let state = &app.addons.radio_installer;
    let copied = state.copied;
    let busy = state.job.is_some() || state.picker.is_some() || state.chosen.is_some();
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(!busy, |ui| {
            if theme::soft_button(ui, &p, None, "Install for game", true).clicked() {
                choose(app, cuts, false);
            }
        });
        if theme::soft_button(
            ui,
            &p,
            None,
            if active { "Disable" } else { "Enable" },
            false,
        )
        .clicked()
        {
            set_enabled(app, cuts, !active);
        }
    });
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        ui.menu_button("Check radio", |ui| {
            ui.set_max_width(290.);
            if app.addons.radio_installer.live {
                ui.label("The game is communicating with Vibefy. Look for one Vibefy slot. Hold 8 to switch stations.");
            } else if copied {
                ui.label("Plugin found, no signal from the game. Load a save using the same VIctory launcher. Check ASI support and game build 1.0.2.1.");
            } else {
                ui.label("Choose Install for game, then select the game folder containing the engine executable or its mods folder.");
            }
        });
        ui.menu_button("Controls", |ui| {
            ui.label("7   Previous     8   Play / Pause     9   Next");
            ui.label(
                "Hold 8 for stations. Use - / = for volume. Tap 8 to resume after Esc or Alt+Tab.",
            );
            ui.label("Number row or NumPad with Num Lock on.");
            ui.separator();
            ui.label("Hold D-pad left and press");
            ui.label("LB / L1    Controller menu");
            ui.label("Y / Triangle    Change station");
            ui.label("A / Cross    Play or pause");
            ui.label("X / Square    Previous");
            ui.label("B / Circle    Next");
        });
        if app.addons.radio.ignored != 0 && ui.button("Reconnect").clicked() {
            app.addons.radio.ignored = 0;
        }
    });
}

pub fn installer(app: &mut App, ctx: &egui::Context) {
    let state = &mut app.addons.radio_installer;
    if state
        .checked
        .is_none_or(|t| t.elapsed() > Duration::from_secs(8))
    {
        state.checked = Some(Instant::now());
        state.copied = crate::radio_install::default_mods()
            .ok()
            .flatten()
            .or_else(|| state.last.clone())
            .is_some_and(|p| crate::radio_install::installed(&p));
    }
    if state.job.is_some() || state.picker.is_some() {
        ctx.request_repaint_after(Duration::from_millis(100));
    }
    if state.picker.as_ref().is_some_and(|p| p.is_finished()) {
        match state.picker.take().unwrap().join() {
            Ok(Ok(folder)) => state.chosen = folder,
            Ok(Err(e)) => {
                app.toast_error(e.to_string());
                return;
            }
            Err(_) => {
                app.toast_error("Could not open folder picker.");
                return;
            }
        }
    }
    if state.job.as_ref().is_some_and(|p| p.is_finished()) {
        let cuts = state.cuts;
        let result = state.job.take().unwrap().join();
        match result {
            Ok(Ok(new)) => {
                state.copied = true;
                set_enabled(app, cuts, true);
                app.toast(if new {
                    "Plugin copied. Start the game and look for the Vibefy station."
                } else {
                    "Plugin verified. Start the game from this launcher with ASI support."
                });
            }
            Ok(Err(e)) => app.toast_error(format!("Radio installation failed. {e}")),
            Err(_) => app.toast_error("Radio installation failed."),
        }
        return;
    }
    let Some(folder) = state.chosen.clone() else {
        return;
    };
    let mut open = true;
    let mut cancel = false;
    let mut change = false;
    let mut install = false;
    egui::Window::new(format!("Install {}", details(state.cuts).0))
        .id(egui::Id::new("radio-folder-confirm"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(390.)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_max_width(390.);
            if let Some(name) = folder
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .filter(|s| {
                    s.starts_with('v') && s.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
                })
            {
                ui.strong(format!("VIctory AMD by Bogdy · {name}"));
            }
            ui.label(
                "Close the game first. Both stations share one Vibefy slot. Hold 8 to switch.",
            );
            ui.add_space(8.);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(folder.join("vi_radio.asi").display().to_string())
                        .color(app.palette.accent),
                )
                .wrap(),
            );
            ui.collapsing("VI Radio 0.4.0 · License", |ui| {
                egui::ScrollArea::vertical()
                    .max_height(130.)
                    .show(ui, |ui| {
                        ui.small(crate::radio_install::LICENSE);
                    });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                install = theme::soft_button(ui, &app.palette, None, "Install", true).clicked();
                change =
                    theme::soft_button(ui, &app.palette, None, "Change folder", false).clicked();
                cancel = theme::soft_button(ui, &app.palette, None, "Cancel", false).clicked();
            });
        });
    if !open || cancel || change || install {
        state.chosen = None;
    }
    if install {
        state.last = Some(folder.clone());
        state.job = Some(std::thread::spawn(move || {
            crate::radio_install::install(&folder)
        }));
    } else if change {
        let cuts = state.cuts;
        choose(app, cuts, true);
    }
}
