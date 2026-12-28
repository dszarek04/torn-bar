//! Keeps the widget up to date: on its start it asks GitHub for the latest release, and when that is newer it downloads
//! the new program, checks it against the SHA-256 GitHub gives for it, puts it in place of this one and starts it.
use crate::{log, torn};
use serde_json::Value;
use std::{fs, path::Path};
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

const LATEST: &str = "https://api.github.com/repos/dszarek04/torn-bar/releases/latest";
/// Only a file of this project's own releases is ever downloaded.
const FROM: &str = "https://github.com/dszarek04/torn-bar/releases/download/";
const PROGRAM: &str = "torn-bar.exe";

#[derive(PartialEq, Debug)]
pub struct Release { pub version: String, url: String, sha256: String }

/// "v1.2.3" or "1.2.3" as numbers that compare.
fn number(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let n = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(n)
}

/// The release GitHub's answer names, when it is newer than version `mine` and holds the program with its SHA-256.
pub fn newer(answer: &str, mine: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(answer).ok()?;
    let tag = v["tag_name"].as_str()?;
    if number(tag)? <= number(mine)? { return None }
    let file = v["assets"].as_array()?.iter().find(|a| a["name"] == PROGRAM)?;
    let url = file["browser_download_url"].as_str().filter(|u| u.starts_with(FROM))?;
    let sha256 = file["digest"].as_str()?.strip_prefix("sha256:").filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    Some(Release { version: tag.trim_start_matches('v').to_string(), url: url.to_string(), sha256: sha256.to_lowercase() })
}

/// The SHA-256 of a file, as GitHub writes it.
fn sha256(path: &Path) -> Option<String> {
    let (data, mut hash) = (fs::read(path).ok()?, [0u8; 32]);
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &data, &mut hash) }.ok().ok()?;
    Some(hash.iter().map(|b| format!("{b:02x}")).collect())
}

/// Looks for a newer version and installs it. Blocks: call it on a worker thread. True when the new program is in
/// place and starting; this one then has to leave. Anything that goes wrong leaves this version as it is.
pub fn run() -> bool {
    // never a program that was just built here
    if cfg!(debug_assertions) { return false }
    let Ok(exe) = std::env::current_exe() else { return false };
    let (new, old) = (exe.with_extension("exe.new"), exe.with_extension("exe.old"));
    // what the last update left behind
    let _ = (fs::remove_file(&new), fs::remove_file(&old));
    let Some(release) = torn::get(LATEST).ok().and_then(|answer| newer(&answer, env!("CARGO_PKG_VERSION"))) else { return false };
    let fail = |why: &str| { let _ = fs::remove_file(&new); log(&format!("update to {}: {why}", release.version)); false };
    if !torn::save(&release.url, &new) { return fail("no download") }
    if sha256(&new).as_deref() != Some(&release.sha256) { return fail("the download is not the released file") }
    // Windows lets a running program be renamed, not overwritten: this one steps aside for the new one
    if fs::rename(&exe, &old).is_err() { return fail("cannot move the old program") }
    if fs::rename(&new, &exe).is_err() { let _ = fs::rename(&old, &exe); return fail("cannot place the new program") }
    if std::process::Command::new(&exe).arg("--updated").spawn().is_err() {
        let _ = fs::rename(&exe, &new).and_then(|_| fs::rename(&old, &exe));
        return fail("the new program does not start");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, file: &str, digest: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","assets":[{{"name":"Torn-Bar.zip","digest":"sha256:{0}","browser_download_url":"{FROM}{tag}/Torn-Bar.zip"}},
            {{"name":"{file}","digest":"{digest}","browser_download_url":"{FROM}{tag}/{file}"}}]}}"#, "0".repeat(64))
    }

    #[test]
    fn only_a_newer_release_with_the_program_counts() {
        let sha = format!("sha256:{}", "AB".repeat(32));
        let r = newer(&answer("v1.10.0", PROGRAM, &sha), "1.9.3").unwrap();
        assert_eq!(r, Release { version: "1.10.0".into(), url: format!("{FROM}v1.10.0/torn-bar.exe"), sha256: "ab".repeat(32) });
        assert_eq!(newer(&answer("v1.2.0", PROGRAM, &sha), "1.2.0"), None, "the same version");
        assert_eq!(newer(&answer("v1.1.9", PROGRAM, &sha), "1.2.0"), None, "an older one");
        assert_eq!(newer(&answer("v2.0.0", "other.exe", &sha), "1.2.0"), None, "a release without the program");
        assert_eq!(newer(&answer("v2.0.0", PROGRAM, "sha256:abc"), "1.2.0"), None, "nothing to check the download against");
        assert_eq!(newer(&answer("nightly", PROGRAM, &sha), "1.2.0"), None);
        assert_eq!(newer(r#"{"message":"rate limit"}"#, "1.2.0"), None);
        let elsewhere = answer("v2.0.0", PROGRAM, &sha).replace("https://github.com/dszarek04/torn-bar/releases/download/v2.0.0/torn-bar.exe", "https://example.com/torn-bar.exe");
        assert_eq!(newer(&elsewhere, "1.2.0"), None, "only from this project's releases");
    }

    #[test]
    fn versions_and_hashes() {
        assert_eq!((number("v1.2.3"), number("10.0.1"), number("1.2"), number("1.2.3.4"), number("1.x.3")), (Some((1, 2, 3)), Some((10, 0, 1)), None, None, None));
        let file = std::env::temp_dir().join(format!("torn-bar-test-{}.txt", std::process::id()));
        fs::write(&file, "abc").unwrap();
        let hash = sha256(&file);
        let _ = fs::remove_file(&file);
        assert_eq!(hash.as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }
}
