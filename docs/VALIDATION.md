# Validation

I use Windows CI to check the code and a PC with a paired phone to check the
installed app.

## Automated checks

On every push and pull request to `main`, CI on Windows runs rustfmt, Clippy
with warnings denied, the Rust and release-check tests, the documentation link
check and the writing style check. The Rust tests cover navigation, command
origin, settings, badge rendering, preview validation and toast rate limiting.
The release workflow builds the MSI and NSIS installers from the tagged commit.

These checks don't open the app, load Google's page or pair a phone.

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
- **Ctrl+Alt+Shift+M** restores TextPier when another app is active and hides it
  when it is focused, and the tray switch disables the shortcut;
- **Start at login** starts off, and after I enable it and sign out and sign
  in again, TextPier loads in the tray without showing its window;
- TextPier restores size and maximized state, centers on the primary
  display after I disconnect the display with its saved position, and
  follows changes to the Windows light or dark theme;
- **Reload** keeps the pairing, and **About TextPier** shows the installed
  version and opens the project page from its button;
- uninstalling removes the app, and deleting the app data folder removes the
  pairing.

Screenshots for reports use the signed-out pairing screen with the QR code
hidden, or made-up data.

## v0.1.0

- **Automated checks.** Rust, release metadata, and docs checks run before the
  release workflow builds packages.
- **Local build.** Built both x64 installers. Installed the NSIS setup for the
  current user, opened the signed-out pairing page and uninstalled TextPier.
- **Manual checks.** I still need to test the draft installers on a clean
  Windows account, pair my phone, and check unread counts and toasts.

## Known limits

- TextPier depends on Google's web page. If Google changes it, sign-in or
  pairing can break, or the unread badge and toasts can stop updating.
- The notification plugin reports banner clicks on Windows. It does not
  report clicks from Notification Center.
- Early installers are unsigned, so Windows SmartScreen warns on first run.
