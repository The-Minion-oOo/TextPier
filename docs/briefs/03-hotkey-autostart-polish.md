# Brief 3: Hotkey, start at login and polish

| | |
| --- | --- |
| Roadmap step | 3 (see [ROADMAP.md](../ROADMAP.md)) |
| Depends on | [Brief 2](02-tray-badge-notifications.md) is Done |
| Issue | [#4](https://github.com/The-Minion-oOo/TextPier/issues/4) |
| Status | Ready |
| Implementer | Codex |
| Reviewer | Maintainer (Claude) |

## Prompt

Paste everything below this line into the Codex app as the first message.

---

You are working in the TextPier repository (current directory). First read AGENTS.md completely and follow it strictly. Then read docs/ROADMAP.md, docs/ARCHITECTURE.md and the existing `src-tauri/src/` modules so you extend what steps 1 and 2 built instead of duplicating it. If anything in this brief conflicts with AGENTS.md, AGENTS.md wins: stop and say so.

Task: Roadmap step 3. Make TextPier feel like a finished desktop app: a global hotkey, start at login, remembered window placement, theme-aware chrome, an About dialog, a final icon and a few useful tray items. No new remote permissions: the bridge from step 2 must stay exactly two commands.

## 1. Global hotkey
- Use `tauri-plugin-global-shortcut` (Rust side only; give the webview no JS permission). `Ctrl+Alt+M` toggles the main window: show, unminimize and focus it if it is hidden or behind other windows, hide it if it is focused.
- If registration fails because another app owns the shortcut, log it, show one notification ("Ctrl+Alt+M is used by another app, so the TextPier shortcut is off.") and carry on. Never crash.
- Add `hotkey_enabled: bool` (default true) to `Settings` and a `Global shortcut (Ctrl+Alt+M)` check item in the tray that registers or unregisters the shortcut live.

## 2. Start at login
- Use `tauri-plugin-autostart` (Rust side only). It is **off by default**. The tray check item `Start at login` reads the real state from the plugin each time the menu opens (not a cached setting) and toggles it.
- When launched by autostart, pass `--minimized` and start hidden in the tray: no window flash, but the webview still loads so notifications work.

## 3. Window state and appearance
- Use `tauri-plugin-window-state` to remember size, position and maximized state. Don't restore visibility (the app controls it). If the saved position is off-screen (for example a monitor was unplugged), center the window on the primary monitor instead. Put that check in a pure, tested function.
- Follow the Windows light/dark setting for the title bar (`theme: None`). Set the window background color to match the current theme so there is no white flash before the page paints, and update it when the system theme changes.
- Keep the Windows defaults for WebView2 zoom (Ctrl +/−/0) and spellcheck.

## 4. Tray menu (final layout)
```
Open TextPier
Reload
──────────
Show message previews   ✓
Global shortcut (Ctrl+Alt+M)   ✓
Start at login
──────────
About TextPier
Quit TextPier
```
`Reload` reloads the Messages page (useful when it gets stuck) and keeps the session.

## 5. About dialog
- A native message dialog from Rust (`tauri-plugin-dialog`, no webview permission). Show `TextPier <version>`, one line describing it as an unofficial desktop app for Google Messages for Web, the disclaimer "Not affiliated with or endorsed by Google.", the license (MIT), and buttons `Project page` (opens `https://github.com/The-Minion-oOo/TextPier` through the opener) and `Close`.
- Read the version from the package info at runtime; never hard-code it.

## 6. Final icon
- Replace the placeholder with a polished original icon: a speech bubble resting on a pier. Keep it flat and readable at 16 px, with no resemblance to Google's Messages icon, colors or shapes. Keep the editable source as `assets/icon.svg` and regenerate the set with `cargo tauri icon assets/icon.svg`.
- Add `assets/tray-icon.svg` if a simpler shape reads better at tray size, and use it for the tray.

## 7. Docs
Update, in the house style: README (feature list, the tray menu and the shortcut; refresh the icon in the header), docs/ARCHITECTURE.md (modules and plugins), docs/SECURITY.md (plugins are Rust-side only, and the remote capability is unchanged), docs/VALIDATION.md (a manual checklist for this step, including autostart after sign-out/sign-in and the off-screen window case), docs/DEVELOPMENT.md if commands changed, CHANGELOG.md under `## Next release`, and THIRD_PARTY_NOTICES.md for new crates.

## Checks
Run fmt, clippy `-D warnings`, tests, `node tools/check-docs.mjs`, `node tools/check-style.mjs` and `cargo tauri build`, and fix until all pass. Confirm `capabilities/remote.json` is unchanged from step 2 and that no capability grants global-shortcut, autostart, dialog, window-state or opener permissions to any webview. Then follow the GitHub workflow in AGENTS.md: issue, branch, PR, CI, and stop at the review gate. Scan your changes for absolute paths, names or emails.

## Report
List the files changed, the commands run with pass/fail, what still needs a human check on a real desktop (hotkey with other apps open, autostart after sign-in, multi-monitor restore), anything you are unsure about, and any deviation from AGENTS.md with the reason.
