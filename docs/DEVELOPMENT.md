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
cargo tauri build
```

Regenerate icons from the [source SVG](../assets/icon.svg) with
`cargo tauri icon assets/icon.svg`.

## Work briefs

Start with [AGENTS.md](../AGENTS.md) and the active
[numbered brief](briefs/README.md). Keep changes within the brief, update the
matching docs and changelog for behavior changes, and report the checks you
ran. I update brief statuses after review and handle commits and publication.
