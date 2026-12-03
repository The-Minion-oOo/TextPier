# Contributing

I keep changes small and reviewable. Each change has an issue with its scope
and checks, a branch from `main`, and a pull request that links the issue
with `Tracks #N`. CI must pass and I review the diff before I squash-merge
it and close the issue.

Use an [issue](https://github.com/The-Minion-oOo/TextPier/issues/new/choose)
to discuss bugs and feature requests. Report vulnerabilities
[privately](SECURITY.md). Use made-up data or the signed-out pairing screen in
examples and screenshots.

Run the checks in [Development](docs/DEVELOPMENT.md) and describe the change
and what you verified. Follow the [Code of Conduct](CODE_OF_CONDUCT.md) when
taking part in the project.

## Writing style

Docs, commit messages and PRs use plain language in the maintainer's own
voice: "I" for me, "you" for the reader. Name the file, setting or command
instead of describing it in general terms, and say plainly what the app
doesn't do. No filler phrases, no exclamation marks, and no emoji outside the
README feature list. `node tools/check-style.mjs` flags the common filler
words.

Use short actions or check names in issue and PR checklists.
