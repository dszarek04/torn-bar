//! Ties it together: the windows, the once-a-second tick, asking Torn, and what each menu row does.
use crate::{bars, update, gfx::Gfx, icons::{self, Icons}, menu::{Cmd, Menu}, settings::{self, Cfg, ITEMS, Monitors, Place, REFRESH, Store}, theme::{self, Theme}, torn::{self, Status}, view::{self, Cell, Level}, widget::{Glance, Up, Widget}};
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
    /// what the last menu action answered, shown at the top of the menu
    pub said: String,
    store: Store, main: HWND, status: Option<(Status, Instant)>, problem: Option<String>, asking: bool, asked: Option<Instant>,
}

struct All { app: App, widgets: Vec<Widget>, menu: Menu, quick: u8 }

thread_local!(static ALL: RefCell<Option<All>> = const { RefCell::new(None) });
static MAIN: AtomicIsize = AtomicIsize::new(0);
static ANSWER: Mutex<Option<std::result::Result<Status, String>>> = Mutex::new(None);

fn tell(msg: u32) { unsafe { let _ = PostMessageW(Some(HWND(MAIN.load(Relaxed) as _)), msg, WPARAM(0), LPARAM(0)); } }

fn open(target: &str) { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL); } }

/// The text on the clipboard, if it holds one.
fn clipboard() -> Option<String> {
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
        if !torn::valid_key(&self.cfg.key) { return view::notice("Set API key", "Right-click", Level::Warn) }
        let fresh = self.status.as_ref().filter(|s| s.1.elapsed() < Duration::from_secs(300));
        match (&self.problem, fresh) {
            // no connection for a moment: the last answer still counts down
            (Some(p), Some((s, at))) if p == "Offline" => view::cells(s, &self.cfg, at.elapsed().as_secs() as i64),
            (Some(p), _) => view::notice(p, "Torn", Level::Bad),
            (None, Some((s, at))) => view::cells(s, &self.cfg, at.elapsed().as_secs() as i64),
            (None, None) => view::notice("Loading…", "Torn", Level::Plain),
        }
    }

    /// Asks Torn when the last answer is old enough, on a worker thread.
    fn ask(&mut self, now: bool) {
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

    fn answer(&mut self) {
        self.asking = false;
        match ANSWER.lock().unwrap().take() {
            Some(Ok(s)) => (self.status, self.problem) = (Some((s, Instant::now())), None),
            Some(Err(e)) => self.problem = Some(e),
            None => {}
        }
    }

    fn set(&mut self, key: &str, value: Option<&str>) {
        self.store.set(key, value);
        self.cfg = self.store.cfg();
    }

    fn flip(&mut self, key: &str, now: bool) { self.set(key, Some(if now { "no" } else { "yes" })) }

    fn act(&mut self, cmd: Cmd, bar: usize) {
        self.said.clear();
        match cmd {
            Cmd::Open => open(&self.cfg.click_url),
            Cmd::Refresh => self.ask(true),
            Cmd::MakeKey => open(torn::KEY_PAGE),
            Cmd::PasteKey => match clipboard().map(|t| t.trim().to_string()).filter(|t| torn::valid_key(t)) {
                Some(key) => {
                    self.set("api_key", Some(&key));
                    (self.status, self.problem, self.said) = (None, None, "Key saved".into());
                    self.ask(true);
                }
                None => self.said = "The clipboard holds no 16-character key".into(),
            },
            Cmd::ForgetKey => { self.set("api_key", None); (self.status, self.problem, self.said) = (None, None, "Key removed from this PC".into()) }
            Cmd::Glass => self.set("style", Some(if self.cfg.glass { "bar" } else { "glass" })),
            Cmd::Compact => self.flip("compact", self.cfg.compact),
            Cmd::Show(i) => self.flip(&format!("show_{}", ITEMS[i].1), self.cfg.show[i]),
            Cmd::Colors => self.flip("colors", self.cfg.colors),
            Cmd::Captions => self.flip("captions", self.cfg.captions),
            Cmd::Icons => self.flip("icons", self.cfg.icons),
            Cmd::Logo => self.flip("logo", self.cfg.logo),
            Cmd::Update => self.flip("update", self.cfg.update),
            Cmd::FullRed => self.set("full", Some(if self.cfg.full_is_red { "green" } else { "red" })),
            Cmd::Every => {
                let next = REFRESH[(REFRESH.iter().position(|r| *r >= self.cfg.refresh).unwrap_or(0) + 1) % REFRESH.len()];
                self.set("refresh", Some(&next.to_string()));
            }
            Cmd::Monitors => self.set("monitors", Some(match self.cfg.monitors { Monitors::All => "main", Monitors::Main => "others", Monitors::Others => "all" })),
            Cmd::Follow => self.flip("follow", self.cfg.follow),
            Cmd::ResetPlace => self.set(&settings::place_key(bar), None),
            Cmd::Help => open(HELP),
            Cmd::Quit => unsafe { PostQuitMessage(0) },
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
                    Up::Click if torn::valid_key(&all.app.cfg.key) => open(&all.app.cfg.click_url),
                    Up::Click => { let (r, s, top) = (w.rect, w.scale(), bars::get(i).is_some_and(|b| b.top)); all.menu.open(&all.app, i, r, s, top) }
                    Up::Nothing => {}
                }
            }
            WM_RBUTTONUP => {
                all.app.said.clear();
                let (r, s, top) = (w.rect, w.scale(), bars::get(i).is_some_and(|b| b.top));
                all.menu.open(&all.app, i, r, s, top);
            }
            WM_SETCURSOR => return Some(LRESULT(1)),
            _ => return None,
        }
        paint(all);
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
        all.app.act(cmd, owner);
        if !cmd.stays() { all.menu.close() }
        paint(all);
    }
    ok
}

pub fn run(look_for_update: bool) -> Result<()> {
    unsafe {
        let class = w!("TornBar");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(None)?.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let close = CreateEventW(None, false, false, w!("TornBar.close"))?; // first of all, so that no "close" gets lost
        let main = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("Torn Bar main"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)?;
        MAIN.store(main.0 as isize, Relaxed);
        let gfx = Gfx::new()?;
        let store = Store::open();
        let icon_font = gfx.font(&["Segoe Fluent Icons".into(), "Segoe MDL2 Assets".into()]);
        let mut app = App { cfg: store.cfg(), theme: Theme::default(), font: String::new(), icon_font, icons: Icons::load(&gfx), said: String::new(), gfx, store, main, status: None, problem: None, asking: false, asked: None };
        app.look();
        let mut all = All { app, widgets: vec![], menu: Menu::new(window(class, w!("Torn Bar menu"), true)?), quick: 0 };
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
