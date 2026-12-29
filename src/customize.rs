//! The Customize window: a preview of the widget on its bar, whose fields are dragged into another order and clicked
//! for their own settings, and under it the settings of what was clicked. Every change goes to settings.ini at once,
//! so the widget on the bar shows it right away. Drawn here, in the way of Windows 11, light or dark.
use crate::{app::{self, App}, bars, gfx::{Canvas, Gfx, Label, rect, room_of}, settings::{CAPTION, Cfg, ITEMS, Item, Monitors, N, REFRESH, TEXTS, Text, hex, hex_text, order_text}, theme::{BAD, GOOD, Rgb, WARN, mix}, torn::{Bar, HOME, Status, Travel, valid_key}, view::{self, Cell}, widget::{self, Laid, PAD}};
use windows::{Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{LibraryLoader::GetModuleHandleW, Registry::*}, UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::*};

pub const CLASS: PCWSTR = w!("TornBarCustomize");
const W: f32 = 1040.0;
const EDGE: f32 = 24.0;
const TOP: f32 = 20.0; // above the bar of the preview
const HINT: f32 = 44.0; // under it, down to the settings
const COLS: f32 = 3.0;
const COL_GAP: f32 = 32.0;
const NAME: f32 = 124.0; // where a row's control starts
const WHITE: Rgb = Rgb(255, 255, 255);

/// What the settings under the preview are of: the whole widget, its logo, or one field (its place in `ITEMS`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sel { Widget, Logo, Field(usize) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Run { MakeKey, PasteKey, ForgetKey, Middle, Help, Restore, RestoreField(usize), Widget, Left(usize), Right(usize) }

/// What a click or a key in the window asks of the program.
#[derive(Clone, PartialEq, Debug)]
pub enum Act { Set(String, Option<String>), Run(Run) }

/// What became of a message: not one of the window's, taken care of, something to do, or the window is to close.
pub enum Out { Pass, Done, Act(Act), Close }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit { Percent, Pixels, Tenths, Hours }

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Head, Note,
    /// a tick box: its name in settings.ini, and whether it is on
    Switch(String, bool),
    /// a list to choose from: each choice as (on screen, in settings.ini), and the one chosen
    Choice(String, Vec<(String, String)>, usize),
    /// a number on a slider: its value, the least and the most
    Num(String, i64, i64, i64, Unit),
    /// a text to type: what it is, what it shows while it is empty, and its longest
    Write(String, String, String, usize),
    Push(Run),
    /// the next column starts here
    Break,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Row { pub name: String, pub kind: Kind }

fn list(v: &[(&str, &str)]) -> Vec<(String, String)> { v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }

/// The settings of what is selected, column by column. `said`: what the last action answered. `narrow`: the key may
/// not read the basic profile. `raw`: a value as it stands in settings.ini, for the texts being typed.
pub fn rows(cfg: &Cfg, sel: Sel, said: &str, narrow: bool, raw: &dyn Fn(&str) -> String) -> Vec<Row> {
    let row = |name: &str, kind: Kind| Row { name: name.into(), kind };
    let head = |name: &str| row(name, Kind::Head);
    let note = |name: &str| row(name, Kind::Note);
    let switch = |name: &str, key: &str, on: bool| row(name, Kind::Switch(key.into(), on));
    let choice = |name: &str, key: &str, all: &[(&str, &str)], now: usize| row(name, Kind::Choice(key.into(), list(all), now));
    let num = |name: &str, key: &str, v: i64, min: i64, max: i64, unit: Unit| row(name, Kind::Num(key.into(), v, min, max, unit));
    let write = |name: &str, key: &str, empty: &str, max: usize| row(name, Kind::Write(key.into(), raw(key), empty.into(), max));
    let push = |name: &str, run: Run| row(name, Kind::Push(run));
    let brk = || row("", Kind::Break);
    match sel {
        Sel::Field(i) => {
            let (item, key, name, _) = ITEMS[i];
            let f = &cfg.fields[i];
            let k = |setting: &str| format!("{setting}_{key}");
            let (usual, over) = match item { _ if item.is_bar() => ("Full", "When it is full"), _ if item.is_stay() => ("Out", "When you are out"), _ => ("Ready", "When it is over") };
            let mut r = vec![head(name)];
            if item == Item::Travel { r.push(note("It is on the widget only while you fly.")) }
            if item.is_stay() && narrow { r.push(note("Your key may not read this. Generate a new one in the widget's settings: it replaces the old one.")) }
            r.extend([switch("Show", &k("show"), f.show), write("Caption", &k("caption"), if item == Item::Travel { "Flying" } else { name }, CAPTION)]);
            if item.is_bar() { r.push(choice("Text", &k("text"), &[("120/150", "both"), ("120", "now"), ("80%", "percent"), ("Time until full", "left")], TEXTS.iter().position(|t| t.0 == f.text).unwrap_or(0))) }
            if item == Item::Travel { r.push(choice("Text", &k("text"), &[("Place and time", "both"), ("Time", "left")], (f.text != Text::Both) as usize)) }
            r.push(choice("Times", &k("time"), &[("1h23m", "short"), ("1:23:05", "exact")], f.exact as usize));
            if item != Item::Travel {
                r.push(choice(over, &k("ready"), &[("Show it", "show"), ("Hide it", "hide")], f.hide_ready as usize));
                r.push(write("It says then", &k("done"), usual, CAPTION));
                r.push(note(if item.is_bar() { "In place of the time until it is full, unless it is hidden then." } else { "In place of the time, unless it is hidden then." }));
            }
            r.extend([brk(), head("Look")]);
            if !item.is_bar() { r.push(switch("Torn's icon", &k("icon"), f.icon)) }
            r.push(switch("Line under it", &k("line"), f.line));
            if item != Item::Travel { r.push(switch("Green, yellow and red", &k("colors"), f.colors)) }
            r.push(write("Own colour", &k("color"), "none", 7));
            if item.is_bar() {
                r.push(choice("A full bar is", &k("full"), &[("Green: good", "green"), ("Red: wasting", "red")], f.full_red as usize));
                if !f.full_red { r.extend([num("Yellow below", &k("warn"), f.warn, 0, 100, Unit::Percent), num("Red below", &k("bad"), f.bad, 0, 100, Unit::Percent)]) }
            }
            if item.has_limit() {
                r.push(switch("Show its limit", &k("limit"), f.limit));
                r.push(num("Limit", &format!("{key}_max"), f.max.min(72), 1, 72, Unit::Hours));
            }
            let at = cfg.order.iter().position(|o| *o == i).unwrap_or(0);
            r.extend([brk(), head("Click"), write("It opens", &k("url"), "the widget's page", 200), head("Place"), note("Drag the field in the preview, or:")]);
            if at > 0 { r.push(push("Move left", Run::Left(i))) }
            if at + 1 < N { r.push(push("Move right", Run::Right(i))) }
            r.extend([head(""), push(&format!("Restore {name}"), Run::RestoreField(i)), push("The widget's settings", Run::Widget)]);
            r
        }
        Sel::Logo => vec![head("Torn's logo"), switch("Show", "logo", cfg.logo), note("Torn's site icon, in front of the fields. With Torn's icons off it is a letter."), head(""), push("The widget's settings", Run::Widget)],
        Sel::Widget => {
            let has_key = valid_key(&cfg.key);
            let every = REFRESH.iter().position(|r| *r >= cfg.refresh).unwrap_or(REFRESH.len() - 1);
            let key_note = if !said.is_empty() { said } else if has_key { "API key: saved on this PC" } else { "API key: not set" };
            vec![
                head("Look"),
                choice("Style", "style", &[("Match the bar", "bar"), ("Glass", "glass")], cfg.glass as usize),
                num("Glass", "solid", cfg.solid, 0, 100, Unit::Percent),
                switch("Compact: opens under the mouse", "compact", cfg.compact),
                switch("Captions", "captions", cfg.captions),
                switch("Torn's icons", "icons", cfg.icons),
                switch("Torn's logo", "logo", cfg.logo),
                switch("Bold numbers", "bold", cfg.bold),
                num("Text size", "size", cfg.size, 80, 140, Unit::Percent),
                num("Spacing", "gap", cfg.gap, 4, 40, Unit::Pixels),
                num("Lines", "thick", cfg.thick, 10, 60, Unit::Tenths),
                brk(),
                head("Colours"),
                switch("Green, yellow and red", "colors", cfg.colors),
                write("Good", "color_good", &hex_text(GOOD), 7),
                write("Getting low", "color_warn", &hex_text(WARN), 7),
                write("Bad", "color_bad", &hex_text(BAD), 7),
                head("Place"),
                choice("Show on", "monitors", &[("All monitors", "all"), ("Main monitor", "main"), ("Other monitors", "others")], match cfg.monitors { Monitors::All => 0, Monitors::Main => 1, Monitors::Others => 2 }),
                switch("Sit next to View Bar Spotify", "follow", cfg.follow),
                push("Back to the middle of the bar", Run::Middle),
                brk(),
                head("Torn"),
                note(key_note),
                push("Generate a key on torn.com\u{2026}", Run::MakeKey),
                push("Paste key from clipboard", Run::PasteKey),
                push("Forget key", Run::ForgetKey),
                choice("Refresh every", "refresh", &REFRESH.map(|r| (format!("{r} seconds"), r.to_string())).iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>(), every),
                write("A click opens", "click_url", HOME, 200),
                head(concat!("Torn Bar ", env!("CARGO_PKG_VERSION"))),
                switch("Update automatically", "update", cfg.update),
                push("Help and source code", Run::Help),
                push("Restore defaults", Run::Restore),
            ]
        }
    }
}

/// Where a row is: its whole rectangle.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Place { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

fn column() -> f32 { (W - 2.0 * EDGE - (COLS - 1.0) * COL_GAP) / COLS }

/// Lays the rows out in columns from `top` down. `note`: how high a note's text is at a column's width.
pub fn places(rows: &[Row], top: f32, note: &dyn Fn(&str) -> f32) -> Vec<Place> {
    let (mut col, mut y) = (0.0, top);
    rows.iter().map(|r| {
        let h = match &r.kind {
            Kind::Break => { col += 1.0; y = top; return Place::default() }
            // the first head of a column stands at its top; an empty one is only room
            Kind::Head => if r.name.is_empty() { 16.0 } else if y == top { 38.0 } else { 54.0 },
            Kind::Note => note(&r.name) + 8.0,
            Kind::Push(_) => 40.0,
            _ => 40.0,
        };
        let p = Place { x: EDGE + col * (column() + COL_GAP), y, w: column(), h };
        y += h;
        p
    }).collect()
}

/// The rectangle of a row's control: x, y, width, height.
pub fn control(r: &Row, p: &Place) -> (f32, f32, f32, f32) {
    match r.kind {
        Kind::Push(_) => (p.x, p.y + p.h - 36.0, p.w, 32.0),
        Kind::Switch(..) => (p.x, p.y + p.h - 36.0, p.w, 32.0),
        _ => (p.x + NAME, p.y + p.h - 36.0, p.w - NAME, 32.0),
    }
}

fn inside(p: (f32, f32), r: (f32, f32, f32, f32)) -> bool { p.0 >= r.0 && p.0 < r.0 + r.2 && p.1 >= r.1 && p.1 < r.1 + r.3 }

/// The row whose control is under a point.
pub fn hit(rows: &[Row], places: &[Place], p: (f32, f32)) -> Option<usize> {
    rows.iter().zip(places).position(|(r, pl)| !matches!(r.kind, Kind::Head | Kind::Note | Kind::Break) && inside(p, control(r, pl)))
}

/// The slider's rail inside its control: where it starts and how long it is. The number stands to its right.
fn rail(c: (f32, f32, f32, f32)) -> (f32, f32) { (c.0 + 10.0, c.2 - 20.0 - 58.0) }

/// The number a slider says with the mouse at `x`.
pub fn slid(c: (f32, f32, f32, f32), x: f32, min: i64, max: i64) -> i64 {
    let (from, long) = rail(c);
    (min + ((x - from) / long * (max - min) as f32).round() as i64).clamp(min, max)
}

fn shown(v: i64, unit: Unit) -> String {
    match unit { Unit::Percent => format!("{v}%"), Unit::Pixels => format!("{v} px"), Unit::Tenths => format!("{}.{} px", v / 10, v % 10), Unit::Hours => format!("{v} h") }
}

/// The open list of a choice with `n` rows, under its control or above it where there is no room.
fn list_rect(c: (f32, f32, f32, f32), n: usize, room: f32) -> (f32, f32, f32, f32) {
    let high = n as f32 * 32.0 + 8.0;
    (c.0, if c.1 + c.3 + high > room && c.1 > high { c.1 - high - 2.0 } else { c.1 + c.3 + 2.0 }, c.2, high)
}

/// Where the field at place `from` of a row of fields lands when it is let go with its left edge at `x`, measured
/// from where the row starts. `widths`: every field's, in their order now; `gap`: the room between two. It passes a
/// neighbour once it is half over it, and a field that was not moved stays.
pub fn dropped(widths: &[f32], gap: f32, from: usize, x: f32) -> usize {
    let (mut base, mut before) = (0.0, 0);
    for (i, w) in widths.iter().enumerate() {
        if i == from { continue }
        if base + w / 2.0 < x { before += 1 }
        base += w + gap;
    }
    before
}

/// The order with the field `item` one place further left (`by` -1) or right (+1).
pub fn moved(order: &[usize; N], item: usize, by: i32) -> [usize; N] {
    let mut o = *order;
    if let Some(at) = o.iter().position(|i| *i == item) && let Some(to) = at.checked_add_signed(by as isize).filter(|t| *t < N) { o.swap(at, to) }
    o
}

/// The numbers of the preview: every field has something to show.
fn sample() -> Status {
    let bar = |now, max, full| Bar { now, max, full };
    Status { energy: bar(150, 150, 0), nerve: bar(21, 60, 11700), happy: bar(4250, 5000, 2700), life: bar(950, 1000, 900), drug: 5025, booster: 36000, medical: 0,
        travel: Some(Travel { to: "Mexico".into(), left: 960, total: 1560 }), hospital: 2520, jail: 0 }
}

struct Drag { item: usize, grab: f32, from: f32, x: f32, moved: bool }

/// The preview measured: the cells left to right with their left edges in the window, and the one being dragged.
struct Preview { cells: Vec<Cell>, laid: Vec<Laid>, order: Vec<usize>, xs: Vec<f32>, left: f32, wide: f32, float: Option<(usize, f32)> }

struct Look { bg: Rgb, ink: Rgb, field: Rgb, list: Rgb, accent: Rgb, on_accent: Rgb }

pub struct Custom {
    pub hwnd: HWND, canvas: Option<Canvas>, scale: f32, bar_h: f32, font: String, dark: bool, accent: Rgb,
    sel: Sel, over: (f32, f32), press: Option<usize>, focus: Option<String>, list: Option<(usize, usize)>, slide: Option<usize>, drag: Option<Drag>,
}

fn dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)).is_ok().then_some(v) }
}

impl Custom {
    /// The window's state without a window: `bar_h` is how high the bar of the preview is.
    pub fn new(a: &App, hwnd: HWND, scale: f32, bar_h: f32) -> Custom {
        let dark = dword(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme")) == Some(0);
        let c = dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).unwrap_or(0xFFD47800);
        let accent = Rgb(c as u8, (c >> 8) as u8, (c >> 16) as u8);
        // Windows itself uses a lighter accent on dark and a darker one on light
        let accent = if dark { mix(accent, WHITE, 0.4) } else { mix(accent, Rgb(0, 0, 0), 0.1) };
        let font = a.gfx.font(&["Segoe UI Variable Text".into(), "Segoe UI".into()]);
        Custom { hwnd, canvas: None, scale, bar_h, font, dark, accent, sel: Sel::Widget, over: (-1.0, -1.0), press: None, focus: None, list: None, slide: None, drag: None }
    }

    /// Opens the window in the middle of the monitor of the widget on bar `bar`.
    pub fn open(a: &App, bar: usize, near: HWND) -> Option<Custom> {
        unsafe {
            let room = room_of(near);
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, w!("Torn Bar \u{b7} Customize"), style, room.left, room.top, 200, 200, None, None, Some(GetModuleHandleW(None).ok()?.into()), None).ok()?;
            let dpi = GetDpiForWindow(h).max(96);
            let bar_h = bars::get(bar).map_or(48.0, |b| ((b.rect.bottom - b.rect.top) as f32 / b.scale).clamp(32.0, 64.0));
            let c = Custom::new(a, h, dpi as f32 / 96.0, bar_h);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &(c.dark as i32) as *const _ as _, 4);
            let (w, high) = c.outer(a, dpi);
            let _ = SetWindowPos(h, None, (room.left + (room.right - room.left - w) / 2).max(room.left), (room.top + (room.bottom - room.top - high) / 2).max(room.top), w, high, SWP_NOZORDER);
            let _ = ShowWindow(h, SW_SHOW);
            let _ = SetForegroundWindow(h);
            Some(c)
        }
    }

    /// In front again, when it is open already.
    pub fn front(&self) {
        unsafe {
            if IsIconic(self.hwnd).as_bool() { let _ = ShowWindow(self.hwnd, SW_RESTORE); }
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    /// Asks for a new picture: a setting, the bar's look or Torn's pictures may have changed.
    pub fn stale(&self) { unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); } }

    fn body_top(&self) -> f32 { TOP + self.bar_h + HINT }

    /// The size of the picture in 96 DPI pixels: as high as the longest page of settings needs.
    fn size(&self, a: &App) -> (f32, f32) {
        let pages = [Sel::Widget, Sel::Logo].into_iter().chain((0..N).map(Sel::Field));
        let tall = pages.map(|s| { let r = self.rows_of(a, s); self.places(a, &r).iter().map(|p| p.y + p.h).fold(0.0, f32::max) }).fold(0.0, f32::max);
        (W, tall + EDGE)
    }

    /// The size of the whole window in pixels, with its frame.
    fn outer(&self, a: &App, dpi: u32) -> (i32, i32) {
        let (w, h) = self.size(a);
        let mut r = RECT { left: 0, top: 0, right: (w * self.scale).round() as i32, bottom: (h * self.scale).round() as i32 };
        unsafe { let _ = AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, false, WINDOW_EX_STYLE(0), dpi); }
        (r.right - r.left, r.bottom - r.top)
    }

    fn rows_of(&self, a: &App, sel: Sel) -> Vec<Row> { rows(&a.cfg, sel, &a.said, crate::torn::NARROW.load(std::sync::atomic::Ordering::Relaxed), &|k| a.raw(k)) }
    fn rows(&self, a: &App) -> Vec<Row> { self.rows_of(a, self.sel) }

    fn text(&self, a: &App, s: &str, size: f32, weight: i32) -> Option<Label> { a.gfx.label(s, &self.font, size, weight) }

    fn places(&self, a: &App, rows: &[Row]) -> Vec<Place> {
        places(rows, self.body_top(), &|s| a.gfx.para(s, &self.font, 13.0, column()).map_or(18.0, |l| l.h))
    }

    fn look(&self) -> Look {
        let accent = self.accent;
        if self.dark { Look { bg: Rgb(32, 32, 32), ink: WHITE, field: Rgb(45, 45, 45), list: Rgb(44, 44, 44), accent, on_accent: Rgb(0, 0, 0) } }
        else { Look { bg: Rgb(243, 243, 243), ink: Rgb(27, 27, 27), field: Rgb(253, 253, 253), list: Rgb(249, 249, 249), accent, on_accent: WHITE } }
    }

    /// The preview as it is right now: in the user's order, or while a field is dragged, as it would be let go.
    fn preview(&self, a: &App) -> Preview {
        let cells = view::cells(&sample(), &a.cfg, 0, true);
        let two = widget::two_lines(a, self.bar_h);
        let mut laid: Vec<Laid> = cells.iter().map(|c| widget::measure(a, c, two)).collect();
        let mut order: Vec<usize> = cells.iter().map(|c| ITEMS.iter().position(|i| Some(i.0) == c.item).unwrap_or(0)).collect();
        let mut cells = cells;
        let (gap, lead) = (a.cfg.gap as f32, PAD + widget::tile(self.bar_h));
        let fields: f32 = laid.iter().map(|l| gap + l.w).sum();
        let wide = lead + fields + PAD + 2.0;
        let left = ((W - wide) / 2.0).max(EDGE + 4.0);
        let mut float = None;
        if let Some(d) = self.drag.as_ref().filter(|d| d.moved) && let Some(from) = order.iter().position(|i| *i == d.item) {
            let first = left + lead + gap;
            let x = (d.x - d.grab).clamp(first, (first + fields - gap - laid[from].w).max(first));
            let to = dropped(&laid.iter().map(|l| l.w).collect::<Vec<_>>(), gap, from, x - first);
            let (c, l, o) = (cells.remove(from), laid.remove(from), order.remove(from));
            cells.insert(to, c);
            laid.insert(to, l);
            order.insert(to, o);
            float = Some((to, x));
        }
        let mut x = left + lead;
        let xs = laid.iter().map(|l| { x += gap; let at = x; x += l.w; at }).collect();
        Preview { cells, laid, order, xs, left, wide, float }
    }

    /// What of the preview is under a point: a field, the logo, or the bar around them (the widget).
    fn slot(&self, a: &App, pv: &Preview, p: (f32, f32)) -> Option<Sel> {
        if p.1 < TOP || p.1 >= TOP + self.bar_h || p.0 < EDGE || p.0 >= W - EDGE { return None }
        let half = a.cfg.gap as f32 / 2.0;
        if p.0 >= pv.left && p.0 < pv.left + PAD + widget::tile(self.bar_h) + half { return Some(Sel::Logo) }
        let field = pv.xs.iter().zip(&pv.laid).position(|(x, l)| p.0 >= x - half && p.0 < x + l.w + half);
        Some(field.map_or(Sel::Widget, |i| Sel::Field(pv.order[i])))
    }

    fn select(&mut self, sel: Sel) {
        if sel != self.sel { (self.sel, self.focus, self.list, self.press) = (sel, None, None, None) }
    }

    /// The whole picture.
    pub fn draw(&mut self, a: &App) {
        let (w, h) = self.size(a);
        let (pw, ph) = ((w * self.scale).round() as i32, (h * self.scale).round() as i32);
        if self.canvas.as_ref().is_none_or(|c| c.w != pw || c.h != ph) { self.canvas = Canvas::new(pw, ph).ok() }
        let Some(canvas) = &self.canvas else { return };
        let (rows, pv, k, t) = (self.rows(a), self.preview(a), self.look(), &a.theme);
        let places = self.places(a, &rows);
        let hot = if self.list.is_none() && self.drag.is_none() && self.slide.is_none() { hit(&rows, &places, self.over) } else { None };
        let over = if self.drag.is_none() && self.list.is_none() { self.slot(a, &pv, self.over) } else { None };
        a.gfx.paint(canvas, self.scale, |g| {
            g.fill(rect(0.0, 0.0, w + 1.0, h + 1.0), 0.0, k.bg, 1.0);
            // the bar, and the widget on it as it is on the real one
            let round = if t.square { 0.0 } else { 8.0 };
            g.fill(rect(EDGE, TOP, W - 2.0 * EDGE, self.bar_h), round, t.bg, 1.0);
            g.outline(rect(EDGE, TOP, W - 2.0 * EDGE, self.bar_h), round, k.ink, 0.14);
            let bh = self.bar_h;
            g.clip(rect(EDGE, TOP, W - 2.0 * EDGE, bh), |g| g.shift(pv.left, TOP, |g| widget::draw_body(g, a, pv.wide, bh, false)));
            g.clip(rect(EDGE, TOP, W - 2.0 * EDGE, bh), |g| g.shift(0.0, TOP, |g| {
                let mark = |g: &Gfx, x: f32, w: f32, on: bool| {
                    let r = rect(x - 5.0, 4.0, w + 10.0, bh - 8.0);
                    if on { g.fill(r, 6.0, t.accent, 0.16); g.outline(r, 6.0, t.accent, 1.0) } else { g.fill(r, 6.0, t.text, 0.08) }
                };
                let tile = widget::tile(bh);
                if self.sel == Sel::Logo || over == Some(Sel::Logo) { mark(g, pv.left + PAD, tile, self.sel == Sel::Logo) }
                widget::draw_logo(g, a, pv.left + PAD, bh, if a.cfg.logo { 1.0 } else { 0.3 });
                for (i, (c, l)) in pv.cells.iter().zip(&pv.laid).enumerate() {
                    let (sel, x) = (Sel::Field(pv.order[i]), pv.xs[i]);
                    if let Some((at, _)) = pv.float && at == i { g.fill(rect(x - 5.0, 4.0, l.w + 10.0, bh - 8.0), 6.0, t.text, 0.06); continue }
                    if self.sel == sel || over == Some(sel) { mark(g, x, l.w, self.sel == sel) }
                    widget::draw_cell(g, a, c, l, x, bh, if c.off { 0.3 } else { 1.0 });
                }
                // the field in the hand, above the others
                if let Some((at, x)) = pv.float {
                    let (c, l) = (&pv.cells[at], &pv.laid[at]);
                    let r = rect(x - 5.0, 3.0, l.w + 10.0, bh - 6.0);
                    g.fill(r, 6.0, t.hover, 1.0);
                    g.outline(r, 6.0, t.accent, 1.0);
                    widget::draw_cell(g, a, c, l, x, bh, if c.off { 0.45 } else { 1.0 });
                }
            }));
            let hint = self.text(a, "Drag a field to move it. Click it for its own settings, or the bar for the widget's. Faded fields are not on the widget right now. The numbers are examples.", 13.0, 400);
            g.write(&hint, EDGE, TOP + self.bar_h + 9.0, k.ink, 0.7);

            for (i, (r, p)) in rows.iter().zip(&places).enumerate() {
                let c = control(r, p);
                let (mid, lit) = (c.1 + c.3 / 2.0, hot == Some(i));
                let word = |g: &Gfx, s: &str, x: f32, alpha: f32| { let l = self.text(a, s, 14.0, 400); if let Some(m) = &l { g.write(&l, x, mid - m.h / 2.0, k.ink, alpha) } };
                let field = |g: &Gfx, c: (f32, f32, f32, f32)| { g.fill(rect(c.0, c.1, c.2, c.3), 4.0, k.field, if lit { 0.8 } else { 1.0 }); g.outline(rect(c.0, c.1, c.2, c.3), 4.0, k.ink, 0.12) };
                match &r.kind {
                    Kind::Break => {}
                    Kind::Head => { let l = self.text(a, &r.name, 17.0, 600); if let Some(m) = &l { g.write(&l, p.x, p.y + p.h - m.h - 8.0, k.ink, 1.0) } }
                    Kind::Note => g.write(&a.gfx.para(&r.name, &self.font, 13.0, p.w), p.x, p.y + 4.0, k.ink, 0.7),
                    Kind::Switch(_, on) => {
                        let b = rect(p.x, mid - 10.0, 20.0, 20.0);
                        if *on {
                            g.fill(b, 4.0, k.accent, if lit { 0.9 } else { 1.0 });
                            let l = g.label("\u{E73E}", &a.icon_font, 12.0, 400);
                            if let Some(m) = &l { g.write(&l, p.x + (20.0 - m.w) / 2.0, mid - m.h / 2.0, k.on_accent, 1.0) }
                        } else {
                            g.fill(b, 4.0, k.field, 1.0);
                            g.outline(b, 4.0, k.ink, if lit { 0.75 } else { 0.5 });
                        }
                        word(g, &r.name, p.x + 30.0, 1.0);
                    }
                    Kind::Choice(_, all, now) => {
                        word(g, &r.name, p.x, 1.0);
                        field(g, c);
                        g.clip(rect(c.0, c.1, c.2 - 30.0, c.3), |g| word(g, &all[(*now).min(all.len() - 1)].0, c.0 + 11.0, 1.0));
                        let l = g.label("\u{E70D}", &a.icon_font, 10.0, 400);
                        if let Some(m) = &l { g.write(&l, c.0 + c.2 - 12.0 - m.w, mid - m.h / 2.0, k.ink, 0.7) }
                    }
                    Kind::Num(_, v, min, max, unit) => {
                        word(g, &r.name, p.x, 1.0);
                        let (from, long) = rail(c);
                        let at = from + long * (*v - *min) as f32 / (*max - *min).max(1) as f32;
                        g.fill(rect(from - 10.0, mid - 2.0, long + 20.0, 4.0), 2.0, k.ink, 0.45);
                        g.fill(rect(from - 10.0, mid - 2.0, at - from + 10.0, 4.0), 2.0, k.accent, 1.0);
                        g.fill(rect(at - 10.0, mid - 10.0, 20.0, 20.0), 10.0, if self.dark { Rgb(69, 69, 69) } else { WHITE }, 1.0);
                        g.outline(rect(at - 10.0, mid - 10.0, 20.0, 20.0), 10.0, k.ink, 0.12);
                        let knob = if lit || self.slide == Some(i) { 7.0 } else { 6.0 };
                        g.dot(at, mid, knob, k.accent, 1.0);
                        let l = self.text(a, &shown(*v, *unit), 14.0, 400);
                        if let Some(m) = &l { g.write(&l, c.0 + c.2 - m.w, mid - m.h / 2.0, k.ink, 0.7) }
                    }
                    Kind::Write(key, text, empty, _) => {
                        word(g, &r.name, p.x, 1.0);
                        field(g, c);
                        let on = self.focus.as_deref() == Some(key.as_str());
                        // a colour shows what it is
                        let dot = if key.starts_with("color_") { hex(if text.is_empty() { empty } else { text }) } else { None };
                        let room = c.2 - 22.0 - if dot.is_some() { 24.0 } else { 0.0 };
                        let l = self.text(a, if text.is_empty() && !on { empty } else { text }, 14.0, 400);
                        let wide = l.as_ref().map_or(0.0, |l| l.w);
                        // a text longer than its box shows its end, where the typing goes on
                        let shift = (wide - room).max(0.0);
                        g.clip(rect(c.0 + 8.0, c.1, room + 6.0, c.3), |g| {
                            if let Some(m) = &l { g.write(&l, c.0 + 11.0 - shift, mid - m.h / 2.0, k.ink, if text.is_empty() { 0.5 } else { 1.0 }) }
                            if on { g.fill(rect(c.0 + 11.5 + wide - shift, mid - 9.0, 1.0, 18.0), 0.0, k.ink, 1.0) }
                        });
                        if let Some(d) = dot { g.fill(rect(c.0 + c.2 - 26.0, mid - 8.0, 16.0, 16.0), 4.0, d, 1.0); g.outline(rect(c.0 + c.2 - 26.0, mid - 8.0, 16.0, 16.0), 4.0, k.ink, 0.3) }
                        if on { g.fill(rect(c.0 + 1.0, c.1 + c.3 - 2.0, c.2 - 2.0, 2.0), 1.0, k.accent, 1.0) }
                    }
                    Kind::Push(_) => {
                        g.fill(rect(c.0, c.1, c.2, c.3), 4.0, k.field, if self.press == Some(i) { 0.5 } else if lit { 0.8 } else { 1.0 });
                        g.outline(rect(c.0, c.1, c.2, c.3), 4.0, k.ink, 0.12);
                        let l = self.text(a, &r.name, 14.0, 400);
                        if let Some(m) = &l { g.write(&l, c.0 + (c.2 - m.w) / 2.0, mid - m.h / 2.0, k.ink, 1.0) }
                    }
                }
            }
            // the open list, above everything
            if let Some((i, at)) = self.list && let Some(Row { kind: Kind::Choice(_, all, now), .. }) = rows.get(i) {
                let l = list_rect(control(&rows[i], &places[i]), all.len(), h);
                g.fill(rect(l.0, l.1, l.2, l.3), 8.0, k.list, 1.0);
                g.outline(rect(l.0, l.1, l.2, l.3), 8.0, k.ink, 0.2);
                for (j, o) in all.iter().enumerate() {
                    let top = l.1 + 4.0 + j as f32 * 32.0;
                    if j == at { g.fill(rect(l.0 + 4.0, top + 1.0, l.2 - 8.0, 30.0), 4.0, k.ink, 0.08) }
                    if j == *now { g.fill(rect(l.0 + 4.0, top + 8.0, 3.0, 16.0), 1.5, k.accent, 1.0) }
                    let t = self.text(a, &o.0, 14.0, 400);
                    if let Some(m) = &t { g.write(&t, l.0 + 15.0, top + 16.0 - m.h / 2.0, k.ink, 1.0) }
                }
            }
        });
    }

    /// The picture of one page as a file, for the test that draws the window.
    #[cfg(test)]
    pub fn shot(&mut self, a: &App, sel: Sel, list: Option<(usize, usize)>, path: &std::path::Path) {
        (self.sel, self.list) = (sel, list);
        self.draw(a);
        if let Some(c) = &self.canvas { c.save(path) }
    }

    /// The row of the open list under a point.
    fn option(&self, rows: &[Row], places: &[Place], i: usize, p: (f32, f32), room: f32) -> Option<usize> {
        let Some(Row { kind: Kind::Choice(_, all, _), .. }) = rows.get(i) else { return None };
        let l = list_rect(control(&rows[i], &places[i]), all.len(), room);
        (inside(p, l) && p.1 >= l.1 + 4.0 && p.1 < l.1 + l.3 - 4.0).then(|| (((p.1 - l.1 - 4.0) / 32.0) as usize).min(all.len() - 1))
    }

    /// What a click on a row's control does.
    fn click(&mut self, row: &Row) -> Out {
        match &row.kind {
            Kind::Switch(key, on) => Out::Act(Act::Set(key.clone(), Some(if *on { "no" } else { "yes" }.into()))),
            Kind::Push(Run::Widget) => { self.select(Sel::Widget); Out::Done }
            Kind::Push(run) => Out::Act(Act::Run(*run)),
            _ => Out::Done,
        }
    }

    /// The window's mouse and keys. `a` is the program as it is before whatever the message asks for.
    pub fn message(&mut self, a: &App, msg: u32, wp: WPARAM, lp: LPARAM) -> Out {
        let p = ((lp.0 as i16) as f32 / self.scale, ((lp.0 >> 16) as i16) as f32 / self.scale);
        let mut out = Out::Done;
        match msg {
            WM_PAINT => unsafe {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(self.hwnd, &mut ps);
                self.draw(a);
                if let Some(c) = &self.canvas { c.copy_to(dc) }
                let _ = EndPaint(self.hwnd, &ps);
                return Out::Done;
            },
            WM_CLOSE => return Out::Close,
            WM_DPICHANGED => unsafe {
                let dpi = ((wp.0 & 0xFFFF) as u32).max(96);
                self.scale = dpi as f32 / 96.0;
                let (r, (w, h)) = (*(lp.0 as *const RECT), self.outer(a, dpi));
                let _ = SetWindowPos(self.hwnd, None, r.left, r.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            },
            WM_MOUSEMOVE => {
                unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 }); }
                self.over = p;
                if let Some(d) = &mut self.drag { d.x = p.0; if (p.0 - d.from).abs() >= 4.0 { d.moved = true } }
                let rows = self.rows(a);
                let places = self.places(a, &rows);
                if let Some(i) = self.slide && let Some(Row { kind: Kind::Num(key, v, min, max, _), .. }) = rows.get(i) {
                    let to = slid(control(&rows[i], &places[i]), p.0, *min, *max);
                    if to != *v { out = Out::Act(Act::Set(key.clone(), Some(to.to_string()))) }
                }
                if let Some((i, _)) = self.list && let Some(n) = self.option(&rows, &places, i, p, self.size(a).1) { self.list = Some((i, n)) }
            }
            WM_MOUSELEAVE => self.over = (-1.0, -1.0),
            WM_LBUTTONDOWN => {
                let rows = self.rows(a);
                let places = self.places(a, &rows);
                let pv = self.preview(a);
                self.focus = None;
                if let Some((i, _)) = self.list.take() {
                    if let Some(n) = self.option(&rows, &places, i, p, self.size(a).1) && let Kind::Choice(key, all, _) = &rows[i].kind { out = Out::Act(Act::Set(key.clone(), Some(all[n].1.clone()))) }
                } else if let Some(sel) = self.slot(a, &pv, p) {
                    self.select(sel);
                    if let Sel::Field(item) = sel && let Some(at) = pv.order.iter().position(|o| *o == item) {
                        self.drag = Some(Drag { item, grab: p.0 - pv.xs[at], from: p.0, x: p.0, moved: false });
                        unsafe { SetCapture(self.hwnd); }
                    }
                } else if let Some(i) = hit(&rows, &places, p) {
                    match &rows[i].kind {
                        Kind::Num(key, v, min, max, _) => {
                            self.slide = Some(i);
                            unsafe { SetCapture(self.hwnd); }
                            let to = slid(control(&rows[i], &places[i]), p.0, *min, *max);
                            if to != *v { out = Out::Act(Act::Set(key.clone(), Some(to.to_string()))) }
                        }
                        Kind::Write(key, ..) => self.focus = Some(key.clone()),
                        Kind::Choice(_, _, now) => self.list = Some((i, *now)),
                        _ => self.press = Some(i),
                    }
                }
            }
            WM_LBUTTONUP => {
                if self.drag.as_ref().is_some_and(|d| d.moved) {
                    // the order as the preview shows it at this moment
                    let order = self.preview(a).order;
                    out = Out::Act(Act::Set("order".into(), Some(order_text(&order))));
                }
                if self.drag.take().is_some() | self.slide.take().is_some() { unsafe { let _ = ReleaseCapture(); } }
                else if let Some(i) = self.press.take() {
                    let rows = self.rows(a);
                    if hit(&rows, &self.places(a, &rows), p) == Some(i) { out = self.click(&rows[i]) }
                }
            }
            WM_CAPTURECHANGED => (self.drag, self.slide) = (None, None),
            WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => {
                if self.list.take().is_none() && self.focus.take().is_none() { return Out::Close }
            }
            WM_KEYDOWN => return Out::Pass,
            WM_CHAR => {
                let (Some(key), Some(c)) = (self.focus.clone(), char::from_u32(wp.0 as u32)) else { return Out::Done };
                let rows = self.rows(a);
                let Some((text, max)) = rows.iter().find_map(|r| match &r.kind { Kind::Write(k, text, _, max) if *k == key => Some((text.clone(), *max)), _ => None }) else { return Out::Done };
                let mut s = text.clone();
                match c {
                    '\u{8}' => { s.pop(); }
                    '\u{16}' => s.extend(app::clipboard().unwrap_or_default().trim().chars().filter(|c| !c.is_control())),
                    '\r' | '\t' => self.focus = None,
                    c if c.is_control() => {}
                    c => s.push(c),
                }
                let s: String = s.chars().take(max).collect();
                if s != text { out = Out::Act(Act::Set(key, (!s.is_empty()).then_some(s))) }
            }
            _ => return Out::Pass,
        }
        self.stale();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(lines: &[(&str, &str)]) -> Cfg {
        let mut s = crate::settings::Store::default();
        for (k, v) in lines { s.put(k, v) }
        s.cfg()
    }

    fn page(lines: &[(&str, &str)], sel: Sel) -> Vec<Row> { rows(&cfg(lines), sel, "", false, &|_| String::new()) }
    fn find<'a>(r: &'a [Row], name: &str) -> Option<&'a Kind> { r.iter().find(|r| r.name == name).map(|r| &r.kind) }

    #[test]
    fn the_widgets_page_says_the_settings_as_they_are() {
        let r = page(&[("style", "glass"), ("refresh", "60"), ("monitors", "others"), ("compact", "yes"), ("gap", "20")], Sel::Widget);
        assert!(matches!(find(&r, "Style"), Some(Kind::Choice(k, _, 1)) if k == "style"));
        assert!(matches!(find(&r, "Refresh every"), Some(Kind::Choice(_, all, 2)) if all[2] == ("60 seconds".to_string(), "60".to_string())));
        assert!(matches!(find(&r, "Show on"), Some(Kind::Choice(_, _, 2))));
        assert_eq!(find(&r, "Compact: opens under the mouse"), Some(&Kind::Switch("compact".into(), true)));
        assert_eq!(find(&r, "Spacing"), Some(&Kind::Num("gap".into(), 20, 4, 40, Unit::Pixels)));
        assert!(r.iter().any(|r| r.name == "API key: not set") && r.iter().filter(|r| r.kind == Kind::Break).count() == 2);
        let said = rows(&cfg(&[("api_key", "AbCd1234EfGh5678")]), Sel::Widget, "Key saved", false, &|_| String::new());
        assert!(said.iter().any(|r| r.name == "Key saved") && !said.iter().any(|r| r.name.starts_with("API key")));
    }

    #[test]
    fn every_field_has_its_own_page() {
        let energy = page(&[("text_energy", "percent")], Sel::Field(0));
        assert_eq!(energy[0], Row { name: "Energy".into(), kind: Kind::Head });
        assert!(matches!(find(&energy, "Text"), Some(Kind::Choice(k, all, 2)) if k == "text_energy" && all.len() == 4));
        assert!(find(&energy, "Yellow below").is_some() && find(&energy, "Torn's icon").is_none() && find(&energy, "Limit").is_none());
        assert!(find(&page(&[("full_energy", "red")], Sel::Field(0)), "Yellow below").is_none(), "full is red has its own steps");
        let booster = page(&[], Sel::Field(5));
        assert_eq!(find(&booster, "Limit"), Some(&Kind::Num("booster_max".into(), 24, 1, 72, Unit::Hours)));
        assert_eq!(find(&booster, "Show its limit"), Some(&Kind::Switch("limit_booster".into(), true)));
        assert!(find(&booster, "Torn's icon").is_some() && find(&booster, "Text").is_none() && find(&page(&[], Sel::Field(4)), "Limit").is_none());
        let travel = page(&[], Sel::Field(7));
        assert!(matches!(find(&travel, "Text"), Some(Kind::Choice(_, all, 0)) if all.len() == 2) && find(&travel, "When it is over").is_none());
        let hospital = rows(&cfg(&[]), Sel::Field(8), "", true, &|_| String::new());
        assert!(matches!(find(&hospital, "When you are out"), Some(Kind::Choice(_, _, 1))), "hidden unless asked");
        assert!(hospital.iter().any(|r| r.kind == Kind::Note && r.name.starts_with("Your key may not read this")));
        assert!(find(&energy, "Move left").is_none() && find(&energy, "Move right").is_some(), "the first field cannot go further left");
        assert!(find(&page(&[], Sel::Field(9)), "Move right").is_none());
        for i in 0..N { assert!(page(&[], Sel::Field(i)).iter().filter(|r| r.kind == Kind::Break).count() == 2) }
    }

    #[test]
    fn rows_stand_in_columns() {
        let r = page(&[], Sel::Widget);
        let p = places(&r, 100.0, &|_| 18.0);
        assert_eq!((p[0].x, p[0].y, p[0].h, p[1].y), (EDGE, 100.0, 38.0, 138.0));
        let second = r.iter().position(|r| r.kind == Kind::Break).unwrap() + 1;
        assert_eq!((p[second].x, p[second].y), (EDGE + column() + COL_GAP, 100.0), "a new column starts at the top");
        assert!(p.iter().all(|p| p.x + p.w <= W - EDGE + 0.5));
        // the control of a named row starts after its name; a tick box and a button take the whole row
        let style = r.iter().position(|r| r.name == "Style").unwrap();
        let c = control(&r[style], &p[style]);
        assert_eq!((c.0, c.2), (EDGE + NAME, column() - NAME));
        assert_eq!(hit(&r, &p, (c.0 + 5.0, c.1 + 5.0)), Some(style));
        assert_eq!(hit(&r, &p, (EDGE + 5.0, c.1 + 5.0)), None, "its name is not the control");
        assert_eq!(hit(&r, &p, (EDGE + 5.0, p[0].y + 5.0)), None, "a head is nothing to click");
        let compact = r.iter().position(|r| r.name.starts_with("Compact")).unwrap();
        assert_eq!(hit(&r, &p, (EDGE + 100.0, p[compact].y + 20.0)), Some(compact));
    }

    #[test]
    fn a_slider_says_the_number_under_the_mouse() {
        let c = (100.0, 0.0, 200.0, 32.0);
        let (from, long) = rail(c);
        assert_eq!((slid(c, from, 0, 100), slid(c, from + long, 0, 100), slid(c, from + long / 2.0, 80, 140)), (0, 100, 110));
        assert_eq!((slid(c, -50.0, 1, 72), slid(c, 5000.0, 1, 72)), (1, 72), "never past its ends");
        assert_eq!((shown(25, Unit::Tenths), shown(24, Unit::Hours), shown(110, Unit::Percent)), ("2.5 px".to_string(), "24 h".to_string(), "110%".to_string()));
    }

    #[test]
    fn a_dragged_field_lands_between_its_neighbours() {
        let w = [50.0, 80.0, 40.0, 60.0];
        // the fields start at 0, 64, 158 and 212
        assert_eq!(dropped(&w, 14.0, 1, 64.0), 1, "not moved: it stays");
        assert_eq!(dropped(&w, 14.0, 0, 0.0), 0);
        assert_eq!(dropped(&w, 14.0, 3, 212.0), 3);
        assert_eq!((dropped(&w, 14.0, 1, 80.0), dropped(&w, 14.0, 1, 90.0)), (1, 2), "past half of the next one");
        assert_eq!((dropped(&w, 14.0, 1, 30.0), dropped(&w, 14.0, 1, 20.0)), (1, 0), "past half of the one before");
        assert_eq!((dropped(&w, 14.0, 0, 500.0), dropped(&w, 14.0, 3, -10.0)), (3, 0));
        let mut at = 0;
        for x in 0..300 { let to = dropped(&w, 14.0, 0, x as f32); assert!(to >= at, "one way only"); at = to }
    }

    #[test]
    fn a_field_moves_one_place() {
        let o = crate::settings::order("");
        assert_eq!(moved(&o, 1, 1)[..3], [0, 2, 1]);
        assert_eq!(moved(&o, 1, -1)[..3], [1, 0, 2]);
        assert_eq!((moved(&o, 0, -1), moved(&o, 9, 1)), (o, o), "the ends stay");
    }

    #[test]
    fn an_open_list_stays_inside_the_window() {
        let c = (10.0, 500.0, 100.0, 32.0);
        assert_eq!(list_rect(c, 4, 600.0).1, 500.0 - 136.0 - 2.0, "no room under it: above");
        assert_eq!(list_rect(c, 2, 700.0).1, 534.0);
    }

    #[test]
    fn the_preview_has_something_in_every_field() {
        let c = view::cells(&sample(), &cfg(&[]), 0, true);
        assert_eq!(c.len(), N);
        assert!(c.iter().all(|c| !c.title.is_empty()));
    }
}
