//! ViceHook SDK script. The game's own overlay draws the tablet each frame.
use crate::tablet_bus::{Bus, FrameUpdate, H, W};
use std::sync::atomic::{AtomicU64, Ordering};
use windows_sys::Win32::{
    Foundation::{HMODULE, RECT},
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
    UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow},
};
macro_rules! api {
    ($module:expr,$name:literal,$ty:ty) => {{
        let Some(f) = GetProcAddress($module, concat!($name, "\0").as_ptr()) else {
            return;
        };
        std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(f)
    }};
}
static EDIT_UNTIL: AtomicU64 = AtomicU64::new(0);
pub fn editing() -> bool {
    EDIT_UNTIL.load(Ordering::Acquire) > crate::protocol::now()
}
thread_local! { static INPUT: std::cell::RefCell<Option<(u64,Bus)>> = const { std::cell::RefCell::new(None) }; }
type Handler = unsafe extern "C" fn(u32, u16, u8, i32, i32, i32, i32);
unsafe extern "C" fn typing(
    key: u32,
    _repeat: u16,
    _code: u8,
    _ext: i32,
    alt: i32,
    was: i32,
    up: i32,
) {
    if key == 0x73 && alt != 0 && up == 0 && was == 0 && crate::pad::game_in_front() {
        crate::controller::request_exit_pause();
        return;
    }
    if up != 0 || alt != 0 || key > 255 || !crate::pad::game_in_front() {
        return;
    }
    let visible = UNTIL.load(Ordering::Acquire) > crate::protocol::now();
    crate::keys::pressed(key, was != 0, visible, editing());
    if !visible || !editing() {
        return;
    }
    let id = SESSION.load(Ordering::Acquire);
    if id == 0 {
        return;
    }
    INPUT.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().map(|t| t.0) != Some(id) {
            *slot = Bus::open(id).map(|b| (id, b));
        }
        let Some((_, bus)) = slot.as_ref() else {
            return;
        };
        if !bus.focused() {
            return;
        }
        match key {
            8 => bus.type_char('\x08'),
            13 => bus.type_char('\r'),
            27 => bus.type_char('\x1b'),
            _ if was == 0 => {
                let mut out = [0u8; 16];
                let convert = api!(
                    sdk(),
                    "keyToText",
                    unsafe extern "C" fn(u32, *mut u8, i32) -> i32
                );
                let n = convert(key, out.as_mut_ptr(), 16);
                if n > 0 && n <= 16 {
                    if let Ok(v) = std::str::from_utf8(&out[..n as usize]) {
                        for c in v.chars().filter(|c| !c.is_control()) {
                            bus.type_char(c);
                        }
                    }
                }
            }
            _ => {}
        }
    })
}
#[link(name = "user32")]
unsafe extern "system" {
    fn ClientToScreen(hwnd: *mut std::ffi::c_void, pt: *mut [i32; 2]) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
}
pub static SESSION: AtomicU64 = AtomicU64::new(0);
pub static UNTIL: AtomicU64 = AtomicU64::new(0);
#[repr(C)]
#[derive(Default)]
struct Mouse {
    size: u32,
    x: f32,
    y: f32,
    inside: i32,
    buttons: u32,
    wheel: i32,
}
unsafe fn sdk() -> HMODULE {
    let name: Vec<u16> = "ViceHook.dll".encode_utf16().chain([0]).collect();
    GetModuleHandleW(name.as_ptr())
}
pub unsafe fn register(module: HMODULE, attach: bool) {
    let sdk = sdk();
    if sdk.is_null() {
        return;
    }
    if attach {
        api!(
            sdk,
            "scriptRegister",
            unsafe extern "C" fn(HMODULE, unsafe extern "C" fn())
        )(module, main);
        api!(
            sdk,
            "keyboardHandlerRegister",
            unsafe extern "C" fn(Handler)
        )(typing);
    } else {
        api!(
            sdk,
            "keyboardHandlerUnregister",
            unsafe extern "C" fn(Handler)
        )(typing);
        api!(sdk, "scriptUnregister", unsafe extern "C" fn(HMODULE))(module);
    }
}
// Use physical, whole pixels for both rendering and hit testing. The worker
// provides a fixed-size framebuffer, so upscaling only softens the labels.
fn tablet_bounds(width: i32, height: i32) -> [i32; 4] {
    let scale = (width as f64 * 0.90 / W as f64)
        .min(height as f64 * 0.84 / H as f64)
        .min(1.0);
    let w = (W as f64 * scale).round().max(1.) as i32;
    let h = (H as f64 * scale).round().max(1.) as i32;
    [(width - w) / 2, (height - h) / 2, w, h]
}

#[test]
fn centered_native_tablet() {
    assert_eq!(tablet_bounds(1920, 1080), [617, 327, 686, 426]);
    for (width, height) in [
        (640, 360),
        (800, 600),
        (1280, 720),
        (1365, 767),
        (2560, 1440),
        (3440, 1440),
        (3840, 2160),
    ] {
        let [x, y, w, h] = tablet_bounds(width, height);
        assert!(x >= 0 && y >= 0 && w <= W as i32 && h <= H as i32);
        assert!((width - 2 * x - w).abs() <= 1 && (height - 2 * y - h).abs() <= 1);
        assert!((w as f32 * H as f32 / W as f32 - h as f32).abs() < 1.);
    }
}

// ViceHook 0.16 sdk/inc/main.h. PAD_NAV covers D-pad/A/B only.
// VIctory can also send the same physical mouse events as stick/trigger input.
const BLOCK_TABLET: u32 = 1 | 2 | 4 | 8;
const DISABLE_CONTROL_ACTION: u64 = 0xF863094301664992;
struct PadFilter {
    init: unsafe extern "C" fn(u64),
    push: unsafe extern "C" fn(u64),
    call: unsafe extern "C" fn() -> *mut u64,
}

impl PadFilter {
    // Resolve only the public SDK functions, once on the script fiber.
    unsafe fn load(sdk: HMODULE) -> Option<Self> {
        macro_rules! optional {
            ($name:literal,$ty:ty) => {{
                let f = GetProcAddress(sdk, concat!($name, "\0").as_ptr())?;
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(f)
            }};
        }
        let exists = optional!("nativeExists", unsafe extern "C" fn(u64) -> i32);
        if exists(DISABLE_CONTROL_ACTION) == 0 {
            return None;
        }
        Some(Self {
            init: optional!("nativeInit", unsafe extern "C" fn(u64)),
            push: optional!("nativePush64", unsafe extern "C" fn(u64)),
            call: optional!("nativeCall", unsafe extern "C" fn() -> *mut u64),
        })
    }

    unsafe fn frame(&self, mouse: u32) {
        tablet_actions(mouse, |group, action| {
            (self.init)(DISABLE_CONTROL_ACTION);
            (self.push)(group as u64);
            (self.push)(action as u64);
            (self.push)(1);
            (self.call)();
        });
    }
}

// These are the game's named script keys, not GTA V control indices.
// One-frame requests expire without a global enable/reset that could affect other mods.
fn tablet_actions(mouse: u32, mut disable: impl FnMut(u32, u32)) {
    for axis in [0xA987235F, 0xD2047988] {
        // LOOK_LR, LOOK_UD
        disable(0, axis);
        disable(1, axis);
    }
    for action in [
        0x07CE1E61, 0xF84FA74F, // attack, aim
        0xF4330038, 0xD7CAFCEF, // driver attack, aim
        0xB6F3E4FE, 0x482560EE, // vehicle gun axes
        0x27AD4433, 0xEE2804D0, // passenger attack, aim
        0x889A626F, 0x0C97BAC7, // vehicle weapon wheel
        0xD0842EDF, 0xF78D7337, // next / previous weapon
        0x22E0F7E7, 0x9785CE13, // next / previous station
        0xF7FA2DDC, 0x0A94C4FF, // next / previous radio track
    ] {
        disable(0, action);
    }
    // Only mask driving triggers while a corresponding mouse button is held.
    if mouse & 1 != 0 {
        disable(0, 0x5B9FD4E2);
    }
    if mouse & 2 != 0 {
        disable(0, 0x6E1F639B);
    }
}

#[derive(Default)]
struct Pointer {
    wheel: Option<i32>,
    // Do not turn a held button into a fresh press on entry or after focus loss.
    armed: bool,
}
impl Pointer {
    fn sample(&mut self, mouse: &Mouse, inside: bool) -> (bool, i32) {
        let delta = self
            .wheel
            .replace(mouse.wheel)
            .map_or(0, |w| mouse.wheel.wrapping_sub(w));
        let down = mouse.buttons & 1 != 0;
        if !inside {
            self.armed = false;
            return (false, 0);
        }
        if !down {
            self.armed = true;
        }
        (self.armed && down, delta.clamp(-1200, 1200))
    }
}

fn fresh_frame(now: u64, rendered: u64) -> bool {
    rendered != 0 && now.saturating_sub(rendered) <= 650
}

unsafe extern "C" fn main() {
    let sdk = sdk();
    if sdk.is_null() {
        return;
    }
    let wait = api!(sdk, "scriptWait", unsafe extern "C" fn(u32));
    let create = api!(
        sdk,
        "createTextureFromPixels",
        unsafe extern "C" fn(*const u32, i32, i32) -> i32
    );
    let update = api!(
        sdk,
        "setTexturePixels",
        unsafe extern "C" fn(i32, *const u32, i32, i32) -> i32
    );
    let draw = api!(
        sdk,
        "drawImage",
        unsafe extern "C" fn(i32, f32, f32, f32, f32, f32)
    );
    let mouse = api!(
        sdk,
        "getMouseState",
        unsafe extern "C" fn(*mut Mouse) -> i32
    );
    let block = api!(sdk, "blockGameInput", unsafe extern "C" fn(u32));
    let rect = api!(
        sdk,
        "drawRect",
        unsafe extern "C" fn(f32, f32, f32, f32, u32)
    );
    // ViceHook compares draw commands to determine the dirty rectangle.
    // Reusing one ID can leave only the area under the pointer repainted.
    let mut textures = [-1; 2];
    let mut front = 0usize;
    let mut pixels = vec![0u32; W * H];
    let mut bus = None;
    let mut session = 0;
    let mut last = 0;
    let mut pointer = Pointer::default();
    let mut pad = None;
    let mut upload = false;
    let mut rendered = 0u64;
    let mut logged = false;
    let mut opened = 0;
    loop {
        wait(0);
        let current = SESSION.load(Ordering::Acquire);
        if current == 0 {
            continue;
        }
        if current != session {
            bus = Bus::open(current);
            if bus.is_none() {
                continue;
            }
            session = current;
            last = 0;
            rendered = 0;
            pointer = Pointer::default();
            upload = true;
            logged = false;
            crate::log("radio: ViceHook tablet renderer ready");
        }
        let Some(channel) = bus.as_ref() else {
            continue;
        };
        let now = crate::protocol::now();
        if UNTIL.load(Ordering::Acquire) <= now || !crate::pad::game_in_front() {
            EDIT_UNTIL.store(0, Ordering::Release);
            if pointer.wheel.is_some() {
                pointer = Pointer::default();
                channel.mouse(None, 0);
            }
            if logged {
                crate::log("radio: tablet draw ended");
                logged = false;
            }
            rendered = 0;
            continue;
        }
        match channel.read(&mut last, &mut pixels) {
            FrameUpdate::Changed => {
                upload = true;
                rendered = now;
            }
            FrameUpdate::Identical => rendered = now,
            FrameUpdate::Pending => {}
        }
        if !fresh_frame(now, rendered) {
            if logged {
                pointer = Pointer::default();
                channel.mouse(None, 0);
                logged = false;
            }
            EDIT_UNTIL.store(0, Ordering::Release);
            continue;
        }
        // Keep drawing the previous texture if the SDK temporarily rejects an upload.
        if upload {
            let next = front ^ 1;
            let id = textures[next];
            let ready = if id < 0 {
                textures[next] = create(pixels.as_ptr(), W as i32, H as i32);
                textures[next] >= 0
            } else {
                update(id, pixels.as_ptr(), W as i32, H as i32) != 0
            };
            if ready {
                front = next;
                upload = false;
            } else if textures[front] < 0 {
                continue;
            }
        }
        let mut bounds: RECT = std::mem::zeroed();
        if GetClientRect(GetForegroundWindow(), &mut bounds) == 0
            || bounds.right <= 0
            || bounds.bottom <= 0
        {
            continue;
        }
        let [px, py, pw, ph] = tablet_bounds(bounds.right, bounds.bottom);
        let width = bounds.right as f32;
        let height = bounds.bottom as f32;
        let left = px as f32 / width;
        let top = py as f32 / height;
        let w = pw as f32 / width;
        let h = ph as f32 / height;
        // Only a drawable, foreground tablet owns input. Do not retain a block
        // on Alt-Tab, game exit, a stale worker, or a zero-sized window.
        block(BLOCK_TABLET);
        crate::tablet_camera::drawn(now);
        let mut m = Mouse {
            size: std::mem::size_of::<Mouse>() as u32,
            ..Default::default()
        };
        let mouse_ready = mouse(&mut m) != 0;
        let filter = pad.get_or_insert_with(|| {
            let filter = PadFilter::load(sdk);
            crate::log(if filter.is_some() {
                "radio: tablet controller input filter ready"
            } else {
                "radio: tablet using ViceHook pointer only"
            });
            filter
        });
        if let Some(filter) = filter {
            filter.frame(m.buttons);
        }
        EDIT_UNTIL.store(
            if channel.focused() { now + 200 } else { 0 },
            Ordering::Release,
        );
        // Separate the tablet from the radio wheel underneath it.
        rect(0., 0., 1., 1., 0x03071160);
        draw(textures[front], left, top, w, h, 1.);
        if !logged {
            crate::log(&format!(
                "radio: tablet drawn {pw}x{ph} at {px},{py} on {}x{}",
                bounds.right, bounds.bottom
            ));
            logged = true;
            opened = now;
            let mut pt = [px + pw / 2, py + ph / 2];
            if mouse_ready
                && ((m.x - 0.5).abs() * width > 2. || (m.y - 0.5).abs() * height > 2.)
                && crate::pad::game_in_front()
                && ClientToScreen(GetForegroundWindow().cast(), &mut pt) != 0
            {
                SetCursorPos(pt[0], pt[1]);
            }
        }
        if !mouse_ready {
            channel.mouse(None, 0);
            pointer = Pointer::default();
            continue;
        }
        let x = (m.x - left) / w;
        let y = (m.y - top) / h;
        let inside = m.inside != 0 && (0.0..1.).contains(&x) && (0.0..1.).contains(&y);
        let (down, delta) = pointer.sample(&m, inside);
        if inside {
            channel.mouse(
                Some(((x * W as f32) as u32, (y * H as f32) as u32, down)),
                delta,
            );
            let cx = (m.x * width).floor();
            let cy = (m.y * height).floor();
            let pulse = 1. - (now.saturating_sub(opened) as f32 / 600.).min(1.);
            let size = 4. + (pulse * 6.).round();
            for (r, color) in [
                (size + 1., 0x07121bff),
                (size, 0x42ffdcff),
                (size - 2., 0x062125ff),
                (1., 0xffffffff),
            ] {
                rect(
                    (cx - r) / width,
                    (cy - r) / height,
                    (2. * r + 1.) / width,
                    (2. * r + 1.) / height,
                    color,
                );
            }
        } else {
            channel.mouse(None, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_covers_camera_and_vehicle_only_masks_triggers_for_clicks() {
        for buttons in 0..=3 {
            let mut keys = Vec::new();
            tablet_actions(buttons, |group, key| keys.push((group, key)));
            for group in [0, 1] {
                assert!(keys.contains(&(group, 0xA987235F)));
                assert!(keys.contains(&(group, 0xD2047988)));
            }
            assert!(keys.contains(&(0, 0xF4330038)));
            assert!(keys.contains(&(0, 0xEE2804D0)));
            assert_eq!(keys.contains(&(0, 0x5B9FD4E2)), buttons & 1 != 0);
            assert_eq!(keys.contains(&(0, 0x6E1F639B)), buttons & 2 != 0);
            assert!(keys.iter().all(|(g, _)| *g < 2));
        }
    }

    #[test]
    fn sdk_dispatch_uses_only_per_frame_disable_with_three_arguments() {
        use std::cell::RefCell;
        thread_local! { static CALLS: RefCell<Vec<Vec<u64>>> = const { RefCell::new(Vec::new()) }; }
        unsafe extern "C" fn init(id: u64) {
            CALLS.with(|calls| calls.borrow_mut().push(vec![id]));
        }
        unsafe extern "C" fn push(arg: u64) {
            CALLS.with(|calls| calls.borrow_mut().last_mut().unwrap().push(arg));
        }
        unsafe extern "C" fn call() -> *mut u64 {
            CALLS.with(|calls| calls.borrow_mut().last_mut().unwrap().push(u64::MAX));
            std::ptr::null_mut()
        }
        let filter = PadFilter { init, push, call };
        unsafe {
            filter.frame(3);
        }
        let mut expected = Vec::new();
        tablet_actions(3, |group, key| {
            expected.push(vec![
                DISABLE_CONTROL_ACTION,
                group as u64,
                key as u64,
                1,
                u64::MAX,
            ])
        });
        CALLS.with(|calls| assert_eq!(*calls.borrow(), expected));
    }

    #[test]
    fn opening_dragging_and_focus_changes_do_not_synthesize_clicks() {
        let mut p = Pointer::default();
        let mut m = Mouse {
            buttons: 1,
            wheel: 960,
            ..Default::default()
        };
        assert_eq!(p.sample(&m, true), (false, 0));
        m.buttons = 0;
        assert_eq!(p.sample(&m, true), (false, 0));
        m.buttons = 1;
        m.wheel += 120;
        assert_eq!(p.sample(&m, true), (true, 120));
        assert_eq!(p.sample(&m, false), (false, 0));
        assert_eq!(p.sample(&m, true), (false, 0));
        assert_eq!(Pointer::default().sample(&m, true), (false, 0));
    }

    #[test]
    fn frame_lease_expires_when_worker_stalls() {
        assert!(!fresh_frame(100, 0));
        assert!(fresh_frame(750, 100));
        assert!(!fresh_frame(751, 100));
    }
}
