use crate::{
    pad::Skip,
    protocol::{self, Frame},
};
use std::time::{Duration, Instant};

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
static EXIT_PAUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn request_exit_pause() {
    EXIT_PAUSE.store(true, Ordering::Release);
}
static TAP: AtomicU64 = AtomicU64::new(0);
pub fn tablet_tap() {
    TAP.store(protocol::now(), Ordering::Release);
}
static VOLUME: AtomicU8 = AtomicU8::new(100);
pub fn gain() -> f32 {
    f32::from(VOLUME.load(Ordering::Relaxed)) / 100.0
}
// Residual mixer hits after switching off must never restart the player.
pub fn audible(selected: bool, playing: bool, world: bool) -> bool {
    playing && (selected || world)
}
pub struct Controller {
    tx: Frame,
    suspended: bool,
    menu_until: Option<Instant>,
    paused: bool,
    lost_signal: Option<Instant>,
    stopping: Option<Instant>,
    last: Option<Instant>,
    tuning: Option<Instant>,
    pub connected: bool,
    pub wheel_cuts: bool,
    last_station: Option<bool>,
    song_bus: Option<crate::tablet_bus::Bus>,
    song_seq: u32,
    song_title: String,
    state: String,
    hud: Frame,
    worker: Option<std::process::Child>,
    worker_job: Option<std::os::windows::io::OwnedHandle>,
    retry: Option<Instant>,
    touch: u64,
    dismissed: bool,
    camera: crate::tablet_camera::CameraGuard,
    pinned: bool,
    wheel: bool,
    enabled: u8,
}

impl Controller {
    pub fn new() -> Self {
        #[cfg(not(test))]
        VOLUME.store(protocol::saved_volume().unwrap_or(100), Ordering::Relaxed);
        Self {
            suspended: false,
            menu_until: None,
            paused: false,
            lost_signal: None,
            stopping: None,
            tx: Frame {
                session: protocol::now(),
                ..Default::default()
            },
            last: None,
            tuning: None,
            connected: false,
            wheel_cuts: false,
            last_station: None,
            song_bus: None,
            song_seq: 0,
            song_title: String::new(),
            state: String::new(),
            hud: Frame::default(),
            worker: None,
            worker_job: None,
            retry: None,
            touch: 0,
            dismissed: false,
            camera: Default::default(),
            pinned: false,
            wheel: false,
            enabled: 0,
        }
    }

    fn acknowledge(&mut self, frame: Option<Frame>) {
        self.connected = false;
        self.state.clear();
        if let Some(reply) = frame.filter(|a| a.session == self.tx.session && a.seq <= self.tx.seq)
        {
            let remain = (self.tx.seq - reply.seq).min(self.tx.data.len() as u64) as usize;
            self.tx.data.drain(..self.tx.data.len() - remain);
            self.connected = reply.mode != 0;
            self.enabled = reply.mode;
            self.state = reply.data;
        } else {
            self.tx.data.clear();
        }
    }

    fn menu(&self) -> bool {
        self.connected && self.wheel && !self.dismissed
    }
    fn pin(&mut self, available: bool, tapped: bool) {
        if !available || self.dismissed {
            self.pinned = false;
        }
        if available && tapped {
            self.pinned = !self.pinned;
            self.dismissed = !self.pinned;
        }
    }
    fn update_tablet(&mut self, available: bool, drawn: bool) -> u8 {
        self.wheel = available && drawn;
        if !self.wheel {
            self.dismissed = false;
        }
        u8::from(self.menu())
    }
    fn set_transport(&mut self, play: bool) {
        if !play {
            self.paused = true;
            self.tx.data.clear();
        } else {
            if !self.paused
                && self.tx.mode == 1
                && matches!(self.state.get(1..), Some("pause" | "error"))
                && !self.tx.data.contains('t')
            {
                self.tx.data.push('t');
                self.tx.seq += 1;
            }
            self.paused = false;
            self.suspended = false;
        }
    }
    fn key(&mut self, key: Skip) -> Option<char> {
        if matches!(key, Skip::Softer | Skip::Louder) {
            let current = VOLUME.load(Ordering::Relaxed);
            VOLUME.store(
                if key == Skip::Softer {
                    current.saturating_sub(5)
                } else {
                    (current + 5).min(100)
                },
                Ordering::Relaxed,
            );
            return None;
        }
        if key == Skip::Help {
            if self.wheel {
                self.dismissed = false;
            }
            return None;
        }
        match key {
            Skip::Next => Some('n'),
            Skip::Previous => Some('p'),
            Skip::Channel if self.enabled == 3 => Some('c'),
            Skip::Toggle => Some('t'),
            _ => None,
        }
    }

    fn tune(&mut self, want: bool, now: Instant) -> bool {
        if !want {
            self.tuning = None;
            return false;
        }
        now.duration_since(*self.tuning.get_or_insert(now)) >= Duration::from_millis(220)
    }

    pub fn routing(&self) -> bool {
        self.tuning.is_some() && !self.suspended && !self.paused
    }
    pub fn awaiting_pause(&self) -> bool {
        self.stopping
            .is_some_and(|at| at.elapsed() < Duration::from_secs(3))
            && self.connected
            && !self.state.ends_with("off")
    }
    fn permitted(&mut self, want: bool, _front: bool, stop: bool, resume: bool) -> bool {
        if stop {
            self.suspended |= self.tx.mode == 1 || want || self.menu_until.is_some();
        } else if resume && want {
            self.suspended = false;
        }
        want && !self.suspended && !stop
    }

    pub fn fast_poll(&self) -> bool {
        self.wheel
            || EXIT_PAUSE.load(Ordering::Acquire)
            || TAP.load(Ordering::Acquire) != 0
            || self.lost_signal.is_some()
            || (self.routing() && self.tx.mode == 0 && self.connected)
            || self.awaiting_pause()
    }
    // Only bridge brief mixer dropouts on the same station. Radio Off,
    // station changes and loss of capture must stop immediately.
    fn advance(
        &mut self,
        selected: bool,
        audible: bool,
        front: bool,
        input: &[(Instant, Skip)],
        now: Instant,
    ) {
        // Escape also backs out of submenus. Wait out the 600 ms mixer
        // history instead of guessing menu state from odd/even key presses.
        if front && input.iter().any(|(_, k)| *k == Skip::Menu) {
            self.menu_until = Some(now + Duration::from_millis(650));
        }
        if self
            .menu_until
            .is_some_and(|until| now >= until && selected && audible && front)
        {
            self.menu_until = None;
        }
        let menu_wait = self.menu_until.is_some();

        let want = if !front && selected && self.tx.mode == 1 && !menu_wait {
            true
        } else if menu_wait {
            false
        } else if selected && !audible && self.tx.mode == 1 && self.tuning.is_some() {
            now.duration_since(*self.lost_signal.get_or_insert(now)) < Duration::from_millis(350)
        } else {
            self.lost_signal = None;
            audible
        };
        let pressed = |key| input.iter().any(|(_, k)| *k == key);
        let resuming = self.suspended && pressed(Skip::Toggle);
        let allowed = self.permitted(want, front, pressed(Skip::Suspend), resuming);
        let ready = self.tune(allowed, now);
        if !allowed {
            self.tx.data.clear();
        }
        if resuming && allowed {
            self.paused = false;
        }
        if allowed && self.connected && !resuming {
            for &(_, key) in input {
                if self.tx.data.len() >= 16 {
                    break;
                }
                // During tuning allow pause and volume, but do not acknowledge
                // skips before the desktop can process them.
                if !ready && !matches!(key, Skip::Toggle | Skip::Softer | Skip::Louder) {
                    continue;
                }
                let Some(cmd) = self.key(key) else { continue };
                if cmd == 't'
                    && (self.paused
                        || !ready
                        || !matches!(self.state.get(1..), Some("error" | "pause")))
                {
                    self.paused = !self.paused;
                    if self.paused {
                        self.tx.data.clear();
                    }
                    continue;
                }
                if !self.menu() {
                    self.paused = false;
                }
                self.tx.data.push(cmd);
                self.tx.seq += 1;
            }
        }
        let active = ready && !self.paused && self.connected;
        if active {
            self.stopping = None;
        } else if self.tx.mode == 1 {
            self.stopping = Some(now);
        }
        self.tx.mode = u8::from(active);
    }

    // Closing a game is not a switch to desktop playback. Drop stale requests
    // and keep pause latched if the user cancels the game's exit dialog.
    fn pause_for_exit(&mut self) {
        self.set_transport(false);
        self.tuning = None;
        self.lost_signal = None;
        self.menu_until = None;
        self.stopping = None;
        self.tx.mode = 0;
    }

    pub fn shutdown(&mut self) {
        self.camera.release();
        crate::tablet_overlay::UNTIL.store(0, Ordering::Release);
        self.pause_for_exit();
        let _ = protocol::write(protocol::GAME, &self.tx);
    }

    pub fn poll(
        &mut self,
        in_vehicle: bool,
        selected: bool,
        station: bool,
        audible: bool,
        mut input: Vec<(Instant, Skip)>,
    ) {
        crate::tablet_overlay::SESSION.store(self.tx.session, Ordering::Release);
        self.acknowledge(protocol::read(protocol::APP));
        if !self.connected
            && self.last.is_some()
            && self
                .retry
                .map_or(true, |at| at.elapsed() > Duration::from_secs(8))
        {
            self.retry = Some(Instant::now());
            let running = self
                .worker
                .as_mut()
                .map_or(false, |c| matches!(c.try_wait(), Ok(None)));
            if !running {
                let folder = crate::our_dir().join("VibefyRadio");
                let exe = folder.join("VibefyRadio.exe");
                if exe.is_absolute() && exe.is_file() {
                    self.worker = std::process::Command::new(exe)
                        .current_dir(folder)
                        .arg("--radio-tablet")
                        .arg(self.tx.session.to_string())
                        .spawn()
                        .ok();
                    self.worker_job = self.worker.as_ref().and_then(crate::radio_job::for_worker);
                    if self.worker.is_some() && self.worker_job.is_none() {
                        crate::log("radio: launcher limits child jobs; using silent lease expiry");
                    }
                }
            }
        }
        let front = crate::pad::game_in_front();
        let before = self.tx.mode;
        let seq = self.tx.seq;
        input.retain(|(at, _)| crate::pad::fresh(*at));
        if let Some(tap) = protocol::read("touch-v1").filter(|t| {
            station && self.connected && t.session == self.tx.session && t.seq > self.touch
        }) {
            self.touch = tap.seq;
            if self.hud.mode != 0 && front {
                let key = match tap.data.as_str() {
                    "pause" | "play" => {
                        self.set_transport(tap.data == "play");
                        None
                    }
                    "toggle" => Some(Skip::Toggle),
                    "prev" => Some(Skip::Previous),
                    "next" => Some(Skip::Next),
                    "close" => {
                        self.dismissed = true;
                        None
                    }
                    "stay" => None,
                    v if v.starts_with("vol") && v.len() == 4 => {
                        VOLUME.store((v.as_bytes()[3] - b'a').min(20) * 5, Ordering::Relaxed);
                        None
                    }
                    _ => None,
                };
                if let Some(k) = key {
                    input.push((Instant::now(), k));
                }
            }
        }
        self.advance(selected, audible, front, &input, Instant::now());
        if EXIT_PAUSE.swap(false, Ordering::AcqRel) {
            self.pause_for_exit();
        }
        // Keep requesting the route, but do not start the player while
        // Windows is still creating or attenuating its output session.
        if self.tx.mode == 1
            && (!crate::inject::feeding() || (before == 0 && !crate::inject::radio_ready()))
        {
            self.tx.mode = 0;
        }
        if before != self.tx.mode {
            crate::log(&format!(
                "radio: mode={} selected={} audible={} manual_pause={} suspended={} connected={}",
                self.tx.mode, selected, audible, self.paused, self.suspended, self.connected
            ));
        }
        let tap = TAP.swap(0, Ordering::AcqRel);
        let available = self.menu_until.is_none()
            && station
            && self.connected
            && front
            && !input.iter().any(|(_, k)| *k == Skip::Suspend);
        let available = available && in_vehicle;
        self.pin(
            available,
            tap != 0 && protocol::now().saturating_sub(tap) < 350,
        );
        let wheel = self.pinned;
        let mode = self.update_tablet(available, wheel);
        crate::tablet_overlay::UNTIL.store(
            if mode != 0 { protocol::now() + 320 } else { 0 },
            Ordering::Release,
        );
        self.camera.update(mode != 0);
        let hud = Frame {
            session: self.tx.session,
            seq: VOLUME.load(Ordering::Relaxed) as u64,
            mode,
            data: if (self.suspended || self.menu_until.is_some()) && mode == 0 {
                "suspended"
            } else if self.paused || self.suspended {
                "pausedtablet"
            } else {
                "tablet"
            }
            .into(),
        };
        if mode != self.hud.mode {
            crate::log(if mode == 1 {
                "radio: tablet opening"
            } else {
                "radio: tablet closed"
            });
        }
        self.refresh_song();
        let changed = self.hud != hud || self.last_station != Some(self.wheel_cuts);
        if changed
            || before != self.tx.mode
            || seq != self.tx.seq
            || self.last.is_none_or(|t| {
                t.elapsed() >= Duration::from_millis(if self.wheel { 200 } else { 800 })
            })
        {
            if protocol::write("hud-v1", &hud).is_ok() {
                self.hud = hud;
            }
            let mut frame = self.tx.clone();
            frame.data.insert(0, if self.wheel_cuts { 'j' } else { 'v' });
            if protocol::write(protocol::GAME, &frame).is_ok() {
                self.last_station = Some(self.wheel_cuts);
                self.last = Some(Instant::now());
            } else {
                self.connected = false;
                self.last = None;
            }
        }
    }

    fn refresh_song(&mut self) {
        if !self.connected {
            if self.song_bus.take().is_some() {
                self.song_title.clear();
                self.song_seq = 0;
                crate::icon::show_art(None);
                crate::icon::cuts::show_art(None);
            }
            return;
        }
        if self.song_bus.is_none() {
            self.song_bus = crate::tablet_bus::Bus::open(self.tx.session);
        }
        if self.last_station != Some(self.wheel_cuts) { self.song_title.clear(); }
        if let Some((title, cover, cuts)) = self.song_bus.as_ref().and_then(|b| b.song(&mut self.song_seq)) {
            if cuts != self.wheel_cuts { return; }
            self.song_title = title;
            let show = if cuts && crate::setup::dual() { crate::icon::cuts::show_art } else { crate::icon::show_art };
            show(cover.map(|pixels| {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                pixels.hash(&mut h);
                (h.finish(), pixels)
            }));
        }
    }

    pub fn display(&self, song: (String, String)) -> (String, String) {
        let channel = if self.wheel_cuts { "JuiceWrld_Vault gta 6 radio" } else { "Vibefy gta 6 radio" };
        if self.menu() {
            return (channel.into(), "Radio tablet".into());
        }
        if !self.connected {
            return (
                channel.into(),
                match self.state.as_str() {
                    "remote" => "Select this PC in Vibefy",
                    "disabled" => "Enable Radio in Vibefy Mods",
                    _ => "Starting radio…",
                }
                .into(),
            );
        }
        if self.suspended {
            return ("Radio paused".into(), "T Tablet".into());
        }

        let status = if self.paused {
            Some("pause")
        } else {
            self.state.get(1..)
        };
        let label = match status {
            Some("empty") => "Choose a playlist",
            Some("load") => "Tuning in...",
            Some("error") => "Unavailable",
            Some("pause") => "Paused",
            Some("off") => "Select radio",
            _ => "",
        };

        let heading = if !label.is_empty() {
            format!("{channel} / {label}")
        } else if !self.song_title.is_empty() {
            self.song_title.clone()
        } else if song.0.is_empty() {
            channel.into()
        } else {
            format!("{channel} / {} - {}", song.0, song.1)
        };
        (
            heading,
            format!("{channel}   T Tablet   - Prev   = Next"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tap_requires_vehicle_and_survives_release() {
        let mut c = Controller::new();
        c.pin(false, true);
        assert!(!c.pinned);
        c.pin(true, true);
        c.pin(true, false);
        assert!(c.pinned);
        c.pin(true, true);
        assert!(!c.pinned);
        c.pin(true, true);
        assert!(c.pinned);
        c.pin(false, false);
        assert!(!c.pinned);
    }
    #[test]
    fn tablet_never_lingers_after_wheel_or_focus_loss() {
        let mut c = Controller::new();
        c.connected = true;
        assert_eq!(c.update_tablet(true, false), 0);
        assert_eq!(c.update_tablet(true, true), 1);
        c.dismissed = true;
        assert_eq!(c.update_tablet(true, true), 0);
        assert_eq!(c.update_tablet(true, false), 0);
        assert_eq!(c.update_tablet(true, true), 1);
        assert_eq!(c.update_tablet(false, true), 0);
        c.key(Skip::Help);
        assert_eq!(c.update_tablet(true, false), 0);
    }
    #[test]
    fn wheel_always_shows_contextual_bindings() {
        let mut c = Controller::new();
        c.connected = true;
        c.enabled = 3;
        assert!(c.display(("".into(), "".into())).1.contains("T Tablet"));
        c.update_tablet(true, true);
        assert!(c.display(("".into(), "".into())).1.contains("Radio tablet"));
    }
    #[test]

    fn explicit_suspension_requires_resume_but_focus_does_not() {
        let mut c = Controller::new();
        assert!(!c.permitted(true, true, true, false));
        assert!(!c.permitted(false, true, false, false));
        assert!(!c.permitted(true, true, false, false));
        assert!(c.permitted(true, true, false, true));
        assert!(c.permitted(true, false, false, true));
        assert!(c.permitted(true, true, false, false));
        assert!(c.permitted(true, true, false, true));
    }
    #[test]
    fn radio_off_and_volume() {
        let mut c = Controller::new();
        let now = Instant::now();
        assert!(!c.tune(audible(true, true, false), now));
        assert!(c.tune(true, now + Duration::from_millis(230)));
        assert!(!c.tune(
            audible(false, true, false),
            now + Duration::from_millis(240)
        ));
        assert!(!c.tune(true, now + Duration::from_millis(250)));
        assert!(!audible(true, false, false));
        for _ in 0..25 {
            assert_eq!(c.key(Skip::Softer), None);
        }
        assert_eq!(gain(), 0.);
        for _ in 0..25 {
            assert_eq!(c.key(Skip::Louder), None);
        }
        assert_eq!(gain(), 1.);
    }
    #[test]
    fn tablet_preserves_transport() {
        let mut c = Controller::new();
        c.connected = true;
        c.enabled = 3;
        assert_eq!(c.key(Skip::Help), None);
        assert_eq!(c.key(Skip::Next), Some('n'));
        assert_eq!(c.key(Skip::Previous), Some('p'));
        assert_eq!(c.key(Skip::Toggle), Some('t'));
        assert_eq!(c.key(Skip::Help), None);
        assert_eq!(c.key(Skip::Next), Some('n'));
        c.enabled = 1;
        assert_eq!(c.key(Skip::Channel), None);
    }
    #[test]
    fn station_covers_are_independent() {
        use crate::icon;
        assert_ne!(icon::OWN_KEY, icon::cuts::OWN_KEY);
        icon::show_art(Some((1, vec![1; icon::PIXELS])));
        icon::cuts::show_art(Some((2, vec![2; icon::PIXELS])));
        assert_eq!(icon::art_target(),Some(1));
        assert_eq!(icon::cuts::art_target(),Some(2));
        icon::cuts::show_art(None);
        assert_eq!(icon::art_target(),Some(1));
        icon::show_art(None);
    }
    #[test]
    fn only_acknowledged_presses_are_removed() {
        let mut c = Controller::new();
        c.tx.data = "pnc".into();
        c.tx.seq = 5;
        c.acknowledge(Some(Frame {
            session: c.tx.session,
            seq: 4,
            mode: 3,
            data: "cplay".into(),
        }));
        assert_eq!(c.tx.data, "c");
        // A delayed reply from Cuts must not overwrite the selected station.
        assert!(c.display(("Song".into(), "Artist".into())).0.starts_with("Vibefy gta 6 radio"));
        c.wheel_cuts = true;
        assert!(c
            .display(("Song".into(), "Artist".into()))
            .0
            .starts_with("JuiceWrld_Vault"));
        c.acknowledge(None);
        assert!(c.tx.data.is_empty());
        assert!(!c.connected);
    }
    fn tuned() -> (Controller, Instant) {
        let mut c = Controller::new();
        c.connected = true;
        c.state = "vplay".into();
        let start = Instant::now();
        c.advance(true, true, true, &[], start);
        assert_eq!(c.tx.mode, 0);
        let at = start + Duration::from_millis(250);
        c.advance(true, true, true, &[], at);
        assert_eq!(c.tx.mode, 1);
        (c, at)
    }

    #[test]
    fn duplicate_pause_survives_station_loss() {
        let (mut c, t) = tuned();
        c.set_transport(false);
        c.set_transport(false);
        c.advance(false, false, true, &[], t);
        for n in 1..4 {
            c.advance(true, true, true, &[], t + Duration::from_secs(n));
            assert_eq!(c.tx.mode, 0);
        }
        c.set_transport(true);
        c.advance(true, true, true, &[], t + Duration::from_secs(5));
        assert_eq!(c.tx.mode, 1);
    }
    #[test]
    fn paused_during_loading_stays_paused_until_resume() {
        let (mut c, t) = tuned();
        c.state = "vload".into();
        c.advance(true, true, true, &[(t, Skip::Toggle)], t);
        assert_eq!(c.tx.mode, 0);
        assert!(!c.routing());
        c.advance(true, false, true, &[], t);
        c.advance(true, false, true, &[], t + Duration::from_secs(1));
        for n in 2..6 {
            c.advance(true, true, true, &[], t + Duration::from_secs(n));
            assert_eq!(c.tx.mode, 0);
        }
        c.advance(
            true,
            true,
            true,
            &[(t, Skip::Toggle)],
            t + Duration::from_secs(6),
        );
        assert_eq!(c.tx.mode, 1);
        assert!(c.tx.data.is_empty());
    }
    #[test]
    fn rapid_taps_do_not_depend_on_desktop_ack() {
        let (mut c, t) = tuned();
        c.advance(true, true, true, &[(t, Skip::Toggle), (t, Skip::Toggle)], t);
        assert_eq!(c.tx.mode, 1);
        assert!(c.tx.data.is_empty());
        c.advance(true, true, true, &[(t, Skip::Toggle)], t);
        assert_eq!(c.tx.mode, 0);
        c.advance(true, true, true, &[(t, Skip::Next)], t);
        assert_eq!((c.tx.mode, c.tx.data.as_str()), (1, "n"));
    }
    #[test]
    fn emitter_gap_but_not_radio_off_is_debounced() {
        let (mut c, t) = tuned();
        c.advance(true, false, true, &[], t);
        c.advance(true, false, true, &[], t + Duration::from_millis(300));
        assert_eq!(c.tx.mode, 1);
        c.advance(true, true, true, &[], t + Duration::from_millis(320));
        assert_eq!(c.tx.mode, 1);
        c.advance(false, false, true, &[], t + Duration::from_millis(330));
        assert_eq!(c.tx.mode, 0);
        assert!(!c.routing());
        c.advance(true, true, true, &[], t + Duration::from_millis(340));
        assert_eq!(c.tx.mode, 0);
    }
    #[test]
    fn closing_during_play_or_loading_never_resumes_on_focus_change() {
        for state in ["vplay", "vload", "cplay"] {
            let (mut c, t) = tuned();
            c.tx.data.push('n');
            c.state = state.into();
            c.pause_for_exit();
            assert!(c.tx.data.is_empty());
            for n in 1..6 {
                c.advance(true, n % 2 == 0, n >= 4, &[], t + Duration::from_secs(n));
                assert_eq!(c.tx.mode, 0);
                assert!(!c.routing());
            }
            c.set_transport(true);
            c.advance(true, true, true, &[], t + Duration::from_secs(8));
            assert_eq!(c.tx.mode, 0);
            c.advance(true, true, true, &[], t + Duration::from_millis(8250));
            assert_eq!(c.tx.mode, 1);
        }
    }
    #[test]
    fn lost_emitter_never_restarts_a_stopped_player() {
        let (mut c, t) = tuned();
        c.tx.mode = 0;
        c.advance(true, false, true, &[], t + Duration::from_millis(10));
        assert_eq!(c.tx.mode, 0);
        assert!(!c.routing());
    }
    #[test]
    fn alt_tab_keeps_music_and_respects_pause() {
        let (mut c, t) = tuned();
        c.advance(true, false, false, &[], t + Duration::from_secs(3));
        assert_eq!(c.tx.mode, 1);
        c.advance(
            true,
            true,
            true,
            &[(t, Skip::Toggle)],
            t + Duration::from_secs(4),
        );
        c.advance(true, true, false, &[], t + Duration::from_secs(5));
        assert_eq!(c.tx.mode, 0);
    }
    #[test]
    fn explicit_suspend_consumes_resume_once() {
        for front in [true, false] {
            let (mut c, t) = tuned();
            c.advance(true, true, front, &[(t, Skip::Suspend), (t, Skip::Next)], t);
            assert_eq!(c.tx.mode, 0);
            c.advance(true, true, true, &[], t + Duration::from_secs(2));
            assert_eq!(c.tx.mode, 0);
            c.advance(
                true,
                true,
                true,
                &[(t, Skip::Toggle)],
                t + Duration::from_secs(3),
            );
            c.advance(true, true, true, &[], t + Duration::from_secs(4));
            assert_eq!(c.tx.mode, 1);
            assert!(c.tx.data.is_empty());
        }
    }
    #[test]
    fn repeated_escape_waits_for_fresh_station_audio() {
        let (mut c, t) = tuned();
        for ms in [0, 150, 360, 600] {
            let at = t + Duration::from_millis(ms);
            c.advance(true, true, true, &[(at, Skip::Menu)], at);
            assert_eq!(c.tx.mode, 0);
            assert!(!c.suspended);
        }
        c.advance(true, true, true, &[], t + Duration::from_millis(1200));
        assert!(!c.routing());
        c.advance(true, false, true, &[], t + Duration::from_secs(3));
        c.advance(false, true, true, &[], t + Duration::from_secs(4));
        assert!(!c.routing());
        c.advance(true, true, true, &[], t + Duration::from_secs(5));
        c.advance(true, true, true, &[], t + Duration::from_secs(6));
        assert_eq!(c.tx.mode, 1);
        assert!(c.tx.data.is_empty());
    }
    #[test]
    fn menu_preserves_manual_pause_and_focus_loss() {
        for manual in [true, false] {
            let (mut c, t) = tuned();
            if manual {
                c.advance(true, true, true, &[(t, Skip::Toggle)], t);
            }
            c.advance(true, true, true, &[(t, Skip::Menu)], t);
            c.advance(false, false, true, &[], t + Duration::from_secs(1));
            if !manual {
                c.advance(
                    true,
                    true,
                    false,
                    &[(t, Skip::Suspend)],
                    t + Duration::from_secs(2),
                );
            }
            for n in 3..6 {
                c.advance(true, true, true, &[], t + Duration::from_secs(n));
            }
            assert_eq!(c.tx.mode, 0);
        }
    }
    #[test]
    fn loss_of_connection_never_leaves_play_requested() {
        let (mut c, t) = tuned();
        c.acknowledge(None);
        c.advance(true, true, true, &[(t, Skip::Next)], t);
        assert_eq!(c.tx.mode, 0);
        assert!(c.tx.data.is_empty());
    }
}
