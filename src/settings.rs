//! settings.ini next to the program: `name=value` lines. The open widget notices a change on its own.
use std::{fs, path::PathBuf, time::SystemTime};

pub fn dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item { Energy, Nerve, Happy, Life, Drug, Booster, Medical, Travel }

/// Every reading the widget can show: its name in settings.ini, its caption, and whether it is on at first.
pub const ITEMS: [(Item, &str, &str, bool); 8] = [
    (Item::Energy, "energy", "Energy", true),
    (Item::Nerve, "nerve", "Nerve", true),
    (Item::Happy, "happy", "Happy", false),
    (Item::Life, "life", "Life", false),
    (Item::Drug, "drug", "Drug", true),
    (Item::Booster, "booster", "Booster", true),
    (Item::Medical, "medical", "Medical", false),
    (Item::Travel, "travel", "Travel", true),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Monitors { All, Main, Others }

pub const REFRESH: [u64; 4] = [15, 30, 60, 120];

/// The settings as the widget uses them.
#[derive(Clone, PartialEq, Debug)]
pub struct Cfg {
    pub key: String, pub glass: bool, pub compact: bool, pub colors: bool, pub full_is_red: bool, pub captions: bool, pub icons: bool, pub logo: bool, pub follow: bool, pub update: bool,
    pub show: [bool; 8], pub refresh: u64, pub monitors: Monitors, pub click_url: String,
    /// the longest the booster cooldown can get, in hours
    pub booster_max: i64,
}

impl Cfg {
    pub fn shows(&self, item: Item) -> bool { self.show[ITEMS.iter().position(|i| i.0 == item).unwrap()] }
}

#[derive(Default)]
pub struct Store { stamp: Option<SystemTime>, all: Vec<(String, String)> }

fn file() -> PathBuf { dir().join("settings.ini") }

fn parse(text: &str) -> Vec<(String, String)> {
    text.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim_start().starts_with(['#', ';'])).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()
}

impl Store {
    pub fn open() -> Store {
        let mut s = Store::default();
        s.reload();
        s
    }

    /// Reads the file again when it changed on disk; true when it did.
    pub fn reload(&mut self) -> bool {
        let stamp = fs::metadata(file()).and_then(|m| m.modified()).ok();
        if stamp == self.stamp && stamp.is_some() { return false }
        let all = match fs::read_to_string(file()) {
            Ok(t) => parse(&t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(_) => return false, // busy for a moment: keep what is known
        };
        let changed = all != self.all || stamp != self.stamp;
        (self.stamp, self.all) = (stamp, all);
        changed
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.all.iter().rev().find(|p| p.0 == key).map(|p| p.1.as_str())
    }

    /// Sets or (with None) removes a value and writes the whole file in one step.
    pub fn set(&mut self, key: &str, value: Option<&str>) {
        self.reload();
        self.all.retain(|p| p.0 != key);
        if let Some(v) = value { self.all.push((key.to_string(), v.replace(['\r', '\n'], " "))) }
        let text: String = self.all.iter().map(|(k, v)| format!("{k}={v}\r\n")).collect();
        let new = dir().join("settings.ini.new");
        if fs::write(&new, text).and_then(|_| fs::rename(&new, file())).is_ok() {
            self.stamp = fs::metadata(file()).and_then(|m| m.modified()).ok();
        }
    }

    /// For tests: a value in memory only.
    #[cfg(test)]
    pub fn put(&mut self, key: &str, value: &str) { self.all.push((key.to_string(), value.to_string())) }

    pub fn cfg(&self) -> Cfg { cfg(|k| self.get(k)) }
}

fn cfg<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Cfg {
    let flag = |key: &str, normal: bool| match get(key) { Some("yes") => true, Some("no") => false, _ => normal };
    Cfg {
        key: get("api_key").unwrap_or("").to_string(),
        glass: get("style") == Some("glass"),
        compact: flag("compact", false),
        colors: flag("colors", true),
        full_is_red: get("full") == Some("red"),
        captions: flag("captions", true),
        icons: flag("icons", true),
        logo: flag("logo", true),
        update: flag("update", true),
        booster_max: get("booster_max").and_then(|v| v.parse().ok()).map_or(24, |v: i64| v.clamp(1, 999)),
        follow: flag("follow", false),
        show: ITEMS.map(|(_, name, _, on)| flag(&format!("show_{name}"), on)),
        refresh: get("refresh").and_then(|v| v.parse().ok()).map_or(30, |v: u64| v.clamp(10, 3600)),
        monitors: match get("monitors") { Some("main") => Monitors::Main, Some("others") => Monitors::Others, _ => Monitors::All },
        click_url: get("click_url").filter(|u| u.starts_with("https://")).unwrap_or(crate::torn::HOME).to_string(),
    }
}

/// Where the user dragged the widget on a bar: the gap to the bar's left (`L`) or right (`R`) edge, in 96 DPI pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place { Left(i32), Right(i32) }

pub fn place_key(bar: usize) -> String { if bar == 0 { "position".into() } else { format!("position{}", bar + 1) } }

pub fn parse_place(text: &str) -> Option<Place> {
    let n = text.get(1..)?.parse().ok()?;
    match text.as_bytes()[0] { b'L' => Some(Place::Left(n)), b'R' => Some(Place::Right(n)), _ => None }
}

pub fn place_text(p: Place) -> String {
    match p { Place::Left(n) => format!("L{n}"), Place::Right(n) => format!("R{n}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_values() {
        let c = cfg(|_| None);
        assert_eq!((c.glass, c.compact, c.colors, c.captions, c.refresh, c.monitors), (false, false, true, true, 30, Monitors::All));
        assert_eq!((c.logo, c.update, c.booster_max), (true, true, 24));
        assert_eq!(c.show, [true, true, false, false, true, true, false, true]);
        assert_eq!(c.click_url, crate::torn::HOME);
        let all = parse("# a comment\r\nstyle = glass\nshow_happy=yes\nshow_energy=no\nrefresh=5\nclick_url=calc.exe\nfull=red\nlogo=no\nupdate=no\nbooster_max=0\n");
        let c = cfg(|k| all.iter().find(|p| p.0 == k).map(|p| p.1.as_str()));
        assert!(c.glass && c.full_is_red && c.shows(Item::Happy) && !c.shows(Item::Energy) && !c.logo && !c.update);
        assert_eq!(c.booster_max, 1);
        assert_eq!((c.refresh, c.click_url.as_str()), (10, crate::torn::HOME), "too fast is slowed down, only https opens");
    }

    #[test]
    fn places_read_back() {
        for p in [Place::Left(0), Place::Left(412), Place::Right(96)] { assert_eq!(parse_place(&place_text(p)), Some(p)) }
        assert_eq!((parse_place(""), parse_place("X5"), parse_place("L")), (None, None, None));
        assert_eq!((place_key(0), place_key(1)), ("position".to_string(), "position2".to_string()));
    }
}
