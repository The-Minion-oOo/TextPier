# Brief 1b: GitHub issues, labels, PRs and branch protection

| | |
| --- | --- |
| Roadmap step | 1b (see [ROADMAP.md](../ROADMAP.md)) |
| Depends on | [Brief 1](01-scaffold.md) is Done |
| Issue | [#2](https://github.com/The-Minion-oOo/TextPier/issues/2) |
| Status | Done |
| Implementer | Codex |
| Reviewer | Maintainer (Claude) |

## Prompt

Paste everything below this line into the Codex app as the first message.

---

You are working in the TextPier repository (current directory), which is public at https://github.com/The-Minion-oOo/TextPier. First read AGENTS.md completely, especially "GitHub workflow" and "Writing rules", and follow it strictly. `gh` is already signed in as the repository owner.

Task: set up the GitHub side of the project so every brief from now on runs through issue → branch → PR → review → squash-merge. This brief is the first one to follow that path itself.

## 1. Repository settings
- Merge options: squash merge only (turn off merge commits and rebase merges). Turn on "automatically delete head branches" and "always suggest updating pull request branches". Use the PR title as the squash commit title and the PR body as its message.
- Labels: keep GitHub's defaults. Add `release` (0E8A16, "Versioning, packaging and publication"), `security` (B60205, "Bridge, navigation, capabilities and data boundaries"), `brief` (5319E7, "Work tracked by a brief in docs/briefs") and `planned` (C5DEF5, "Agreed on the roadmap, no brief yet"). Make sure `dependencies` and `github_actions` exist, because Dependabot uses them.

## 2. Issues (create in this order so the numbers match)
Write every issue in the house style: first person, plain, no filler; it must pass the spirit of `tools/check-style.mjs`. Each brief issue has `## Summary`, `## Steps` and `## Testing` checklists, and links its brief with an absolute GitHub URL.
1. `[Feature] Scaffold the app, docs and CI` (labels `enhancement`, `brief`). Brief 01. Tick every box. Say plainly that this work went straight to `main` as commit `931bcc4` before the PR workflow existed, and that CI passed on that commit. Then close it as completed.
2. `[Chore] Set up issues, labels, pull requests and branch protection` (labels `brief`). This brief (01b). Leave it open; your PR closes it.
3. `[Feature] Add the tray, unread badge and notifications` (labels `enhancement`, `brief`, `security`). Brief 02.
4. `[Feature] Add the hotkey, start at login and polish` (labels `enhancement`, `brief`). Brief 03.
5. `[Release] TextPier v0.1.0` (labels `release`, `brief`). Brief 04. Include the maintainer-only publishing steps from the brief as unticked boxes.
6. `[Feature] Update TextPier from GitHub Releases` (labels `enhancement`, `planned`). Roadmap step 5, with no brief yet: a short Summary of the goal and the open questions (user consent, signature checking).
7. `[Release] Sign the Windows installers` (labels `release`, `planned`). Roadmap step 6.
8. `[Release] Publish TextPier on winget` (labels `release`, `planned`). Roadmap step 7.

If a number doesn't match because an issue or PR already exists, use the real numbers everywhere below.

## 3. Branch and file changes (branch `chore/github-workflow`)
- Add an `| Issue | [#N](https://github.com/The-Minion-oOo/TextPier/issues/N) |` row to the header table of every brief, under `Depends on` (or `Roadmap step` for brief 01). Don't change the prompts.
- Brief index (`docs/briefs/README.md`): add an Issue column, add the 1b row, and rewrite "How a step runs" to describe issue → branch → PR → review comment → squash-merge, matching AGENTS.md.
- `docs/ROADMAP.md`: add an Issue column to the status table, add the 1b row, link issues 6–8 from steps 5–7, and add a decisions row for today: "Codex runs the GitHub workflow; the maintainer reviews before merge".
- `.github/pull_request_template.md`: `## Summary` (first person, what changed and why), `## Validation` (a checklist of checks actually run, with anything unchecked stated plainly), and `Tracks #`.
- Add `.github/ISSUE_TEMPLATE/work_item.yml` for maintainers: title prefix `[Type] `, with Summary, Steps and Testing fields. Keep the bug and feature forms.
- CONTRIBUTING.md and docs/RELEASING.md: describe the same workflow in a few sentences each. RELEASING must say that only the maintainer publishes a release.
- Set this brief's Status to Done and the 1b roadmap row to Done in the same PR.

Run fmt, clippy, tests, `node tools/check-docs.mjs` and `node tools/check-style.mjs`; all must pass. Then open the PR `[Chore] Set up issues, labels, pull requests and branch protection` with `Tracks #2` and wait for CI.

## 4. Review gate, merge and protection
- When CI passes, stop and report that the PR is ready for review. Wait until the PR has a `Reviewed: OK to merge` comment (the maintainer may ask for changes first), then squash-merge and close issue #2 with a short first-person comment.
- After merging, protect `main` with a ruleset or branch protection: require a pull request before merging (0 approvals, since this is a one-person repo), require the CI status check `checks` to pass with the branch up to date, block force pushes and deletions, and include administrators. Then confirm that a direct `git push` to `main` would be rejected (`gh api` on the protection or ruleset settings is enough; don't actually push to main).

## Report
List the issue numbers with their titles, the PR link, the settings changed, the CI result, and anything you couldn't do (for example a setting the API refused), with the reason.
