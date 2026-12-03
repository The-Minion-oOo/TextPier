# Brief 4: First release, v0.1.0

| | |
| --- | --- |
| Roadmap step | 4 (see [ROADMAP.md](../ROADMAP.md)) |
| Depends on | [Brief 3](03-hotkey-autostart-polish.md) is Done |
| Issue | [#5](https://github.com/The-Minion-oOo/TextPier/issues/5) |
| Status | Ready |
| Implementer | Codex (preparation) and maintainer (publishing) |
| Reviewer | Maintainer (Claude) |

## What this step delivers

Installers anyone can download from GitHub Releases:

- `TextPier_0.1.0_x64_en-US.msi`, the Windows Installer package (good for managed PCs);
- `TextPier_0.1.0_x64-setup.exe`, the NSIS setup (per-user install, no admin needed);
- `SHA256SUMS.txt` with checksums for both.

They are built by GitHub Actions from the tagged commit, not on a personal PC. Early
releases are not code-signed, so Windows SmartScreen will warn on first run.

## Prompt

Paste everything below this line into the Codex app as the first message.

---

You are working in the TextPier repository (current directory). First read AGENTS.md completely and follow it strictly, then read docs/ROADMAP.md, docs/RELEASING.md, docs/VALIDATION.md and both workflows in `.github/workflows/`. If anything in this brief conflicts with AGENTS.md, AGENTS.md wins: stop and say so.

Task: Roadmap step 4. Prepare the repository so the maintainer can publish v0.1.0 by pushing one tag. You prepare and verify everything through a normal PR; you do not create the tag or publish the release.

## 1. Version consistency
- Version `0.1.0` in `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` (or have tauri.conf read it from Cargo.toml, which is preferred: one source of truth).
- Add `tools/check-release.mjs` (Node, no dependencies). It fails when:
  - the Cargo and Tauri versions differ;
  - `CHANGELOG.md` has no `## vX.Y.Z — YYYY-MM-DD` entry for the version;
  - `docs/releases/vX.Y.Z.md` is missing or contains a relative link;
  - optionally, a tag passed as an argument (`node tools/check-release.mjs v0.1.0`) doesn't match the version.
- Add unit tests for it under `tools/tests/` using `node --test`, and run them in `ci.yml`.

## 2. Changelog and release notes
- Move everything under `## Next release` into `## v0.1.0 — <today's date>` and leave an empty `## Next release` above it.
- Write `docs/releases/v0.1.0.md` in the house style, using absolute GitHub links only: what TextPier is, what works, how to install (MSI vs. setup .exe), what the SmartScreen warning looks like and how to get past it, how to verify the checksum (`Get-FileHash`), known limits (Windows only, unsigned, no auto-update yet, depends on Google's web page), and the Google disclaimer.

## 3. Release workflow (`.github/workflows/release.yml`)
- Trigger on tags `v*.*.*`. Job on `windows-latest` with `permissions: contents: write` and nothing else.
- Steps: checkout → Rust toolchain + cache → `node tools/check-release.mjs ${{ github.ref_name }}` → fmt, clippy and tests (the same gate as CI) → `tauri-apps/tauri-action` building MSI + NSIS → compute `SHA256SUMS.txt` for the two installers → create a **draft** release named `TextPier v0.1.0` whose body is `docs/releases/<tag>.md`, with the two installers and the checksum file attached.
- Pin third-party actions to a full commit SHA with a version comment. No secrets are needed yet. Leave clearly commented placeholders for future signing (`TAURI_SIGNING_PRIVATE_KEY`, a Windows code-signing step) without enabling them.

## 4. Installer settings
- `bundle.targets`: `msi` and `nsis`. The NSIS install mode is `currentUser`. Set the publisher to `TextPier contributors`, the homepage to the repo URL, the short and long descriptions with the disclaimer, and the license file.
- WebView2: use the `downloadBootstrapper` install mode so Windows 10 machines without the runtime get it.
- Build locally with `cargo tauri build`, then confirm both installers exist and that their file names match the names above (adjust the names in this brief's docs if Tauri's naming differs, and say so).

## 5. Docs
- README: an Install section pointing to the latest release, release and downloads badges (flat-square), and system requirements (Windows 10 1809+ or 11, x64; WebView2 installed automatically).
- docs/INSTALL.md: download, verify the checksum, install, first run (pairing by QR code), updating (install the newer version over the old one; the pairing stays), uninstalling, and removing local data.
- docs/RELEASING.md: the exact maintainer steps (prechecks, tag, wait for the workflow, test the draft's installers on a clean user account, publish).
- docs/VALIDATION.md: a `## v0.1.0` section that honestly separates automated checks, local build checks and the manual phone checks the maintainer still has to do.

## Checks
Run fmt, clippy `-D warnings`, tests, `node --test tools/tests/`, `node tools/check-docs.mjs`, `node tools/check-style.mjs`, `node tools/check-release.mjs v0.1.0` and `cargo tauri build`, and fix until all pass. Install the built NSIS setup for the current user, launch it once, uninstall it, and report the result. Then follow the GitHub workflow in AGENTS.md: issue, branch, PR, CI, and stop at the review gate. Scan your changes for absolute paths, names or emails.

## Report
List the files changed, the commands run with pass/fail, the installer file names and sizes, the install/uninstall result, the remaining maintainer steps, and any deviation from AGENTS.md with the reason.

---

## Maintainer steps after review (not for Codex)

1. Review the PR, comment `Reviewed: OK to merge`, and let Codex squash-merge it; wait for CI on `main`.
2. `git tag v0.1.0` on that commit and push the tag.
3. Wait for the release workflow; download the draft's installers and checksums.
4. Install on a clean Windows user account, pair a phone, and run the manual checklist in docs/VALIDATION.md.
5. Publish the draft release, then set this brief and the roadmap row to Done.
