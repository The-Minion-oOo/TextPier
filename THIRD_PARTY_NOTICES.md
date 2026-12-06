# Third-party notices

TextPier is licensed under the [MIT License](LICENSE). These are the main Rust
crates used to build and run it. The [lockfile](Cargo.lock) records exact
versions and transitive dependencies. The linked crate sources contain their
license terms and notices.

| Crate | License |
| --- | --- |
| [tauri](https://crates.io/crates/tauri) | Apache-2.0 or MIT |
| [tauri-build](https://crates.io/crates/tauri-build) | Apache-2.0 or MIT |
| [tauri-plugin-global-shortcut](https://crates.io/crates/tauri-plugin-global-shortcut) | Apache-2.0 or MIT |
| [tauri-plugin-log](https://crates.io/crates/tauri-plugin-log) | Apache-2.0 or MIT |
| [tauri-plugin-opener](https://crates.io/crates/tauri-plugin-opener) | Apache-2.0 or MIT |
| [tauri-plugin-single-instance](https://crates.io/crates/tauri-plugin-single-instance) | Apache-2.0 or MIT |
| [tauri-plugin-updater](https://crates.io/crates/tauri-plugin-updater) | Apache-2.0 or MIT |
| [tauri-plugin-window-state](https://crates.io/crates/tauri-plugin-window-state) | Apache-2.0 or MIT |
| [sha2](https://crates.io/crates/sha2) | Apache-2.0 or MIT |
| [rfd](https://crates.io/crates/rfd) | MIT |
| [winreg](https://crates.io/crates/winreg) | MIT |
| [log](https://crates.io/crates/log) | Apache-2.0 or MIT |
| [chrono](https://crates.io/crates/chrono) | Apache-2.0 or MIT |
| [regex](https://crates.io/crates/regex) | Apache-2.0 or MIT |
| [tokio](https://crates.io/crates/tokio) | MIT |
| [windows](https://crates.io/crates/windows) | MIT or Apache-2.0 |
| [windows-future](https://crates.io/crates/windows-future) | MIT or Apache-2.0 |
| [webview2-com](https://crates.io/crates/webview2-com) | MIT |

The Windows setup template comes from tauri-bundler 2.11.0 under its
[MIT license](src-tauri/windows/TAURI-LICENSE.md).

On Windows, the app uses the installed
[Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).
