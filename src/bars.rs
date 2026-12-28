//! Finds the WinRust bars and says whether a widget may show on them.
use windows::{Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*}}, core::*};

/// A bar on screen. `usable`: visible, lying along the bottom or top, and no full screen program on its monitor.
#[derive(Clone, Copy)]
pub struct Bar { pub rect: RECT, pub scale: f32, pub top: bool, pub usable: bool }

fn rect_of(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok()? };
    Some(r)
}

fn monitor(h: HWND) -> (HMONITOR, RECT) {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let m = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    unsafe { let _ = GetMonitorInfoW(m, &mut mi); }
    (m, mi.rcMonitor)
}

/// The bars of the other monitors, left to right.
fn others() -> Vec<HWND> {
    let (mut all, mut last) = (vec![], None);
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("topbar_second"), None) } {
        if h.is_invalid() { break }
        if let Some(r) = rect_of(h) { all.push((r.left, r.top, h)) }
        last = Some(h);
    }
    all.sort_by_key(|b| (b.0, b.1));
    all.into_iter().map(|b| b.2).collect()
}

/// How many bars there are: the main one and one per other monitor.
pub fn count() -> usize {
    if unsafe { FindWindowW(w!("topbar"), None) }.is_ok_and(|h| !h.is_invalid()) { 1 + others().len() } else { 0 }
}

/// 0 = the main bar; 1, 2... = the other monitors' bars.
pub fn get(index: usize) -> Option<Bar> {
    let hwnd = if index == 0 { unsafe { FindWindowW(w!("topbar"), None) }.ok().filter(|h| !h.is_invalid())? } else { *others().get(index - 1)? };
    let r = rect_of(hwnd)?;
    let (mon, m) = monitor(hwnd);
    let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
    let on_screen = r.top >= m.top - 2 && r.bottom <= m.bottom + 2;
    let flat = r.right - r.left > (r.bottom - r.top) * 4;
    let usable = unsafe { IsWindowVisible(hwnd).as_bool() } && on_screen && flat && !full_screen(mon, m);
    Some(Bar { rect: r, scale, top: r.top + r.bottom < m.top + m.bottom, usable })
}

/// True while the window in front covers the whole monitor and is not the desktop or a bar: a game, a video.
fn full_screen(mon: HMONITOR, m: RECT) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if front.is_invalid() || monitor(front).0 != mon { return false }
        let Some(r) = rect_of(front) else { return false };
        if r.left > m.left || r.top > m.top || r.right < m.right || r.bottom < m.bottom { return false }
        let mut name = [0u16; 64];
        let n = GetClassNameW(front, &mut name) as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        !["Progman", "WorkerW", "Shell_TrayWnd", "topbar", "topbar_second", "TornBar"].contains(&name.as_str()) && !name.starts_with("rust-explorer")
    }
}

/// The View Bar Spotify widget on this bar, if that mod runs: its rectangle and whether it shows right now (it leaves
/// after a while without music). A hidden one still says where it would be.
pub fn neighbour(bar: RECT) -> Option<(RECT, bool)> {
    let mut last = None;
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("ViewBarSpotify"), w!("View Bar Spotify")) } {
        if h.is_invalid() { break }
        last = Some(h);
        let Some(r) = rect_of(h) else { continue };
        let on_bar = r.left >= bar.left && r.right <= bar.right && r.top < bar.bottom && r.bottom > bar.top && r.right - r.left > 8;
        if on_bar { return Some((r, unsafe { IsWindowVisible(h).as_bool() })) }
    }
    None
}

/// Puts the window back above the bar when the bar came in front of it.
pub fn keep_above(h: HWND) {
    unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
}

/// True when this is the only open widget. Waits for an earlier one that is just closing.
pub fn single() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, true, w!("TornBar.single")) else { return false };
        GetLastError() != ERROR_ALREADY_EXISTS || matches!(WaitForSingleObject(m, 5000), WAIT_OBJECT_0 | WAIT_ABANDONED)
    }
}
