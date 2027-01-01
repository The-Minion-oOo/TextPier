# Roadmap

This is the living plan for TextPier. It changes whenever priorities change. I
keep the status table accurate: it is the one place that says what is done,
what is next and what is only an idea.

## Goal

A small, trustworthy Windows app for Google Messages for Web that feels native:
its own window, tray, unread badge, notifications, a hotkey and start at login.
No collection, no reverse engineering, nothing that could put a user's account at
risk. The boundaries are in [Security](SECURITY.md) and [Privacy](../PRIVACY.md).

## Status

| Step | Scope | Issue | Status |
| --- | --- | --- | --- |
| 1 | Scaffold: window, saved pairing, link handling, single instance, docs and CI | [#1](https://github.com/The-Minion-oOo/TextPier/issues/1) | Done |
| 1b | GitHub issues, labels, PR workflow and branch protection | [#2](https://github.com/The-Minion-oOo/TextPier/issues/2) | Done |
| 2 | Tray, close to tray, unread badge, native notifications | [#3](https://github.com/The-Minion-oOo/TextPier/issues/3) | Done |
| 3 | Hotkey, start at login, window state, theme, About, final icon | [#4](https://github.com/The-Minion-oOo/TextPier/issues/4) | Done |
| 4 | First public release v0.1.0 with MSI and setup installers | [#5](https://github.com/The-Minion-oOo/TextPier/issues/5) | Done |
| 5 | Auto-update through GitHub Releases | [#6](https://github.com/The-Minion-oOo/TextPier/issues/6) | Done |
| 6 | Authenticode signing for the installers | [#7](https://github.com/The-Minion-oOo/TextPier/issues/7) | Planned |
| 7 | WinGet package | [#8](https://github.com/The-Minion-oOo/TextPier/issues/8) | Done |
| 8 | macOS and Linux builds | — | Idea |
| 9 | Quiet hours and one-off notification pauses | [#60](https://github.com/The-Minion-oOo/TextPier/issues/60) | Done |
| 10 | Choice of global shortcut | [#62](https://github.com/The-Minion-oOo/TextPier/issues/62) | Done |
| 11 | Tray icon variants for light and dark taskbars | [#64](https://github.com/The-Minion-oOo/TextPier/issues/64) | Done |
| 12 | Compact window and always-on-top option | [#66](https://github.com/The-Minion-oOo/TextPier/issues/66) | Done |
| 13 | Translations of TextPier menus and messages | [#68](https://github.com/The-Minion-oOo/TextPier/issues/68) | Done |
| 14 | README and site illustrations match Windows 11 and the current app | [#74](https://github.com/The-Minion-oOo/TextPier/issues/74) | Done |
| 15 | Return to Messages after sign-in on country Google domains | [#78](https://github.com/The-Minion-oOo/TextPier/issues/78) | Done |
| 16 | Switch the tray icon when the Windows taskbar theme changes | [#84](https://github.com/The-Minion-oOo/TextPier/issues/84) | Done |
| 17 | TextPier artwork for the setup, uninstaller and MSI | [#90](https://github.com/The-Minion-oOo/TextPier/issues/90) | Done |
| 18 | Mica title bar on Windows 11 | [#97](https://github.com/The-Minion-oOo/TextPier/issues/97) | Done |
| 19 | Copy one-time codes from notifications | [#99](https://github.com/The-Minion-oOo/TextPier/issues/99) | Done |
| 20 | Notifications while the window is hidden | [#106](https://github.com/The-Minion-oOo/TextPier/issues/106) | Done |
| 21 | One notification per conversation, cleared once read | [#109](https://github.com/The-Minion-oOo/TextPier/issues/109) | Done |
| 22 | Mute a conversation for an hour | [#111](https://github.com/The-Minion-oOo/TextPier/issues/111) | Done |
| 23 | Text size presets | [#113](https://github.com/The-Minion-oOo/TextPier/issues/113) | Done |
| 24 | Choice of notification sound | [#115](https://github.com/The-Minion-oOo/TextPier/issues/115) | Done |
| 25 | Taskbar jump list | [#117](https://github.com/The-Minion-oOo/TextPier/issues/117) | Done |
| 26 | Unread dot on the tray icon | [#119](https://github.com/The-Minion-oOo/TextPier/issues/119) | Done |
| 27 | Hide when Windows locks | [#121](https://github.com/The-Minion-oOo/TextPier/issues/121) | Done |
| 28 | Themed About window | [#123](https://github.com/The-Minion-oOo/TextPier/issues/123) | Done |
| 29 | Windows Hello lock | [#128](https://github.com/The-Minion-oOo/TextPier/issues/128) | Done |
| 30 | Second account window | [#131](https://github.com/The-Minion-oOo/TextPier/issues/131) | Done |
| 31 | Native ARM64 installers | [#133](https://github.com/The-Minion-oOo/TextPier/issues/133) | Done |
| 32 | Portable zip and Scoop manifest | [#135](https://github.com/The-Minion-oOo/TextPier/issues/135) | Done |
| 33 | Settings window | [#140](https://github.com/The-Minion-oOo/TextPier/issues/140) | Done |
| 34 | More mute choices | [#143](https://github.com/The-Minion-oOo/TextPier/issues/143) | Done |
| 35 | Taskbar preview buttons | [#145](https://github.com/The-Minion-oOo/TextPier/issues/145) | Done |
| 36 | Clear cache and reload | [#147](https://github.com/The-Minion-oOo/TextPier/issues/147) | Done |
| 37 | Open log folder | [#149](https://github.com/The-Minion-oOo/TextPier/issues/149) | Done |
| 38 | README feature pictures and a shared website illustration | [#156](https://github.com/The-Minion-oOo/TextPier/issues/156) | Done |
| 39 | Windows Hello, privacy and update signing fixes | [#160](https://github.com/The-Minion-oOo/TextPier/issues/160) | Done |
| 40 | Release the Windows Hello and update signing fixes | [#163](https://github.com/The-Minion-oOo/TextPier/issues/163) | Done |
| 41 | Measure memory in About and publish release benchmarks | [#158](https://github.com/The-Minion-oOo/TextPier/issues/158) | Done |
| 42 | Interactive feature demos on the website | [#172](https://github.com/The-Minion-oOo/TextPier/issues/172) | Done |
| 43 | Interactive desktop illustration on the website | [#174](https://github.com/The-Minion-oOo/TextPier/issues/174) | Done |
| 44 | Copy code for longer messages | [#176](https://github.com/The-Minion-oOo/TextPier/issues/176) | Done |
| 45 | Release the longer code detection and About memory reading | [#178](https://github.com/The-Minion-oOo/TextPier/issues/178) | Done |
| 46 | Release the JSON parser security fixes and dependency updates | [#195](https://github.com/The-Minion-oOo/TextPier/issues/195) | Done |
| 47 | Find text in the open conversation | [#205](https://github.com/The-Minion-oOo/TextPier/issues/205) | Done |
| 48 | Dropped files, Lock now, a lost pairing notice and taskbar flashing | [#249](https://github.com/The-Minion-oOo/TextPier/issues/249) | Done |
| 49 | Settings with tabs and an overview, About as a tab and a redrawn logo | [#255](https://github.com/The-Minion-oOo/TextPier/issues/255) | Done |
| 50 | Settings recovery and privacy controls | [#269](https://github.com/The-Minion-oOo/TextPier/issues/269) | Done |
| 51 | Compare releases on the same ARM64 runners | [#275](https://github.com/The-Minion-oOo/TextPier/issues/275) | Done |
| 52 | Install with WinGet from the website | [#277](https://github.com/The-Minion-oOo/TextPier/issues/277) | Done |
| 53 | Trace ARM64 memory use by process | [#279](https://github.com/The-Minion-oOo/TextPier/issues/279) | Done |
| 54 | Check for drift during memory sampling | [#281](https://github.com/The-Minion-oOo/TextPier/issues/281) | Done |

Status values: **Idea** (worth considering) → **Planned** (agreed, not scoped
yet) → **Ready** (scoped, with its checks listed) → **In progress** →
**In review** → **Done**.

## Milestones

- **v0.1.0: usable on Windows.** Steps 1–4. Anyone can download an installer,
  pair a phone and use TextPier daily.
- **v0.2.0: updates from the tray.** Step 5. TextPier checks GitHub Releases and
  verifies the update signature before installing after you choose **Install**.
- **v0.3.5.** Background notifications, more tray controls and a themed About
  window. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/125).
- **v0.4.0.** Windows Hello lock, a second account window, native ARM64
  installers, portable ZIPs and Scoop. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/137).
- **v0.5.0.** Settings, more mute choices, taskbar preview buttons, cache reload
  and an About shortcut to the log folder. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/151).
- **v0.6.1.** Settings recovery, Windows Hello and About fixes. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/271).
- **v0.6.0.** Settings with tabs and an overview, About as a tab and a redrawn logo. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/260).
- **v0.5.9.** Dropped files, Lock now, a lost pairing notice and taskbar flashing. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/251).
- **v0.5.8.** Clearer Settings controls that match About. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/238).
- **v0.5.7.** Navigation, settings recovery, Windows Hello and one-time code fixes. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/231).
- **v0.5.6.** Jiff for quiet hours and mute expiry, plus updates to Tauri, Serde and Tokio. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/225).
- **v0.5.5.** Find in conversation and the TextPier logo in the update dialog. [Release tracker](https://github.com/The-Minion-oOo/TextPier/issues/210).
- **Later on Windows.** Authenticode signing.
- **Later.** Other platforms and ideas from the backlog, if people ask for them.

TextPier installers have no Authenticode signature yet.

## Backlog

- 0install feed.

## Decisions

A short log so later changes know why things are the way they are. Newest first.

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-03 | Separate release builds from publication and attest both installers | The build uses read-only permissions and users can verify where the installers came from |
| 2026-12-03 | Keep the About box and Windows toasts outside the page | Google sign-in keeps the original browser dialogs and notifications |
| 2026-12-03 | Return to Messages after Google sign-in | Known follow-up pages can leave the TextPier window on the sign-in page |
| 2026-12-03 | Google sign-in stays in the app | Google is removing QR pairing, so users in regions without it need Google Account pairing |
| 2026-12-03 | One issue and one pull request per step; CI and a review before each merge | I can see each change and its checks in one place |
| 2026-12-03 | Small steps, each reviewed before it merges | Keeps a public repo clean and safe |
| 2026-12-03 | Name: TextPier | "TextDock" is taken by a similar app; TextPier had no conflicts |
| 2026-12-03 | Rust + Tauri v2 with WebView2, no JS framework | Small installer, uses the engine built into Windows |
| 2026-12-03 | Only show the official web page; no private APIs | Keeps users within Google's terms and the project legally simple |
| 2026-12-03 | MIT license, copyright "TextPier contributors" | Permissive, and no personal names in a public repo |

## Changing the plan

1. Edit the status table, the milestones or the backlog in this file.
2. For a new step, add a row and open an issue that lists its scope and checks.
3. Record anything that changes direction in the decisions table.
4. If a change affects scope, privacy or security boundaries, update
   [Security](SECURITY.md) and [Privacy](../PRIVACY.md) in the same change.
