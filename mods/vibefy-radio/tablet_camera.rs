//! VIctory's native aim consumes WM_INPUT on its own thread, after PAD filtering.
//! Leave its registration and bindings intact. Only suppress messages removed
//! from the game's dedicated mouse queue during a visible tablet frame.
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Input::{GetRegisteredRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK},
        WindowsAndMessaging::*,
    },
};

static WINDOW: AtomicUsize = AtomicUsize::new(0);
static DRAWN_UNTIL: AtomicU64 = AtomicU64::new(0);
static BLOCKED: AtomicUsize = AtomicUsize::new(0);

pub fn drawn(now: u64) {
    DRAWN_UNTIL.store(now.saturating_add(300), Ordering::Release);
}

fn known_target(class: &str, pid: u32, thread: u32) -> bool {
    thread != 0
        && pid == std::process::id()
        && [
            "BogdyRawMouseInput",
            "victoryRawMouseInput",
            "VodkaRawMouseInput",
        ]
        .iter()
        .any(|name| class.eq_ignore_ascii_case(name))
}

unsafe fn target() -> Option<(HWND, u32)> {
    let mut devices: [RAWINPUTDEVICE; 32] = std::mem::zeroed();
    let mut count = devices.len() as u32;
    let n = GetRegisteredRawInputDevices(
        devices.as_mut_ptr(),
        &mut count,
        std::mem::size_of::<RAWINPUTDEVICE>() as u32,
    );
    let list = devices.get(..n as usize)?;
    let mouse = list
        .iter()
        .find(|d| d.usUsagePage == 1 && d.usUsage == 2 && d.dwFlags == RIDEV_INPUTSINK)?;
    let hwnd = mouse.hwndTarget;
    if hwnd.is_null() || list.iter().filter(|d| d.hwndTarget == hwnd).count() != 1 {
        return None;
    }
    let mut pid = 0;
    let tid = GetWindowThreadProcessId(hwnd, &mut pid);
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    let class = String::from_utf16(buf.get(..len as usize)?).ok()?;
    known_target(&class, pid, tid).then_some((hwnd, tid))
}

fn active(now: u64, open_until: u64, drawn_until: u64) -> bool {
    now < open_until && now < drawn_until && open_until - now <= 320 && drawn_until - now <= 300
}

fn matches_event(msg: &MSG, window: usize) -> bool {
    msg.message == WM_INPUT && window != 0 && msg.hwnd as usize == window
}

unsafe extern "system" fn filter(code: i32, removed: WPARAM, param: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && removed == PM_REMOVE as usize && param != 0 {
        let msg = &mut *(param as *mut MSG);
        if matches_event(msg, WINDOW.load(Ordering::Acquire))
            && active(
                crate::protocol::now(),
                crate::tablet_overlay::UNTIL.load(Ordering::Acquire),
                DRAWN_UNTIL.load(Ordering::Acquire),
            )
            && crate::pad::game_in_front()
        {
            // Complete WM_INPUT cleanup without ever reading the input payload.
            DefWindowProcW(msg.hwnd, WM_INPUT, msg.wParam, msg.lParam);
            msg.message = WM_NULL;
            msg.wParam = 0;
            msg.lParam = 0;
            BLOCKED.fetch_add(1, Ordering::Relaxed);
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, removed, param)
}

#[derive(Default)]
pub struct CameraGuard {
    handle: usize,
    attempted: bool,
}
impl CameraGuard {
    pub fn update(&mut self, open: bool) {
        if !open || !crate::pad::game_in_front() {
            self.release();
            return;
        }
        if self.attempted {
            return;
        }
        self.attempted = true;
        unsafe {
            let Some((hwnd, tid)) = target() else {
                crate::log("radio: no dedicated game mouse target; using SDK controls");
                return;
            };
            // Nonzero thread ID, same process only. No desktop-wide filter.
            let handle = SetWindowsHookExW(WH_GETMESSAGE, Some(filter), std::ptr::null_mut(), tid);
            if handle.is_null() {
                crate::log("radio: camera filter unavailable; using SDK controls");
                return;
            }
            self.handle = handle as usize;
            BLOCKED.store(0, Ordering::Relaxed);
            WINDOW.store(hwnd as usize, Ordering::Release);
            crate::log("radio: tablet native camera filter ready");
        }
    }
    pub fn release(&mut self) {
        if !self.attempted {
            return;
        }
        DRAWN_UNTIL.store(0, Ordering::Release);
        WINDOW.store(0, Ordering::Release);
        if self.handle != 0 {
            unsafe {
                UnhookWindowsHookEx(self.handle as HHOOK);
            }
            crate::log(&format!(
                "radio: tablet camera released; {} messages blocked",
                BLOCKED.load(Ordering::Relaxed)
            ));
        }
        self.handle = 0;
        self.attempted = false;
    }
}

impl Drop for CameraGuard {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_twice_and_dropping_is_safe() {
        let mut guard = CameraGuard {
            handle: 0,
            attempted: true,
        };
        guard.release();
        guard.release();
        assert!(!guard.attempted);
        assert_eq!(guard.handle, 0);
        drop(guard);
    }
    #[test]
    fn only_dedicated_game_thread_is_allowed() {
        let pid = std::process::id();
        assert!(known_target("BogdyRawMouseInput", pid, 17));
        assert!(known_target("victoryRawMouseInput", pid, 17));
        assert!(!known_target("BogdyRawMouseInput", pid, 0));
        assert!(!known_target("BogdyRawMouseInput", pid + 1, 17));
        assert!(known_target("VodkaRawMouseInput", pid, 17));
        assert!(!known_target("VodkaRawMouseInput", pid + 1, 17));
        assert!(!known_target("VodkaRawMouseInput", pid, 0));
        assert!(!known_target("SDL_app", pid, 17));
    }
    #[test]
    fn focus_loss_close_and_stalled_renderer_fail_open() {
        assert!(active(100, 420, 400));
        assert!(!active(100, 0, 400));
        assert!(!active(100, 420, 0));
        assert!(!active(400, 420, 400));
        assert!(!active(420, 420, 600));
        assert!(!active(10, 420, 400));
    }
    #[test]
    fn pass_other_windows_keyboard_and_timers() {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        msg.hwnd = 12usize as HWND;
        msg.message = WM_INPUT;
        assert!(matches_event(&msg, 12));
        assert!(!matches_event(&msg, 13));
        assert!(!matches_event(&msg, 0));
        for other in [
            WM_TIMER,
            WM_KEYDOWN,
            WM_MOUSEMOVE,
            WM_QUIT,
            WM_INPUT_DEVICE_CHANGE,
        ] {
            msg.message = other;
            assert!(!matches_event(&msg, 12));
        }
    }
}
