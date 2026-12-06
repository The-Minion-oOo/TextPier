# Releasing

I prepare each release in an issue and a pull request. I review the diff
after CI passes, squash-merge it, and check CI on the merged commit.

1. Set the version in `src-tauri/Cargo.toml` and refresh `Cargo.lock`. Tauri
   uses the Cargo package version.
2. Move completed changes from `Next release` to a dated version heading
   in the [changelog](../CHANGELOG.md). The tagged section becomes the list in
   the update dialog, so write one short, plain-text change per bullet. Add
   notes at `docs/releases/vX.Y.Z.md` with absolute links.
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
   The build matrix checks the tag and builds an MSI, setup executable and portable ZIP
   for x64 and ARM64 with a read-only token. The ARM64 runner installs the
   setup, checks the installed binary and starts TextPier. Only the tagged
   build step receives the repository secret
   `TAURI_SIGNING_PRIVATE_KEY` and an empty
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. It uploads the installers, ZIPs and the
   setup executables' `.sig` files. Keep a private backup of the signing key
   outside the repository.
   The `release` job writes `latest.json` and `SHA256SUMS.txt`, attests all
   four installers, both portable ZIPs and the manifest, then attaches the
   files to a draft.
   The `measure` job uploads one memory record for each architecture as a
   workflow artifact.
5. Download all draft assets. Check the filenames, versions and release
   notes. Confirm `latest.json` lists the release version, the setup
   executable's GitHub download URL and signature for both
   `windows-x86_64` and `windows-aarch64`, and the tagged changelog's bullets.
   Verify the checksums and the attestations for all installers, ZIPs and the
   manifest using the [install guide](INSTALL.md#download-and-check). Check
   that each ZIP contains only `textpier.exe` and `portable.txt`.
6. Publish the draft as Latest after those checks pass. Download the public
   files without signing in and verify their checksums again. Close the
   issue and record the release and any outstanding
   [manual checks](VALIDATION.md) in the validation guide.

## Record the memory readings

Add both `measure` artifacts to [the memory data](performance/memory.json)
in the release documentation pull request, newest release first. Compare
TextPier with the previous release on the same runner image. If the
headline figure rose by more than 15%, wait for review before merging the
documentation update. Run `node tools/render-memory.mjs` to refresh the
[table and chart](PERFORMANCE.md) and the README.

To measure a published version again, run the Release workflow manually
with its release tag as the version input. Include a check to run
`tools/measure-memory.ps1 -Running` after a normal day of use in the
installed-build issue. Add paired readings to the data file with the source
`my PC, phone paired` when I have them.

## Update the winget manifests

Keep all three manifests under `packaging/winget/` on the latest published
release while preparing the next version. The release check reads that version
from GitHub.

After publication, set `PackageVersion` and `ReleaseNotesUrl` for the new
release. Add an installer entry for each published setup architecture with
its `InstallerUrl` and verified `InstallerSha256` from `SHA256SUMS.txt`.
Run `winget validate packaging/winget/` and test the local
manifest on a test Windows user. Submit the verified manifests to the
[winget package repository](https://github.com/microsoft/winget-pkgs).

## Update the Scoop manifest

After publishing, put the verified public ZIPs and `SHA256SUMS.txt` in the
same folder. Generate `bucket/textpier.json` for the release record.

```powershell
node tools/check-release.mjs --write-scoop-manifest vX.Y.Z path-to-release-files
```

Check both URLs and hashes. If Scoop is installed, query the new version
with its [checkver script](https://github.com/ScoopInstaller/Scoop/wiki/App-Manifest-Autoupdate).
The manifest preserves the portable `data` folder between Scoop updates.
