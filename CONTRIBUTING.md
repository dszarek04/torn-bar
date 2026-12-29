# Contributing to Torn Bar

Thanks for helping. Bug reports and ideas go to [Issues](https://github.com/dszarek04/torn-bar/issues); code comes in as a pull request.

## How changes get in

- `main` is protected: nobody pushes to it directly. Fork the repository, make a branch, open a pull request.
- Every pull request runs **CI** on Windows: the linter (warnings are errors), the tests and a release build. It must be green before the pull request can be merged.
- A maintainer reviews and merges. Releases are made by the maintainer by pushing a `v*` tag; the zip and the `torn-bar.exe` that open widgets update themselves to are built by GitHub, never uploaded by hand.

## Build and try it

You need [Rust](https://rustup.rs) with the Visual Studio C++ build tools, and [WinRust](https://github.com/HuhDept/WinRust) with its taskbar running.

```powershell
cargo clippy --all-targets -- -D warnings
cargo test
cargo run            # shows the widget on the bar; settings.ini is made next to the exe in target\debug
target\debug\torn-bar.exe --close
cargo test shots -- --ignored   # draws the Customize window into .bmp files, without a bar (see the test in app.rs)
```

`install.ps1` in a clone builds from source and installs for real.

## The code

| File | What |
|---|---|
| `src/torn.rs` | the one request to the Torn API and its answer as numbers; fetching a text or a file |
| `src/update.rs` | finding a newer release on GitHub and swapping it in |
| `src/view.rs` | what is shown for a status: texts, colours, lines (no Windows calls, all tested) |
| `src/settings.rs` | `settings.ini` and the settings as the widget uses them |
| `src/theme.rs` | the WinRust bar's colours, font and corners |
| `src/icons.rs` | downloading Torn's pictures and picking the icon for a cooldown |
| `src/widget.rs` | one widget on one bar: layout, drawing, dragging |
| `src/menu.rs` | the right-click menu |
| `src/customize.rs` | the Customize window: the preview, the settings of what is selected, its mouse and keys |
| `src/bars.rs` | finding the bars, full screen programs |
| `src/gfx.rs` | Direct2D drawing into a layered window |
| `src/app.rs` | the windows, the tick, the worker threads, what each menu row and each control of the Customize window does |

## Rules

- Logic that needs no Windows call goes into a function with a test (see `view.rs`, `settings.rs`).
- A new setting gets: a line in `settings.rs`, a row in `customize.rs`, a line in the README table.
- The widget asks Torn for as little as it shows. A new reading that needs another API selection must also be added to the key link in `torn.rs` and named in the README.
- **Torn's artwork is never committed.** The widget downloads it from torn.com at run time (`icons.rs`).
- **No keys.** Never commit, log or print an API key; `errors.log` holds only where an error happened.
- No new dependency without a reason in the pull request.
