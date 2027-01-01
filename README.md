<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="TextPier icon" width="96" height="96">
</p>
<h1 align="center">TextPier</h1>
<p align="center"><strong>An unofficial Windows desktop app for Google Messages for Web.</strong></p>
<p align="center">
  <a href="#download">Download</a> ·
  <a href="docs/INSTALL.md">Install guide</a> ·
  <a href="PRIVACY.md">Privacy</a> ·
  <a href="CHANGELOG.md" title="What changed">Changelog</a> ·
  <a href="https://textpier.com">textpier.com</a> ·
  <a href="docs/DEVELOPMENT.md">Development</a> ·
  <a href="docs/LOGO.md">Logo</a>
</p>
<p align="center">
  <a href="https://github.com/The-Minion-oOo/TextPier/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/The-Minion-oOo/TextPier/ci.yml?branch=main&amp;style=flat-square&amp;label=CI" alt="CI status"></a>
  <a href="https://github.com/The-Minion-oOo/TextPier/releases/latest"><img src="https://img.shields.io/github/v/release/The-Minion-oOo/TextPier?style=flat-square" alt="Latest release"></a>
  <a href="https://github.com/The-Minion-oOo/TextPier/releases"><img src="https://img.shields.io/github/downloads/The-Minion-oOo/TextPier/total?style=flat-square" alt="Total downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="MIT license"></a>
  <a href="docs/INSTALL.md"><img src="https://img.shields.io/badge/Windows-10%20%2F%2011-blue?style=flat-square" alt="Windows 10 and 11"></a>
  <a href="docs/INSTALL.md#download-and-check"><img src="https://img.shields.io/badge/build-provenance-15343c?style=flat-square" alt="Verify build provenance"></a>
</p>
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/images/hero-light.png">
    <img src="docs/images/hero-light.png" alt="TextPier illustration with a Mica title bar, tray menu, message notification and unread taskbar badge">
  </picture>
</p>
<p align="center"><sub>These illustrations use made-up messages. TextPier displays Google's own Messages for Web page, which looks different. <a href="https://textpier.com/#try">Try the controls on the website</a>.</sub></p>

TextPier adds a tray icon, an unread badge and Windows notifications for your texts.
It displays the official Google Messages for Web page in its own window.

## Download

<a href="https://github.com/The-Minion-oOo/TextPier/releases/latest"><img src="https://img.shields.io/badge/Download_for_Windows-15343c?style=for-the-badge" alt="Download TextPier for Windows"></a>

Choose the setup executable for a per-user install or the MSI for Windows Installer deployment.
When the release offers portable ZIPs, you can also run TextPier from an extracted folder or install it with Scoop. See the [portable install steps](docs/INSTALL.md#portable-zip).
TextPier runs on Windows 10 version 1809 or later and Windows 11. Choose x64 for an Intel or AMD PC. On Windows 11 on Arm, choose ARM64 when the release offers it. The native build avoids x64 emulation for better performance and battery life. The x64 build also runs under emulation. The installer downloads WebView2 if needed.

To install with WinGet, run this in PowerShell.

```powershell
winget install TextPier.TextPier
```

SmartScreen may warn about the unsigned installer.
See the [install guide](docs/INSTALL.md#download-and-check) to verify its SHA-256 and build attestation.

## Why not just a browser tab or installed web app?

| | **TextPier** | Edge or Chrome app | Browser tab |
| :--- | :---: | :---: | :---: |
| **Its own taskbar icon** | ✓ | ✓ | – |
| **Its own tray icon and menu** | ✓ | – | – |
| **Unread count on the taskbar** | ✓ | If the site adds it | – |
| **Buttons on the taskbar preview** | ✓ | – | – |
| **One shortcut to show or hide it** | ✓ | – | – |
| **Compact window that stays on top** | ✓ | – | – |
| **Copy code button in notifications** | ✓ | Sometimes | Sometimes |
| **Mute timer in notifications** | ✓ | – | – |
| **Its own quiet hours** | ✓ | – | – |
| **Windows Hello to open it** | ✓ Windows 11 | – | – |
| **Hides when Windows locks** | ✓ | – | – |
| **Second account** | Built in | Extra profile | Extra profile |
| **Start at login** | ✓ | ✓ | – |
| **Portable version** | ✓ | – | – |
| **macOS and Linux** | – | ✓ | ✓ |
| **Memory, phone paired** | **122 MB** | 630 MB in Edge | Not measured |

<sub>The memory row uses <a href="docs/PERFORMANCE.md">one v0.6.0 session on my PC</a>, excluding Edge's extensions. Windows 11 can add a copy button to some browser notifications.</sub>

See the [Edge web app features](https://learn.microsoft.com/en-us/microsoft-edge/progressive-web-apps/ux) and [Chrome web app features](https://support.google.com/chrome/answer/9658361).

## Features

### Window and tray

- Close the window to keep TextPier in the tray. Select **Quit TextPier** to exit.
- Launch TextPier again to focus the existing window.
- Find text in the open conversation with Ctrl+F.
- Choose a global shortcut to show or hide TextPier from any app.
- See the tray icon switch when the Windows taskbar changes between light and dark.
- Use a resizable compact window that stays above other apps, or keep the full-size window on top.
- TextPier menus and dialogs follow your Windows display language. English, Spanish, French, German, Brazilian Portuguese, Italian, Japanese, Simplified Chinese and Hindi are available.
- Keep your window position and size between launches and follow the Windows theme.
- Drop files on the window, as in a browser. Google Messages decides which ones it accepts.
- Use the Mica title bar on Windows 11 22H2 or later.
- Choose a text size in Settings and keep it between launches.
- Use the taskbar menu to open TextPier, switch compact mode, pause notifications, check for updates or quit.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/taskbar-dark.png">
    <img src="docs/images/taskbar-light.png" alt="TextPier taskbar preview with Pause and Compact icons next to the taskbar menu" width="720">
  </picture><br>
  <sub>Hover over the taskbar icon to pause notifications for one hour or switch to a compact window. Right-click for the taskbar menu.</sub>
</p>

### Notifications

- See a red dot on the tray icon while messages are unread, with the count on the taskbar and in the tray tooltip.
- Receive Windows notifications while the TextPier window is in the background.
- See a generic notification when the unread count rises in the background and TextPier receives no page notification for the rise.
- Keep the latest notification for each sender title. TextPier clears its notifications when the unread count drops to zero.
- Copy a one-time code from its notification when message previews are on.
- Choose a duration on a notification with a sender preview, then select **Mute**. Choose one hour, eight hours, until 08:00 tomorrow or always. The conversation still counts as unread.
- Turn off **Show message previews** to hide the sender and message text from new notifications.
- Set **Quiet hours** in Settings for a daily schedule or use **Pause notifications** from the tray. Unread counts still update.
- Choose the default Windows sound, the message sound or silence.
- Turn on **Flash the taskbar button** to notice messages while the window is open behind other apps.
- Get a notification when TextPier goes back to the pairing page, so texts don't stop without a sign.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/toast-dark.png">
    <img src="docs/images/toast-light.png" alt="TextPier notification with Copy code, Mute and an open picker showing four mute durations" width="720">
  </picture><br>
  <sub>Copy a one-time code or choose how long to mute a conversation.</sub>
</p>

### Settings

- **Overview:** see unread counts, today's quiet hours and muted conversations, or pause notifications for an hour.
- **Notifications:** choose previews, sound, taskbar flashing, quiet hours and which conversations to unmute.
- **Window:** change text size, the Mica title bar, lock-screen behavior, the show or hide shortcut and start at login.
- **Privacy:** choose when the Windows Hello lock engages.
- **Accounts:** turn the second account on or off, or remove its pairing and browsing data.
- **About:** check for updates, copy diagnostic details, open the log folder, or clear cached content and reload an account while keeping its pairing.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.png">
    <img src="docs/images/settings-light.png" alt="TextPier Settings overview with two unread messages, overnight quiet hours and two muted conversations" width="720">
  </picture><br>
  <sub>Open Settings from the tray to see what's quiet, what's muted and what's waiting.</sub>
</p>

### Privacy and security

- Keep your pairing in a local WebView2 profile across restarts.
- Sign in on Google's own page inside TextPier.
- Open **Second account** from the tray to pair a different phone or sign in with another Google account.
- Hide TextPier automatically when Windows locks.
- Require Windows Hello at launch and when opening a new account window on Windows 11. Choose when it locks again in Settings, or select **Lock now** from the tray. Notification previews stay off while the lock is on. If Windows Hello is unavailable, TextPier stays locked. Open it again to retry.
- Open other HTTPS links in the default browser.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/accounts-dark.png">
    <img src="docs/images/accounts-light.png" alt="Two TextPier account windows, a second-account notification and an illustrated Verify button" width="720">
  </picture><br>
  <sub>Each account opens in its own window. Windows Hello can lock access to TextPier.</sub>
</p>

### Updates

- Check GitHub Releases on startup at most once every 24 hours, or check from the tray.
- Read **What's new** before choosing **Install**, **Later** or **Release notes**.
- Install only after you choose **Install** and TextPier verifies the update signature.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/update-dark.png">
    <img src="docs/images/update-light.png" alt="TextPier update dialog with release notes next to the About tab in Settings and its Open log folder button" width="720">
  </picture><br>
  <sub>Read the changes before installing. The About tab shows your version and update status.</sub>
</p>

### Tray menu and shortcuts

| Item | Action |
| --- | --- |
| Left-click the tray icon | Show or hide the window. Right-click to open the menu. |
| **Open TextPier** or **Reload** | Open or reload the last-used Messages window. |
| **Find in conversation…** | Open the find bar in the last-used Messages window. |
| **Compact window** | Move the last-used window to the bottom-right of its display and keep it on top. Turn this off to restore its previous layout. |
| **Keep on top** | Keep the last-used window above other apps. Compact mode always stays on top. |
| **Pause notifications** | Pause for an hour or until 08:00 tomorrow. Select the active pause to end it. |
| **Second account** | Open or close the second window. Turning it off keeps the pairing. |
| **Lock now** | Hide and lock every account window and close Settings. The item appears while the Windows Hello lock is on. |
| **Settings…** | See unread counts, quiet hours and mutes, and change preferences. Verify with Windows Hello first if an account window is locked. |
| **Check for updates** | Check GitHub Releases now. |
| **About TextPier** | Open Settings on the About tab, with the installed version, last update result and copyable diagnostics. Open the local log folder from here. |
| **Quit TextPier** | Exit the app. |

In a Messages window, press <kbd>Ctrl</kbd>+<kbd>F</kbd> to open WebView2’s find
bar. In its search field, press <kbd>Enter</kbd> for the next match and
<kbd>Shift</kbd>+<kbd>Enter</kbd> for the previous match, or use the bar’s
arrow buttons. Press <kbd>Esc</kbd> to close
the bar. The find bar needs a WebView2 runtime with Find support.

Use <kbd>Ctrl</kbd>+<kbd>+</kbd> or <kbd>Ctrl</kbd>+<kbd>−</kbd> to change the
size for the current page. <kbd>Ctrl</kbd>+<kbd>0</kbd> and **Reload** restore
the size saved in Settings.

Right-click TextPier's taskbar button to open the app, switch compact mode,
pause notifications for one hour, check for updates or quit. When the second
account is enabled, choose **Open second account** from the same menu.

Hover over the taskbar button to see the preview for each Messages window.
Use its buttons to pause notifications for one hour, resume them during a
pause, or switch that window between compact and normal size.

The default show or hide shortcut is <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/tray-dark.png">
    <img src="docs/images/tray-light.png" alt="TextPier tray menu with window, notification, account, Settings and update actions" width="720">
  </picture><br>
  <sub>Right-click the tray icon to open TextPier's controls even when its window is closed.</sub>
</p>

## Pair your phone

1. In Google Messages on your Android phone, tap your profile picture and choose **Device pairing**.
2. Open TextPier and sign in with the same Google Account you use on your phone.
3. On your phone, tap the emoji that matches the one in the TextPier window.

See the [pairing guide](docs/INSTALL.md#pair-your-phone) and [Google sign-in notes](docs/SECURITY.md#google-sign-in).

## Private and light

I use Windows' WebView2 runtime, so there's no bundled browser. TextPier has no backend, analytics, telemetry or crash upload.
WebView2 keeps your pairing and browsing data on your PC. TextPier keeps no separate message history.
Windows may retain notification previews in Notification Center.

<!-- memory-summary:start -->

On the same x64 Windows runner, v0.6.0 used 96.4 MB and the Edge app used 100.2 MB for signed-out Messages. On my PC with my phone paired, v0.6.0 used 122 MB while the Edge app used 630 MB without its extensions. See the [memory measurements](docs/PERFORMANCE.md).

<!-- memory-summary:end -->

### How it works

```mermaid
flowchart LR
    A[TextPier window] --> B[WebView2]
    B --> C[Google Messages for Web]
    B --> D[Local WebView2 profile]
    B -->|Unread count and notification| E[Windows badge and notifications]
```

Only the official Messages page can pass an unread count or notification to TextPier.
See [Privacy](PRIVACY.md) and [Architecture](docs/ARCHITECTURE.md).

## FAQ

### What should I try if Messages gets stuck?

Choose **Reload** in the tray. If the page still shows an old version or
stops responding, open **Settings → Troubleshooting** and choose
**Clear cache and reload…** for the affected account. Confirm to clear its
cached files and reload Messages. This keeps your phone pairing.

### Is TextPier official?

It's an independent app that displays Google's official Messages for Web client. See the [disclaimer](#license-and-disclaimer).

### Where do I sign in?

Sign in on Google's page within the app. Google's sign-in pages cannot call TextPier commands.
Verify your installer before entering your credentials. See [how TextPier handles sign-in](docs/SECURITY.md#google-sign-in).

### Why isn't there a QR code?

Google has removed QR pairing in the US. Where QR pairing is unavailable, pair with your Google Account and match the emoji.
See the [pairing guide](docs/INSTALL.md#pair-your-phone).

### Does TextPier work when I travel?

Yes, where Google Messages is reachable. TextPier uses no location checks.
Your existing pairing can keep working as long as your phone and PC are online.
Messages won't load where access to Google is blocked.

Google decides whether to offer account sign-in or QR pairing in your region
and may finish sign-in on a country-specific Google address. If a **Verify
it's you** check leads to repeated returns to Messages, TextPier opens
Google My Account in your browser on the next follow-up after three returns
within a minute.

Quiet hours follow your PC's time zone. TextPier's menus and dialogs follow
the Windows display language. Updates come from GitHub Releases.

### Will I lose my login when updating?

The setup keeps your WebView2 profile during an in-place update.
You may need to pair again if Google has ended your session. See [Updating](docs/INSTALL.md#updating).

### How do I uninstall and remove my data?

Uninstall from Windows Settings. To remove the pairing, select **Delete app data** in setup's uninstaller
or follow the [manual cleanup steps](docs/INSTALL.md#uninstall-and-remove-local-data).

### Does it work on macOS or Linux?

TextPier currently ships for Windows. See the [roadmap](docs/ROADMAP.md#status) for platform plans.

## Building from source

Install [Rust stable](https://rustup.rs/) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), then run:

```powershell
cargo install tauri-cli --version "^2" --locked
cargo tauri build --config src-tauri/tauri.unsigned.conf.json
```

See [Development](docs/DEVELOPMENT.md) for the full checklist.

## License and disclaimer

TextPier is available under the [MIT license](LICENSE).

TextPier is not affiliated with, endorsed by or sponsored by Google LLC.
Google and Google Messages are trademarks of Google LLC.
