//! The Torn API: one request for bars, cooldowns and travel, and its answer as plain numbers.
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Torn's key page with a custom key filled in that may read only what this widget shows.
pub const KEY_PAGE: &str = "https://www.torn.com/preferences.php#tab=api?step=addNewKey&title=Torn%20Bar&user=basic,bars,cooldowns,travel";
pub const HOME: &str = "https://www.torn.com/";

/// A bar. `full`: the seconds until it is full, from the moment of the answer.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bar { pub now: i64, pub max: i64, pub full: i64 }

#[derive(Clone, PartialEq, Debug)]
pub struct Travel { pub to: String, pub left: i64, pub total: i64 }

/// What one answer says. Cooldowns, the stays in hospital and jail and `Travel::left` are seconds from the moment of
/// the answer.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Status { pub energy: Bar, pub nerve: Bar, pub happy: Bar, pub life: Bar, pub drug: i64, pub booster: i64, pub medical: i64, pub travel: Option<Travel>, pub hospital: i64, pub jail: i64 }

/// A Torn API key is 16 letters and digits.
pub fn valid_key(key: &str) -> bool {
    key.len() == 16 && key.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A key made before version 1.3 may not read the basic profile, which says how long the stay in hospital or jail
/// lasts. Torn then refuses the whole request: from there on the widget asks without it, until the key changes.
pub static NARROW: AtomicBool = AtomicBool::new(false);

fn url(key: &str, basic: bool) -> String {
    format!("https://api.torn.com/user/?selections={}bars,cooldowns,travel&comment=TornBar&key={key}", if basic { "basic," } else { "" })
}

/// True when Torn's answer says that the key may not read all that was asked for.
fn refused(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|v| v["error"]["code"] == 16)
}

/// The answer's text as a `Status`, or the short reason Torn gave. Reads both shapes of the answer (v1 and v2).
/// `now`: the time as Unix seconds, to tell how long a stay that ends at a given time still lasts.
pub fn parse(text: &str, now: i64) -> Result<Status, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "Bad answer".to_string())?;
    if let Some(e) = v.get("error") {
        return Err(e.get("error").and_then(Value::as_str).unwrap_or("API error").chars().take(28).collect());
    }
    let bars = v.get("bars").unwrap_or(&v);
    let bar = |name: &str| {
        let b = &bars[name];
        Bar { now: b["current"].as_i64().unwrap_or(0), max: b["maximum"].as_i64().unwrap_or(0), full: b["fulltime"].as_i64().or(b["full_time"].as_i64()).unwrap_or(0).max(0) }
    };
    let cool = |name: &str| v["cooldowns"][name].as_i64().unwrap_or(0).max(0);
    let t = &v["travel"];
    let left = t["time_left"].as_i64().unwrap_or(0);
    let travel = (left > 0).then(|| Travel {
        to: t["destination"].as_str().unwrap_or("").to_string(),
        left,
        total: (t["timestamp"].as_i64().unwrap_or(0) - t["departed"].as_i64().unwrap_or(0)).max(left),
    });
    let stay = |state: &str| if v["status"]["state"] == state { (v["status"]["until"].as_i64().unwrap_or(0) - v["timestamp"].as_i64().unwrap_or(now)).max(0) } else { 0 };
    Ok(Status { energy: bar("energy"), nerve: bar("nerve"), happy: bar("happy"), life: bar("life"), drug: cool("drug"), booster: cool("booster"), medical: cool("medical"), travel, hospital: stay("Hospital"), jail: stay("Jail") })
}

/// The text at an address, never from or into a cache. Blocks: call it on a worker thread.
pub fn get(url: &str) -> windows::core::Result<String> {
    use windows::{Foundation::Uri, Web::Http::{Filters::*, HttpClient}, core::HSTRING};
    let filter = HttpBaseProtocolFilter::new()?;
    let cache = filter.CacheControl()?;
    cache.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
    cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
    let client = HttpClient::Create(&filter)?;
    // GitHub answers only a program that says its name
    client.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(&HSTRING::from(concat!("TornBar/", env!("CARGO_PKG_VERSION"))))?;
    Ok(client.GetStringAsync(&Uri::CreateUri(&HSTRING::from(url))?)?.join()?.to_string_lossy())
}

/// Downloads a file. Blocks. True when it arrived whole, as far as Windows can tell.
pub fn save(url: &str, to: &std::path::Path) -> bool {
    use windows::{Win32::System::Com::Urlmon::URLDownloadToFileW, core::HSTRING};
    unsafe { URLDownloadToFileW(None, &HSTRING::from(url), &HSTRING::from(to.as_os_str()), 0, None) }.is_ok()
}

/// Asks Torn. Blocks: call it on a worker thread. The key goes only to api.torn.com, over HTTPS, and is never cached.
pub fn fetch(key: &str) -> Result<Status, String> {
    let ask = |basic: bool| get(&url(key, basic)).map_err(|_| "Offline".to_string());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut text = ask(!NARROW.load(Relaxed))?;
    if !NARROW.load(Relaxed) && refused(&text) {
        NARROW.store(true, Relaxed);
        text = ask(false)?;
    }
    parse(&text, now)
}

/// 5025 -> "1:23:45", 754 -> "12:34", 42 -> "0:42".
pub fn clock(s: i64) -> String {
    let s = s.max(0);
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// 5025 -> "1h23m", 754 -> "12m", 42 -> "42s".
pub fn dur(s: i64) -> String {
    match s {
        3600.. => format!("{}h{:02}m", s / 3600, s % 3600 / 60),
        60.. => format!("{}m", s / 60),
        _ => format!("{}s", s.max(0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_shapes_of_the_answer() {
        let v1 = r#"{"energy":{"current":120,"maximum":150,"fulltime":1800},"nerve":{"current":25,"maximum":60},"happy":{"current":4000,"maximum":5000},"life":{"current":900,"maximum":1000},
            "cooldowns":{"drug":5025,"medical":0,"booster":86399},"travel":{"destination":"Mexico","timestamp":2000,"departed":440,"time_left":754}}"#;
        let s = parse(v1, 0).unwrap();
        assert_eq!((s.energy, s.nerve), (Bar { now: 120, max: 150, full: 1800 }, Bar { now: 25, max: 60, full: 0 }));
        assert_eq!((s.happy.now, s.life.max, s.drug, s.booster, s.medical), (4000, 1000, 5025, 86399, 0));
        assert_eq!(s.travel, Some(Travel { to: "Mexico".into(), left: 754, total: 1560 }));
        let v2 = r#"{"bars":{"energy":{"current":10,"maximum":100,"full_time":5400},"nerve":{"current":5,"maximum":10}},"cooldowns":{"drug":0},"travel":{"destination":"Torn","time_left":0}}"#;
        let s = parse(v2, 0).unwrap();
        assert_eq!((s.energy.now, s.energy.full, s.nerve.max, s.drug, s.travel), (10, 5400, 10, 0, None));
    }

    #[test]
    fn an_error_is_its_short_text() {
        assert_eq!(parse(r#"{"error":{"code":2,"error":"Incorrect key"}}"#, 0), Err("Incorrect key".into()));
        assert_eq!(parse("<html>", 0), Err("Bad answer".into()));
        assert!(refused(r#"{"error":{"code":16,"error":"Access level of this key is not high enough"}}"#));
        assert!(!refused(r#"{"error":{"code":2,"error":"Incorrect key"}}"#) && !refused("<html>") && !refused(r#"{"energy":{}}"#));
    }

    #[test]
    fn a_stay_in_hospital_or_jail_lasts_until_its_end() {
        let s = parse(r#"{"status":{"description":"In hospital for 1 hrs 2 mins","state":"Hospital","until":5000},"energy":{"current":1,"maximum":2}}"#, 1280).unwrap();
        assert_eq!((s.hospital, s.jail, s.energy.now), (3720, 0, 1));
        let s = parse(r#"{"timestamp":4000,"status":{"state":"Jail","until":5000}}"#, 1280).unwrap();
        assert_eq!((s.hospital, s.jail), (0, 1000), "Torn's own clock wins");
        let s = parse(r#"{"status":{"state":"Okay","until":0}}"#, 1280).unwrap();
        assert_eq!((s.hospital, s.jail), (0, 0));
        assert_eq!(parse(r#"{"status":{"state":"Hospital","until":100}}"#, 1280).unwrap().hospital, 0, "over already");
        assert!(url("K", true).contains("selections=basic,bars,cooldowns,travel&") && url("K", false).contains("selections=bars,cooldowns,travel&"));
    }

    #[test]
    fn keys_and_durations() {
        assert!(valid_key("AbCd1234EfGh5678"));
        assert!(!valid_key("AbCd1234EfGh567") && !valid_key("AbCd1234EfGh567!") && !valid_key("AbCd1234EfGh5678&x=1"));
        assert_eq!((dur(5025), dur(3600), dur(754), dur(60), dur(42), dur(-3)), ("1h23m".into(), "1h00m".into(), "12m".into(), "1m".into(), "42s".into(), "0s".into()));
        assert_eq!((clock(5025), clock(754), clock(42), clock(-3)), ("1:23:45".into(), "12:34".into(), "0:42".into(), "0:00".into()));
    }
}
