//! The right-click menu: the few things done at once. Every setting is in the Customize window.
use crate::{app::App, gfx::{Canvas, rect, screen_of}, settings::Cfg, torn::valid_key};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd { Open, Refresh, Customize, Help, Quit }

/// A row: a command, a note (no command), or a separator (no text).
#[derive(Clone, PartialEq, Debug)]
pub struct Row { pub text: String, pub cmd: Option<Cmd> }

fn item(text: &str, cmd: Cmd) -> Row { Row { text: text.into(), cmd: Some(cmd) } }
fn sep() -> Row { Row { text: String::new(), cmd: None } }
fn note(text: &str) -> Row { Row { text: text.into(), cmd: None } }

/// The menu for these settings.
pub fn rows(cfg: &Cfg) -> Vec<Row> {
    let mut r = vec![];
    if valid_key(&cfg.key) { r.extend([item("Open Torn", Cmd::Open), item("Refresh now", Cmd::Refresh), sep()]) } else { r.push(note("API key: not set")) }
    r.extend([item("Customize\u{2026}", Cmd::Customize), sep(), note(concat!("Torn Bar ", env!("CARGO_PKG_VERSION"))), item("Help and source code", Cmd::Help), item("Close the widget", Cmd::Quit)]);
    r
}

const WIDE: f32 = 220.0;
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
        if self.owner.is_none() { return }
        self.rows = rows(&a.cfg);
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
                    let l = g.label(&r.text, &a.font, 12.5, 400);
                    if let Some(m) = &l { g.write(&l, EDGE + 10.0, y + (h - m.h) / 2.0, t.text, 1.0) }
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
    fn without_a_key_the_menu_leads_to_the_window() {
        let r = rows(&cfg(&[]));
        let cmds: Vec<Cmd> = r.iter().filter_map(|r| r.cmd).collect();
        assert_eq!(cmds, [Cmd::Customize, Cmd::Help, Cmd::Quit]);
        assert_eq!(r[0].text, "API key: not set");
    }

    #[test]
    fn with_a_key_torn_comes_first() {
        let r = rows(&cfg(&[("api_key", "AbCd1234EfGh5678")]));
        let cmds: Vec<Cmd> = r.iter().filter_map(|r| r.cmd).collect();
        assert_eq!(cmds, [Cmd::Open, Cmd::Refresh, Cmd::Customize, Cmd::Help, Cmd::Quit]);
    }
}
