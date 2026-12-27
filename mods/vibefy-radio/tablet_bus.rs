//! Fixed-size local radio surface. The UI process writes premultiplied BGRA.
//! The game never waits for a frame. Only tablet-relative pointer events return.
#![allow(dead_code)]
use std::{
    ffi::c_void,
    sync::atomic::{
        AtomicU32,
        Ordering::{Acquire, Relaxed, Release},
    },
};
pub const W: usize = 686;
pub const H: usize = 426;
const N: usize = W * H;
#[repr(C)]
struct Surface {
    busy: AtomicU32,
    sequence: AtomicU32,
    pointer: AtomicU32,
    scroll: AtomicU32,
    down_count: AtomicU32,
    pixels: std::cell::UnsafeCell<[u32; N]>,
    search: AtomicU32,
    head: AtomicU32,
    tail: AtomicU32,
    chars: [AtomicU32; 64],
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileMappingW(
        file: *mut c_void,
        attr: *const c_void,
        protect: u32,
        hi: u32,
        lo: u32,
        name: *const u16,
    ) -> *mut c_void;
    fn MapViewOfFile(file: *mut c_void, access: u32, hi: u32, lo: u32, len: usize) -> *mut c_void;
    fn UnmapViewOfFile(addr: *const c_void) -> i32;
    fn CloseHandle(file: *mut c_void) -> i32;
}
// Keep the kernel handle alive so another process can open the same name.
pub struct Bus(*mut Surface, *mut c_void);

#[derive(Debug, PartialEq, Eq)]
pub enum FrameUpdate {
    Pending,
    Identical,
    Changed,
}
impl Drop for Bus {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(self.0.cast());
            CloseHandle(self.1);
        }
    }
}
impl Bus {
    pub fn open(session: u64) -> Option<Self> {
        let name: Vec<u16> = format!("Local\\VibefyTablet3-{session}")
            .encode_utf16()
            .chain([0])
            .collect();
        let len = std::mem::size_of::<Surface>();
        unsafe {
            let file = CreateFileMappingW(
                (-1isize) as *mut _,
                std::ptr::null(),
                4,
                0,
                len as u32,
                name.as_ptr(),
            );
            if file.is_null() {
                return None;
            }
            let view = MapViewOfFile(file, 6, 0, 0, len);
            if view.is_null() {
                CloseHandle(file);
                None
            } else {
                Some(Self(view.cast(), file))
            }
        }
    }
    fn surface(&self) -> &Surface {
        unsafe { &*self.0 }
    }
    pub fn send(&self, pixels: &[u32]) {
        let s = self.surface();
        if pixels.len() != N || s.busy.compare_exchange(0, 1, Acquire, Relaxed).is_err() {
            return;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), s.pixels.get().cast(), N);
        }
        s.sequence.fetch_add(1, Release);
        s.busy.store(0, Release);
    }
    pub fn read(&self, last: &mut u32, dst: &mut [u32]) -> FrameUpdate {
        let s = self.surface();
        if dst.len() != N
            || s.sequence.load(Acquire) == *last
            || s.busy.compare_exchange(0, 1, Acquire, Relaxed).is_err()
        {
            return FrameUpdate::Pending;
        }
        // The writer cannot touch the shared pixels until we release busy.
        // Compare whole pixels, without a hash collision risk. An unchanged
        // frame still refreshes the lease but needs no texture upload.
        let src = unsafe { &*s.pixels.get() };
        let update = if dst == src.as_slice() {
            FrameUpdate::Identical
        } else {
            dst.copy_from_slice(src);
            FrameUpdate::Changed
        };
        *last = s.sequence.load(Acquire);
        s.busy.store(0, Release);
        update
    }
    pub fn mouse(&self, point: Option<(u32, u32, bool)>, delta: i32) {
        let s = self.surface();
        let packed = point.map_or(0, |(x, y, b)| {
            1 << 31 | (b as u32) << 30 | x.min(W as u32 - 1) | (y.min(H as u32 - 1) << 12)
        });
        // The script fiber is the only pointer producer.
        let prev = s.pointer.load(Relaxed);
        if prev != packed {
            s.pointer.store(packed, Release);
        }
        if packed & (1 << 30) != 0 && prev & (1 << 30) == 0 {
            s.down_count.fetch_add(1, Release);
        }
        if delta != 0 {
            s.scroll.fetch_add(delta as u32, Release);
        }
    }
    pub fn search_focus(&self, active: bool) {
        let s = self.surface();
        s.search.store(active as u32, Release);
        if !active {
            s.tail.store(s.head.load(Acquire), Release);
        }
    }
    pub fn focused(&self) -> bool {
        self.surface().search.load(Acquire) != 0
    }
    pub fn type_char(&self, c: char) {
        let s = self.surface();
        let h = s.head.load(Relaxed);
        if !self.focused() || h.wrapping_sub(s.tail.load(Acquire)) >= 64 {
            return;
        }
        s.chars[(h % 64) as usize].store(c as u32, Relaxed);
        s.head.store(h.wrapping_add(1), Release);
    }
    pub fn next_char(&self) -> Option<char> {
        let s = self.surface();
        let t = s.tail.load(Relaxed);
        if t == s.head.load(Acquire) {
            return None;
        }
        let c = s.chars[(t % 64) as usize].swap(0, Relaxed);
        s.tail.store(t.wrapping_add(1), Release);
        char::from_u32(c)
    }
    pub fn pointer(&self) -> (Option<(u32, u32, bool)>, u32, i32) {
        let s = self.surface();
        let n = s.down_count.load(Acquire);
        let p = s.pointer.load(Acquire);
        (
            (p >> 31 != 0).then_some((p & 4095, (p >> 12) & 4095, p & (1 << 30) != 0)),
            n,
            s.scroll.swap(0, Acquire) as i32,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn game_radio_native_surface() {
        let id = (std::process::id() as u64) << 32;
        let a = Bus::open(id).unwrap();
        let b = Bus::open(id).unwrap();
        let mut image = vec![0; N];
        let mut last = 0;
        assert_eq!(b.read(&mut last, &mut image), FrameUpdate::Pending);
        a.send(&vec![0xffcc4411; N]);
        assert_eq!(b.read(&mut last, &mut image), FrameUpdate::Changed);
        assert_eq!(image[N - 1], 0xffcc4411);
        assert_eq!(b.read(&mut last, &mut image), FrameUpdate::Pending);
        // Idle redraws must renew the worker lease without re-uploading pixels.
        for _ in 0..60 {
            a.send(&image);
            assert_eq!(b.read(&mut last, &mut image), FrameUpdate::Identical);
        }
        let mut changed = image.clone();
        changed[N - 1] = 123;
        a.send(&changed);
        assert_eq!(b.read(&mut last, &mut image), FrameUpdate::Changed);
        assert_eq!(image[N - 1], 123);
        b.type_char('x');
        assert_eq!(a.next_char(), None);
        a.search_focus(true);
        b.type_char('ș');
        assert_eq!(a.next_char(), Some('ș'));
        a.search_focus(false);
        b.mouse(Some((12, 43, true)), 120);
        b.mouse(Some((12, 43, false)), 0);
        assert_eq!(a.pointer(), (Some((12, 43, false)), 1, 120));
        assert_eq!(a.pointer().2, 0);
    }
}
