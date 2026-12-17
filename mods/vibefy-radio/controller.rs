use crate::{
    pad::Skip,
    protocol::{self, Frame},
};
use std::time::{Duration, Instant};

pub struct Controller {
    tx: Frame,
    last: Option<Instant>,
    left: Option<Instant>,
    pub connected: bool,
    state: String,
    help: Option<Instant>,
    selected: usize,
    enabled: u8,
}

impl Controller {
    pub fn new() -> Self {
        Self {
            tx: Frame {
                session: protocol::now(),
                ..Default::default()
            },
            last: None,
            left: None,
            connected: false,
            state: String::new(),
            help: None,
            selected: 0,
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
        self.connected
            && self
                .help
                .is_some_and(|t| t.elapsed() < Duration::from_secs(12))
    }

    fn key(&mut self, key: Skip) -> Option<char> {
        if key == Skip::Help {
            self.help = if self.menu() {
                None
            } else {
                Some(Instant::now())
            };
            self.selected = usize::from(self.state.starts_with('c'));
            return None;
        }
        if self.menu() {
            match key {
                Skip::Previous | Skip::Next => {
                    self.selected = (self.selected + if key == Skip::Next { 1 } else { 4 }) % 5;
                    self.help = Some(Instant::now());
                    return None;
                }
                Skip::Toggle => {
                    if self.selected < 2 && self.enabled & (1 << self.selected) == 0 {
                        return None;
                    }
                    self.help = None;
                    return Some(['v', 'j', 'p', 't', 'n'][self.selected]);
                }
                _ => {}
            }
        }
        self.help = None;
        match key {
            Skip::Next => Some('n'),
            Skip::Previous => Some('p'),
            Skip::Channel if self.enabled == 3 => Some('c'),
            Skip::Toggle => Some('t'),
            _ => None,
        }
    }

    pub fn poll(&mut self, want: bool, input: Vec<(Instant, Skip)>) {
        self.acknowledge(protocol::read(protocol::APP));
        let before = self.tx.mode;
        let seq = self.tx.seq;
        if want {
            self.left = None;
            self.tx.mode = 1;
        } else if self.left.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(650)
        {
            self.tx.mode = 0;
            self.tx.data.clear();
            self.help = None;
        }
        for (at, key) in input {
            if !want || !crate::pad::fresh(at) {
                continue;
            }
            if !self.connected || self.tx.data.len() >= 16 {
                continue;
            }
            let Some(cmd) = self.key(key) else { continue };
            self.tx.data.push(cmd);
            self.tx.seq += 1;
        }
        if before != self.tx.mode
            || seq != self.tx.seq
            || self
                .last
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(800))
        {
            if protocol::write(protocol::GAME, &self.tx).is_ok() {
                self.last = Some(Instant::now());
            } else {
                self.connected = false;
            }
        }
    }

    pub fn display(&self, song: (String, String)) -> (String, String) {
        if self.menu() {
            let label = [
                "Vibefy Radio",
                "JuiceVault Cuts",
                "Previous track",
                "Play / Pause",
                "Next track",
            ][self.selected];
            let hint = if self.selected < 2 && self.enabled & (1 << self.selected) == 0 {
                "7 / 9 Move   Disabled in Mods"
            } else {
                "7 / 9 Move   8 Select   Hold 8 Back"
            };
            return (
                format!("<  {}  >  {}/5", label, self.selected + 1),
                hint.into(),
            );
        }
        if !self.connected {
            return (
                "Vibefy Radio".into(),
                match self.state.as_str() {
                    "remote" => "Select this PC in Vibefy",
                    "disabled" => "Enable Radio in Vibefy Mods",
                    _ => "Open Vibefy on this PC",
                }
                .into(),
            );
        }
        let channel = if self.state.starts_with('c') {
            "JuiceVault Cuts"
        } else {
            "Vibefy"
        };
        let label = match self.state.get(1..) {
            Some("empty") => "Choose a queue in Vibefy",
            Some("load") => "Tuning in...",
            Some("error") => "Unavailable",
            Some("pause") => "Paused",
            Some("off") => "Select radio",
            _ => "",
        };
        let middle = match self.state.get(1..) {
            Some("play" | "load") => "Pause",
            Some("error") => "Retry",
            _ => "Play",
        };
        let heading = if !label.is_empty() {
            format!("{channel} / {label}")
        } else if song.0.is_empty() {
            channel.into()
        } else {
            format!("{channel} / {} - {}", song.0, song.1)
        };
        (
            heading,
            format!("7 Prev   8 {middle}   9 Next   Hold 8 Menu"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheel_always_shows_contextual_bindings() {
        let mut c = Controller::new();
        c.connected = true;
        c.enabled = 3;
        for (state, key) in [
            ("vplay", "8 Pause"),
            ("cpause", "8 Play"),
            ("cload", "8 Pause"),
            ("verror", "8 Retry"),
        ] {
            c.state = state.into();
            let hint = c.display(("Title".into(), "Artist".into())).1;
            for binding in ["7 Prev", key, "9 Next", "Hold 8 Menu"] {
                assert!(hint.contains(binding));
            }
        }
        c.key(Skip::Help);
        assert!(c
            .display(("".into(), "".into()))
            .1
            .contains("7 / 9 Move   8 Select"));
    }
    #[test]
    fn wheel_navigation_is_not_a_skip() {
        let mut c = Controller::new();
        c.connected = true;
        c.enabled = 3;
        assert_eq!(c.key(Skip::Help), None);
        assert_eq!(c.key(Skip::Next), None);
        assert!(c
            .display((String::new(), String::new()))
            .0
            .contains("JuiceVault Cuts"));
        assert_eq!(c.key(Skip::Toggle), Some('j'));
        assert_eq!(c.key(Skip::Next), Some('n'));
        c.enabled = 1;
        assert_eq!(c.key(Skip::Channel), None);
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
        assert!(c
            .display(("Song".into(), "Artist".into()))
            .0
            .starts_with("JuiceVault Cuts"));
        c.acknowledge(None);
        assert!(c.tx.data.is_empty());
        assert!(!c.connected);
    }
}
