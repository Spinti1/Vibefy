//! ABI 1 visual starter. Identity -1 is for the preview only.
#[link(wasm_import_module = "vibefy")]
unsafe extern "C" {
    fn number(index: i32) -> f32;
    fn emit(kind: i32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32);
}

#[unsafe(no_mangle)]
pub extern "C" fn abi() -> i32 { 1 }
#[unsafe(no_mangle)]
pub extern "C" fn identity() -> i32 { -1 }
#[unsafe(no_mangle)]
pub extern "C" fn capabilities() -> i32 { 0 }

fn read(i: i32) -> f32 { unsafe { number(i) } }

#[unsafe(no_mangle)]
pub extern "C" fn render() {
    let (x, y, w, h) = (read(0), read(1), read(2), read(3));
    if w < 1.0 || h < 1.0 { return; }
    let playing = read(6) > 0.0;
    let beat = if playing { read(17).clamp(0.0, 1.0) } else { 0.0 };
    let bars = 21;
    let step = w / bars as f32;
    for i in 0..bars {
        let distance = (i as f32 - 10.0).abs() / 10.0;
        let height = h * (0.09 + 0.86 * beat * (1.0 - distance).powi(2));
        let left = x + step * (i as f32 + 0.16);
        let top = y + (h - height) * 0.5;
        let alpha = 0.95 - distance * 0.58;
        // A rounded bar in the current theme's accent color.
        unsafe { emit(3, left, top, step * 0.68, height, step * 0.34, alpha, -1.0, 0.0) }
    }
    if playing { unsafe { emit(8, 24.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0) } }
}
