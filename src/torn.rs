//! The Torn API: one request for bars, cooldowns and travel, and its answer as plain numbers.
use serde_json::Value;

/// Torn's key page with a custom key filled in that may read only what this widget shows.
pub const KEY_PAGE: &str = "https://www.torn.com/preferences.php#tab=api?step=addNewKey&title=Torn%20Bar&user=bars,cooldowns,travel";
pub const HOME: &str = "https://www.torn.com/";

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bar { pub now: i64, pub max: i64 }

#[derive(Clone, PartialEq, Debug)]
pub struct Travel { pub to: String, pub left: i64, pub total: i64 }

/// What one answer says. Cooldowns and `Travel::left` are seconds from the moment of the answer.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Status { pub energy: Bar, pub nerve: Bar, pub happy: Bar, pub life: Bar, pub drug: i64, pub booster: i64, pub medical: i64, pub travel: Option<Travel> }

/// A Torn API key is 16 letters and digits.
pub fn valid_key(key: &str) -> bool {
    key.len() == 16 && key.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn url(key: &str) -> String {
    format!("https://api.torn.com/user/?selections=bars,cooldowns,travel&comment=TornBar&key={key}")
}

/// The answer's text as a `Status`, or the short reason Torn gave. Reads both shapes of the answer (v1 and v2).
pub fn parse(text: &str) -> Result<Status, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "Bad answer".to_string())?;
    if let Some(e) = v.get("error") {
        return Err(e.get("error").and_then(Value::as_str).unwrap_or("API error").chars().take(28).collect());
    }
    let bars = v.get("bars").unwrap_or(&v);
    let bar = |name: &str| {
        let b = &bars[name];
        Bar { now: b["current"].as_i64().unwrap_or(0), max: b["maximum"].as_i64().unwrap_or(0) }
    };
    let cool = |name: &str| v["cooldowns"][name].as_i64().unwrap_or(0).max(0);
    let t = &v["travel"];
    let left = t["time_left"].as_i64().unwrap_or(0);
    let travel = (left > 0).then(|| Travel {
        to: t["destination"].as_str().unwrap_or("").to_string(),
        left,
        total: (t["timestamp"].as_i64().unwrap_or(0) - t["departed"].as_i64().unwrap_or(0)).max(left),
    });
    Ok(Status { energy: bar("energy"), nerve: bar("nerve"), happy: bar("happy"), life: bar("life"), drug: cool("drug"), booster: cool("booster"), medical: cool("medical"), travel })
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
    parse(&get(&url(key)).map_err(|_| "Offline".to_string())?)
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
        let v1 = r#"{"energy":{"current":120,"maximum":150},"nerve":{"current":25,"maximum":60},"happy":{"current":4000,"maximum":5000},"life":{"current":900,"maximum":1000},
            "cooldowns":{"drug":5025,"medical":0,"booster":86399},"travel":{"destination":"Mexico","timestamp":2000,"departed":440,"time_left":754}}"#;
        let s = parse(v1).unwrap();
        assert_eq!((s.energy, s.nerve), (Bar { now: 120, max: 150 }, Bar { now: 25, max: 60 }));
        assert_eq!((s.happy.now, s.life.max, s.drug, s.booster, s.medical), (4000, 1000, 5025, 86399, 0));
        assert_eq!(s.travel, Some(Travel { to: "Mexico".into(), left: 754, total: 1560 }));
        let v2 = r#"{"bars":{"energy":{"current":10,"maximum":100},"nerve":{"current":5,"maximum":10}},"cooldowns":{"drug":0},"travel":{"destination":"Torn","time_left":0}}"#;
        let s = parse(v2).unwrap();
        assert_eq!((s.energy.now, s.nerve.max, s.drug, s.travel), (10, 10, 0, None));
    }

    #[test]
    fn an_error_is_its_short_text() {
        assert_eq!(parse(r#"{"error":{"code":2,"error":"Incorrect key"}}"#), Err("Incorrect key".into()));
        assert_eq!(parse("<html>"), Err("Bad answer".into()));
    }

    #[test]
    fn keys_and_durations() {
        assert!(valid_key("AbCd1234EfGh5678"));
        assert!(!valid_key("AbCd1234EfGh567") && !valid_key("AbCd1234EfGh567!") && !valid_key("AbCd1234EfGh5678&x=1"));
        assert_eq!((dur(5025), dur(3600), dur(754), dur(60), dur(42), dur(-3)), ("1h23m".into(), "1h00m".into(), "12m".into(), "1m".into(), "42s".into(), "0s".into()));
    }
}
