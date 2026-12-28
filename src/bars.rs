//! Finds the WinRust bars and says whether a widget may show on them.
use windows::{Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*}}, core::*};

/// A bar on screen. `usable`: visible, lying along the bottom or top, and at least partly on its monitor. `home`: all
/// of it is there; the bar slides off the edge for a full screen program and back. `covered`: such a program is in
/// front on its monitor right now.
#[derive(Clone, Copy)]
pub struct Bar { pub hwnd: HWND, pub rect: RECT, pub scale: f32, pub top: bool, pub usable: bool, pub home: bool, pub covered: bool }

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
    let home = r.top >= m.top - 2 && r.bottom <= m.bottom + 2;
    let flat = r.right - r.left > (r.bottom - r.top) * 4;
    let usable = unsafe { IsWindowVisible(hwnd).as_bool() } && flat && r.bottom > m.top && r.top < m.bottom;
    Some(Bar { hwnd, rect: r, scale, top: r.top + r.bottom < m.top + m.bottom, usable, home, covered: full_screen(mon, m) })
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

/// The View Bar Spotify widget on this bar: its window, where its pill starts and ends on screen, and whether it shows
/// right now (it leaves after a while without music). A hidden one still says where it would be.
#[derive(Clone, Copy, PartialEq)]
pub struct Neighbour { pub hwnd: HWND, pub left: i32, pub right: i32, pub showing: bool }

/// The neighbour on this bar, if that mod runs. `last`: the left edge seen before, for when it cannot be seen now.
pub fn neighbour(bar: RECT, last: Option<i32>) -> Option<Neighbour> {
    let mut prev = None;
    while let Ok(h) = unsafe { FindWindowExW(None, prev, w!("ViewBarSpotify"), w!("View Bar Spotify")) } {
        if h.is_invalid() { break }
        prev = Some(h);
        let Some(r) = rect_of(h) else { continue };
        let on_bar = r.left >= bar.left && r.right <= bar.right && r.top < bar.bottom && r.bottom > bar.top && r.right - r.left > 8;
        if !on_bar { continue }
        let showing = unsafe { IsWindowVisible(h).as_bool() };
        let left = if showing { pill_left(h, r).or(last.filter(|x| (r.left..r.right).contains(x))).unwrap_or(r.left) } else { r.left };
        return Some(Neighbour { hwnd: h, left, right: r.right, showing });
    }
    None
}

/// Where the neighbour's pill starts. Its window always has the same width; the pill grows and shrinks with the song's
/// title at the right end of it, and the rest is clear. Windows gives the mouse only to pixels that are not clear, so
/// asking which window is under a point finds the pill. None while something else covers it.
fn pill_left(h: HWND, r: RECT) -> Option<i32> {
    let y = (r.top + r.bottom) / 2;
    let at = |x: i32| unsafe { WindowFromPoint(POINT { x, y }) } == h;
    let (mut clear, mut pill) = (r.left, r.right - 3);
    if !at(pill) { return None }
    if at(clear) { return Some(clear) }
    while pill - clear > 1 {
        let mid = (clear + pill) / 2;
        if at(mid) { pill = mid } else { clear = mid }
    }
    Some(pill)
}

/// True when `top` is somewhere above `h` among the windows. Above a window that is always on top there are few.
pub fn above(h: HWND, top: HWND) -> bool {
    let mut w = h;
    for _ in 0..400 {
        match unsafe { GetWindow(w, GW_HWNDPREV) } { Ok(up) if up == top => return true, Ok(up) => w = up, Err(_) => break }
    }
    false
}

/// Puts the window back above the bar when the bar came in front of it. `under`: a window to stay right below, so
/// that it is the one on top where the two meet; not while the bar is in front of that one too.
pub fn keep_above(h: HWND, bar: HWND, under: Option<HWND>) {
    let under = under.filter(|n| !above(*n, bar));
    unsafe { let _ = SetWindowPos(h, Some(under.unwrap_or(HWND_TOPMOST)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
}

/// Moves the window and nothing else: it keeps its picture and its place among the other windows.
pub fn move_to(h: HWND, x: i32, y: i32) {
    unsafe { let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
}

/// True when this is the only open widget. Waits for an earlier one that is just closing.
pub fn single() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, true, w!("TornBar.single")) else { return false };
        GetLastError() != ERROR_ALREADY_EXISTS || matches!(WaitForSingleObject(m, 5000), WAIT_OBJECT_0 | WAIT_ABANDONED)
    }
}
