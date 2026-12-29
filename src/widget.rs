//! One widget per bar: where it sits, what it draws, and the mouse on it.
use crate::{app::App, bars, gfx::{Canvas, Gfx, Label, rect}, settings::{Cfg, Item, Place}, theme::{Rgb, STEPS}, view::{Cell, Level}};
use std::time::Instant;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

pub const PAD: f32 = 8.0;
const ICON: f32 = 24.0; // room for an icon in front of a cell's texts
const WHITE: Rgb = Rgb(255, 255, 255);

/// The widget's left edge on screen: where the user dragged it, or the middle of the bar. Never outside the bar.
pub fn left_edge(bar: (i32, i32), w: i32, scale: f32, place: Option<Place>) -> i32 {
    let x = match place {
        None => bar.0 + (bar.1 - bar.0 - w) / 2,
        Some(Place::Left(n)) => bar.0 + (n as f32 * scale) as i32,
        Some(Place::Right(n)) => bar.1 - (n as f32 * scale) as i32 - w,
    };
    x.min(bar.1 - w).max(bar.0)
}

/// The place to remember for a widget dropped at `x`: measured from the nearer end of the bar, so it stays there when
/// the widget grows, shrinks or the screen changes.
pub fn place_for(bar: (i32, i32), x: i32, w: i32, scale: f32) -> Place {
    if x + w / 2 <= (bar.0 + bar.1) / 2 { Place::Left(((x - bar.0) as f32 / scale).round() as i32) } else { Place::Right(((bar.1 - x - w) as f32 / scale).round() as i32) }
}

/// The left edge of a widget that sits next to a neighbour on the bar (the View Bar Spotify widget): to its left while
/// the neighbour shows, in its place while it is hidden.
pub fn beside(neighbour: (i32, i32), showing: bool, w: i32, gap: i32) -> i32 {
    if showing { neighbour.0 - gap - w } else { neighbour.1 - w }
}

/// How far a widget goes in `dt` seconds towards a place `gap` pixels away: fast at first, slower as it arrives, and
/// never less than a pixel, so that it gets there.
pub fn glide(gap: i32, dt: f32) -> i32 {
    let d = (gap as f32 * (1.0 - (-dt.clamp(0.0, 0.05) / 0.07).exp())).round() as i32;
    if d == 0 { gap.signum() } else { d }
}

/// Where a widget on its way starts from when its place changes from `old` to `new` (left and right edges) while its
/// left edge is at `x`. A widget whose right end stays keeps that end still when it grows or shrinks; any other goes
/// on from where it is.
pub fn carry_on(x: i32, old: (i32, i32), new: (i32, i32)) -> i32 {
    if new.1 == old.1 { x + new.0 - old.0 } else { x }
}

/// The colour of a cell's line and dot: the user's own for it, else the one of its level, else the bar's accent.
pub fn level_color(c: &Cell, accent: Rgb, cfg: &Cfg) -> Rgb {
    match c.level {
        _ if c.own.is_some() => c.own.unwrap_or(accent),
        Level::Good if cfg.colors => cfg.good,
        Level::Warn if cfg.colors => cfg.warn,
        Level::Bad if cfg.colors => cfg.bad,
        Level::Step(i) if cfg.colors => STEPS[(i as usize).min(4)],
        _ => accent,
    }
}

struct Drag { cursor: i32, left: i32, moved: bool }

pub enum Up { Click, Dropped(Place), Nothing }

/// What a quick look between two pictures found: nothing new, the widget went along with its bar, or it needs a new
/// picture.
#[derive(Clone, Copy, PartialEq)]
pub enum Glance { Still, Moved, Stale }

pub struct Widget { pub hwnd: HWND, pub bar: usize, canvas: Option<Canvas>, pub hover: bool, shown: bool, drag: Option<Drag>, pub rect: RECT, scale: f32, span: (i32, i32), on: RECT, seen: Option<bars::Neighbour>, goal: i32, at: Instant,
    /// the right end of each field in the picture, in its pixels, with the reading it shows
    fields: Vec<(i32, Option<Item>)> }

/// A cell measured: its texts and how wide it is.
pub struct Laid { title: Option<Label>, caption: Option<Label>, icon: Option<(u32, bool)>, pub w: f32 }

/// Whether a bar `h` high shows the captions under the readings.
pub fn two_lines(a: &App, h: f32) -> bool { a.cfg.captions && h >= 40.0 }

/// The size of the logo on a bar `h` high.
pub fn tile(h: f32) -> f32 { (h - 16.0).clamp(14.0, 28.0) }

pub fn measure(a: &App, c: &Cell, two_lines: bool) -> Laid {
    let k = a.cfg.size as f32 / 100.0;
    let title = a.gfx.label(&c.title, &a.font, 12.5 * k, if a.cfg.bold { 600 } else { 400 });
    let caption = if two_lines { a.gfx.label(&c.caption, &a.font, 10.5 * k, 400) } else { None };
    let icon = c.icon.filter(|i| a.cfg.icons && a.icons.status(i.0).is_some());
    let texts = title.as_ref().map_or(0.0, |l| l.w).max(caption.as_ref().map_or(0.0, |l| l.w)).max(36.0);
    Laid { title, caption, icon, w: texts + if icon.is_some() { ICON } else { 0.0 } }
}

/// What is behind the readings of a widget `w` wide on a bar `h` high. `lit`: the mouse is on it.
pub fn draw_body(g: &Gfx, a: &App, w: f32, h: f32, lit: bool) {
    let (cfg, t) = (&a.cfg, &a.theme);
    let body = rect(0.0, 5.0, w, h - 10.0);
    if cfg.glass {
        let round = if t.square { 0.0 } else { (h - 10.0) / 2.0 };
        g.fill(body, round, t.bg, cfg.solid as f32 / 100.0);
        g.shade(body, round, WHITE, &[(0.0, 0.26), (0.45, 0.12), (0.55, 0.07), (1.0, 0.16)], false);
        g.shade(body, round, WHITE, &[(0.0, 0.55), (0.6, 0.14), (1.0, 0.34)], true);
    } else if lit {
        let radius = if t.square { 0.0 } else { 7.0 };
        g.fill(body, radius, t.hover, 1.0);
        g.outline(body, radius, t.line, 0.6);
    }
}

/// Torn's site icon at `x`; a letter until it has been downloaded.
pub fn draw_logo(g: &Gfx, a: &App, x: f32, h: f32, alpha: f32) {
    let (tile, t) = (tile(h), &a.theme);
    let y = (h - tile) / 2.0;
    match a.icons.logo().filter(|_| a.cfg.icons) {
        Some(b) => g.draw(b, rect(x, y, tile, tile), alpha),
        None => {
            g.fill(rect(x, y, tile, tile), if t.square { 0.0 } else { tile / 2.0 }, t.accent, alpha);
            let l = g.label("T", &a.font, tile * 0.6, 700);
            if let Some(m) = &l { g.write(&l, x + (tile - m.w) / 2.0, y + (tile - m.h) / 2.0, WHITE, alpha) }
        }
    }
}

/// One cell with its left edge at `x` on a bar `h` high.
pub fn draw_cell(g: &Gfx, a: &App, c: &Cell, l: &Laid, x: f32, h: f32, alpha: f32) {
    let t = &a.theme;
    let mut tx = x;
    if let Some((n, faded)) = l.icon && let Some(b) = a.icons.status(n) { g.draw(b, rect(x, (h - 5.0 - 18.0) / 2.0, 18.0, 18.0), alpha * if faded { 0.4 } else { 1.0 }); tx += ICON }
    let (th, ch) = (l.title.as_ref().map_or(0.0, |l| l.h), l.caption.as_ref().map_or(0.0, |l| l.h));
    let top = (h - 5.0 - th - ch) / 2.0 + if ch > 0.0 { 0.5 } else { -1.0 };
    g.write(&l.title, tx, top, t.text, alpha);
    g.write(&l.caption, tx, top + th - 1.5, t.dim, alpha);
    // the line under the cell: how full the bar is, how far the flight is, or the colour of a cooldown
    if let Some(fill) = c.fill {
        let thick = a.cfg.thick as f32 / 10.0;
        let y = h - 6.5 - thick;
        g.fill(rect(x, y, l.w, thick), thick / 2.0, t.text, 0.14 * alpha);
        if fill > 0.0 { g.fill(rect(x, y, (l.w * fill).max(thick), thick), thick / 2.0, level_color(c, t.accent, &a.cfg), alpha) }
    }
}

impl Widget {
    pub fn new(bar: usize, hwnd: HWND) -> Widget {
        Widget { hwnd, bar, canvas: None, hover: false, shown: false, drag: None, rect: RECT::default(), scale: 1.0, span: (0, 0), on: RECT::default(), seen: None, goal: 0, at: Instant::now(), fields: vec![] }
    }

    fn hide(&mut self) {
        if std::mem::replace(&mut self.shown, false) { unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); } }
        (self.hover, self.drag) = (false, None);
    }

    /// The neighbour to sit next to, when the user wants that.
    fn look(&self, a: &App, bar: RECT) -> Option<bars::Neighbour> {
        if a.cfg.follow { bars::neighbour(bar, self.seen.map(|n| n.left)) } else { None }
    }

    /// The next step along the bar towards the widget's place, in pixels.
    fn step(&mut self) -> i32 {
        let dt = std::mem::replace(&mut self.at, Instant::now()).elapsed().as_secs_f32();
        glide(self.goal - self.rect.left, dt)
    }

    /// Keeps the widget on its bar between two pictures. The bar slides off the screen for a full screen program and
    /// back: the widget rides along, leaves with it and comes back with it. Stale when that takes a new picture: the
    /// bar is back, changed its size, or the neighbour moved, grew, shrank, came or left.
    pub fn glance(&mut self, a: &App) -> Glance {
        let Some(bar) = bars::get(self.bar).filter(|b| b.usable && a.on_bar(self.bar)) else {
            return if self.shown { self.hide(); Glance::Moved } else { Glance::Still };
        };
        if !self.shown { return Glance::Stale }
        // the bar comes in front of everything when its Start menu opens: back above it right away, not a tick later
        if !bar.covered && bars::above(self.hwnd, bar.hwnd) { bars::keep_above(self.hwnd, bar.hwnd, self.seen.filter(|n| n.showing).map(|n| n.hwnd)) }
        if self.drag.is_some() { return Glance::Still }
        if bar.home && self.look(a, bar.rect) != self.seen { return Glance::Stale }
        let (was, now) = (self.on, bar.rect);
        if now.left != was.left || now.right != was.right || now.bottom - now.top != was.bottom - was.top || bar.scale != self.scale { return Glance::Stale }
        let (dx, dy) = (self.step(), now.top - was.top);
        if (dx, dy) == (0, 0) { return Glance::Still }
        (self.rect, self.on) = (RECT { left: self.rect.left + dx, top: self.rect.top + dy, right: self.rect.right + dx, bottom: self.rect.bottom + dy }, now);
        bars::move_to(self.hwnd, self.rect.left, self.rect.top);
        Glance::Moved
    }

    /// Measures, draws and places the widget; hides it when its bar is gone, hidden or slid off the screen.
    pub fn update(&mut self, a: &App, cells: &[Cell], open: bool) {
        let Some(bar) = bars::get(self.bar).filter(|b| b.usable && a.on_bar(self.bar)) else { return self.hide() };
        let (scale, h) = (bar.scale, (bar.rect.bottom - bar.rect.top) as f32 / bar.scale);
        let (g, cfg, t) = (&a.gfx, &a.cfg, &a.theme);
        let full = !cfg.compact || self.hover || open;
        let two_lines = two_lines(a, h);
        let tile = tile(h);

        let laid: Vec<Laid> = if full { cells.iter().map(|c| measure(a, c, two_lines)).collect() } else { vec![] };
        let dots = if full { 0.0 } else { cells.len() as f32 * 10.0 };
        let gap = cfg.gap as f32;
        let content: f32 = laid.iter().map(|l| gap + l.w).sum::<f32>() + if dots > 0.0 { 6.0 + dots } else { 0.0 };
        // Torn's logo in front, unless it is switched off; a widget with nothing else to show keeps it
        let logo = cfg.logo || cells.is_empty();
        let lead = if logo { PAD + tile } else if full { PAD + 2.0 - gap } else { 2.0 };
        let (w, hp) = (((lead + content + PAD + 2.0) * scale).ceil() as i32, bar.rect.bottom - bar.rect.top);
        if self.canvas.as_ref().is_none_or(|c| c.w != w || c.h != hp) { self.canvas = Canvas::new(w, hp).ok() }
        let Some(canvas) = &self.canvas else { return };

        let wd = w as f32 / scale;
        g.paint(canvas, scale, |g| {
            // a touch of colour everywhere: Windows gives the mouse only to pixels that are not fully clear
            if !cfg.glass { g.fill(rect(0.0, 0.0, wd, h), 0.0, t.bg, 0.02) }
            draw_body(g, a, wd, h, self.hover || open);
            if logo { draw_logo(g, a, PAD, h, 1.0) }
            let mut x = lead;
            if !full {
                x += 6.0;
                for c in cells { g.dot(x + 5.0, h / 2.0, 3.0, level_color(c, t.accent, cfg), 1.0); x += 10.0 }
                return;
            }
            for (c, l) in cells.iter().zip(&laid) {
                x += gap;
                draw_cell(g, a, c, l, x, h, 1.0);
                x += l.w;
            }
        });
        // where each field is, for a click on it
        let mut x = lead;
        self.fields = cells.iter().zip(&laid).map(|(c, l)| { x += gap + l.w; (((x + gap / 2.0) * scale) as i32, c.item) }).collect();

        let span = (bar.rect.left, bar.rect.right);
        // a bar on its way out or in is not where the neighbour sits: the widget keeps its place along it
        let follow = if bar.home { self.look(a, bar.rect) } else { self.seen };
        let goal = match (&self.drag, follow) {
            (Some(d), _) if d.moved => self.rect.left.min(span.1 - w).max(span.0),
            (_, Some(n)) => beside((n.left, n.right), n.showing, w, (6.0 * scale) as i32).min(span.1 - w).max(span.0),
            _ => left_edge(span, w, scale, a.place(self.bar)),
        };
        // a widget that has to go somewhere else along the bar glides there; a new one, or one on another bar, is there
        let old = (self.goal, self.goal + self.rect.right - self.rect.left);
        let glides = self.shown && span == self.span && scale == self.scale;
        self.goal = goal;
        let dt = std::mem::replace(&mut self.at, Instant::now()).elapsed().as_secs_f32();
        let left = if glides { let x = carry_on(self.rect.left, old, (goal, goal + w)); x + glide(goal - x, dt) } else { goal };
        let top = bar.rect.top;
        (self.rect, self.scale, self.span, self.on, self.seen) = (RECT { left, top, right: left + w, bottom: top + hp }, scale, span, bar.rect, follow);
        canvas.show(self.hwnd, left, top);
        if !std::mem::replace(&mut self.shown, true) { unsafe { let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); } }
        // not over a full screen program: a window raised there knocks a game out of full screen
        if !bar.covered { bars::keep_above(self.hwnd, bar.hwnd, follow.filter(|n| n.showing).map(|n| n.hwnd)) }
    }

    pub fn scale(&self) -> f32 { self.scale }

    /// The reading under the mouse at `cursor` on the screen, if it is on one.
    pub fn field_at(&self, cursor: i32) -> Option<Item> {
        self.fields.iter().find(|f| cursor - self.rect.left < f.0).and_then(|f| f.1)
    }

    pub fn mouse_down(&mut self, cursor: i32) { self.drag = Some(Drag { cursor, left: self.rect.left, moved: false }) }

    /// True while the widget is being dragged along the bar: it wants a new picture.
    pub fn mouse_move(&mut self, cursor: i32) -> bool {
        let (w, span, scale) = (self.rect.right - self.rect.left, self.span, self.scale);
        let Some(d) = &mut self.drag else { return false };
        if !d.moved && (cursor - d.cursor).abs() < (5.0 * scale) as i32 { return false }
        d.moved = true;
        self.rect.left = (d.left + cursor - d.cursor).min(span.1 - w).max(span.0);
        self.rect.right = self.rect.left + w;
        true
    }

    pub fn mouse_up(&mut self) -> Up {
        match self.drag.take() {
            Some(d) if d.moved => Up::Dropped(place_for(self.span, self.rect.left, self.rect.right - self.rect.left, self.scale)),
            Some(_) => Up::Click,
            None => Up::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widget_sits_in_the_middle_until_it_is_dragged() {
        assert_eq!(left_edge((0, 2000), 400, 1.0, None), 800);
        assert_eq!(left_edge((-1920, 0), 400, 1.0, Some(Place::Left(100))), -1820);
        assert_eq!(left_edge((0, 2000), 400, 1.5, Some(Place::Right(100))), 1450);
        assert_eq!(left_edge((0, 2000), 400, 1.0, Some(Place::Left(5000))), 1600, "never past the end of the bar");
        assert_eq!(left_edge((0, 300), 400, 1.0, Some(Place::Right(0))), 0);
    }

    #[test]
    fn a_dropped_widget_remembers_the_nearer_end() {
        assert_eq!(place_for((0, 2000), 150, 400, 1.0), Place::Left(150));
        assert_eq!(place_for((0, 2000), 1500, 400, 1.0), Place::Right(100));
        assert_eq!(place_for((0, 2000), 300, 400, 1.5), Place::Left(200));
        for (x, scale) in [(0, 1.0), (640, 1.25), (1333, 1.5), (1600, 2.0)] {
            assert!((left_edge((0, 2000), 400, scale, Some(place_for((0, 2000), x, 400, scale))) - x).abs() <= 1, "{x} at {scale}");
        }
    }

    #[test]
    fn a_widget_glides_to_its_place() {
        assert_eq!(glide(0, 0.016), 0);
        assert!((15..=25).contains(&glide(100, 0.016)), "a part of the way");
        assert_eq!((glide(1, 0.016), glide(-1, 0.016)), (1, -1), "the last pixel too");
        assert!(glide(100, 5.0) < 100, "no jump after a pause");
        let (mut x, mut steps) = (0, 0);
        while x != 300 { x += glide(300 - x, 0.016); steps += 1 }
        assert!(steps < 40, "{steps}");
        assert_eq!(carry_on(500, (500, 900), (450, 900)), 450, "grown, its right end stayed");
        assert_eq!(carry_on(520, (500, 900), (450, 900)), 470, "the same on its way");
        assert_eq!(carry_on(500, (500, 900), (300, 700)), 500, "moved: goes on from where it is");
    }

    #[test]
    fn colours_can_be_switched_off_or_the_users_own() {
        let cfg = |lines: &[(&str, &str)]| { let mut s = crate::settings::Store::default(); for (k, v) in lines { s.put(k, v) } s.cfg() };
        let cell = |level, own| Cell { item: None, title: String::new(), caption: String::new(), level, own, fill: None, icon: None, off: false };
        let (accent, on, off) = (Rgb(1, 2, 3), cfg(&[("color_bad", "112233")]), cfg(&[("colors", "no")]));
        assert_eq!((level_color(&cell(Level::Good, None), accent, &on), level_color(&cell(Level::Bad, None), accent, &on), level_color(&cell(Level::Plain, None), accent, &on)), (crate::theme::GOOD, Rgb(0x11, 0x22, 0x33), accent));
        assert_eq!(level_color(&cell(Level::Warn, None), accent, &off), accent);
        assert_eq!((level_color(&cell(Level::Step(0), None), accent, &on), level_color(&cell(Level::Step(4), None), accent, &on), level_color(&cell(Level::Step(3), None), accent, &off)), (STEPS[0], STEPS[4], accent));
        assert_eq!(level_color(&cell(Level::Bad, Some(Rgb(9, 9, 9))), accent, &off), Rgb(9, 9, 9));
    }

    #[test]
    fn a_follower_moves_into_its_hidden_neighbours_place() {
        assert_eq!(beside((1700, 1920), true, 400, 6), 1294, "left of the neighbour");
        assert_eq!(beside((1700, 1920), false, 400, 6), 1520, "where the neighbour ends");
    }
}
