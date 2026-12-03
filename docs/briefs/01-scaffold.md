# Brief 1: Scaffold, docs and CI

| | |
| --- | --- |
| Roadmap step | 1 (see [AGENTS.md](../../AGENTS.md#roadmap)) |
| Issue | [#1](https://github.com/The-Minion-oOo/TextPier/issues/1) |
| Status | Done |
| Implementer | Codex |
| Reviewer | Maintainer (Claude) |

## Prompt

Paste everything below this line into the Codex app as the first message.

---

You are working in the TextPier repository (current directory). First read AGENTS.md completely and follow it strictly. It is the source of truth for scope, privacy, code conventions and documentation style.

Task: Roadmap step 1 (scaffold) plus the documentation and CI skeleton.

## Code (Tauri v2, Rust only, no JS framework, no npm project for the app)
- Create `src-tauri/` as a Tauri v2 app (crate name `textpier`, product name `TextPier`, identifier `io.github.theminionooo.textpier`, version 0.1.0). Add a root `Cargo.toml` workspace containing `src-tauri` so `cargo fmt/clippy/test` work from the root. Commit-ready `Cargo.lock`.
- The main window loads `https://messages.google.com/web` directly (WebviewUrl::External), title "TextPier", ~1100x780, min ~480x600, centered.
- Persistent WebView2 profile: set the webview data directory to the app's local data dir (resolved at runtime via Tauri's path API, never hard-coded) so pairing survives restarts.
- Navigation allowlist per AGENTS.md: implement as a pure function `is_allowed_in_app(url: &Url) -> bool` in `src-tauri/src/nav.rs` with unit tests (allowed hosts, http rejected, lookalike hosts like `messages.google.com.evil.example` and `evilgoogle.com` rejected, subdomain rules). Disallowed https URLs go to the default browser via tauri-plugin-opener; non-https are dropped. Handle both in-window navigation (on_navigation) and new-window requests (target=_blank / window.open) the same way.
- Add `src-tauri/inject/bridge.js` as a placeholder with a comment explaining it will hold the title watcher and notification shim in step 2. Do NOT wire any commands yet. The remote origin must get no capabilities at all in this step: `capabilities/` should grant only what the local app itself needs, and nothing to remote URLs.
- Add `tauri-plugin-single-instance` now (second launch focuses the existing window) and `tauri-plugin-log` (local log file only).
- Icon: generate a simple original placeholder icon (a speech bubble resting on a pier/plank, flat, two colors, not resembling Google's Messages icon) as an SVG in `assets/icon.svg`, then produce the icon set with `cargo tauri icon assets/icon.svg`. Install tauri-cli v2 with cargo if it is missing.
- Pure helpers get unit tests. No unwrap/expect on runtime paths.

## Documentation (house style from AGENTS.md; mirror the structure, not the content, of a mature small open-source app)
- Rewrite README.md in the house style (centered icon `src-tauri/icons/128x128.png`, h1, bold tagline, link row, flat-square badges including the CI workflow badge for `ci.yml`, MIT, Windows 10/11, Rust/Tauri), sections listed in AGENTS.md. Clearly mark planned vs. working features (only the window, persistent pairing, link handling and single instance work after this step). Keep the Google disclaimer.
- Keep `docs/briefs/` as it is (do not edit it). CONTRIBUTING.md and docs/DEVELOPMENT.md must describe the brief-based workflow and link `docs/briefs/README.md`.
- Add: CHANGELOG.md (with `## Next release`), CONTRIBUTING.md, CODE_OF_CONDUCT.md (Contributor Covenant 2.1 by reference link with a short summary, no contact email: point to GitHub private reporting), THIRD_PARTY_NOTICES.md (list main crates and licenses), docs/ARCHITECTURE.md, docs/DEVELOPMENT.md, docs/INSTALL.md, docs/SECURITY.md, docs/VALIDATION.md, docs/RELEASING.md. Update PRIVACY.md and root SECURITY.md to match (the app data folder name must match what the code actually uses).
- `.github/`: pull_request_template.md, ISSUE_TEMPLATE/bug_report.yml, feature_request.yml, config.yml (links to https://github.com/The-Minion-oOo/TextPier/...), dependabot.yml (cargo + github-actions weekly).
- `tools/check-docs.mjs`: dependency-free Node script that verifies every local Markdown link and src/href resolves (skip code fences, http(s), mailto, anchors; release notes under docs/releases must use absolute links).

## CI
- `.github/workflows/ci.yml` on push/PR to main, windows-latest: fmt check, clippy -D warnings, tests, `node tools/check-docs.mjs`. Use `dtolnay/rust-toolchain@stable` and `Swatinem/rust-cache`. Minimal `permissions: contents: read`.
- `.github/workflows/release.yml`: on tags `v*`, windows-latest, `tauri-apps/tauri-action@v0` building MSI + NSIS into a DRAFT release; `permissions: contents: write`. No signing secrets yet.

## Finish
Run every command listed in AGENTS.md "Toolchain and commands" except `cargo tauri dev` and fix until all pass (`cargo tauri build` must produce installers). Do not run git commit/push or any gh command. Do not write files outside this repository except the normal cargo/rustup caches. Scan your own changes for absolute paths, names or emails before finishing.

End with a short report: files created, commands run with pass/fail, anything you could not do or are unsure about, and any deviations from AGENTS.md with reasons.
