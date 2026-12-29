//! Torn's own pictures: its site icon and its sheet of status icons (the ones under your name in the game).
//! They are not part of this program: on its first start it downloads them from torn.com into the "icons" folder next
//! to it, as a browser would, and reads them from there afterwards.
use crate::{gfx::Gfx, settings};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

const LOGO: (&str, &str) = ("logo.ico", "https://www.torn.com/favicon.ico");
const SHEET: (&str, &str) = ("status.svg", "https://www.torn.com/images/v2/svg_icons/sprites/user_status_icons_sprite.svg");

/// Torn's numbers of the status icons "Traveling", "Hospital" and "Jail".
pub const TRAVEL: u32 = 71;
pub const HOSPITAL: u32 = 15;
pub const JAIL: u32 = 16;

/// Torn's status icon for a cooldown with `left` seconds to go: the game has five of each, by how long is left.
pub fn booster(left: i64) -> u32 { 39 + step(left, [6 * 3600, 12 * 3600, 18 * 3600, 24 * 3600]) }
pub fn medical(left: i64) -> u32 { 44 + step(left, [90 * 60, 180 * 60, 270 * 60, 360 * 60]) }
pub fn drug(left: i64) -> u32 { 49 + step(left, [10 * 60, 3600, 2 * 3600, 5 * 3600]) }

fn step(left: i64, ends: [i64; 4]) -> u32 { ends.iter().filter(|e| left >= **e).count() as u32 }

/// Every icon the widget may draw.
fn wanted() -> Vec<u32> { (39..=53).chain([TRAVEL, HOSPITAL, JAIL]).collect() }

fn folder() -> std::path::PathBuf { settings::dir().join("icons") }

/// Downloads the pictures that are not there yet. Blocks: call it on a worker thread. True when one arrived.
pub fn download_missing() -> bool {
    let _ = std::fs::create_dir_all(folder());
    let mut got = false;
    for (file, url) in [LOGO, SHEET] {
        let path = folder().join(file);
        if path.is_file() { continue }
        let part = folder().join(format!("{file}.part"));
        let ok = crate::torn::save(url, &part);
        // a half written or empty file must not stay as the picture
        if ok && std::fs::metadata(&part).is_ok_and(|m| m.len() > 100) && std::fs::rename(&part, &path).is_ok() { got = true } else { let _ = std::fs::remove_file(&part); }
    }
    got
}

#[derive(Default)]
pub struct Icons { logo: Option<ID2D1Bitmap>, status: Vec<(u32, ID2D1Bitmap)> }

impl Icons {
    pub fn load(g: &Gfx) -> Icons { Icons::load_from(g, &folder()) }
    pub fn load_from(g: &Gfx, folder: &std::path::Path) -> Icons {
        Icons { logo: g.picture(&folder.join(LOGO.0)), status: g.sheet_icons(&folder.join(SHEET.0), &wanted()) }
    }
    pub fn logo(&self) -> Option<&ID2D1Bitmap> { self.logo.as_ref() }
    pub fn status(&self, number: u32) -> Option<&ID2D1Bitmap> { self.status.iter().find(|p| p.0 == number).map(|p| &p.1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cooldown_gets_the_icon_torn_shows_for_it() {
        assert_eq!((booster(0), booster(6 * 3600 - 1), booster(6 * 3600), booster(30 * 3600)), (39, 39, 40, 43));
        assert_eq!((medical(60), medical(90 * 60), medical(400 * 60)), (44, 45, 48));
        assert_eq!((drug(0), drug(599), drug(600), drug(3600), drug(2 * 3600), drug(5 * 3600)), (49, 49, 50, 51, 52, 53));
        assert!(wanted().contains(&TRAVEL) && wanted().contains(&HOSPITAL) && wanted().len() == 18);
    }
}
