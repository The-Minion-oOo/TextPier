# Validation

I use Windows CI to check the code and a PC with a paired phone to check the
installed app.

## Automated checks

On every push and pull request to `main`, CI on Windows runs rustfmt, Clippy
with warnings denied, the Rust and release-check tests, the documentation link
check and the writing style check. The Rust tests cover navigation, command
origin, settings, badge rendering, preview validation and toast rate limiting.
The release workflow builds the MSI and NSIS installers from the tagged commit.

Pull request CI doesn't open the app, load Google's page or pair a phone.

## Manual checks before a release

I install the release's installer on my PC and check:

- the signed-out pairing page loads in the TextPier window;
- after pairing my phone, the session survives closing and reopening the app;
- a second launch focuses the existing window instead of opening another;
- an external HTTPS link opens in my default browser;
- a link that opens a new window stays in TextPier only for allowed Google
  pages;
- closing the window hides it, the tray hint shows once, and the tray menu
  can restore or quit the app;
- a message on my phone updates the taskbar and tray count, and opening it
  clears the unread count;
- a message shows a toast with the TextPier name and icon while the window
  is hidden and stays quiet while the window is focused;
- clicking an on-screen toast restores and focuses the window;
- turning off **Show message previews** hides the sender and text in the next
  toast and stays off after restarting TextPier;
- the shortcut chosen in **Show or hide shortcut** restores TextPier when
  another app is active and hides it when focused. **Off** disables the shortcut;
- **Start at login** starts off, and after I enable it and sign out and sign
  in again, TextPier loads in the tray without showing its window;
- TextPier restores size and maximized state, centers on the primary
  display after I disconnect the display with its saved position, and
  follows changes to the Windows light or dark theme;
- **Reload** keeps the pairing, and **About TextPier** shows the installed
  version, follows the Windows theme and copies the diagnostic details;
- uninstalling removes the app, and deleting the app data folder removes the
  pairing.

Screenshots for reports use the signed-out pairing screen with the QR code
hidden, or made-up data.

## Current state

I published [TextPier v0.5.2](https://github.com/The-Minion-oOo/TextPier/releases/tag/v0.5.2)
on 2026-12-09 (UTC). The public downloads match `SHA256SUMS.txt`. The installers,
portable ZIPs and `latest.json` have attestations from the
[tagged release workflow](https://github.com/The-Minion-oOo/TextPier/actions/runs/48238504545).
The workflow confirmed the tag is on `main`, built without the updater signing
key and signed both setups in the release job. Both updater signatures match
the public setups, the embedded public key and v0.5.2. The Windows on Arm
runner installed the ARM64 setup and launched TextPier with WebView2.

I haven't checked v0.5.2 on my PC with my phone paired. The Copy code check for
a long one-time code message is in the
[v0.5.2 checklist](https://github.com/The-Minion-oOo/TextPier/issues/180).

I haven't checked v0.5.1 on my PC with my phone paired. The Windows Hello,
taskbar, clipboard and media checks are in the
[v0.5.1 checklist](https://github.com/The-Minion-oOo/TextPier/issues/161).

On a signed-out x64 Windows guest, I upgraded from v0.5.0 to v0.5.1 with the
MSI. The guest showed one installed app entry and TextPier started. The
portable build started with its own profile. An offline check of its Settings
page showed the Start at login warning when portable mode was on.

On v0.5.0 with my phone paired, I checked Windows Hello in Settings, the
notification mute picker and both taskbar preview buttons. Clearing the cache
and reloading kept my phone paired. See the
[v0.5.0 checklist](https://github.com/The-Minion-oOo/TextPier/issues/142).

I haven't tested v0.4.0 on my PC with two accounts paired. The Windows
Hello PIN, second-account and portable startup checks are in the
[v0.4.0 checklist](https://github.com/The-Minion-oOo/TextPier/issues/130).

I haven't checked v0.3.5 on my PC with my phone paired. The installed
notification, tray, taskbar, lock and About checks are in the
[v0.3.5 checklist](https://github.com/The-Minion-oOo/TextPier/issues/107).

I haven't repeated the paired-phone checks on v0.3.4. The installed Mica
and Copy code checks are in the [v0.3.4 checklist](https://github.com/The-Minion-oOo/TextPier/issues/102).

An in-place v0.2.1 setup test with disposable data kept the same install
folder, one installed-app entry, and both app-data folders.

The NSIS update from v0.1.0 kept the existing WebView2 profile. When I opened
v0.1.1, Messages loaded without asking me to sign in or pair again.

The **Check for updates** dialog showed v0.2.0 and v0.2.1. I chose **Install**,
and TextPier restarted on v0.2.1 with my Google session still active.

Through v0.3.2, I checked TextPier on my PC with my phone paired. The unread
badge and tray tooltip updated. Toasts showed the TextPier name and icon,
and clicking one restored the window. The tray menu, About box and shortcut
from another app worked.
Start at login worked after signing out and back in, and the window returned
to the remaining display after I disconnected one.

I installed and paired on a clean Windows account. A fresh Google sign-in
returned to Messages, including one that finished on a country Google
address. The in-app update worked and showed **What's new**. While TextPier
was hidden, the tray and overflow icons matched the taskbar in Light, Dark
and both Custom combinations. See the
[hands-on checklist](https://github.com/The-Minion-oOo/TextPier/issues/34).

## Known limits

- TextPier depends on Google's web page. If Google changes it, sign-in or
  pairing can break, or the unread badge and toasts can stop updating.
- Windows reports clicks on visible toast banners to TextPier. Clicks from
  Notification Center do not reach the app.
- Early installers are unsigned, so Windows SmartScreen warns on first run.
