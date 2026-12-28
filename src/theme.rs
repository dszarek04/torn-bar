//! The WinRust bar's colours, font and corners, read from the files the bar itself uses (%ProgramData%\WinRust).
//! The palettes are WinRust's own (github.com/HuhDept/WinRust, MIT / Apache-2.0).

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Theme { pub bg: Rgb, pub line: Rgb, pub hover: Rgb, pub accent: Rgb, pub text: Rgb, pub dim: Rgb, pub square: bool, pub fonts: Vec<String> }

/// Status colours, the same on every style.
pub const GOOD: Rgb = Rgb(48, 209, 88);
pub const WARN: Rgb = Rgb(255, 214, 10);
pub const BAD: Rgb = Rgb(255, 69, 58);
/// The colours of the arrow on Torn's cooldown icons, from nearly over to longest.
pub const STEPS: [Rgb; 5] = [Rgb(0x42, 0x8E, 0x52), Rgb(0xA5, 0xBD, 0x45), Rgb(0xC9, 0xC1, 0x3C), Rgb(0xD1, 0xA2, 0x38), Rgb(0xC9, 0x6F, 0x48)];

// bg, line, hover, accent, text, dim
const PALETTES: [(&str, [u32; 6]); 15] = [
    ("normal", [0x161618, 0x2E2E32, 0x242428, 0x0A84FF, 0xF5F5F7, 0x8E8E93]),
    ("terminal", [0x080B09, 0x1E3023, 0x101C14, 0x4ADE80, 0xCCE8D4, 0x62846C]),
    ("dock", [0x111219, 0x282A38, 0x1D1F2A, 0x7C86FF, 0xF0F1F6, 0x8A8EA0]),
    ("tiling", [0x101114, 0x26282E, 0x1B1D22, 0xF5B652, 0xE0E2E7, 0x787D8A]),
    ("road", [0xF7F5F0, 0xE2DCCF, 0xEEE9DE, 0xB08634, 0x1C1A16, 0x7C7568]),
    ("ruby", [0x1A070D, 0x481624, 0x2E0D18, 0xE83454, 0xFCEEF1, 0xB27E8B]),
    ("win98", [0xC0C0C0, 0x808080, 0xD4D0C8, 0x000080, 0x000000, 0x404040]),
    ("win7", [0x263E5C, 0x5C7A9E, 0x3A5A80, 0x70C8FF, 0xFFFFFF, 0xB8C9DE]),
    ("win7-dark", [0x12141A, 0x2E333F, 0x21252F, 0x589CFF, 0xF3F5F9, 0x969EAE]),
    ("win11-light", [0xF3F3F3, 0xE5E5E5, 0xEAEAEA, 0x0067C0, 0x1A1A1A, 0x616161]),
    ("win11-dark", [0x202020, 0x3B3B3B, 0x2A2A2A, 0x60CDFF, 0xFFFFFF, 0x9D9D9D]),
    ("oxid", [0x1E1E20, 0x3E3E42, 0x323236, 0x0A84FF, 0xF2F2F7, 0x98989E]),
    ("sakura", [0xFDF0F5, 0xF3CDDC, 0xF9E2EC, 0xD63379, 0x3A1828, 0x8E5C70]),
    ("lagoon", [0x061E22, 0x184A50, 0x0C3036, 0x2DD4BF, 0xE2FAF7, 0x80B0B2]),
    ("oxid-light", [0xECEEF2, 0xCCCED4, 0xE0E2E7, 0x007AFF, 0x1C1C1E, 0x62646C]),
];
const NAMES: [&str; 6] = ["bg", "line", "hover", "accent", "text", "dim"];

fn rgb(v: u32) -> Rgb { Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn read(file: &str) -> String {
    let dir = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    std::fs::read(format!("{dir}\\WinRust\\{file}")).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').trim().to_string()).unwrap_or_default()
}

pub fn load() -> Theme {
    let oxid_light = read("glass.txt").lines().any(|l| l.trim() == "appearance=0");
    build(&read("style.txt"), &read("colors.txt"), &read("corners.txt"), &read("ui-font.txt"), oxid_light)
}

/// The theme from the texts of the bar's files. Colours the user set win; the ones left out follow the background and
/// text, by the bar's own rule.
fn build(style: &str, colors: &str, corners: &str, font: &str, oxid_light: bool) -> Theme {
    let mut style = style.trim().to_lowercase();
    if style == "macos" { style = "oxid".into() }
    if style == "oxid" && oxid_light { style = "oxid-light".into() }
    let p = PALETTES.iter().find(|p| p.0 == style).unwrap_or(&PALETTES[0]);
    let (style, p) = (p.0, p.1.map(rgb));
    let mut own = [None; 6];
    for (k, v) in colors.split(['\n', ';']).filter_map(|s| s.split_once('=')) {
        if let (Some(i), 6, Ok(c)) = (NAMES.iter().position(|n| *n == k.trim()), v.trim().len(), u32::from_str_radix(v.trim(), 16)) { own[i] = Some(rgb(c)) }
    }
    let (bg, text) = (own[0].unwrap_or(p[0]), own[4].unwrap_or(p[4]));
    let derive = own[0].is_some() || own[4].is_some();
    let pick = |i: usize, t: f32| own[i].unwrap_or(if derive { mix(bg, text, t) } else { p[i] });
    let square = style == "win98" || match corners { "round" => false, "square" => true, _ => style == "terminal" };
    let mut fonts: Vec<String> = match style {
        "terminal" => vec!["Consolas".into()],
        "win98" => vec!["Tahoma".into()],
        _ => font.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).chain(["Segoe UI Variable Text".to_string()]).collect(),
    };
    fonts.push("Segoe UI".into());
    Theme { bg, line: pick(1, 0.12), hover: pick(2, 0.07), accent: own[3].unwrap_or(p[3]), text, dim: pick(5, 0.55), square, fonts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_gives_its_palette_and_font() {
        let t = build("normal", "", "", "", false);
        assert_eq!((t.bg, t.accent, t.text, t.square), (Rgb(0x16, 0x16, 0x18), Rgb(0x0A, 0x84, 0xFF), Rgb(0xF5, 0xF5, 0xF7), false));
        assert_eq!(t.fonts, ["Segoe UI Variable Text", "Segoe UI"]);
        let t = build("Terminal\r\n", "", "", "Inter", false);
        assert!(t.square && t.fonts == ["Consolas", "Segoe UI"]);
        assert_eq!(build("nonsense", "", "", "", false).bg, Rgb(0x16, 0x16, 0x18), "an unknown style is the normal one");
        assert_eq!(build("macos", "", "", "", true).bg, Rgb(0xEC, 0xEE, 0xF2));
    }

    #[test]
    fn own_colours_win_and_the_rest_follow_them() {
        let t = build("normal", "bg=000000;text=FFFFFF\naccent=FF0000", "square", "Inter, Arial", false);
        assert_eq!((t.bg, t.text, t.accent), (Rgb(0, 0, 0), Rgb(255, 255, 255), Rgb(255, 0, 0)));
        assert_eq!(t.line, mix(Rgb(0, 0, 0), Rgb(255, 255, 255), 0.12));
        assert!(t.square && t.fonts == ["Inter", "Arial", "Segoe UI Variable Text", "Segoe UI"]);
    }
}
