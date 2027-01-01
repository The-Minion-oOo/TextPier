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

I published [TextPier v0.6.1](https://github.com/The-Minion-oOo/TextPier/releases/tag/v0.6.1)
on 2027-01-01 (UTC). GitHub locks the release files and tag. Every public
download matched its draft and the checksums covered all nine other files.
I checked the installers, portable ZIPs and update manifest against the
[tagged build attestations](https://github.com/The-Minion-oOo/TextPier/actions/runs/53096425573).
Both setup signatures matched v0.6.1 and the updater key. The Windows on Arm
runner installed the ARM64 setup and launched TextPier with WebView2.

Temporary settings files covered failed saves, retries and second account
cleanup. The lock tests simulated Windows Hello availability. I checked
the save warning and About requests in all nine languages with sample data.

I haven't installed v0.6.1 with my phone paired or checked Windows Hello
on an installed copy. The [installed-build checklist](https://github.com/The-Minion-oOo/TextPier/issues/262)
includes the upgrade from v0.6.0 and the remaining account and notification checks.

See [earlier checks](https://github.com/The-Minion-oOo/TextPier/blob/v0.6.0/docs/VALIDATION.md#current-state)
for previous releases.

## Known limits

- TextPier depends on Google's web page. If Google changes it, sign-in or
  pairing can break, or the unread badge and toasts can stop updating.
- Windows reports clicks on visible toast banners to TextPier. Clicks from
  Notification Center do not reach the app.
- The v0.6.1 installers have no Windows publisher signature yet. SmartScreen
  may warn on first run. [#7](https://github.com/The-Minion-oOo/TextPier/issues/7)
  tracks Authenticode signing.
