<h1 align="center">Torn Bar</h1>

<p align="center">Your <a href="https://www.torn.com">Torn City</a> status, inside the <a href="https://github.com/HuhDept/WinRust">WinRust</a> taskbar.</p>

<p align="center"><img src="docs/style-bar.png" alt="The widget on the taskbar: energy, nerve, drug and booster cooldowns, each with a coloured line"></p>

> [!IMPORTANT]
> This is a mod for WinRust, not a standalone app. **[WinRust](https://github.com/HuhDept/WinRust) must be installed.**
> Torn Bar is a fan project. It is not made, endorsed or supported by Torn.

## Features

- Energy, nerve, happy and life, with a line that shows how full each bar is.
- Drug, booster and medical cooldowns, counting down every second. The booster shows its limit too: `13h20m/24h`.
- Your flight while you travel: destination, time left and how far along you are.
- Green, yellow and red at a glance. A full energy bar can be green (good) or red (wasting), your choice.
- Torn's own status icons, the same ones the game shows for each cooldown.
- Matches your WinRust style, colours and font, or uses a Glass look.
- Compact mode: just a row of coloured dots that opens under the mouse.
- Click to open Torn. Drag it anywhere along the bar, or let it sit next to the View Bar Spotify widget. Works on every monitor's bar.
- Every setting is in the right-click menu. No config file to learn.
- Updates itself: on its start it looks for a newer release and installs it.

| Match the bar | Glass | Compact |
|:---:|:---:|:---:|
| <img src="docs/style-bar.png" width="300" alt="Widget in the bar's own style"> | <img src="docs/style-glass.png" width="300" alt="Widget in the Glass style"> | <img src="docs/style-compact.png" width="110" alt="Widget in compact mode"> |

## Requirements

- [WinRust](https://github.com/HuhDept/WinRust) with **topbar** and **rust-search**.
- Windows 11 x64. Windows 10 (version 2004 or later) should work but is untested.
- A Torn account.

## Install

1. Install WinRust.
2. Download `Torn-Bar.zip` from [Releases](https://github.com/dszarek04/torn-bar/releases) and extract it.
3. Open PowerShell in the extracted folder and run:

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

Do not run it as administrator. The program is not digitally signed, so Windows may show a warning.

WinRust starts the widget every time you sign in. From version 1.2.0 it [updates itself](#updates); an older one is updated by downloading the latest version and running the script again. Your settings and key are kept. To remove everything, run `install.ps1 -Uninstall`.

<details>
<summary>Build it yourself</summary>

Clone this repository and run the same `install.ps1`. Without the ready `app` folder it builds from `src`, which needs [Rust](https://rustup.rs) with the Visual Studio C++ build tools. `cargo test` runs the tests and `pack.ps1` makes the release zip.

</details>

## Your API key

The widget needs a Torn API key to read your status.

1. Right-click the widget and choose **Generate a key on torn.com…**. Torn opens with a custom key already filled in, named "Torn Bar", that can read only your **bars, cooldowns and travel**. Press **Create** there.
2. Copy the new key.
3. Right-click the widget again and choose **Paste key from clipboard**.

The key is saved on your PC only, in `%LOCALAPPDATA%\WinRust\torn-bar\settings.ini`, and is sent only to `api.torn.com`. **Forget key** in the menu removes it. See [SECURITY.md](SECURITY.md).

## Usage

| Action | Result |
|---|---|
| Click | Open Torn |
| Drag | Move the widget along the bar |
| Hover (compact mode) | Open the widget |
| Right-click | Settings |

<p align="center"><img src="docs/menu.png" width="264" alt="The right-click menu with every setting"></p>

In the search card (Alt+Space) the widget adds: `Torn Bar: open`, `Torn Bar: close`, `Torn Bar: Glass style`, `Torn Bar: bar style`.

## Settings

Everything is in the right-click menu. The same settings live in `%LOCALAPPDATA%\WinRust\torn-bar\settings.ini`, one `name=value` per line; the widget notices a change within a second.

| Menu | `settings.ini` | Values |
|---|---|---|
| Show: Energy, Nerve, Happy, Life, Drug, Booster, Medical, Travel | `show_energy`, `show_nerve`, … | `yes` / `no` |
| Style | `style` | `bar` (match the bar), `glass` |
| Compact | `compact` | `yes` / `no` |
| Captions | `captions` | `yes` / `no` |
| Torn's icons | `icons` | `yes` / `no` |
| Torn's logo | `logo` | `yes` / `no`: the logo in front of the readings |
| Green, yellow and red | `colors` | `yes` / `no` (off: everything in the bar's accent colour) |
| Full energy and nerve | `full` | `green` (full is good), `red` (full wastes what you would regain) |
| Refresh every | `refresh` | seconds, 10 to 3600 (menu: 15, 30, 60, 120) |
| Show on | `monitors` | `all`, `main`, `others` |
| Sit next to View Bar Spotify | `follow` | `yes` / `no`: stay left of the [View Bar Spotify](https://github.com/jefimdev/view-bar-spotify) widget and move into its place when it hides. Dragging switches it off |
| Back to the middle of the bar | `position`, `position2`, … | set by dragging |
| Update automatically | `update` | `yes` / `no` |
| not in the menu | `booster_max` | the longest your booster cooldown can get, in hours (`24` unless set) |
| not in the menu | `click_url` | the page a click opens, for example `https://www.torn.com/gym.php` |

**What the colours mean**

- Bars: green from two thirds full, yellow from one third, red below. With "full is red": red when full, yellow from three quarters, green below.
- Cooldowns: green when ready; while running, the colour of the arrow on Torn's own icon for it, in five steps from green (nearly over) through yellow and orange to red (longest). The medical cooldown has a line in that colour; drug and booster have none, since a drug's time is partly chance and boosters add up.

## Torn's icons

The icons are Torn's artwork and are **not part of this repository or the download**. On its first start the widget fetches Torn's site icon and its status icon sheet from torn.com, as your browser does, and keeps them in `%LOCALAPPDATA%\WinRust\torn-bar\icons`. Switch **Torn's icons** off in the menu to use none.

## Updates

When it starts, the widget asks GitHub for the latest [release](https://github.com/dszarek04/torn-bar/releases). If that is newer, it downloads the new `torn-bar.exe`, checks it against the SHA-256 GitHub publishes for the file, swaps it in and restarts: the widget blinks once. Settings, key and icons stay. Anything that goes wrong leaves the version you have, with a line in `errors.log`.

Switch **Update automatically** off in the menu to stay on a version. The menu shows which one you have.

## How often it asks Torn

One request per refresh (every 30 seconds by default), for bars, cooldowns and travel together. Torn allows 100 requests a minute per player. Between two answers the cooldowns and the flight count down on their own.

## Contributing

Ideas and bug reports are welcome in [Issues](https://github.com/dszarek04/torn-bar/issues). For code, see [CONTRIBUTING.md](CONTRIBUTING.md): changes come in as pull requests and must pass the checks.

## Credits

- [WinRust](https://github.com/HuhDept/WinRust) by HuhDept: the taskbar this lives in, and the colour palettes in `src/theme.rs`.
- [View Bar Spotify](https://github.com/jefimdev/view-bar-spotify) by jefimdev: the idea of a widget that sits on the WinRust bar as its own program.
- Torn and its artwork belong to Torn Ltd.

Licence: [MIT](LICENSE).
