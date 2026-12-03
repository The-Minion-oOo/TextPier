# Releasing

I track release preparation in an [issue and brief](briefs/README.md). Codex
opens a branch and PR for the work. After CI passes, I review the PR and
comment `Reviewed: OK to merge` before Codex squash-merges it and closes the
issue. Only the maintainer publishes a release.

1. Update the Cargo package and Tauri config versions and refresh the lockfile.
2. Move the completed changes from `Next release` to a dated version heading
   in the [changelog](../CHANGELOG.md). Add notes at `docs/releases/vX.Y.Z.md`
   with absolute links.
3. Run the [validation checklist](VALIDATION.md). I tag the reviewed revision
   on `main` with `vX.Y.Z`.
4. The [release workflow](../.github/workflows/release.yml) builds the MSI and
   NSIS installers on Windows and attaches them to a draft GitHub release.
5. I inspect the draft and its unsigned installers before publishing.
