# Releasing

I prepare each release in an issue and a pull request. After CI passes, I
review the diff and squash-merge it, then close the issue. Only I publish a
release.

1. Set the version in `src-tauri/Cargo.toml` and refresh `Cargo.lock`. Tauri
   uses the Cargo package version.
2. Move completed changes from `Next release` to a dated version heading
   in the [changelog](../CHANGELOG.md). Add notes at `docs/releases/vX.Y.Z.md`
   with absolute links.
3. Run `node tools/check-release.mjs v0.1.0` and the
   [validation checks](VALIDATION.md). I wait for CI on the reviewed
   `main` commit, then tag it.

   ```powershell
   git switch main
   git pull --ff-only
   git tag v0.1.0
   git push origin v0.1.0
   ```

4. Wait for the [release workflow](../.github/workflows/release.yml). It
   builds the MSI and NSIS installers and creates a draft with
   `SHA256SUMS.txt` and the notes from `docs/releases/v0.1.0.md`.
5. Download the draft's files and verify both hashes. Install each package
   on a clean Windows user account and run the
   [manual checks](VALIDATION.md#manual-checks-before-a-release), including
   pairing a phone.
6. I publish the draft from [GitHub Releases](https://github.com/The-Minion-oOo/TextPier/releases)
   after those checks pass.
