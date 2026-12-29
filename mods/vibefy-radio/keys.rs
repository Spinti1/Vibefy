use crate::pad::Skip;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Instant;

static COMMAND: AtomicU8 = AtomicU8::new(0);
pub fn pressed(key: u32, repeat: bool, visible: bool, editing: bool) {
    match key {
        0x54 if !editing && !repeat => crate::controller::tablet_tap(),
        0x1b if !editing && !repeat && visible => crate::controller::tablet_tap(),
        0x1b if !visible && !repeat => COMMAND.store(1, Ordering::Release),
        0xbd | 0x6d if !editing && !repeat => COMMAND.store(4, Ordering::Release),
        0xbb | 0x6b if !editing && !repeat => COMMAND.store(5, Ordering::Release),
        0x26 if visible => COMMAND.store(2, Ordering::Release),
        0x28 if visible => COMMAND.store(3, Ordering::Release),
        _ => {}
    }
}
#[derive(Default)]
pub struct Keys;
impl Keys {
    pub fn poll(&mut self, front: bool, _now: Instant) -> Option<Skip> {
        let action = COMMAND.swap(0, Ordering::AcqRel);
        if !front {
            return None;
        }
        match action {
            1 => Some(Skip::Menu),
            2 => Some(Skip::Louder),
            3 => Some(Skip::Softer),
            4 => Some(Skip::Previous),
            5 => Some(Skip::Next),
            _ => None,
        }
    }
}
#[test]
fn arrows_only_control_tablet() {
    let mut keys = Keys;
    for (vk, action) in [(0xbd, Skip::Previous), (0xbb, Skip::Next)] {
        pressed(vk, false, false, false);
        assert_eq!(keys.poll(true, Instant::now()), Some(action));
        pressed(vk, true, true, false);
        pressed(vk, false, true, true);
        assert_eq!(keys.poll(true, Instant::now()), None);
    }
    pressed(0x26, false, false, false);
    assert_eq!(keys.poll(true, Instant::now()), None);
    pressed(0x26, false, true, false);
    assert_eq!(keys.poll(true, Instant::now()), Some(Skip::Louder));
    pressed(0x28, false, true, false);
    assert_eq!(keys.poll(false, Instant::now()), None);
}
