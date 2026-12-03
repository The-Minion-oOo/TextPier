# Roadmap

This is the living plan for TextPier. It changes whenever priorities change. Edit
it freely, but keep the status table accurate: it is the one place that says what
is done, what is next and what is only an idea.

## Goal

A small, trustworthy Windows app for Google Messages for Web that feels native:
its own window, tray, unread badge, notifications, a hotkey and start at login.
No collection, no reverse engineering, nothing that could put a user's account at
risk. The fixed rules live in [AGENTS.md](../AGENTS.md).

## Status

| Step | Scope | Brief | Issue | Status |
| --- | --- | --- | --- | --- |
| 1 | Scaffold: window, saved pairing, link handling, single instance, docs and CI skeleton | [01](briefs/01-scaffold.md) | [#1](https://github.com/The-Minion-oOo/TextPier/issues/1) | Done |
| 1b | GitHub issues, labels, PR workflow and branch protection | [01b](briefs/01b-github-workflow.md) | [#2](https://github.com/The-Minion-oOo/TextPier/issues/2) | Done |
| 2 | Tray, close to tray, unread badge, native notifications | [02](briefs/02-tray-badge-notifications.md) | [#3](https://github.com/The-Minion-oOo/TextPier/issues/3) | Ready |
| 3 | Hotkey, start at login, window state, theme, About, final icon | [03](briefs/03-hotkey-autostart-polish.md) | [#4](https://github.com/The-Minion-oOo/TextPier/issues/4) | Ready |
| 4 | First public release v0.1.0 with MSI and setup installers | [04](briefs/04-release-v0.1.0.md) | [#5](https://github.com/The-Minion-oOo/TextPier/issues/5) | Ready |
| 5 | Auto-update through GitHub Releases | Not written | [#6](https://github.com/The-Minion-oOo/TextPier/issues/6) | Planned |
| 6 | Code signing (for example SignPath for open source) | Not written | [#7](https://github.com/The-Minion-oOo/TextPier/issues/7) | Planned |
| 7 | winget package | Not written | [#8](https://github.com/The-Minion-oOo/TextPier/issues/8) | Planned |
| 8 | macOS and Linux builds | Not written | — | Idea |

Status values: **Idea** (worth considering) → **Planned** (agreed, no brief yet) →
**Ready** (brief written) → **In progress** → **In review** → **Done**. The same
values are used in [docs/briefs](briefs/README.md).

## Milestones

- **v0.1.0: usable on Windows.** Steps 1–4. Anyone can download an installer,
  pair a phone and use TextPier daily.
- **v0.2.0: hands-off.** Steps 5–7. Updates install themselves after the user
  agrees, the installer is signed, and `winget install TextPier` works.
- **Later.** Other platforms and ideas from the backlog, if people ask for them.

## Backlog and ideas

Not committed to. Move an item into the status table once it is agreed.

- Do-not-disturb hours that pause toasts.
- A setting to change the global shortcut.
- A compact "mini window" mode that stays on top.
- Tray icon variants that match a light or dark taskbar.
- Translations of the app's own menus.

## Decisions

A short log so later changes know why things are the way they are. Newest first.

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-03 | Codex runs the GitHub workflow. The maintainer reviews before merge | I use one PR per brief to review the changes and CI together |
| 2026-12-03 | Work in numbered briefs: Codex implements, the maintainer reviews and commits | Small reviewed steps keep a public repo clean and safe |
| 2026-12-03 | Name: TextPier | "TextDock" is taken by a similar app; TextPier had no conflicts |
| 2026-12-03 | Rust + Tauri v2 with WebView2, no JS framework | Small installer, uses the engine built into Windows |
| 2026-12-03 | Only show the official web page; no private APIs | Keeps users within Google's terms and the project legally simple |
| 2026-12-03 | MIT license, copyright "TextPier contributors" | Permissive, and no personal names in a public repo |

## Changing the plan

1. Edit the status table, the milestones or the backlog in this file.
2. For a new step, add a row, then write its brief in `docs/briefs/` using an
   existing brief as the template, and link the brief from the row.
3. Record anything that changes direction in the decisions table.
4. If a change affects the fixed rules (scope, privacy, style), update
   [AGENTS.md](../AGENTS.md) in the same commit.
