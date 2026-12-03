# Brief 2: Tray, unread badge and notifications

| | |
| --- | --- |
| Roadmap step | 2 (see [ROADMAP.md](../ROADMAP.md)) |
| Depends on | [Brief 1](01-scaffold.md) is Done |
| Issue | [#3](https://github.com/The-Minion-oOo/TextPier/issues/3) |
| Status | Ready |
| Implementer | Codex |
| Reviewer | Maintainer (Claude) |

## Prompt

Paste everything below this line into the Codex app as the first message.

---

You are working in the TextPier repository (current directory). First read AGENTS.md completely and follow it strictly, then read docs/ARCHITECTURE.md and docs/SECURITY.md so you build on what step 1 created. If anything in this brief conflicts with AGENTS.md, AGENTS.md wins: stop and say so.

Task: Roadmap step 2. Add the tray icon, close-to-tray, the unread badge and native notifications. This is the first time the remote Messages page talks to the app, so the security rules below are the most important part of the task.

## 1. Settings store (`src-tauri/src/settings.rs`)
- A small `Settings` struct (serde, JSON) in the app config dir, resolved at runtime. Fields for now: `show_message_previews: bool` (default true) and `tray_hint_shown: bool` (default false). Later briefs add fields, so use `#[serde(default)]`.
- Load falls back to defaults on a missing or corrupt file (log a warning; never crash). Save writes atomically (temp file, then rename).
- Unit tests: defaults, round trip, corrupt file, unknown fields ignored.

## 2. Tray and close-to-tray (`src-tauri/src/tray.rs`)
- Tray icon (Tauri `tray-icon` feature) using the app icon, tooltip `TextPier`.
- Left click shows, unminimizes and focuses the main window, or hides it if it is already visible and focused.
- Menu: `Open TextPier`, separator, `Show message previews` (check item bound to the setting), separator, `Quit TextPier`. Keep menu construction in one function so brief 3 can add items.
- Closing the main window hides it instead of quitting (`CloseRequested` → prevent close → hide). `Quit TextPier` exits for real.
- The first time the window hides to the tray, show one notification ("TextPier is still running. Use the tray icon to open it or quit.") and set `tray_hint_shown`.

## 3. The bridge (the only remote → app channel)
- Two app commands only: `set_unread(count: u32)` and `notify(title: String, body: String)`.
- Generate their permissions through the app manifest in `build.rs` (`tauri_build::Attributes` + `AppManifest::commands(&["set_unread", "notify"])`), so they show up as `allow-set-unread` and `allow-notify`.
- `capabilities/remote.json`: window `main`, `remote.urls` exactly `["https://messages.google.com/*"]`, permissions exactly `["allow-set-unread", "allow-notify"]`. No core, plugin, opener, fs, shell or event permissions. The local capability must not be widened for remote URLs.
- Defense in depth inside both commands: check that the calling webview's current URL is `https` on host `messages.google.com` (reuse the nav module); otherwise ignore the call and log at debug level.
- Validation as pure functions in `src-tauri/src/bridge.rs` with unit tests:
  - count clamped to 0..=999;
  - title max 120 chars, body max 400 chars, truncated on a char boundary with `…`;
  - control characters removed except newline in the body, and whitespace trimmed;
  - an empty title becomes `New message`;
  - rate limit: at most 10 notifications per 10 seconds (a token bucket that can be tested with an injected clock). Extra calls are dropped.
- When `show_message_previews` is false, the toast shows `TextPier` / `New message` instead of the sender and text.

## 4. Injected script (`src-tauri/inject/bridge.js`)
- Load it with `initialization_script` on the main webview. The script must do nothing unless `window.top === window` and `location.hostname === "messages.google.com"`.
- Unread count: watch `document.title` with a `MutationObserver` on `<head>`/`<title>`, parse a leading `(N)` (no match means 0), and send `set_unread` only when the value changes, debounced by about 300 ms.
- Notifications: replace `window.Notification` with a minimal compatible shim. `permission` is `"granted"`, `requestPermission()` resolves `"granted"`, and the constructor calls `notify(title, options.body)` and returns an object with no-op `close()` and `addEventListener`. Also wrap `ServiceWorkerRegistration.prototype.showNotification` the same way if it exists.
- Call commands through `window.__TAURI_INTERNALS__.invoke`. Keep the global API off (`withGlobalTauri: false`). Wrap everything in try/catch so a page change can never break the page.
- Keep it under about 80 lines, commented, no dependencies.

## 5. Unread badge (`src-tauri/src/badge.rs`)
- Windows has no numeric taskbar badge API in Tauri, so use `set_overlay_icon`. Render the overlay in Rust: a pure function `badge_rgba(count) -> (width, height, Vec<u8>)` drawing a red circle with white digits from a tiny built-in bitmap digit font. Show `1`–`9` as digits and anything larger as `9+`. Count 0 clears the overlay. Unit-test the size, transparency of the corners and the 0/1/9/10/999 cases.
- The tray tooltip becomes `TextPier: N unread` when N > 0.

## 6. Toasts (`src-tauri/src/notify.rs`)
- Show native Windows toasts with the app name and icon. Clicking a toast must show and focus the main window. If `tauri-plugin-notification` cannot report clicks on Windows, use `tauri-winrt-notification` directly with an activation callback, and record the choice in docs/ARCHITECTURE.md.
- Don't show a toast while the main window is visible and focused.

## 7. Docs
Update, in the house style: README (move tray, badge and notifications from planned to working), docs/ARCHITECTURE.md (bridge diagram and module list), docs/SECURITY.md (bridge boundary, capability file, validation, rate limit, origin check), PRIVACY.md (message previews and the setting), docs/VALIDATION.md (a manual checklist for this step), CHANGELOG.md under `## Next release`.

## Checks
Run fmt, clippy `-D warnings`, tests, `node tools/check-docs.mjs`, `node tools/check-style.mjs` and `cargo tauri build`, and fix until all pass. Then grep the built config and capabilities to confirm the remote capability grants exactly the two permissions. Then follow the GitHub workflow in AGENTS.md: issue, branch, PR, CI, and stop at the review gate. Scan your changes for absolute paths, names or emails.

## Report
List the files changed, the commands run with pass/fail, and what still needs a human with a paired phone (real unread count, real toasts, toast click). Say how you verified the bridge without a real account (for example a local test page or a unit test), anything you are unsure about, and any deviation from AGENTS.md with the reason.
