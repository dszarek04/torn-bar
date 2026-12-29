# Security

## Your API key

- The key is stored in plain text in `%LOCALAPPDATA%\WinRust\torn-bar\settings.ini`, readable by your Windows user.
- It is sent only to `api.torn.com`, over HTTPS. It is never logged.
- Use the key the widget's Customize window generates: it can read only your basic profile, bars, cooldowns and travel. Do not give the widget a full access key.
- If a key leaks, delete it in Torn under Settings > API Keys.

## Updates

- With **Update automatically** on (the default), the widget asks `api.github.com` for this repository's latest release when it starts and installs a newer `torn-bar.exe` from it. No key or setting is sent.
- The file is taken only from this repository's releases, over HTTPS, and must match the SHA-256 GitHub publishes for it. The program is not digitally signed.
- Releases are built by GitHub Actions from a tag, never uploaded by hand.

## Reporting a problem

Please do not open a public issue for a security problem. Use **Report a vulnerability** on the repository's Security tab (a private report to the maintainer).
