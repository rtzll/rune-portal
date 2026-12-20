//! Main-thread bridge to Quartz, Accessibility and ScreenCaptureKit.
use crate::geometry::Rect;
use rune::Pixels;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Mouse {
    pub x: f32,
    pub y: f32,
    pub down: bool,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Window {
    pub frame: Rect,
    pub id: u32,
    pub pid: i32,
}

unsafe extern "C" {
    fn rp_work_area() -> Rect;
    fn rp_access(prompt: bool) -> bool;
    fn rp_capture_access(prompt: bool) -> bool;
    fn rp_warp(pid: i32, x: f32, y: f32) -> bool;
    fn rp_continuous() -> bool;
    fn rp_mouse() -> Mouse;
    fn rp_window(id: u32, mouse: Mouse) -> Window;
    fn rp_finder() -> Window;
    fn rp_land(window: Window, x: f32, y: f32, probe: bool) -> bool;
    fn rp_clear(token: u64);
    fn rp_capture(id: u32, token: u64, ids: *const u32, count: usize);
}
pub fn work_area() -> Rect {
    unsafe { rp_work_area() }
}
pub fn access(prompt: bool) -> bool {
    unsafe { rp_access(prompt) }
}
pub fn capture_access(prompt: bool) -> bool {
    unsafe { rp_capture_access(prompt) }
}
pub fn continuous() -> bool {
    unsafe { rp_continuous() }
}
pub fn warp(w: Window, dest: Mouse) -> bool {
    unsafe { rp_warp(w.pid, dest.x, dest.y) }
}
pub fn mouse() -> Mouse {
    unsafe { rp_mouse() }
}
pub fn window(id: u32, m: Mouse) -> Window {
    unsafe { rp_window(id, m) }
}
pub fn land(w: Window, destination: Rect) -> bool {
    unsafe { rp_land(w, destination.x, destination.y, false) }
}
pub fn finder() -> Window {
    unsafe { rp_finder() }
}
pub fn movable(w: Window) -> bool {
    unsafe { rp_land(w, 0., 0., true) }
}
struct Pending {
    live: Option<Pixels>,
    frames: u64,
    token: u64,
    images: Vec<Option<Pixels>>,
    failed: bool,
}
static PENDING: std::sync::Mutex<Pending> = std::sync::Mutex::new(Pending {
    token: 0,
    live: None,
    frames: 0,
    images: Vec::new(),
    failed: false,
});
fn pending() -> std::sync::MutexGuard<'static, Pending> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner())
}
fn reset() -> u64 {
    let mut p = pending();
    p.token = p.token.wrapping_add(1);
    p.images = vec![None, None];
    p.failed = false;
    p.frames = 0;
    p.live = None;
    p.token
}
pub fn clear() {
    unsafe { rp_clear(reset()) }
}
pub fn capture(id: u32, ids: &[u32]) {
    let token = reset();
    pending().images = std::iter::once(None)
        .chain(ids.iter().map(|id| (*id == 0).then(Pixels::new)))
        .collect();
    unsafe { rp_capture(id, token, ids.as_ptr(), ids.len()) }
}
pub fn failed() -> bool {
    pending().failed
}
#[unsafe(no_mangle)]
extern "C" fn rp_failed(token: u64) {
    let mut p = pending();
    if p.token == token {
        p.failed = true;
    }
}
#[unsafe(no_mangle)]
extern "C" fn rp_pixels(token: u64, slot: u32, ptr: *const u8, w: u32, h: u32) {
    if token != pending().token
        || slot > 16
        || ptr.is_null()
        || w == 0
        || h == 0
        || w > 8192
        || h > 8192
    {
        return;
    }
    // The native bitmap remains valid until this callback returns.
    let mut rgba = unsafe { std::slice::from_raw_parts(ptr, (w * h * 4) as usize) }.to_vec();
    straight(&mut rgba);
    publish(token, slot as usize, w, h, rgba, false);
}
pub(crate) fn straight(rgba: &mut [u8]) {
    // Cocoa supplies premultiplied pixels. Rune expects straight alpha.
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn rp_video(token: u64, ptr: *const u8, w: u32, h: u32, stride: usize) {
    if token != pending().token
        || ptr.is_null()
        || w == 0
        || h == 0
        || w > 8192
        || h > 8192
        || stride < (w as usize) * 4
        || stride > 131072
    {
        return;
    }
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h {
        // CVPixelBuffer owns each padded row until this callback returns.
        let bytes =
            unsafe { std::slice::from_raw_parts(ptr.add(row as usize * stride), w as usize * 4) };
        rgba.extend_from_slice(bytes);
    }
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    straight(&mut rgba);
    publish(token, 0, w, h, rgba, true);
}
pub fn live_frames() -> u64 {
    pending().frames
}
fn publish(token: u64, slot: usize, w: u32, h: u32, rgba: Vec<u8>, video: bool) {
    let mut p = pending();
    if p.token != token || (slot >= p.images.len() && !(video && p.live.is_some())) {
        return;
    }
    if slot == 0 {
        if !video && p.frames > 0 {
            return;
        }
        let pixels = p.live.get_or_insert_with(Pixels::new).clone();
        pixels.set(w, h, rgba);
        if video {
            p.frames += 1;
        }
        if !p.images.is_empty() && p.images[0].is_none() && p.frames <= 1 {
            p.images[0] = Some(pixels);
        }
    } else {
        let pixels = Pixels::new();
        pixels.set(w, h, rgba);
        p.images[slot] = Some(pixels);
    }
}
pub fn images() -> Option<Vec<Pixels>> {
    let mut p = pending();
    if p.images.is_empty() || !p.images.iter().all(Option::is_some) {
        return None;
    }
    Some(
        std::mem::take(&mut p.images)
            .into_iter()
            .map(Option::unwrap)
            .collect(),
    )
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Shot {
    pub x: f32,
    pub y: f32,
    pub buttons: u32,
}
unsafe extern "C" {
    fn rp_begin_aim() -> bool;
    fn rp_next_shot() -> Shot;
    fn rp_end_aim();
    #[cfg(debug_assertions)]
    fn rp_test_aim(x: f32, y: f32, button: i32) -> bool;
}
pub fn begin_aim() -> bool {
    unsafe { rp_begin_aim() }
}
pub fn shot() -> Shot {
    unsafe { rp_next_shot() }
}
pub fn end_aim() {
    unsafe { rp_end_aim() }
}
#[cfg(debug_assertions)]
pub fn test_aim(x: f32, y: f32, button: i32) -> bool {
    unsafe { rp_test_aim(x, y, button) }
}

unsafe extern "C" {
    fn rp_menu(shortcut: bool);
    fn rp_mode(practice: bool);
    #[cfg(debug_assertions)]
    fn rp_test_menu() -> bool;
    fn rp_settings(capture: bool);
    fn rp_setup();
    fn rp_reveal();
}

static MENU: std::sync::OnceLock<Box<dyn Fn(i32) + Send + Sync>> = std::sync::OnceLock::new();
#[unsafe(no_mangle)]
extern "C" fn rp_command(command: i32) {
    if let Some(callback) = MENU.get() {
        callback(command);
    }
}
pub fn menu(shortcut: bool, callback: impl Fn(i32) + Send + Sync + 'static) {
    assert!(MENU.set(Box::new(callback)).is_ok());
    unsafe { rp_menu(shortcut) }
}
pub fn setup() {
    unsafe { rp_setup() }
}
pub fn settings(capture: bool) {
    unsafe { rp_settings(capture) }
}
pub fn reveal() {
    unsafe { rp_reveal() }
}

pub fn mode(practice: bool) {
    unsafe { rp_mode(practice) }
}
#[cfg(debug_assertions)]
pub fn test_menu() -> bool {
    unsafe { rp_test_menu() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_pairs_only_images_from_the_same_drag() {
        let pixel = [64u8, 32, 0, 128];
        let first = reset();
        rp_pixels(first, 0, pixel.as_ptr(), 1, 1);
        assert!(images().is_none());
        let next = reset();
        rp_failed(first);
        rp_pixels(first, 0, pixel.as_ptr(), 1, 1);
        rp_pixels(next, 1, pixel.as_ptr(), 1, 1);
        assert!(!failed());
        assert!(images().is_none());
        rp_pixels(next, 0, pixel.as_ptr(), 1, 1);
        let pair = images().unwrap();
        assert!(images().is_none());
        for layer in &pair {
            layer
                .with_rgba(|_, _, bytes| assert_eq!(bytes, &[128, 64, 0, 128]))
                .unwrap();
        }
        let bgra = [3u8, 2, 1, 255, 0, 0, 0, 0, 6, 5, 4, 255, 0, 0, 0, 0];
        rp_video(next, bgra.as_ptr(), 1, 2, 8);
        rp_pixels(next, 0, pixel.as_ptr(), 1, 1);
        assert_eq!(live_frames(), 1);
        pair[0]
            .with_rgba(|_, _, bytes| assert_eq!(bytes, &[1, 2, 3, 255, 4, 5, 6, 255]))
            .unwrap();
        reset();
        rp_video(next, bgra.as_ptr(), 1, 2, 8);
        assert_eq!(live_frames(), 0);
    }
}
