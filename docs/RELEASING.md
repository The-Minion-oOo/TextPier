# Releasing

I prepare each release in an issue and a pull request. I review the diff
after CI passes, merge it with a merge commit and check CI on that commit.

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
   The build matrix checks that the tag points to a commit on `main` and
   builds the MSI, setup and portable ZIP for x64 and ARM64 with a read-only
   token. The ARM64 runner checks the installed binary and starts TextPier.
   The `sign` job receives only the two setups and the updater key, and its
   token has no repository permissions. It binds each signature to the version.
   The `release` job verifies both signatures before writing `latest.json` and
   `SHA256SUMS.txt`, attesting the files and attaching them to a draft. Keep a private backup of the key outside the
   repository.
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

## Record memory use

Run the [memory workflow](../.github/workflows/memory.yml) three times for the
new release and three times for the previous release on the same day.
Download the records for both runner architectures. Run
`tools/measure-memory.ps1 -Running -Output <record-file>` on my PC if
TextPier is open with a phone paired. Add the readings to their matching
release in [the memory data](performance/memory.json), newest release first. Run
`node tools/render-memory.mjs` to update the [table and chart](PERFORMANCE.md)
and README in the release documentation PR.

For each runner image, compare the median signed-out TextPier memory for the
two releases, separately for the open window and the tray. Use only these
same-day medians for the 15% check. If either new median rises by more than
15%, report both values and leave the documentation PR open.

To check an ARM64 increase, enter the new tag in `version` and the previous
tag in `compare_with`. Three ARM64 runners each measure both releases twice.
Runners 1 and 3 start with the older version and runner 2 starts with the
newer one. Each runner reverses the order in the second round, uninstalls
after each measurement and uses fresh profiles throughout.

Each artifact groups the usual `memory.json` and all three trials in
`trials.json` by round and version. For each version, average the two
rounds on each runner, then take the median across the three runners.
Apply the same 15% limit to the open and tray medians. Report both rounds
alongside the original results.

For a closer look at an open-window difference, select `profile_open` with
both tags. Four ARM64 runners alternate the order over four rounds. Each
install opens the window once. The ten samples in `open.json` include
private bytes and private working set by process role, plus available
system memory. Compare `samples` with `laterSamples`, which start 90 seconds
later. `initialStable` and `laterStable` show which windows stayed within
the 2% check. A notice in the release run flags drift without replacing
the original median. Keep the full open and tray runs for the release check.

## Update the website download

After publication, set the version in every setup link in
[site/index.html](../site/index.html). The release check fails until each one
points to the latest published x64 setup.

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
