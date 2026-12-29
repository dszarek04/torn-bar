//! Ties it together: the windows, the once-a-second tick, asking Torn, and what each menu row does.
use crate::{bars, update, customize::{self, Act, Custom, Out, Run}, gfx::Gfx, icons::{self, Icons}, menu::{Cmd, Menu}, settings::{self, Cfg, ITEMS, Monitors, Place, Store}, theme::{self, Theme}, torn::{self, Status}, view::{self, Cell, Level}, widget::{Glance, Up, Widget}};
use std::{sync::{Mutex, atomic::{AtomicIsize, Ordering::Relaxed}}, cell::RefCell, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Threading::*}, UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*}}, core::*};

const WM_ANSWER: u32 = WM_APP + 1;
const WM_ICONS: u32 = WM_APP + 2;
const WM_UPDATED: u32 = WM_APP + 3;
const TICK: usize = 1;
const GLANCE: usize = 2; // a quick look at the bar and the neighbour, which move with short animations
const HELP: &str = "https://github.com/dszarek04/torn-bar#readme";

pub struct App {
    pub gfx: Gfx, pub cfg: Cfg, pub theme: Theme, pub font: String, pub icon_font: String, pub icons: Icons,
    /// what the last action in the Customize window answered, shown there
    pub said: String,
    store: Store, main: HWND, status: Option<(Status, Instant)>, problem: Option<String>, asking: bool, asked: Option<Instant>,
}

struct All { app: App, widgets: Vec<Widget>, menu: Menu, custom: Option<Custom>, quick: u8 }

thread_local!(static ALL: RefCell<Option<All>> = const { RefCell::new(None) });
static MAIN: AtomicIsize = AtomicIsize::new(0);
static ANSWER: Mutex<Option<std::result::Result<Status, String>>> = Mutex::new(None);

fn tell(msg: u32) { unsafe { let _ = PostMessageW(Some(HWND(MAIN.load(Relaxed) as _)), msg, WPARAM(0), LPARAM(0)); } }

fn open(target: &str) { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL); } }

/// The text on the clipboard, if it holds one.
pub fn clipboard() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let text = GetClipboardData(13 /* CF_UNICODETEXT */).ok().and_then(|h| {
            let mem = HGLOBAL(h.0);
            let p = GlobalLock(mem) as *const u16;
            if p.is_null() { return None }
            let len = (0..4096).take_while(|i| *p.add(*i) != 0).count();
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            let _ = GlobalUnlock(mem);
            Some(text)
        });
        let _ = CloseClipboard();
        text
    }
}

impl App {
    /// A value as it stands in settings.ini; empty when it is not there.
    pub fn raw(&self, key: &str) -> String { self.store.get(key).unwrap_or("").to_string() }

    pub fn place(&self, bar: usize) -> Option<Place> { self.store.get(&settings::place_key(bar)).and_then(settings::parse_place) }

    /// Whether the settings want a widget on this bar.
    pub fn on_bar(&self, bar: usize) -> bool {
        match self.cfg.monitors { Monitors::All => true, Monitors::Main => bar == 0, Monitors::Others => bar > 0 }
    }

    fn look(&mut self) {
        let t = theme::load();
        if t != self.theme { self.font = self.gfx.font(&t.fonts); self.theme = t }
    }

    /// What the widgets show right now.
    fn cells(&self) -> Vec<Cell> {
        if !torn::valid_key(&self.cfg.key) { return view::notice("Set API key", "Click here", Level::Warn) }
        let fresh = self.status.as_ref().filter(|s| s.1.elapsed() < Duration::from_secs(300));
        match (&self.problem, fresh) {
            // no connection for a moment: the last answer still counts down
            (Some(p), Some((s, at))) if p == "Offline" => view::cells(s, &self.cfg, at.elapsed().as_secs() as i64, false),
            (Some(p), _) => view::notice(p, "Torn", Level::Bad),
            (None, Some((s, at))) => view::cells(s, &self.cfg, at.elapsed().as_secs() as i64, false),
            (None, None) => view::notice("Loading…", "Torn", Level::Plain),
        }
    }

    /// Asks Torn when the last answer is old enough, on a worker thread.
    fn ask(&mut self, now: bool) {
        // a question without an answer after a minute is over: its worker is gone
        if self.asking && self.asked.is_some_and(|a| a.elapsed() > Duration::from_secs(60)) { self.asking = false }
        if self.asking || !torn::valid_key(&self.cfg.key) { return }
        let wait = if self.problem.is_some() { self.cfg.refresh.min(20) } else { self.cfg.refresh };
        if !now && self.asked.is_some_and(|a| a.elapsed() < Duration::from_secs(wait)) { return }
        (self.asking, self.asked) = (true, Some(Instant::now()));
        let key = self.cfg.key.clone();
        std::thread::spawn(move || {
            *ANSWER.lock().unwrap() = Some(torn::fetch(&key));
            tell(WM_ANSWER);
        });
    }

    /// Takes the answer a worker left, if there is one. The worker also says so with a message, but a message that
    /// arrives while a click is being handled (opening the browser takes a moment) is lost: the tick looks too.
    fn answer(&mut self) {
        match ANSWER.lock().unwrap().take() {
            Some(Ok(s)) => (self.status, self.problem) = (Some((s, Instant::now())), None),
            Some(Err(e)) => self.problem = Some(e),
            None => return,
        }
        self.asking = false;
    }

    fn set(&mut self, key: &str, value: Option<&str>) {
        self.store.set(key, value);
        self.cfg = self.store.cfg();
    }

    /// What a row of the menu does. Customize opens a window, which is not done here.
    fn act(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Open => open(&self.cfg.click_url),
            Cmd::Refresh => self.ask(true),
            Cmd::Help => open(HELP),
            Cmd::Quit => unsafe { PostQuitMessage(0) },
            Cmd::Customize => {}
        }
    }

    /// What a click or a key in the Customize window asks for.
    fn custom(&mut self, act: Act) {
        self.said.clear();
        match act {
            Act::Set(key, value) => self.set(&key, value.as_deref()),
            Act::Run(Run::MakeKey) => open(torn::KEY_PAGE),
            Act::Run(Run::PasteKey) => match clipboard().map(|t| t.trim().to_string()).filter(|t| torn::valid_key(t)) {
                Some(key) => {
                    self.set("api_key", Some(&key));
                    // a new key may read what the old one could not
                    torn::NARROW.store(false, Relaxed);
                    (self.status, self.problem, self.said) = (None, None, "Key saved".into());
                    self.ask(true);
                }
                None => self.said = "The clipboard holds no 16-character key".into(),
            },
            Act::Run(Run::ForgetKey) => { self.set("api_key", None); (self.status, self.problem, self.said) = (None, None, "Key removed from this PC".into()) }
            Act::Run(Run::Middle) => for bar in 0..4 { self.set(&settings::place_key(bar), None) },
            Act::Run(Run::Help) => open(HELP),
            // everything but the key
            Act::Run(Run::Restore) => { self.store.clear(|k| k == "api_key"); self.cfg = self.store.cfg() }
            Act::Run(Run::RestoreField(i)) => {
                let name = ITEMS[i].1;
                self.store.clear(|k| !(k.ends_with(&format!("_{name}")) || k == format!("{name}_max")));
                self.cfg = self.store.cfg();
            }
            Act::Run(Run::Left(i)) => self.set("order", Some(&settings::order_text(&customize::moved(&self.cfg.order, i, -1)))),
            Act::Run(Run::Right(i)) => self.set("order", Some(&settings::order_text(&customize::moved(&self.cfg.order, i, 1)))),
            Act::Run(Run::Widget) => {}
        }
    }
}

fn window(class: PCWSTR, title: PCWSTR, active: bool) -> Result<HWND> {
    let ex = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | if active { WINDOW_EX_STYLE(0) } else { WS_EX_NOACTIVATE };
    unsafe { CreateWindowExW(ex, class, title, WS_POPUP, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None)?.into()), None) }
}

/// Looks where the bars and the neighbours are. Slowly while all is still; as fast as Windows lets a timer go while
/// something moves and a little after, so that a widget stays on a bar that slides.
fn glance(all: &mut All) {
    let found: Vec<Glance> = all.widgets.iter_mut().map(|w| w.glance(&all.app)).collect();
    if found.contains(&Glance::Stale) { paint(all) }
    let was = all.quick;
    all.quick = if found.iter().any(|g| *g != Glance::Still) { 40 } else { was.saturating_sub(1) };
    if (was > 0) != (all.quick > 0) { unsafe { SetTimer(Some(all.app.main), GLANCE, if all.quick > 0 { 10 } else { 40 }, None); } }
}

/// Draws every widget, and the menu when it is open.
fn paint(all: &mut All) {
    let cells = all.app.cells();
    let owner = all.menu.owner;
    for w in &mut all.widgets { w.update(&all.app, &cells, owner == Some(w.bar)) }
    all.menu.draw(&all.app);
    if let Some(c) = &all.custom { c.stale() }
}

/// Opens the Customize window near the widget on bar `bar`, or brings it to the front.
fn customize(all: &mut All, bar: usize) {
    match &all.custom {
        Some(c) => c.front(),
        None => all.custom = Custom::open(&all.app, bar, all.widgets.get(bar).map_or(all.menu.hwnd, |w| w.hwnd)),
    }
}

fn tick(all: &mut All) {
    let a = &mut all.app;
    if a.store.reload() { a.cfg = a.store.cfg() }
    a.look();
    // one window per bar; a bar that went away just leaves its window hidden
    while all.widgets.len() < bars::count().min(4) {
        let Ok(h) = window(w!("TornBar"), w!("Torn Bar"), false) else { break };
        all.widgets.push(Widget::new(all.widgets.len(), h));
    }
    a.answer();
    a.ask(false);
    paint(all);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // a call of ours into Windows can come back here in the middle of another message: those get the normal handling
    let done = ALL.with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.as_mut().and_then(|all| handle(all, h, msg, wp, lp))));
    done.unwrap_or_else(|| unsafe { DefWindowProcW(h, msg, wp, lp) })
}

fn cursor_x() -> i32 {
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    p.x
}

fn handle(all: &mut All, h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let ok = Some(LRESULT(0));
    let y = (lp.0 >> 16) as i16 as i32;
    let track = || unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); };
    if h == all.app.main {
        match msg {
            WM_TIMER if wp.0 == GLANCE => glance(all),
            WM_TIMER => tick(all),
            WM_ANSWER => { all.app.answer(); paint(all) }
            WM_ICONS => { all.app.icons = Icons::load(&all.app.gfx); paint(all) }
            // the new version is in place and starting: it waits for this one to leave
            WM_UPDATED => unsafe { PostQuitMessage(0) },
            _ => return None,
        }
        return ok;
    }
    if let Some(i) = all.widgets.iter().position(|w| w.hwnd == h) {
        let w = &mut all.widgets[i];
        match msg {
            WM_MOUSEMOVE => {
                track();
                let entered = !std::mem::replace(&mut w.hover, true);
                if !w.mouse_move(cursor_x()) && !entered { return ok }
            }
            WM_MOUSELEAVE => w.hover = false,
            WM_LBUTTONDOWN => { w.mouse_down(cursor_x()); unsafe { SetCapture(h); } return ok }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                match w.mouse_up() {
                    // a widget put somewhere by hand stays there: it no longer follows its neighbour
                    Up::Dropped(place) => { all.app.set(&settings::place_key(i), Some(&settings::place_text(place))); if all.app.cfg.follow { all.app.set("follow", Some("no")) } }
                    // a click on a field opens that field's page
                    Up::Click if torn::valid_key(&all.app.cfg.key) => open(all.app.cfg.url(w.field_at(cursor_x()))),
                    Up::Click => customize(all, i),
                    Up::Nothing => {}
                }
            }
            WM_RBUTTONUP => {
                let (r, s, top) = (w.rect, w.scale(), bars::get(i).is_some_and(|b| b.top));
                all.menu.open(&all.app, i, r, s, top);
            }
            WM_SETCURSOR => return Some(LRESULT(1)),
            _ => return None,
        }
        paint(all);
        return ok;
    }
    if let Some(c) = all.custom.as_mut().filter(|c| c.hwnd == h) {
        match c.message(&all.app, msg, wp, lp) {
            Out::Pass => return None,
            Out::Done => {}
            Out::Act(act) => { all.app.custom(act); paint(all) }
            Out::Close => { all.custom = None; unsafe { let _ = DestroyWindow(h); } }
        }
        return ok;
    }
    if h != all.menu.hwnd { return None }
    let picked = match msg {
        WM_MOUSEMOVE => { track(); if all.menu.mouse_move(y) { all.menu.draw(&all.app) } None }
        WM_MOUSELEAVE => { if all.menu.mouse_move(-1) { all.menu.draw(&all.app) } None }
        WM_LBUTTONUP => all.menu.click(y),
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => { all.menu.close(); paint(all); None }
        WM_KEYDOWN => { let (changed, cmd) = all.menu.key(wp.0 as u32); if changed { all.menu.draw(&all.app) } cmd }
        WM_ACTIVATE if wp.0 as u16 == 0 => { all.menu.close(); paint(all); None }
        _ => return None,
    };
    if let (Some(cmd), Some(owner)) = (picked, all.menu.owner) {
        all.menu.close();
        all.app.act(cmd);
        if cmd == Cmd::Customize { customize(all, owner) }
        paint(all);
    }
    ok
}

pub fn run(look_for_update: bool) -> Result<()> {
    unsafe {
        let class = w!("TornBar");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(None)?.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(None)?.into(), lpszClassName: customize::CLASS, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let close = CreateEventW(None, false, false, w!("TornBar.close"))?; // first of all, so that no "close" gets lost
        let main = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("Torn Bar main"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)?;
        MAIN.store(main.0 as isize, Relaxed);
        let gfx = Gfx::new()?;
        let store = Store::open();
        let icon_font = gfx.font(&["Segoe Fluent Icons".into(), "Segoe MDL2 Assets".into()]);
        let mut app = App { cfg: store.cfg(), theme: Theme::default(), font: String::new(), icon_font, icons: Icons::load(&gfx), said: String::new(), gfx, store, main, status: None, problem: None, asking: false, asked: None };
        app.look();
        let mut all = All { app, widgets: vec![], menu: Menu::new(window(class, w!("Torn Bar menu"), true)?), custom: None, quick: 0 };
        tick(&mut all);
        ALL.set(Some(all));
        // Torn's pictures, the first time
        std::thread::spawn(|| if icons::download_missing() { tell(WM_ICONS) });
        // a newer version, once per start
        let wanted = look_for_update && ALL.with(|c| c.borrow().as_ref().is_some_and(|all| all.app.cfg.update));
        if wanted { std::thread::spawn(|| if update::run() { tell(WM_UPDATED) }); }
        SetTimer(Some(main), TICK, 1000, None);
        SetTimer(Some(main), GLANCE, 40, None);
        let mut msg = MSG::default();
        loop {
            if MsgWaitForMultipleObjects(Some(&[close]), false, INFINITE, QS_ALLINPUT).0 == 0 { break }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT { finish() }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        finish()
    }
}

/// Lets go of the windows and the drawing while Windows is still whole, and leaves without waiting for a worker.
fn finish() -> ! {
    drop(ALL.with(|c| c.borrow_mut().take()));
    std::process::exit(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::customize::Sel;

    /// Draws the Customize window into .bmp files, to look at it without a bar: `cargo test shots -- --ignored`.
    /// SHOTS names the folder for them, ICONS a folder with Torn's pictures, LINES settings as `a=b;c=d`.
    #[test]
    #[ignore]
    fn shots() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let gfx = Gfx::new().unwrap();
        let mut store = Store::default();
        store.put("api_key", "AbCd1234EfGh5678");
        for line in std::env::var("LINES").unwrap_or_default().split(';') { if let Some((k, v)) = line.split_once('=') { store.put(k, v) } }
        let icons = std::env::var("ICONS").map_or_else(|_| Icons::default(), |f| Icons::load_from(&gfx, std::path::Path::new(&f)));
        let icon_font = gfx.font(&["Segoe Fluent Icons".into(), "Segoe MDL2 Assets".into()]);
        let mut app = App { cfg: store.cfg(), theme: Theme::default(), font: String::new(), icon_font, icons, said: String::new(), gfx, store, main: HWND::default(), status: None, problem: None, asking: false, asked: None };
        app.look();
        let dir = std::path::PathBuf::from(std::env::var("SHOTS").unwrap_or_else(|_| ".".into()));
        let mut c = Custom::new(&app, HWND::default(), 1.0, 48.0);
        c.shot(&app, Sel::Widget, None, &dir.join("widget.bmp"));
        c.shot(&app, Sel::Field(0), None, &dir.join("energy.bmp"));
        c.shot(&app, Sel::Field(0), Some((3, 1)), &dir.join("list.bmp"));
        c.shot(&app, Sel::Field(5), None, &dir.join("booster.bmp"));
        c.shot(&app, Sel::Field(8), None, &dir.join("hospital.bmp"));
    }
}
