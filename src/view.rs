//! What the widget shows for a status: one cell per reading, with its text, colour and line. No Windows calls here.
use crate::{icons, settings::{Cfg, ITEMS, Item}, torn::{Bar, Status, dur}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Good, Warn, Bad, Plain,
    /// a running cooldown, in the five steps (0 = nearly over, 4 = longest) and colours of Torn's own icon for it
    Step(u8),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub item: Option<Item>, pub title: String, pub caption: &'static str, pub level: Level,
    /// how much of the line under the cell is filled, 0 to 1; None: no line
    pub fill: Option<f32>,
    /// Torn's number of the status icon in front of the cell, and whether it is faded (a cooldown that is over)
    pub icon: Option<(u32, bool)>,
}

/// A bar by how full it is. Energy and nerve may be read the other way round: full is red, because a full bar wastes
/// what it would regain.
fn bar_level(b: Bar, full_is_red: bool) -> Level {
    let pct = if b.max > 0 { b.now * 100 / b.max } else { 0 };
    match (full_is_red, pct) {
        (false, 67..) => Level::Good,
        (false, 34..) => Level::Warn,
        (false, _) => Level::Bad,
        (true, 100..) => Level::Bad,
        (true, 75..) => Level::Warn,
        (true, _) => Level::Good,
    }
}

/// The cells for a status that is `age` seconds old: cooldowns and the flight count down in between two answers.
pub fn cells(s: &Status, cfg: &Cfg, age: i64) -> Vec<Cell> {
    let mut out = vec![];
    for (item, _, caption, _) in ITEMS {
        if !cfg.shows(item) { continue }
        let bar = |b: Bar, flip: bool| Cell { item: Some(item), title: format!("{}/{}", b.now, b.max), caption, level: bar_level(b, flip && cfg.full_is_red), fill: Some(if b.max > 0 { (b.now as f32 / b.max as f32).clamp(0.0, 1.0) } else { 0.0 }), icon: None };
        // a cooldown: green when it is over, else the colour of the icon Torn shows for what is left. `max`: the most
        // it can grow to, shown behind what is left. `line`: a line in that colour under it
        let cool = |total: i64, icon: fn(i64) -> u32, max: Option<i64>, line: bool| {
            let left = (total - age).max(0);
            let level = if left == 0 { Level::Good } else { Level::Step((icon(left) - icon(0)) as u8) };
            let title = match max { _ if left == 0 => "Ready".into(), Some(m) => format!("{}/{}", dur(left), limit(m)), None => dur(left) };
            Cell { item: Some(item), title, caption, level, fill: line.then_some(1.0), icon: Some((icon(left), left == 0)) }
        };
        out.push(match item {
            Item::Energy => bar(s.energy, true),
            Item::Nerve => bar(s.nerve, true),
            Item::Happy => bar(s.happy, false),
            Item::Life => bar(s.life, false),
            // how long a drug lasts is partly chance, and boosters add up towards a limit: neither has a line to fill
            Item::Drug => cool(s.drug, icons::drug, None, false),
            Item::Booster => cool(s.booster, icons::booster, Some(cfg.booster_max * 3600), false),
            Item::Medical => cool(s.medical, icons::medical, None, true),
            Item::Travel => {
                let Some(t) = &s.travel else { continue };
                let left = t.left - age;
                if left <= 0 { continue }
                Cell { item: Some(item), title: format!("{} {}", short(&t.to), dur(left)), caption: "Flying", level: Level::Plain, fill: Some(if t.total > 0 { (1.0 - left as f32 / t.total as f32).clamp(0.0, 1.0) } else { 0.0 }), icon: Some((icons::TRAVEL, false)) }
            }
        });
    }
    out
}

/// One cell that says what is wrong, or what to do.
pub fn notice(title: &str, caption: &'static str, level: Level) -> Vec<Cell> {
    vec![Cell { item: None, title: title.to_string(), caption, level, fill: None, icon: None }]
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
        Status { energy: Bar { now: 150, max: 150 }, nerve: Bar { now: 10, max: 60 }, happy: Bar { now: 1, max: 2 }, life: Bar { now: 100, max: 100 }, drug: 5025, booster: 600, medical: 0,
            travel: Some(Travel { to: "United Arab Emirates".into(), left: 1000, total: 4000 }) }
    }

    #[test]
    fn the_default_cells() {
        let c = cells(&status(), &cfg(&[]), 0);
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["150/150", "10/60", "1h23m", "10m/24h", "UAE 16m"]);
        assert_eq!(c.iter().map(|c| c.level).collect::<Vec<_>>(), [Level::Good, Level::Bad, Level::Step(2), Level::Step(0), Level::Plain]);
        assert_eq!(c.iter().map(|c| c.fill).collect::<Vec<_>>(), [Some(1.0), Some(1.0 / 6.0), None, None, Some(0.75)], "no line under the drug and the booster");
        assert_eq!(c.iter().map(|c| c.icon).collect::<Vec<_>>(), [None, None, Some((51, false)), Some((49 - 10, false)), Some((71, false))], "Torn's icons: drug 1-2 h, booster under 6 h, traveling");
    }

    #[test]
    fn time_passes_between_answers() {
        let c = cells(&status(), &cfg(&[("show_medical", "yes")]), 700);
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["150/150", "10/60", "1h12m", "Ready", "Ready", "UAE 5m"]);
        assert_eq!((c[3].level, c[3].icon), (Level::Good, Some((39, true))), "a cooldown that is over keeps its icon, faded");
        assert_eq!((c[4].fill, c[2].fill), (Some(1.0), None), "the medical cooldown keeps its line");
        assert!(cells(&status(), &cfg(&[]), 1000).iter().all(|c| c.item != Some(Item::Travel)), "landed");
    }

    #[test]
    fn the_booster_shows_its_limit() {
        let title = |lines: &[(&str, &str)], age| cells(&status(), &cfg(lines), age).into_iter().find(|c| c.item == Some(Item::Booster)).unwrap().title;
        assert_eq!((title(&[], 0), title(&[], 600)), ("10m/24h".to_string(), "Ready".to_string()));
        assert_eq!(title(&[("booster_max", "48")], 0), "10m/48h");
        assert_eq!((limit(86400), limit(91800)), ("24h".to_string(), "25h30m".to_string()));
    }

    #[test]
    fn a_full_bar_can_be_the_red_one() {
        let c = cells(&status(), &cfg(&[("full", "red"), ("show_life", "yes")]), 0);
        assert_eq!((c[0].level, c[1].level), (Level::Bad, Level::Good), "energy 150/150 wastes, nerve 10/60 does not");
        assert_eq!(c[2].level, Level::Good, "life is never read the other way round");
    }

    #[test]
    fn switched_off_items_are_left_out() {
        let c = cells(&status(), &cfg(&[("show_energy", "no"), ("show_travel", "no"), ("show_happy", "yes")]), 0);
        assert_eq!(c.iter().map(|c| c.caption).collect::<Vec<_>>(), ["Nerve", "Happy", "Drug", "Booster"]);
    }
}
