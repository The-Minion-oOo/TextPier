# Work briefs

TextPier is built in small, reviewed steps. Each step starts as a brief in this
folder. A coding agent implements the brief, and the maintainer reviews the result
before anything is committed.

## How a step runs

1. **Brief.** The maintainer writes `NN-short-name.md` here with the scope, the
   files to touch and the checks that must pass. Every brief builds on
   [AGENTS.md](../../AGENTS.md), which holds the rules that never change
   (boundaries, privacy, code and documentation style).
2. **Implement.** Open this repository folder as the project in the Codex app,
   choose a model your account can use, and paste the brief's prompt section as
   the first message. Codex edits files and runs the checks. It does not commit,
   push or publish.
3. **Review.** The maintainer reads the whole diff, reruns every check, scans for
   private data (names, emails, local paths, secrets), and fixes or sends back
   whatever is wrong.
4. **Commit.** The maintainer commits with a short imperative subject, updates
   the brief's status, and pushes.

## Status values

| Status | Meaning |
| --- | --- |
| Ready | Written and waiting for an implementer |
| In progress | An agent is working on it |
| In review | Implemented; the maintainer is checking it |
| Done | Reviewed, committed and pushed |

## Briefs

| # | Brief | Roadmap step | Status |
| --- | --- | --- | --- |
| 01 | [Scaffold, docs and CI](01-scaffold.md) | 1 and 4 (skeleton) | Ready |

Briefs are public, like the rest of the repository. They never contain local
paths, account details or secrets.
