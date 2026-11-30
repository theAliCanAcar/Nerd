# Changelog

## 0.1.0

- Local PTY terminal with tabs, splits, scrollback search, clipboard, paste confirmation, and a command palette.
- File search by name, with an opt-in `/ai` natural-language mode that shows the query and asks before sending it to the configured AI provider.
- Ask AI is off until enabled. Every suggested command waits for explicit approval, and pasted provider keys are stored in the system keychain rather than the settings file.
- Release scripts for macOS, Windows, and Linux live in `Deploy/`.
