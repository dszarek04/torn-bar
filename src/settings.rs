//! settings.ini next to the program: `name=value` lines. The open widget notices a change on its own.
use crate::theme::{BAD, GOOD, Rgb, WARN};
use std::{fs, path::PathBuf, time::SystemTime};

pub fn dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item { Energy, Nerve, Happy, Life, Drug, Booster, Medical, Travel, Hospital, Jail }

/// How many readings there are.
pub const N: usize = 10;

/// Every reading the widget can show: its name in settings.ini, its caption, and whether it is on at first.
pub const ITEMS: [(Item, &str, &str, bool); N] = [
    (Item::Energy, "energy", "Energy", true),
    (Item::Nerve, "nerve", "Nerve", true),
    (Item::Happy, "happy", "Happy", false),
    (Item::Life, "life", "Life", false),
    (Item::Drug, "drug", "Drug", true),
    (Item::Booster, "booster", "Booster", true),
    (Item::Medical, "medical", "Medical", false),
    (Item::Travel, "travel", "Travel", true),
    (Item::Hospital, "hospital", "Hospital", true),
    (Item::Jail, "jail", "Jail", true),
];

impl Item {
    pub fn is_bar(self) -> bool { matches!(self, Item::Energy | Item::Nerve | Item::Happy | Item::Life) }
    /// The time in hospital or in jail: there only while it lasts, unless asked otherwise.
    pub fn is_stay(self) -> bool { matches!(self, Item::Hospital | Item::Jail) }
    /// A cooldown that grows towards a limit which can be shown behind it.
    pub fn has_limit(self) -> bool { matches!(self, Item::Booster | Item::Medical) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Monitors { All, Main, Others }

pub const REFRESH: [u64; 4] = [15, 30, 60, 120];

/// What a field's text says. A bar: `Both` 120/150, `Now` 120, `Percent` 80%, `Left` the time until it is full.
/// The flight: `Both` the place and the time left, anything else the time alone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Text { Both, Now, Percent, Left }

pub const TEXTS: [(Text, &str); 4] = [(Text::Both, "both"), (Text::Now, "now"), (Text::Percent, "percent"), (Text::Left, "left")];

/// One reading's own settings. Each is `<setting>_<name>` in settings.ini (`show_energy`, `caption_drug`); the limit
/// is `<name>_max`.
#[derive(Clone, PartialEq, Debug)]
pub struct Field {
    pub show: bool,
    /// the user's own caption; empty: the usual one
    pub caption: String,
    pub icon: bool, pub line: bool, pub text: Text,
    /// times as 1:23:05 instead of 1h23m
    pub exact: bool,
    /// green, yellow and red by what it reads; and a colour of the user's own instead of those
    pub colors: bool, pub own: Option<Rgb>,
    /// a bar: full is red, because a full bar wastes what it would regain
    pub full_red: bool,
    /// a bar: yellow below this many percent, and red below this many
    pub warn: i64, pub bad: i64,
    /// left out while a bar is full, a cooldown is over, or the stay in hospital or jail has ended
    pub hide_ready: bool,
    /// what it says then instead of "Ready"; empty: the usual word
    pub done: String,
    /// a cooldown: its limit behind the time, and the longest it can get, in hours
    pub limit: bool, pub max: i64,
    /// the page a click on this field opens; empty: the widget's
    pub url: String,
}

/// The settings as the widget uses them.
#[derive(Clone, PartialEq, Debug)]
pub struct Cfg {
    pub key: String, pub glass: bool, pub compact: bool, pub colors: bool, pub captions: bool, pub icons: bool, pub logo: bool, pub follow: bool, pub update: bool,
    /// in the order of `ITEMS`
    pub fields: [Field; N],
    /// the fields left to right, as places in `ITEMS`
    pub order: [usize; N],
    pub refresh: u64, pub monitors: Monitors, pub click_url: String,
    /// the size of the texts in percent, the room between two fields in pixels, how thick the line under a field is
    /// in tenths of a pixel, and how solid the Glass style is in percent
    pub size: i64, pub gap: i64, pub thick: i64, pub solid: i64,
    pub bold: bool,
    /// the colours for good, getting low and bad
    pub good: Rgb, pub warn: Rgb, pub bad: Rgb,
}

/// "30D158" or "#30d158" as a colour.
pub fn hex(text: &str) -> Option<Rgb> {
    let t = text.trim().trim_start_matches('#');
    if t.len() != 6 || !t.is_ascii() { return None }
    u32::from_str_radix(t, 16).ok().map(|v| Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

pub fn hex_text(c: Rgb) -> String { format!("{:02X}{:02X}{:02X}", c.0, c.1, c.2) }

impl Cfg {
    pub fn field(&self, item: Item) -> &Field { &self.fields[ITEMS.iter().position(|i| i.0 == item).unwrap()] }
    #[cfg(test)]
    pub fn shows(&self, item: Item) -> bool { self.field(item).show }
    /// The page a click on this field opens: its own when that is a web page, else the widget's.
    pub fn url(&self, item: Option<Item>) -> &str {
        item.map(|i| self.field(i).url.as_str()).filter(|u| u.starts_with("https://")).unwrap_or(&self.click_url)
    }
}

/// The order `order=drug,energy` asks for: the names it lists, then the rest as usual.
pub fn order(text: &str) -> [usize; N] {
    let mut out: Vec<usize> = vec![];
    for name in text.split(',') {
        if let Some(i) = ITEMS.iter().position(|it| it.1 == name.trim()) && !out.contains(&i) { out.push(i) }
    }
    for i in 0..ITEMS.len() { if !out.contains(&i) { out.push(i) } }
    out.try_into().unwrap_or(std::array::from_fn(|i| i))
}

pub fn order_text(order: &[usize]) -> String {
    order.iter().map(|i| ITEMS[*i].1).collect::<Vec<_>>().join(",")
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
        if self.get(key) == value { return }
        self.all.retain(|p| p.0 != key);
        if let Some(v) = value { self.all.push((key.to_string(), v.replace(['\r', '\n'], " "))) }
        self.save();
    }

    /// Removes every value but the ones `keep` names.
    pub fn clear(&mut self, keep: impl Fn(&str) -> bool) {
        self.reload();
        self.all.retain(|p| keep(&p.0));
        self.save();
    }

    fn save(&mut self) {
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
    let num = |key: &str, normal: i64, min: i64, max: i64| get(key).and_then(|v| v.parse().ok()).map_or(normal, |v: i64| v.clamp(min, max));
    let short = |key: &str, max: usize| -> String { get(key).unwrap_or("").chars().take(max).collect() };
    let field = |(item, name, _, on): (Item, &str, &str, bool)| Field {
        show: flag(&format!("show_{name}"), on),
        caption: short(&format!("caption_{name}"), CAPTION),
        icon: flag(&format!("icon_{name}"), true),
        // how long a drug lasts is partly chance, boosters add up towards a limit, and nobody knows how long a stay
        // was at its start: those have no line at first
        line: flag(&format!("line_{name}"), !matches!(item, Item::Drug | Item::Booster | Item::Hospital | Item::Jail)),
        text: get(&format!("text_{name}")).and_then(|v| TEXTS.iter().find(|t| t.1 == v)).map_or(Text::Both, |t| t.0),
        exact: get(&format!("time_{name}")) == Some("exact"),
        colors: flag(&format!("colors_{name}"), true),
        own: get(&format!("color_{name}")).and_then(hex),
        // `full` is the older setting for energy and nerve together
        full_red: match get(&format!("full_{name}")) { Some(v) => v == "red", None => matches!(item, Item::Energy | Item::Nerve) && get("full") == Some("red") },
        warn: num(&format!("warn_{name}"), 67, 0, 100),
        bad: num(&format!("bad_{name}"), 34, 0, 100),
        hide_ready: match get(&format!("ready_{name}")) { Some(v) => v == "hide", None => item.is_stay() },
        done: short(&format!("done_{name}"), CAPTION),
        limit: flag(&format!("limit_{name}"), item == Item::Booster),
        max: num(&format!("{name}_max"), if item == Item::Medical { 6 } else { 24 }, 1, 999),
        url: get(&format!("url_{name}")).unwrap_or("").to_string(),
    };
    Cfg {
        key: get("api_key").unwrap_or("").to_string(),
        glass: get("style") == Some("glass"),
        compact: flag("compact", false),
        colors: flag("colors", true),
        captions: flag("captions", true),
        icons: flag("icons", true),
        logo: flag("logo", true),
        update: flag("update", true),
        follow: flag("follow", false),
        fields: ITEMS.map(field),
        order: order(get("order").unwrap_or("")),
        refresh: get("refresh").and_then(|v| v.parse().ok()).map_or(30, |v: u64| v.clamp(10, 3600)),
        monitors: match get("monitors") { Some("main") => Monitors::Main, Some("others") => Monitors::Others, _ => Monitors::All },
        click_url: get("click_url").filter(|u| u.starts_with("https://")).unwrap_or(crate::torn::HOME).to_string(),
        size: num("size", 100, 80, 140),
        gap: num("gap", 14, 4, 40),
        thick: num("thick", 25, 10, 60),
        solid: num("solid", 35, 0, 100),
        bold: flag("bold", true),
        good: get("color_good").and_then(hex).unwrap_or(GOOD),
        warn: get("color_warn").and_then(hex).unwrap_or(WARN),
        bad: get("color_bad").and_then(hex).unwrap_or(BAD),
    }
}

/// The longest caption of the user's own, in letters.
pub const CAPTION: usize = 14;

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
        assert_eq!((c.logo, c.update, c.field(Item::Booster).max, c.field(Item::Medical).max), (true, true, 24, 6));
        assert_eq!(c.fields.clone().map(|f| f.show), [true, true, false, false, true, true, false, true, true, true]);
        assert_eq!(c.fields.clone().map(|f| f.line), [true, true, true, true, false, false, true, true, false, false]);
        assert_eq!(c.fields.clone().map(|f| f.limit), [false, false, false, false, false, true, false, false, false, false]);
        assert_eq!(c.fields.clone().map(|f| f.hide_ready), [false, false, false, false, false, false, false, false, true, true], "out of hospital there is nothing to say");
        assert!(c.fields.iter().all(|f| f.icon && f.colors && !f.full_red && !f.exact && f.text == Text::Both && f.caption.is_empty() && f.own.is_none() && (f.warn, f.bad) == (67, 34)));
        assert_eq!(c.order, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!((c.size, c.gap, c.thick, c.solid, c.bold, c.good, c.bad), (100, 14, 25, 35, true, GOOD, BAD));
        assert_eq!(c.click_url, crate::torn::HOME);
        let all = parse("# a comment\r\nstyle = glass\nshow_happy=yes\nshow_energy=no\nrefresh=5\nclick_url=calc.exe\nfull=red\nlogo=no\nupdate=no\nbooster_max=0\n");
        let c = cfg(|k| all.iter().find(|p| p.0 == k).map(|p| p.1.as_str()));
        assert!(c.glass && c.shows(Item::Happy) && !c.shows(Item::Energy) && !c.logo && !c.update);
        assert!(c.field(Item::Energy).full_red && c.field(Item::Nerve).full_red && !c.field(Item::Life).full_red, "the older setting is for energy and nerve");
        assert_eq!(c.field(Item::Booster).max, 1);
        assert_eq!((c.refresh, c.click_url.as_str()), (10, crate::torn::HOME), "too fast is slowed down, only https opens");
    }

    #[test]
    fn a_field_has_its_own_settings() {
        let all = parse("full=red\nfull_energy=green\ncaption_drug=Xanax and a very long name\ntext_nerve=percent\ntext_life=nonsense\nready_medical=hide\nlimit_medical=yes\nmedical_max=8\nicon_drug=no\ncolors_happy=no\nline_drug=yes\n");
        let c = cfg(|k| all.iter().find(|p| p.0 == k).map(|p| p.1.as_str()));
        assert!(!c.field(Item::Energy).full_red && c.field(Item::Nerve).full_red, "a field's own answer wins");
        assert_eq!(c.field(Item::Drug).caption, "Xanax and a ve");
        assert_eq!((c.field(Item::Nerve).text, c.field(Item::Life).text), (Text::Percent, Text::Both));
        let m = c.field(Item::Medical);
        assert!(m.hide_ready && m.limit && m.max == 8);
        assert!(!c.field(Item::Drug).icon && c.field(Item::Drug).line && !c.field(Item::Happy).colors);
        let all = parse("color_energy=#ff8800\ncolor_nerve=red\nwarn_energy=150\ntime_drug=exact\nready_hospital=show\ndone_drug=Take one\nurl_energy=https://www.torn.com/gym.php\nurl_nerve=calc.exe\nsize=500\ncolor_good=00FF00\n");
        let c = cfg(|k| all.iter().find(|p| p.0 == k).map(|p| p.1.as_str()));
        assert_eq!((c.field(Item::Energy).own, c.field(Item::Nerve).own, c.field(Item::Energy).warn), (Some(Rgb(255, 136, 0)), None, 100));
        assert!(c.field(Item::Drug).exact && !c.field(Item::Hospital).hide_ready && c.field(Item::Drug).done == "Take one");
        assert_eq!((c.url(Some(Item::Energy)), c.url(Some(Item::Nerve)), c.url(None)), ("https://www.torn.com/gym.php", crate::torn::HOME, crate::torn::HOME), "only https opens");
        assert_eq!((c.size, c.good, hex_text(c.good).as_str(), hex("12345"), hex("zzzzzz")), (140, Rgb(0, 255, 0), "00FF00", None, None));
    }

    #[test]
    fn the_order_names_fields_and_the_rest_follow() {
        assert_eq!(order("travel, drug,energy"), [7, 4, 0, 1, 2, 3, 5, 6, 8, 9]);
        assert_eq!(order("drug,drug,nonsense,"), [4, 0, 1, 2, 3, 5, 6, 7, 8, 9]);
        assert_eq!(order_text(&order("booster,life")), "booster,life,energy,nerve,happy,drug,medical,travel,hospital,jail");
        assert_eq!(order(&order_text(&[9, 8, 7, 6, 5, 4, 3, 2, 1, 0])), [9, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
    }

    #[test]
    fn places_read_back() {
        for p in [Place::Left(0), Place::Left(412), Place::Right(96)] { assert_eq!(parse_place(&place_text(p)), Some(p)) }
        assert_eq!((parse_place(""), parse_place("X5"), parse_place("L")), (None, None, None));
        assert_eq!((place_key(0), place_key(1)), ("position".to_string(), "position2".to_string()));
    }
}
