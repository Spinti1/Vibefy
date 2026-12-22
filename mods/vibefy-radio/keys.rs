//! Only the radio controls, while the game is in front.
use crate::pad::Skip;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Keys {
    previous: [bool; 5],
    pressed: Option<Instant>,
    focused: bool,
    escape: bool,
    left_down: bool,
    wheel_since: Option<Instant>,
    radio_key: Option<i32>,
    hold_menu: bool,
}

impl Keys {
    // The launcher maps keyboard input internally. XInput alone misses this.
    pub fn radio(&mut self, front: bool, pad: bool, now: Instant) {
        let vk = *self.radio_key.get_or_insert_with(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| std::fs::read_to_string(p.parent()?.join("bindings.ini")).ok())
                .and_then(|s| binding(&s))
                .unwrap_or(0x25)
        });
        let held = |code| unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(code) } < 0;
        let left = held(0x25);
        if left && !self.left_down && front && self.focused && !crate::tablet_overlay::editing() {
            crate::controller::left_tap();
        }
        self.left_down = left;
        let wheel = front && self.focused && (pad || (vk != 0 && vk != 0x25 && held(vk)));
        self.hold_menu &= front && self.focused && self.previous[1];
        if self.held(wheel, now) || self.hold_menu {
            crate::controller::held_open();
        }
    }
    fn held(&mut self, down: bool, now: Instant) -> bool {
        if !down {
            self.wheel_since = None;
            return false;
        }
        now.duration_since(*self.wheel_since.get_or_insert(now)) >= Duration::from_millis(220)
    }

    pub fn poll(&mut self, front: bool, now: Instant) -> Option<Skip> {
        if front && crate::tablet_overlay::editing() {
            self.pressed = None;
            self.focused = false;
            self.hold_menu = false;
            return None;
        }
        let mut keys = [false; 5];
        if front {
            for (i, key) in keys[..3].iter_mut().enumerate() {
                let down = |code| unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(code) } < 0;
                *key = down(0x37 + i as i32) || down(0x67 + i as i32);
            }
            let held = |code| unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(code) } < 0;
            keys[3] = held(0xbd) || held(0x6d);
            keys[4] = held(0xbb) || held(0x6b);
        }
        let esc = front
            && unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x1b) }
                < 0;
        if !front || esc {
            self.pressed = None;
            let stop = self.focused && (!front || !self.escape);
            self.escape = esc;
            self.focused = false;
            return stop.then_some(if esc { Skip::Menu } else { Skip::Suspend });
        }
        self.escape = false;
        let prev = self.previous;
        let active = front && self.focused;
        self.previous[3..].copy_from_slice(&keys[3..]);
        self.update(front, [keys[0], keys[1], keys[2]], now)
            .or_else(|| {
                if active && keys[3] != keys[4] {
                    if keys[3] && !prev[3] {
                        return Some(Skip::Softer);
                    }
                    if keys[4] && !prev[4] {
                        return Some(Skip::Louder);
                    }
                }
                None
            })
    }

    fn update(&mut self, front: bool, down: [bool; 3], now: Instant) -> Option<Skip> {
        let prev = self.previous;
        self.previous[..3].copy_from_slice(&down);
        if !std::mem::replace(&mut self.focused, front) || !front {
            self.pressed = None;
            return None;
        }
        if down[1] && !prev[1] {
            self.pressed = Some(now);
        }
        if let Some(at) = self.pressed {
            if now.duration_since(at) >= Duration::from_millis(550) {
                self.pressed = None;
                self.hold_menu = true;
                return Some(Skip::Help);
            }
            if !down[1] {
                self.pressed = None;
                return Some(Skip::Toggle);
            }
        }
        if down[0] && !prev[0] {
            return Some(Skip::Previous);
        }
        if down[2] && !prev[2] {
            return Some(Skip::Next);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_press_long_press_and_focus_loss_are_exclusive() {
        let mut keys = Keys::default();
        let start = Instant::now();
        let mut poll = |active, keys_down, time| {
            keys.update(active, keys_down, start + Duration::from_millis(time))
        };
        let up = [false; 3];
        let eight = [false, true, false];
        assert_eq!(poll(true, up, 0), None);
        assert_eq!(poll(true, eight, 10), None);
        assert_eq!(poll(true, up, 100), Some(Skip::Toggle));
        assert_eq!(poll(true, eight, 200), None);
        assert_eq!(poll(true, eight, 750), Some(Skip::Help));
        assert_eq!(poll(true, eight, 920), None);
        assert_eq!(poll(true, up, 1000), None);
        assert_eq!(poll(true, eight, 1010), None);
        assert_eq!(poll(false, up, 1020), None);
        assert_eq!(poll(true, up, 1200), None);
        assert_eq!(poll(true, [true, false, false], 1300), Some(Skip::Previous));
        assert_eq!(poll(true, [true, false, false], 1400), None);
        assert_eq!(poll(true, [false, false, true], 1500), Some(Skip::Next));
    }
}

fn binding(s: &str) -> Option<i32> {
    let v = s
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("DpadLeft"))?
        .1
        .split([',', '#', ';'])
        .next()?
        .trim()
        .to_ascii_uppercase();
    Some(match v.as_str() {
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "TAB" => 9,
        "SPACE" => 32,
        _ if v.len() == 1 && v.as_bytes()[0].is_ascii_alphanumeric() => v.as_bytes()[0] as i32,
        _ => 0,
    })
}
#[test]
fn wheel_hold_and_release() {
    assert_eq!(binding("DpadLeft = Left"), Some(0x25));
    assert_eq!(binding("DpadLeft = q, Left"), Some(81));
    let mut keys = Keys::default();
    let t = Instant::now();
    assert!(!keys.held(true, t));
    assert!(keys.held(true, t + Duration::from_millis(221)));
    assert!(!keys.held(false, t + Duration::from_millis(222)));
}
