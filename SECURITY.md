# Security

## Your API key

- The key is stored in plain text in `%LOCALAPPDATA%\WinRust\torn-bar\settings.ini`, readable by your Windows user.
- It is sent only to `api.torn.com`, over HTTPS. It is never logged.
- Use the key the widget's menu generates: it can read only your bars, cooldowns and travel. Do not give the widget a full access key.
- If a key leaks, delete it in Torn under Settings > API Keys.

## Reporting a problem

Please do not open a public issue for a security problem. Use **Report a vulnerability** on the repository's Security tab (a private report to the maintainer).
