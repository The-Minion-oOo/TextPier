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
  <a href="docs/DEVELOPMENT.md">Development</a>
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
    <img src="docs/images/hero-light.png" alt="TextPier illustration with a Mica title bar, tray menu, message notification and unread taskbar badge" width="980">
  </picture>
</p>
<p align="center"><sub>Illustration with made-up messages. TextPier displays Google's own Messages for Web page, which looks different.</sub></p>

TextPier adds a tray icon, an unread badge and Windows notifications for your texts.
It displays the official Google Messages for Web page in its own window.

## Download

<a href="https://github.com/The-Minion-oOo/TextPier/releases/latest"><img src="https://img.shields.io/badge/Download_for_Windows-15343c?style=for-the-badge" alt="Download TextPier for Windows"></a>

Choose the setup executable for a per-user install or the MSI for Windows Installer deployment.
When the release offers portable ZIPs, you can also run TextPier from an extracted folder or install it with Scoop. See the [portable install steps](docs/INSTALL.md#portable-zip).
TextPier runs on Windows 10 version 1809 or later and Windows 11. Choose x64 for an Intel or AMD PC. On Windows 11 on Arm, choose ARM64 when the release offers it. The native build avoids x64 emulation for better performance and battery life. The x64 build also runs under emulation. The installer downloads WebView2 if needed.

<!-- Add the Windows Package Manager install option after catalog publication. -->

SmartScreen may warn about the unsigned installer.
See the [install guide](docs/INSTALL.md#download-and-check) to verify its SHA-256 and build attestation.

## Why not just a browser tab or installed web app?

| Feature | Browser tab | Edge or Chrome installed app | TextPier |
| --- | --- | --- | --- |
| Own window | Move the tab to a separate window | Yes | Yes |
| Close to tray | No dedicated tray menu | No dedicated tray menu | Yes |
| Unread badge on the taskbar | No separate taskbar icon | Partial, if the site supplies a badge | Yes |
| Native notifications with a privacy switch | Partial, site permissions control notifications | Partial, site permissions control notifications | Yes, with a switch to hide sender and text |
| Global show or hide shortcut | No built-in shortcut | No built-in shortcut | Yes |
| Start at login | No per-tab setting | Yes in Edge | Yes, opt in from the tray |
| Signed automatic updates | Browser and site update separately | Browser and site update separately | Automatic checks, signed install after you choose **Install** |

See the [Edge web app features](https://learn.microsoft.com/en-us/microsoft-edge/progressive-web-apps/ux) and [Chrome web app features](https://support.google.com/chrome/answer/9658361).

## Features

### Window and tray

- Close the window to keep TextPier in the tray. Select **Quit TextPier** to exit.
- Launch TextPier again to focus the existing window.
- Open **Second account** from the tray to pair a different phone or sign in with another Google account.
- Choose a global shortcut to show or hide TextPier from any app.
- See the tray icon switch when the Windows taskbar changes between light and dark.
- Use a resizable compact window that stays above other apps, or keep the full-size window on top.
- TextPier menus and dialogs follow your Windows display language. English, Spanish, French, German, Brazilian Portuguese, Italian, Japanese, Simplified Chinese and Hindi are available.
- Keep your window position and size between launches and follow the Windows theme.
- Use the Mica title bar on Windows 11 22H2 or later.
- Choose a text size from the tray and keep it between launches.
- Use the taskbar menu to open TextPier, switch compact mode, pause notifications, check for updates or quit.
- Hide TextPier automatically when Windows locks.
- Require Windows Hello to open TextPier on Windows 11. Choose when the lock engages from the tray.

### Notifications

- See a red dot on the tray icon while messages are unread, with the count on the taskbar and in the tray tooltip.
- Receive Windows notifications while the TextPier window is in the background.
- See a generic notification when the unread count rises in the background and TextPier receives no page notification for the rise.
- Keep the latest notification for each sender title. TextPier clears its notifications when the unread count drops to zero.
- Copy a one-time code from its notification when message previews are on.
- Choose **Mute for 1 hour** on a notification banner with a sender preview. The conversation still counts as unread.
- Turn off **Show message previews** to hide the sender and message text from new notifications.
- Set **Quiet hours** to pause toasts on a schedule or take a one-off break. Unread counts still update.
- Choose the default Windows sound, the message sound or silence.

### Updates

- Check GitHub Releases on startup at most once every 24 hours, or check from the tray.
- Read **What's new** before choosing **Install**, **Later** or **Release notes**.
- Install only after you choose **Install** and TextPier verifies the update signature.

### Privacy and security

- Keep your pairing in a local WebView2 profile across restarts.
- Sign in on Google's own page inside TextPier.
- Open other HTTPS links in the default browser.

<table>
  <tr>
    <td align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/tray-dark.png">
        <img src="docs/images/tray-light.png" alt="TextPier tray menu illustration" width="384">
      </picture><br><strong>Tray menu</strong>
    </td>
    <td align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/update-dark.png">
        <img src="docs/images/update-light.png" alt="Update dialog illustration showing the v0.4.0 changes" width="384">
      </picture><br><strong>What's new in an update</strong>
    </td>
  </tr>
  <tr>
    <td align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/about-dark.png">
        <img src="docs/images/about-light.png" alt="About TextPier window with update status and current settings" width="384">
      </picture><br><strong>About TextPier</strong>
    </td>
    <td align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/toast-dark.png">
        <img src="docs/images/toast-light.png" alt="TextPier notification illustration with Copy code and Mute for 1 hour buttons" width="384">
      </picture><br><strong>Windows notification</strong>
    </td>
  </tr>
</table>
<p align="center"><sub>Illustrations of TextPier's controls and a Windows notification with a made-up message.</sub></p>

## Tray menu and shortcuts

| Item | Action |
| --- | --- |
| Left-click the tray icon | Show or hide the window. Right-click to open the menu. |
| **Open TextPier** or **Reload** | Open or reload the last-used Messages window. |
| **Compact window** | Move the last-used window to the bottom-right of its display and keep it on top. Turn this off to restore its previous layout. |
| **Keep on top** | Keep the last-used window above other apps. Compact mode always stays on top. |
| **Mica title bar** | Use the Windows 11 backdrop on the title bar. On by default on Windows 11 22H2 or later. |
| **Hide when Windows locks** | Hide the window on lock. On by default. When you return, open it from the tray or with your shortcut. |
| **Lock with Windows Hello** | Require Windows Hello at launch, after 5 or 15 minutes hidden or idle, or every time the window opens. Keeps message previews off while enabled. |
| **Second account** | Open or close the second window. Turning it off keeps the pairing. |
| **Remove second account data…** | Close the second window and delete its local pairing and browsing data after you confirm. |
| **Show message previews** | Show or hide the sender and text in new notifications. |
| **Notification sound** | Choose **Windows default**, **Message** or **Silent**. Silent keeps the toast visible. |
| **Quiet hours** | Choose a daily range, pause for one hour or until 08:00 tomorrow. Select the active pause again to end it. |
| **Muted conversations** | See how many conversations are muted or choose **Unmute all**. |
| **Text size** | Set the default size for Messages to 90%, 100%, 110%, 125% or 150%. |
| **Show or hide shortcut** | Choose the keys that show or hide TextPier, or choose **Off**. The default is <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>. |
| **Start at login** | Open TextPier in the tray when you sign in to Windows. |
| **Check for updates** | Check GitHub Releases now. |
| **Check for updates automatically** | Enable or disable the startup check. |
| **About TextPier** | Show the installed version, last update result, settings and copyable diagnostics. |
| **Quit TextPier** | Exit the app. |

Use <kbd>Ctrl</kbd>+<kbd>+</kbd> or <kbd>Ctrl</kbd>+<kbd>−</kbd> to change the
size for the current page. <kbd>Ctrl</kbd>+<kbd>0</kbd> and **Reload** restore
the size saved in the tray menu.

Right-click TextPier's taskbar button to open the app, switch compact mode,
pause notifications for one hour, check for updates or quit. When the second
account is enabled, choose **Open second account** from the same menu.

## Pair your phone

1. In Google Messages on your Android phone, tap your profile picture and choose **Device pairing**.
2. Open TextPier and sign in with the same Google Account you use on your phone.
3. On your phone, tap the emoji that matches the one in the TextPier window.

See the [pairing guide](docs/INSTALL.md#pair-your-phone) and [Google sign-in notes](docs/SECURITY.md#google-sign-in).

## Private and light

I use Windows' WebView2 runtime, so there's no bundled browser. TextPier has no backend, analytics, telemetry or crash upload.
WebView2 keeps your pairing and browsing data on your PC. TextPier keeps no separate message history.
Windows may retain notification previews in Notification Center.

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
