<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="TextPier icon" width="96" height="96">
</p>
<h1 align="center">TextPier</h1>
<p align="center"><strong>An unofficial Windows desktop app for Google Messages for Web.</strong></p>
<p align="center">
  <a href="https://textpier.com">textpier.com</a> ·
  <a href="docs/INSTALL.md">Install</a> ·
  <a href="docs/DEVELOPMENT.md">Development</a> ·
  <a href="PRIVACY.md">Privacy</a> ·
  <a href="CHANGELOG.md">What changed</a>
</p>
<p align="center">
  <a href="https://github.com/The-Minion-oOo/TextPier/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/The-Minion-oOo/TextPier/ci.yml?branch=main&amp;style=flat-square&amp;label=CI" alt="CI status"></a>
  <a href="https://github.com/The-Minion-oOo/TextPier/releases/latest"><img src="https://img.shields.io/github/v/release/The-Minion-oOo/TextPier?style=flat-square" alt="Latest release"></a>
  <a href="https://github.com/The-Minion-oOo/TextPier/releases"><img src="https://img.shields.io/github/downloads/The-Minion-oOo/TextPier/total?style=flat-square" alt="Total downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="MIT license"></a>
  <a href="docs/INSTALL.md"><img src="https://img.shields.io/badge/Windows-10%20%2F%2011-blue?style=flat-square" alt="Windows 10 and 11"></a>
  <a href="docs/DEVELOPMENT.md"><img src="https://img.shields.io/badge/Rust-Tauri%20v2-orange?style=flat-square" alt="Rust and Tauri v2"></a>
</p>

## What it is

TextPier opens the official Google Messages for Web page in its own Windows
window. Pair your phone from that page as you would in a browser. I’m building
for Windows 10 and 11 first. The project is in early development.

## How it works

```mermaid
flowchart LR
    A[TextPier window] --> B[WebView2]
    B --> C[Google Messages for Web]
    B --> D[Local pairing profile]
    B -->|Other HTTPS links| E[Default browser]
```

## What it does

- Opens Messages for Web in a dedicated window.
- Keeps your pairing profile on your computer between launches.
- Keeps Messages and supported sign-in pages in the app and opens other HTTPS
  links in your default browser.
- Focuses the existing window when you launch TextPier again.
- Keeps running in the Windows tray when you close its window. Use **Quit TextPier** to exit.
- Shows unread counts on the taskbar and in the tray tooltip.
- Shows Windows notifications when the window is in the background. Turn off
  **Show message previews** in the tray menu to hide the sender and text.
- Remembers the window size and position and follows the Windows theme.
- Uses **Ctrl+Alt+Shift+M** to show or hide the window. Enable **Start at login** to
  launch it in the tray when you sign in.
- Checks GitHub Releases for updates starting in v0.2.0. Choose **Install** to
  apply a signed update or turn off automatic checks in the tray.

Click the tray icon to show or hide the window. Right-click it to reload
Messages, change the shortcut or startup preference, open **About TextPier**,
or quit.

## Private and light

I use Windows’ WebView2 runtime, so there’s no bundled browser. TextPier has no
analytics, telemetry or backend. Only Messages for Web can send unread counts
and notification previews to the app. Read the [privacy policy](PRIVACY.md) and
[architecture notes](docs/ARCHITECTURE.md).

See the [Google sign-in notes](docs/SECURITY.md#google-sign-in) before pairing.

## Get started

TextPier requires x64 Windows 10 version 1809 or later, or Windows 11.
The installer downloads WebView2 if it is missing.

### Install

Download [TextPier v0.1.1](https://github.com/The-Minion-oOo/TextPier/releases/tag/v0.1.1).
Choose the setup executable for a per-user install or the MSI for Windows
Installer deployment. The [install guide](docs/INSTALL.md) covers SHA-256
checksums, build provenance and phone pairing. The website at
[textpier.com](https://textpier.com) links to the same GitHub release.

## Building

Install [Rust stable](https://rustup.rs/) and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), then run:

```powershell
cargo install tauri-cli --version "^2" --locked
cargo tauri build --config src-tauri/tauri.unsigned.conf.json
```

See [Development](docs/DEVELOPMENT.md) for the full checklist.

## License and disclaimer

TextPier is available under the [MIT license](LICENSE).

TextPier is not affiliated with, endorsed by or sponsored by Google LLC.
Google and Google Messages are trademarks of Google LLC.
