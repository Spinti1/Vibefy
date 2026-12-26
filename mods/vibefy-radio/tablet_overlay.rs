//! ViceHook SDK script. The game's own overlay draws the tablet each frame.
use crate::tablet_bus::{Bus, H, W};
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
    let mut prev_wheel = None;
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
            crate::log("radio: ViceHook tablet renderer ready");
        }
        let Some(channel) = bus.as_ref() else {
            continue;
        };
        let now = crate::protocol::now();
        if UNTIL.load(Ordering::Acquire) <= now || !crate::pad::game_in_front() {
            EDIT_UNTIL.store(0, Ordering::Release);
            if prev_wheel.take().is_some() {
                channel.mouse(None, 0);
            }
            if logged {
                crate::log("radio: tablet draw ended");
                logged = false;
            }
            rendered = 0;
            continue;
        }
        // ViceHook: block keys, buttons, wheel and the captured camera pointer.
        block(1 | 2 | 4 | 8);
        if channel.focused() {
            EDIT_UNTIL.store(now + 200, Ordering::Release);
        } else {
            EDIT_UNTIL.store(0, Ordering::Release);
        }
        if channel.read(&mut last, &mut pixels) {
            let next = front ^ 1;
            let id = textures[next];
            if id < 0 {
                textures[next] = create(pixels.as_ptr(), W as i32, H as i32);
                if textures[next] < 0 {
                    continue;
                }
            } else if update(id, pixels.as_ptr(), W as i32, H as i32) == 0 {
                continue;
            }
            front = next;
            rendered = now;
        }
        if rendered == 0 || now.saturating_sub(rendered) > 650 {
            channel.mouse(None, 0);
            continue;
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
            if crate::pad::game_in_front()
                && ClientToScreen(GetForegroundWindow().cast(), &mut pt) != 0
            {
                SetCursorPos(pt[0], pt[1]);
            }
        }
        let mut m = Mouse {
            size: 24,
            ..Default::default()
        };
        if mouse(&mut m) == 0 {
            channel.mouse(None, 0);
            prev_wheel = None;
            continue;
        }
        let delta = prev_wheel
            .replace(m.wheel)
            .map_or(0, |v| m.wheel.wrapping_sub(v));
        let x = (m.x - left) / w;
        let y = (m.y - top) / h;
        if m.inside != 0 && (0.0..1.).contains(&x) && (0.0..1.).contains(&y) {
            channel.mouse(
                Some((
                    (x * W as f32) as u32,
                    (y * H as f32) as u32,
                    m.buttons & 1 != 0,
                )),
                delta.clamp(-1200, 1200),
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
