# Development

| Tool | Requirement |
| --- | --- |
| Windows | Windows 10 or 11 with the Edge WebView2 Runtime |
| Rust | Stable 1.98 or later with rustfmt and Clippy |
| C++ build tools | Visual Studio Build Tools with Desktop development with C++ |
| Tauri CLI | Version 2 |
| Node.js | Version 22 or later for the docs check |

See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for
Windows setup. Install the CLI with `cargo install tauri-cli --version "^2" --locked`.
There’s no npm project or frontend build.

## Common commands

Run these from the repository root.

```powershell
cargo fmt --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
node tools/check-docs.mjs
node tools/check-style.mjs
cargo tauri dev
cargo tauri build --config src-tauri/tauri.unsigned.conf.json
```

This build produces the MSI and setup executable without signing them for the
updater. The [release workflow](RELEASING.md) signs the release artifacts.

## Logo and icons

The [logo page](LOGO.md) explains the design. The [large](../assets/icon.svg)
and [small](../assets/icon-small.svg) drawings share one `icon.ico`. Rebuild
them from the repository root, then delete the `android` and `ios` folders
that Tauri adds to `src-tauri/icons/`.

```powershell
$png = Join-Path $env:TEMP 'textpier-icons'
cargo tauri icon assets/icon.svg
cargo tauri icon assets/icon.svg --png 48,64,256 --output $png/full
cargo tauri icon assets/icon-small.svg --png 16,20,24,32 --output $png/small
node tools/build-icon.mjs $png/full $png/small
Copy-Item assets/icon-small.svg site/icon.svg
Copy-Item src-tauri/icons/icon.png site/icon-512.png
```

Regenerate the [light](../assets/tray-light.svg) and [dark](../assets/tray-dark.svg)
taskbar variants from the repository root. TextPier loads the 32 px PNGs and
Windows scales them for the tray.

```powershell
cargo tauri icon assets/tray-light.svg --png 16,20,24,32 --output src-tauri/icons/tray-light
cargo tauri icon assets/tray-dark.svg --png 16,20,24,32 --output src-tauri/icons/tray-dark
```

## Website

The [textpier.com](https://textpier.com) site is the static page in `site/`.
It has no build step, cookies or third-party requests. Its one script,
`theme.js`, saves the visitor's light or dark choice in the browser's local
storage. Without a saved choice, the page follows the system theme. The
`Website` workflow publishes `site/` to GitHub Pages when a change to it
reaches `main`. To preview it, run `python -m http.server 8765` from `site/`
and open `http://127.0.0.1:8765/`.

Browsers and Cloudflare keep `style.css`, `theme.js` and `demo.js` for hours,
so their links in `index.html` end in a version such as `?v=674f3faa`. It
comes from the file's contents. After you edit one, `node tools/check-docs.mjs`
prints the new link to use.

The download buttons link to one version's setup on GitHub, so
[update them after each release](RELEASING.md#update-the-website-download).
Cloudflare hosts the DNS for `textpier.com`. The domain is
verified for GitHub Pages on the maintainer's account.

## README illustrations

The renderer captures the website's desktop illustration at a 1200 px
viewport. It uses the [feature panels](../tools/readme-preview.html) for the
720 px section images and renders the Overview and About tabs of the bundled
Settings page with example data. It captures both themes at double resolution and uses Oxipng
for lossless compression when an image exceeds its size limit. All messages
in the illustrations are made up.

```powershell
$renderTools = Join-Path $env:TEMP 'textpier-readme-render'
npm install --prefix $renderTools --no-audit --no-fund --package-lock=false playwright-core@1.65.2
node (Join-Path $renderTools 'node_modules/playwright-core/cli.js') install firefox
cargo install oxipng --version 9.1.5 --locked
node tools/render-readme.mjs $renderTools
```

The PNGs go to `docs/images/`. To refresh the
[social preview](images/social-preview.png) as well, add
`--social` after `$renderTools`. The website uses a copy at
`site/social-preview.png`. Upload the social preview under **Settings →
General → Social preview** in the GitHub repository.

## Installer artwork

Edit the [installer SVGs](../assets/installer/) and use the same Chrome and
Playwright setup as the README illustrations.

```powershell
node tools/render-installer-art.mjs $renderTools
```

The script embeds the [app icon](../assets/icon.svg) and writes 24-bit BMPs
beside the SVGs. The NSIS header is 150 × 57 and its sidebar is 164 × 314.
The WiX banner is 493 × 58 and its dialog background is 493 × 312.
Keep the text area of each image light. Windows scales the bitmaps with
the installer dialogs.

## Making a change

Keep each change to one scope. When behavior changes, update the matching docs
and the `Next release` section of the [changelog](../CHANGELOG.md) in the same
change, and list the checks you ran. The current plan is in the
[roadmap](ROADMAP.md).
