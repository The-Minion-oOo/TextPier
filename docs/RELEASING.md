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
   The `build` job checks the tag and builds both installers with a read-only
   token. Only the build step receives the repository secret
   `TAURI_SIGNING_PRIVATE_KEY` and an empty
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. It uploads the installers and the
   setup executable's `.sig` file. Keep a private backup of the signing key
   outside the repository.
   The `release` job writes `latest.json` and `SHA256SUMS.txt`, attests both
   installers and the manifest, then attaches the files to a draft.
5. Download all draft assets. Check the filenames, versions and release
   notes. Confirm `latest.json` lists the release version, the setup
   executable's GitHub download URL, the signature from its `.sig` file and
   the tagged changelog's bullets.
   Verify the checksums and the attestations for both installers and the
   manifest using the [install guide](INSTALL.md#download-and-check).
6. Publish the draft as Latest after those checks pass. Download the public
   files without signing in and verify their checksums again. Close the
   issue and record the release and any outstanding
   [manual checks](VALIDATION.md) in the validation guide.

## Update the winget manifests

In the release PR, bump `PackageVersion` in all three files under
`packaging/winget/` and set `InstallerUrl` and `ReleaseNotesUrl` to the
new tag. The release check compares all three versions with the Cargo version.
Set `InstallerSha256` to 64 zeroes until the release workflow builds the setup
file.

After publication, replace the placeholder with the verified x64 setup hash
from `SHA256SUMS.txt`. Run `winget validate packaging/winget/` and test the
local manifest on a test Windows user. Submit the verified manifests to the
[winget package repository](https://github.com/microsoft/winget-pkgs).
