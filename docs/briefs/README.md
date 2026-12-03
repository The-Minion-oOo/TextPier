# Work briefs

I write a numbered brief for each step and review its PR before it reaches
`main`.

## How a step runs

1. I write `NN-short-name.md` with the scope and checks. Codex creates an
   issue that links to the brief and lists the steps and tests.
2. Codex branches from the latest `main` using `type/short-name`, implements
   the brief, and runs the checks in [AGENTS.md](../../AGENTS.md).
3. Codex checks the GitHub noreply commit identity before pushing, opens a PR
   with the same title as the issue, and links it with `Tracks #N`. The PR
   includes the validation checklist and the brief and roadmap status updates.
4. I review the PR after CI passes. I comment `Reviewed: OK to merge` when I
   approve it, or ask for changes.
5. After my approval, Codex squash-merges the PR, checks off the issue tasks,
   adds a closing comment with the PR number, and closes the issue. GitHub
   deletes the merged branch.

## Status values

| Status | Meaning |
| --- | --- |
| Ready | Written and waiting for an implementer |
| In progress | An agent is working on it |
| In review | Implemented; the maintainer is checking it |
| Done | I reviewed the change and it reached `main` |

## Briefs

| # | Brief | Roadmap step | Issue | Status |
| --- | --- | --- | --- | --- |
| 01 | [Scaffold, docs and CI](01-scaffold.md) | 1 | [#1](https://github.com/The-Minion-oOo/TextPier/issues/1) | Done |
| 01b | [GitHub issues, labels, PRs and branch protection](01b-github-workflow.md) | 1b | [#2](https://github.com/The-Minion-oOo/TextPier/issues/2) | Done |
| 02 | [Tray, unread badge and notifications](02-tray-badge-notifications.md) | 2 | [#3](https://github.com/The-Minion-oOo/TextPier/issues/3) | Ready |
| 03 | [Hotkey, start at login and polish](03-hotkey-autostart-polish.md) | 3 | [#4](https://github.com/The-Minion-oOo/TextPier/issues/4) | Ready |
| 04 | [First release, v0.1.0](04-release-v0.1.0.md) | 4 | [#5](https://github.com/The-Minion-oOo/TextPier/issues/5) | Ready |

Briefs run in order; each one depends on the one before it being Done. The
overall plan, including steps that have no brief yet, is in
[ROADMAP.md](../ROADMAP.md).

Briefs are public, like the rest of the repository. They never contain local
paths, account details or secrets.
