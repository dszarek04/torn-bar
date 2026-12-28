//! The right-click menu: every setting, drawn in the bar's own colours.
use crate::{app::App, gfx::{Canvas, rect, screen_of}, settings::{Cfg, ITEMS, Monitors}, torn::valid_key};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd { Open, Refresh, PasteKey, MakeKey, ForgetKey, Glass, Compact, Show(usize), Colors, FullRed, Captions, Icons, Logo, Every, Monitors, Follow, ResetPlace, Update, Help, Quit }

impl Cmd {
    /// Switches keep the menu open, so several can be changed in one go.
    pub fn stays(self) -> bool { !matches!(self, Cmd::Open | Cmd::Refresh | Cmd::MakeKey | Cmd::ResetPlace | Cmd::Help | Cmd::Quit) }
}

/// A row: a command with an optional tick and value, a note (no command), or a separator (no text).
#[derive(Clone, PartialEq, Debug)]
pub struct Row { pub text: String, pub value: String, pub tick: Option<bool>, pub cmd: Option<Cmd> }

fn item(text: &str, cmd: Cmd) -> Row { Row { text: text.into(), value: String::new(), tick: None, cmd: Some(cmd) } }
fn tick(text: &str, on: bool, cmd: Cmd) -> Row { Row { tick: Some(on), ..item(text, cmd) } }
fn pick(text: &str, value: &str, cmd: Cmd) -> Row { Row { value: value.into(), ..item(text, cmd) } }
fn sep() -> Row { Row { text: String::new(), value: String::new(), tick: None, cmd: None } }
fn note(text: &str) -> Row { Row { text: text.into(), value: String::new(), tick: None, cmd: None } }

/// The menu for these settings. `said`: what the last action answered (a pasted key that was no key, say).
pub fn rows(cfg: &Cfg, said: &str, dragged: bool) -> Vec<Row> {
    let has_key = valid_key(&cfg.key);
    let mut r = vec![];
    if !said.is_empty() { r.extend([note(said), sep()]) }
    if has_key { r.extend([item("Open Torn", Cmd::Open), item("Refresh now", Cmd::Refresh), sep()]) }
    r.push(note(if has_key { "API key: saved" } else { "API key: not set" }));
    r.push(item("Generate a key on torn.com…", Cmd::MakeKey));
    r.push(item("Paste key from clipboard", Cmd::PasteKey));
    if has_key { r.push(item("Forget key", Cmd::ForgetKey)) }
    r.push(sep());
    r.push(note("Show"));
    r.extend(ITEMS.iter().enumerate().map(|(i, it)| tick(it.2, cfg.show[i], Cmd::Show(i))));
    r.push(sep());
    r.push(pick("Style", if cfg.glass { "Glass" } else { "Match the bar" }, Cmd::Glass));
    r.push(tick("Compact (opens under the mouse)", cfg.compact, Cmd::Compact));
    r.push(tick("Captions", cfg.captions, Cmd::Captions));
    r.push(tick("Torn's icons", cfg.icons, Cmd::Icons));
    r.push(tick("Torn's logo", cfg.logo, Cmd::Logo));
    r.push(tick("Green, yellow and red", cfg.colors, Cmd::Colors));
    r.push(pick("Full energy and nerve", if cfg.full_is_red { "Red" } else { "Green" }, Cmd::FullRed));
    r.push(pick("Refresh every", &format!("{} s", cfg.refresh), Cmd::Every));
    r.push(pick("Show on", match cfg.monitors { Monitors::All => "All monitors", Monitors::Main => "Main monitor", Monitors::Others => "Other monitors" }, Cmd::Monitors));
    r.push(tick("Sit next to View Bar Spotify", cfg.follow, Cmd::Follow));
    if dragged && !cfg.follow { r.push(item("Back to the middle of the bar", Cmd::ResetPlace)) }
    r.extend([sep(), note(concat!("Torn Bar ", env!("CARGO_PKG_VERSION"))), tick("Update automatically", cfg.update, Cmd::Update), item("Help and source code", Cmd::Help), item("Close the widget", Cmd::Quit)]);
    r
}

const WIDE: f32 = 264.0;
const EDGE: f32 = 6.0;

fn height(r: &Row) -> f32 {
    if r.text.is_empty() { 9.0 } else if r.cmd.is_none() { 24.0 } else { 28.0 }
}

pub struct Menu { pub hwnd: HWND, canvas: Option<Canvas>, pub rows: Vec<Row>, hot: Option<usize>, pub owner: Option<usize>, scale: f32, anchor: RECT, up: bool }

impl Menu {
    pub fn new(hwnd: HWND) -> Menu {
        Menu { hwnd, canvas: None, rows: vec![], hot: None, owner: None, scale: 1.0, anchor: RECT::default(), up: true }
    }

    /// Opens next to the widget `owner`: above it on a bottom bar, under it on a top bar.
    pub fn open(&mut self, a: &App, owner: usize, widget: RECT, scale: f32, bar_on_top: bool) {
        (self.owner, self.scale, self.anchor, self.up, self.hot) = (Some(owner), scale, widget, !bar_on_top, None);
        self.draw(a);
        unsafe { let _ = ShowWindow(self.hwnd, SW_SHOW); let _ = SetForegroundWindow(self.hwnd); }
    }

    pub fn close(&mut self) {
        if self.owner.take().is_some() { unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); } }
    }

    /// The row under a point of the menu window (in its own pixels), when it is one that can be clicked.
    fn at(&self, y: i32) -> Option<usize> {
        let (mut top, y) = (EDGE, y as f32 / self.scale);
        for (i, r) in self.rows.iter().enumerate() {
            let h = height(r);
            if y >= top && y < top + h { return r.cmd.map(|_| i) }
            top += h;
        }
        None
    }

    /// True when the row under the mouse changed.
    pub fn mouse_move(&mut self, y: i32) -> bool {
        let hot = self.at(y);
        std::mem::replace(&mut self.hot, hot) != hot
    }

    pub fn click(&self, y: i32) -> Option<Cmd> { self.at(y).and_then(|i| self.rows[i].cmd) }

    /// Up, down and Enter. True when the picture changed; a command when Enter chose one.
    pub fn key(&mut self, vk: u32) -> (bool, Option<Cmd>) {
        let can: Vec<usize> = (0..self.rows.len()).filter(|i| self.rows[*i].cmd.is_some()).collect();
        let at = self.hot.and_then(|h| can.iter().position(|i| *i == h));
        match vk {
            0x26 => { self.hot = Some(can[at.map_or(can.len() - 1, |p| (p + can.len() - 1) % can.len())]); (true, None) }
            0x28 => { self.hot = Some(can[at.map_or(0, |p| (p + 1) % can.len())]); (true, None) }
            0x0D | 0x20 => (false, self.hot.and_then(|h| self.rows[h].cmd)),
            _ => (false, None),
        }
    }

    pub fn draw(&mut self, a: &App) {
        let Some(owner) = self.owner else { return };
        self.rows = rows(&a.cfg, &a.said, a.place(owner).is_some());
        if self.hot.is_some_and(|h| h >= self.rows.len() || self.rows[h].cmd.is_none()) { self.hot = None }
        let tall: f32 = self.rows.iter().map(height).sum::<f32>() + 2.0 * EDGE;
        let (w, h) = ((WIDE * self.scale).ceil() as i32, (tall * self.scale).ceil() as i32);
        if self.canvas.as_ref().is_none_or(|c| c.w != w || c.h != h) { self.canvas = Canvas::new(w, h).ok() }
        let Some(canvas) = &self.canvas else { return };
        let (g, t) = (&a.gfx, &a.theme);
        g.paint(canvas, self.scale, |g| {
            let radius = if t.square { 0.0 } else { 9.0 };
            g.fill(rect(0.0, 0.0, WIDE, tall), radius, t.bg, 1.0);
            g.outline(rect(0.0, 0.0, WIDE, tall), radius, t.line, 1.0);
            let mut y = EDGE;
            for (i, r) in self.rows.iter().enumerate() {
                let h = height(r);
                if r.text.is_empty() {
                    g.fill(rect(EDGE + 6.0, y + 4.0, WIDE - 2.0 * EDGE - 12.0, 1.0), 0.0, t.line, 1.0);
                } else if r.cmd.is_none() {
                    let l = g.label(&r.text, &a.font, 11.0, 600);
                    if let Some(m) = &l { g.write(&l, EDGE + 10.0, y + (h - m.h) / 2.0, t.dim, 1.0) }
                } else {
                    if self.hot == Some(i) { g.fill(rect(EDGE, y, WIDE - 2.0 * EDGE, h), if t.square { 0.0 } else { 6.0 }, t.hover, 1.0) }
                    if r.tick == Some(true) {
                        let l = g.label("\u{E73E}", &a.icon_font, 11.0, 400);
                        if let Some(m) = &l { g.write(&l, EDGE + 10.0, y + (h - m.h) / 2.0, t.accent, 1.0) }
                    }
                    let l = g.label(&r.text, &a.font, 12.5, 400);
                    if let Some(m) = &l { g.write(&l, EDGE + if r.tick.is_some() { 30.0 } else { 10.0 }, y + (h - m.h) / 2.0, t.text, 1.0) }
                    let v = g.label(&r.value, &a.font, 12.0, 400);
                    if let Some(m) = &v { g.write(&v, WIDE - EDGE - 10.0 - m.w, y + (h - m.h) / 2.0, t.dim, 1.0) }
                }
                y += h;
            }
        });
        // next to the widget, inside the monitor
        let m = screen_of(self.hwnd_near());
        let gap = (6.0 * self.scale) as i32;
        let x = self.anchor.left.min(m.right - w - gap).max(m.left + gap);
        let y = if self.up { self.anchor.top - h - gap } else { self.anchor.bottom + gap };
        canvas.show(self.hwnd, x, y.min(m.bottom - h).max(m.top));
        unsafe { let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    }

    /// The menu window is at (0,0) before its first picture: ask about the monitor through the widget's corner instead.
    fn hwnd_near(&self) -> HWND {
        unsafe { WindowFromPoint(POINT { x: self.anchor.left + 1, y: self.anchor.top + 1 }) }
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

    #[test]
    fn without_a_key_the_menu_leads_to_one() {
        let r = rows(&cfg(&[]), "", false);
        let cmds: Vec<Cmd> = r.iter().filter_map(|r| r.cmd).collect();
        assert!(cmds.contains(&Cmd::MakeKey) && cmds.contains(&Cmd::PasteKey));
        assert!(!cmds.contains(&Cmd::Open) && !cmds.contains(&Cmd::ForgetKey) && !cmds.contains(&Cmd::ResetPlace));
        assert_eq!(r[0].text, "API key: not set");
    }

    #[test]
    fn with_a_key_and_the_settings_as_they_are() {
        let r = rows(&cfg(&[("api_key", "AbCd1234EfGh5678"), ("style", "glass"), ("show_happy", "yes"), ("refresh", "60")]), "Key saved", true);
        assert_eq!((r[0].text.as_str(), r[2].cmd), ("Key saved", Some(Cmd::Open)));
        let find = |c: Cmd| r.iter().find(|r| r.cmd == Some(c)).unwrap();
        assert_eq!((find(Cmd::Glass).value.as_str(), find(Cmd::Every).value.as_str()), ("Glass", "60 s"));
        assert_eq!((find(Cmd::Show(2)).text.as_str(), find(Cmd::Show(2)).tick, find(Cmd::Show(3)).tick), ("Happy", Some(true), Some(false)));
        assert!(r.iter().any(|r| r.cmd == Some(Cmd::ForgetKey)) && r.iter().any(|r| r.cmd == Some(Cmd::ResetPlace)));
        assert_eq!((find(Cmd::Logo).tick, find(Cmd::Update).tick), (Some(true), Some(true)));
    }

    #[test]
    fn switches_keep_the_menu_open() {
        assert!(Cmd::Compact.stays() && Cmd::Show(0).stays() && Cmd::PasteKey.stays());
        assert!(!Cmd::Quit.stays() && !Cmd::Open.stays() && !Cmd::MakeKey.stays());
    }
}
