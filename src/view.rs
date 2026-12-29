//! What the widget shows for a status: one cell per reading, with its text, colour and line. No Windows calls here.
use crate::{icons, settings::{Cfg, Field, ITEMS, Item, Text}, theme::Rgb, torn::{Bar, Status, clock, dur}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Good, Warn, Bad, Plain,
    /// a running cooldown, in the five steps (0 = nearly over, 4 = longest) and colours of Torn's own icon for it
    Step(u8),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub item: Option<Item>, pub title: String, pub caption: String, pub level: Level,
    /// a colour of the user's own for the line and the dot, instead of the one of the level
    pub own: Option<Rgb>,
    /// how much of the line under the cell is filled, 0 to 1; None: no line
    pub fill: Option<f32>,
    /// Torn's number of the status icon in front of the cell, and whether it is faded (a cooldown that is over)
    pub icon: Option<(u32, bool)>,
    /// a field the widget leaves out, which only the preview of the Customize window shows
    pub off: bool,
}

/// A bar by how full it is: yellow below `warn` percent, red below `bad`. It may be read the other way round: full
/// is red, because a full bar wastes what it would regain.
fn bar_level(b: Bar, f: &Field) -> Level {
    let pct = if b.max > 0 { b.now * 100 / b.max } else { 0 };
    match f.full_red {
        false if pct >= f.warn.max(f.bad) => Level::Good,
        false if pct >= f.bad => Level::Warn,
        false => Level::Bad,
        true if pct >= 100 => Level::Bad,
        true if pct >= 75 => Level::Warn,
        true => Level::Good,
    }
}

/// The cells for a status that is `age` seconds old, in the user's order: cooldowns, stays and the flight count down
/// in between two answers. `all`: also the fields that are switched off or hidden right now, marked `off`.
pub fn cells(s: &Status, cfg: &Cfg, age: i64, all: bool) -> Vec<Cell> {
    let mut out = vec![];
    for i in cfg.order {
        let (item, _, name, _) = ITEMS[i];
        let f = &cfg.fields[i];
        let time = |left: i64| if f.exact { clock(left) } else { dur(left) };
        let done = |usual: &str| if f.done.trim().is_empty() { usual.to_string() } else { f.done.clone() };
        let bar = |b: Bar| {
            let pct = if b.max > 0 { b.now * 100 / b.max } else { 0 };
            let full = b.now >= b.max;
            let title = match f.text {
                Text::Both => format!("{}/{}", b.now, b.max),
                Text::Now => b.now.to_string(),
                Text::Percent => format!("{pct}%"),
                Text::Left if full => done("Full"),
                Text::Left => time((b.full - age).max(0)),
            };
            (title, bar_level(b, f), if b.max > 0 { (b.now as f32 / b.max as f32).clamp(0.0, 1.0) } else { 0.0 }, None, full && f.hide_ready)
        };
        // a cooldown: green when it is over, else the colour of the icon Torn shows for what is left. Its line is
        // whole, or with the limit shown, as long as the cooldown is of the most it can grow to
        let cool = |total: i64, icon: fn(i64) -> u32| {
            let (left, max) = ((total - age).max(0), f.max * 3600);
            let limit = f.limit && item.has_limit();
            let level = if left == 0 { Level::Good } else { Level::Step((icon(left) - icon(0)) as u8) };
            let title = if left == 0 { done("Ready") } else if limit { format!("{}/{}", time(left), self::limit(max)) } else { time(left) };
            let fill = if limit && left > 0 { (left as f32 / max as f32).clamp(0.0, 1.0) } else { 1.0 };
            (title, level, fill, Some((icon(left), left == 0)), left == 0 && f.hide_ready)
        };
        // the time in hospital or in jail: red while it lasts
        let stay = |total: i64, icon: u32| {
            let left = (total - age).max(0);
            (if left == 0 { done("Out") } else { time(left) }, if left == 0 { Level::Good } else { Level::Bad }, 1.0, Some((icon, left == 0)), left == 0 && f.hide_ready)
        };
        let (title, level, fill, icon, hidden) = match item {
            Item::Energy => bar(s.energy),
            Item::Nerve => bar(s.nerve),
            Item::Happy => bar(s.happy),
            Item::Life => bar(s.life),
            Item::Drug => cool(s.drug, icons::drug),
            Item::Booster => cool(s.booster, icons::booster),
            Item::Medical => cool(s.medical, icons::medical),
            Item::Hospital => stay(s.hospital, icons::HOSPITAL),
            Item::Jail => stay(s.jail, icons::JAIL),
            Item::Travel => {
                let Some(t) = &s.travel else { continue };
                let left = t.left - age;
                if left <= 0 { continue }
                let title = if f.text == Text::Both { format!("{} {}", short(&t.to), time(left)) } else { time(left) };
                (title, Level::Plain, if t.total > 0 { (1.0 - left as f32 / t.total as f32).clamp(0.0, 1.0) } else { 0.0 }, Some((icons::TRAVEL, false)), false)
            }
        };
        let off = !f.show || hidden;
        if off && !all { continue }
        let caption = if !f.caption.trim().is_empty() { f.caption.clone() } else if item == Item::Travel { "Flying".into() } else { name.to_string() };
        out.push(Cell { item: Some(item), title, caption, level: if f.colors { level } else { Level::Plain }, own: f.own, fill: f.line.then_some(fill), icon: icon.filter(|_| f.icon), off });
    }
    out
}

/// One cell that says what is wrong, or what to do.
pub fn notice(title: &str, caption: &str, level: Level) -> Vec<Cell> {
    vec![Cell { item: None, title: title.to_string(), caption: caption.to_string(), level, own: None, fill: None, icon: None, off: false }]
}

/// A cooldown's limit: 86400 -> "24h", 91800 -> "25h30m".
fn limit(s: i64) -> String {
    if s % 3600 == 0 { format!("{}h", s / 3600) } else { dur(s) }
}

fn short(place: &str) -> String {
    match place {
        "United Kingdom" => "UK".into(),
        "United Arab Emirates" => "UAE".into(),
        "Cayman Islands" => "Caymans".into(),
        _ => place.chars().take(14).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torn::Travel;

    fn cfg(lines: &[(&str, &str)]) -> Cfg {
        let mut s = crate::settings::Store::default();
        for (k, v) in lines { s.put(k, v) }
        s.cfg()
    }

    fn status() -> Status {
        let bar = |now, max, full| Bar { now, max, full };
        Status { energy: bar(150, 150, 0), nerve: bar(10, 60, 9000), happy: bar(1, 2, 60), life: bar(100, 100, 0), drug: 5025, booster: 600, medical: 0,
            travel: Some(Travel { to: "United Arab Emirates".into(), left: 1000, total: 4000 }), hospital: 0, jail: 0 }
    }

    #[test]
    fn the_default_cells() {
        let c = cells(&status(), &cfg(&[]), 0, false);
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["150/150", "10/60", "1h23m", "10m/24h", "UAE 16m"]);
        assert_eq!(c.iter().map(|c| c.level).collect::<Vec<_>>(), [Level::Good, Level::Bad, Level::Step(2), Level::Step(0), Level::Plain]);
        assert_eq!(c.iter().map(|c| c.fill).collect::<Vec<_>>(), [Some(1.0), Some(1.0 / 6.0), None, None, Some(0.75)], "no line under the drug and the booster");
        assert_eq!(c.iter().map(|c| c.icon).collect::<Vec<_>>(), [None, None, Some((51, false)), Some((49 - 10, false)), Some((71, false))], "Torn's icons: drug 1-2 h, booster under 6 h, traveling");
        assert_eq!(c.iter().map(|c| c.caption.as_str()).collect::<Vec<_>>(), ["Energy", "Nerve", "Drug", "Booster", "Flying"]);
    }

    #[test]
    fn time_passes_between_answers() {
        let c = cells(&status(), &cfg(&[("show_medical", "yes")]), 700, false);
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["150/150", "10/60", "1h12m", "Ready", "Ready", "UAE 5m"]);
        assert_eq!((c[3].level, c[3].icon), (Level::Good, Some((39, true))), "a cooldown that is over keeps its icon, faded");
        assert_eq!((c[4].fill, c[2].fill), (Some(1.0), None), "the medical cooldown keeps its line");
        assert!(cells(&status(), &cfg(&[]), 1000, false).iter().all(|c| c.item != Some(Item::Travel)), "landed");
    }

    #[test]
    fn the_booster_shows_its_limit() {
        let title = |lines: &[(&str, &str)], age| cells(&status(), &cfg(lines), age, false).into_iter().find(|c| c.item == Some(Item::Booster)).unwrap().title;
        assert_eq!((title(&[], 0), title(&[], 600)), ("10m/24h".to_string(), "Ready".to_string()));
        assert_eq!(title(&[("booster_max", "48")], 0), "10m/48h");
        assert_eq!(title(&[("limit_booster", "no")], 0), "10m");
        assert_eq!((limit(86400), limit(91800)), ("24h".to_string(), "25h30m".to_string()));
        let c = cells(&status(), &cfg(&[("line_booster", "yes"), ("booster_max", "1"), ("limit_drug", "yes"), ("line_drug", "yes")]), 0, false);
        assert_eq!((c[3].fill, c[2].fill, c[2].title.as_str()), (Some(1.0 / 6.0), Some(1.0), "1h23m"), "a line as long as the cooldown; a drug has no limit");
    }

    #[test]
    fn a_full_bar_can_be_the_red_one() {
        let c = cells(&status(), &cfg(&[("full", "red"), ("show_life", "yes")]), 0, false);
        assert_eq!((c[0].level, c[1].level), (Level::Bad, Level::Good), "energy 150/150 wastes, nerve 10/60 does not");
        assert_eq!(c[2].level, Level::Good, "life is not read the other way round unless asked");
        assert_eq!(cells(&status(), &cfg(&[("full_life", "red"), ("show_life", "yes")]), 0, false)[2].level, Level::Bad);
    }

    #[test]
    fn switched_off_items_are_left_out() {
        let c = cells(&status(), &cfg(&[("show_energy", "no"), ("show_travel", "no"), ("show_happy", "yes")]), 0, false);
        assert_eq!(c.iter().map(|c| c.caption.as_str()).collect::<Vec<_>>(), ["Nerve", "Happy", "Drug", "Booster"]);
    }

    #[test]
    fn a_field_reads_as_it_is_set() {
        let lines = [("text_energy", "left"), ("text_nerve", "left"), ("show_happy", "yes"), ("text_happy", "percent"), ("show_life", "yes"), ("text_life", "now"), ("text_travel", "left"),
            ("caption_nerve", "NRV"), ("colors_nerve", "no"), ("line_energy", "no"), ("icon_drug", "no")];
        let c = cells(&status(), &cfg(&lines), 600, false);
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Full", "2h20m", "50%", "100", "1h13m", "Ready", "6m"]);
        assert_eq!((c[1].caption.as_str(), c[1].level, c[0].fill, c[4].icon), ("NRV", Level::Plain, None, None));
    }

    #[test]
    fn a_stay_in_hospital_shows_while_it_lasts() {
        let s = Status { hospital: 3725, ..status() };
        let c = cells(&s, &cfg(&[]), 5, false);
        let h = c.last().unwrap();
        assert_eq!((h.item, h.title.as_str(), h.caption.as_str(), h.level, h.icon, h.fill), (Some(Item::Hospital), "1h02m", "Hospital", Level::Bad, Some((15, false)), None));
        assert!(cells(&s, &cfg(&[]), 4000, false).iter().all(|c| c.item != Some(Item::Hospital)), "out again");
        let c = cells(&Status { jail: 90, ..status() }, &cfg(&[("time_jail", "exact"), ("ready_hospital", "show"), ("done_hospital", "Fine")]), 0, false);
        assert_eq!(c.iter().rev().take(2).map(|c| c.title.as_str()).collect::<Vec<_>>(), ["1:30", "Fine"]);
    }

    #[test]
    fn a_bar_turns_yellow_and_red_where_it_is_told_to() {
        let level = |lines: &[(&str, &str)]| cells(&status(), &cfg(lines), 0, false)[1].level;
        assert_eq!((level(&[]), level(&[("bad_nerve", "10")]), level(&[("bad_nerve", "10"), ("warn_nerve", "15")])), (Level::Bad, Level::Warn, Level::Good), "nerve 10/60 is 16%");
        let c = cells(&status(), &cfg(&[("ready_energy", "hide"), ("color_nerve", "FF8800"), ("time_drug", "exact"), ("done_booster", "Go")]), 600, false);
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["10/60", "1:13:45", "Go", "UAE 6m"], "a full bar can leave");
        assert_eq!(c[0].own, Some(Rgb(255, 136, 0)));
    }

    #[test]
    fn the_order_is_the_users() {
        let c = cells(&status(), &cfg(&[("order", "travel,drug")]), 0, false);
        assert_eq!(c.iter().map(|c| c.item.unwrap()).collect::<Vec<_>>(), [Item::Travel, Item::Drug, Item::Energy, Item::Nerve, Item::Booster]);
    }

    #[test]
    fn the_preview_shows_every_field() {
        let c = cells(&status(), &cfg(&[("ready_medical", "hide"), ("show_medical", "yes"), ("ready_booster", "hide")]), 0, true);
        assert_eq!(c.len(), 10);
        assert_eq!(c.iter().map(|c| c.off).collect::<Vec<_>>(), [false, false, true, true, false, false, true, false, true, true], "happy and life are off, the medical cooldown is over, nobody is in hospital");
        assert!(cells(&status(), &cfg(&[("ready_medical", "hide"), ("show_medical", "yes")]), 0, false).iter().all(|c| c.item != Some(Item::Medical)));
    }
}
