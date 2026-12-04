# Releasing

I prepare each release in an issue and a pull request. I review the diff
after CI passes, squash-merge it, and check CI on the merged commit.

1. Set the version in `src-tauri/Cargo.toml` and refresh `Cargo.lock`. Tauri
   uses the Cargo package version.
2. Move completed changes from `Next release` to a dated version heading
   in the [changelog](../CHANGELOG.md). Add notes at `docs/releases/vX.Y.Z.md`
   with absolute links.
3. Run the [validation checks](VALIDATION.md) and
   `node tools/check-release.mjs` with the version tag. After CI on the
   merged commit passes, create and push an annotated tag.

   ```powershell
   git switch main
   git pull --ff-only
   $tag = 'v0.1.1'
   node tools/check-release.mjs $tag
   git tag -a $tag -m "TextPier $tag"
   git push origin "refs/tags/$tag"
   ```

4. Wait for the [release workflow](../.github/workflows/release.yml).
   The `build` job checks the tag, builds both Windows installers with a
   read-only token and uploads them with `SHA256SUMS.txt`. The `release` job
   downloads the files, attests both installers and creates a draft with
   the tagged release notes.
5. Download all draft assets. Check the filenames, versions and release
   notes. Verify the checksums and both attestations using the
   [install guide](INSTALL.md#download-and-check).
6. Publish the draft as Latest after those checks pass. Download the public
   files without signing in and verify their checksums again. Close the
   issue and record the release and any outstanding
   [manual checks](VALIDATION.md) in the validation guide.
