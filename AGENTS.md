# Working on TextPier

Instructions for coding agents (Codex, Claude) and human contributors. Read this
before changing anything.

## What this is

TextPier is an unofficial, lightweight desktop app for Google Messages for Web
(`https://messages.google.com/web`), built with Rust and Tauri v2. It shows the
official web client in its own window. Around that window it adds a tray icon, an
unread badge, native notifications, a global hotkey and start at login.

The app is small on purpose. Windows 10/11 comes first; macOS and Linux come later.

## Hard boundaries (never cross these)

- **No reverse engineering.** Never call Google's private messaging APIs, never
  intercept or rewrite network traffic, and never automate sending or reading
  messages. The app only shows the official page.
- **No collection.** No analytics, telemetry, crash upload, servers or update
  pings of our own. The only network traffic is the page talking to Google, plus
  (later) a user-initiated GitHub release check.
- **Minimal bridge.** The remote page may call exactly two app commands:
  `set_unread(count)` and `notify(title, body)`. Give it nothing else: no fs,
  shell, opener or any other plugin permission. Validate every argument: clamp
  counts, truncate strings, reject control characters.
- **Navigation allowlist.** Only `messages.google.com` and Google sign-in hosts
  (`accounts.google.com`, `accounts.youtube.com`, `*.google.com` sign-in
  redirects) may load in the main window. Everything else opens in the default
  browser through the opener, and only for `https:` URLs.
- **Trademarks.** Never use Google's name or logo as our branding, never bundle
  Google assets (code, fonts, icons, images). Keep the "not affiliated with
  Google" disclaimer in the README and About dialog.

## Privacy rules for the repository (public repo)

Never commit or print into files:

- real names, email addresses, phone numbers or message content;
- absolute local paths (`C:\Users\...`, `/home/...`) or machine names;
- tokens, keys, certificates, `.env` files or signing passwords;
- screenshots of a real Messages account. Use a signed-out pairing screen or
  made-up data only.

Copyright lines say `TextPier contributors`. Commits are made by the maintainer;
agents do **not** run `git commit`, `git push`, `gh` or anything that publishes.

## How work is organized

Work arrives as numbered briefs in [`docs/briefs/`](docs/briefs/README.md). Do
exactly what the active brief asks, within the rules in this file. If the two
conflict, this file wins: stop and say so in your report instead of guessing.
Don't edit brief files; the maintainer updates their status after review.

Keep the repository tidy: source in `src-tauri/`, source art in `assets/`,
docs in `docs/`, repo tooling in `tools/`, GitHub config in `.github/`. Don't
leave scratch files, logs or build output in the tree.

## Toolchain and commands

Rust stable (1.98+), Node 22+ for the doc tools, WebView2 runtime (built into Windows 11).

```powershell
cargo fmt --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
cargo tauri dev            # run the app (needs tauri-cli: cargo install tauri-cli --version "^2" --locked)
cargo tauri build          # MSI + NSIS installers
node tools/check-docs.mjs  # every local Markdown link resolves
```

All of these must pass before work is handed back.

## Code conventions

- Keep logic in small pure functions that can be unit-tested (URL allowlist,
  title → unread count parsing, argument validation). UI and OS glue stays thin.
- No `unwrap()`/`expect()` on runtime paths; log and degrade quietly. If Google
  changes the page, the window must keep working even when badge/notification
  detection stops.
- Use official Tauri v2 plugins (`single-instance`, `window-state`,
  `global-shortcut`, `autostart`, `notification`, `opener`, `log`) over custom
  code. Pin dependencies through `Cargo.lock` (committed).
- The injected script (`src-tauri/inject/bridge.js`) stays small, commented and
  dependency-free.

## Documentation style

Follow the house style used in the maintainer's other repositories:

- **Voice:** plain, first-person maintainer voice ("I check…"), short sentences,
  no marketing fluff, no emoji in docs other than the README feature list.
  Explain what the app does *and does not* do.
- **README:** centered icon, `<h1>`, one-line bold tagline, link row
  (Install · Development · Privacy · What changed), shields.io badges
  (`style=flat-square`), then sections: what it is, how it works (a mermaid
  flowchart), what it does, **Private and light**, get started, building,
  license and disclaimer.
- **Root files:** `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`,
  `CODE_OF_CONDUCT.md`, `SECURITY.md` (short: how to report privately),
  `THIRD_PARTY_NOTICES.md`, `LICENSE`, `PRIVACY.md`.
- **`docs/`:** `ARCHITECTURE.md` (product boundary, responsibility split, a text
  data-flow line, layers), `DEVELOPMENT.md` (toolchain table, common commands
  block), `INSTALL.md`, `SECURITY.md` (data, storage, bridge and navigation
  boundaries), `VALIDATION.md` (what each release is checked with, and what that
  does *not* cover; never call emulator or CI results "tested on a real device"),
  `RELEASING.md`, and `docs/releases/vX.Y.Z.md` release notes (absolute links only).
- **CHANGELOG:** newest first, `## vX.Y.Z — YYYY-MM-DD` headings, short bullets
  starting with a verb ("Show…", "Keep…", "Fix…"). Unreleased work sits under
  `## Next release`.
- **`.github/`:** `pull_request_template.md` (Change / Checks), YAML issue forms
  (`bug_report.yml`, `feature_request.yml`, `config.yml` with blank issues
  off and a privacy warning), `dependabot.yml` (cargo + github-actions, weekly),
  workflows.
- **Commits and PR titles:** short imperative subject (`Add a tray menu`), body
  only when the diff doesn't explain why.

When behavior changes, update the matching doc and the `Next release` changelog
section in the same change.

## Roadmap

1. Scaffold: Tauri app, main window on Messages for Web, persistent WebView2
   profile in the app data folder, navigation allowlist.
2. Tray (Open, Start at login, About, Quit), close-to-tray, unread badge,
   native notifications through the bridge.
3. Global hotkey `Ctrl+Alt+M`, autostart, single instance, window state, dark
   title bar, About dialog, own icon.
4. Docs, CI (`ci.yml`: fmt, clippy, test, docs check on windows-latest) and
   `release.yml` (tauri-action on `v*` tags, draft release).
5. Later: updater, macOS/Linux, code signing, winget.
