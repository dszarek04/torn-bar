//! Torn Bar, by dszarek04: your Torn City status inside the WinRust taskbar.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app; mod bars; mod customize; mod gfx; mod icons; mod menu; mod settings; mod theme; mod torn; mod update; mod view; mod widget;

use std::io::Write;
use windows::{Win32::{System::{Com::*, Threading::*}, UI::HiDpi::*}, core::*};

/// errors.log next to the program, a few KB at most. Only where an error happened: never a key or an answer of Torn.
pub fn log(text: &str) {
    let path = settings::dir().join("errors.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 32_000) { let _ = std::fs::remove_file(&path); }
    let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = writeln!(f, "{when} v{} {text}", env!("CARGO_PKG_VERSION")); }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    unsafe {
        if args.iter().any(|a| a == "--close") {
            if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, w!("TornBar.close")) { let _ = SetEvent(e); }
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--style") {
            settings::Store::open().set("style", Some(if args.get(i + 1).is_some_and(|s| s == "glass") { "glass" } else { "bar" }));
        }
        if !bars::single() { return }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    std::panic::set_hook(Box::new(|p| {
        if let Some(l) = p.location() { log(&format!("panic {}:{}", l.file().rsplit(['\\', '/']).next().unwrap_or(""), l.line())) }
        std::process::exit(1);
    }));
    // a widget that has just updated itself does not look again: a release that is somehow wrong must not loop
    if let Err(e) = app::run(!args.iter().any(|a| a == "--updated")) { log(&format!("start {:?}", e.code())) }
}
