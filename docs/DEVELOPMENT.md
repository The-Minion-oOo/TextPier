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

Regenerate icons from the [source SVG](../assets/icon.svg) with
`cargo tauri icon assets/icon.svg`.

## Website

The [textpier.com](https://textpier.com) site is the static page in `site/`.
It has no build step, cookies or third-party requests. Its one script,
`theme.js`, saves the visitor's light or dark choice in the browser's local
storage. Without a saved choice, the page follows the system theme. The
`Website` workflow publishes `site/` to GitHub Pages when a change to it
reaches `main`. To preview it, run `python -m http.server 8765` from `site/`
and open `http://127.0.0.1:8765/`.

The download button points to the latest GitHub release, so a release doesn't
need a site change. Cloudflare hosts the DNS for `textpier.com`. The domain is
verified for GitHub Pages on the maintainer's account.

## Making a change

Keep each change to one scope. When behavior changes, update the matching docs
and the `Next release` section of the [changelog](../CHANGELOG.md) in the same
change, and list the checks you ran. The current plan is in the
[roadmap](ROADMAP.md).
