# TextHarbor

**An unofficial, lightweight desktop app for [Google Messages for Web](https://messages.google.com/web), built with Rust and [Tauri v2](https://v2.tauri.app/).**

> TextHarbor is an independent open-source project. It is **not affiliated with, endorsed by, or sponsored by Google LLC**. "Google" and "Google Messages" are trademarks of Google LLC.

> 🚧 **Status: early development.** No release is available yet.

## What it is

TextHarbor opens the official Google Messages for Web page in its own native window. Inside that window it adds what a browser tab lacks:

- 🗂️ **Its own app window and taskbar icon**, separate from your browser
- 📥 **Close to tray**: keeps running in the background so you don't miss messages
- 🔴 **Unread badge** on the taskbar icon and tray
- 🔔 **Native Windows notifications**; click one to jump to the conversation
- ⌨️ **Global hotkey** (`Ctrl+Alt+M`) to show or hide the window
- 🚀 **Optional start at login**
- 🔗 External links open in your default browser
- 🪶 **Small**: uses the Microsoft Edge WebView2 engine built into Windows, with no bundled Chromium

TextHarbor does **not** reverse-engineer, intercept or automate Google's messaging service. You pair your phone with the official web client the same way you would in a browser.

## Privacy

TextHarbor has **no analytics, no telemetry, no accounts and no servers**. Your messages travel only between the app window and Google, as they would in a browser. See [PRIVACY.md](PRIVACY.md).

## Planned platforms

| Platform | Status |
|---|---|
| Windows 10/11 | First target |
| macOS / Linux | Later |

## Building from source

Requirements: [Rust](https://rustup.rs/) (stable) and the [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/).

Build instructions will be added once the first version lands.

## A note on installer warnings

Early releases will not be code-signed, so Windows SmartScreen may show "Windows protected your PC". Click **More info → Run anyway**. You can always build from source instead.

## License

[MIT](LICENSE)
