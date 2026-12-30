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

I published [TextPier v0.6.0](https://github.com/The-Minion-oOo/TextPier/releases/tag/v0.6.0)
on 2026-12-30 (UTC). GitHub locks its files and tag against changes. The public downloads match the draft and SHA256SUMS.txt.
The installers, portable ZIPs and update manifest have attestations from the
[tagged release workflow](https://github.com/The-Minion-oOo/TextPier/actions/runs/52829737245).
Both updater signatures match the setups, the embedded public key and v0.6.0.
The Windows on Arm runner installed the ARM64 setup and launched TextPier
with WebView2.

In a signed-out build of the new Settings, the taskbar flash, pause and resume
saved, and About opened its tab from the tray. Every tab fits in all nine
languages with sample data.

I installed v0.6.0 over v0.5.9 on my PC and my settings stayed. I haven't
checked About behind Windows Hello. The
[v0.6.0 installed-build checklist](https://github.com/The-Minion-oOo/TextPier/issues/262)
lists these checks.

In a signed-out v0.5.9 test build, a dropped file reached a page that accepts
it, and a drop the page ignored left the window on Messages. The pairing check
followed simulated Messages addresses. Lock now appeared in the tray only with
the Windows Hello lock on.

I haven't installed v0.5.9 with my phone paired, dropped a photo into a real
conversation, opened a window after Lock now or seen the taskbar flash. The
[v0.5.9 installed-build checklist](https://github.com/The-Minion-oOo/TextPier/issues/252)
lists these checks.

I checked the v0.5.8 Settings and About pages in light and dark with sample data. I
haven't installed v0.5.8 with my phone paired. The
[v0.5.8 installed-build checklist](https://github.com/The-Minion-oOo/TextPier/issues/243)
covers the update and the new Settings text.

In a signed-out v0.5.7 test build, a malformed address that opened in v0.5.6 stayed
blocked. A damaged setting showed the recovery message and kept the other
settings.

I haven't checked v0.5.7 with my phone paired, the away lock after my PC
sleeps, or an installed update that clears a copied code. The
[v0.5.7 installed-build checklist](https://github.com/The-Minion-oOo/TextPier/issues/233)
lists these checks.

I haven't checked v0.5.6 with my phone paired. The
[v0.5.6 installed-build checklist](https://github.com/The-Minion-oOo/TextPier/issues/227)
covers updating from v0.5.5 and checking saved quiet hours and mute expiry.

I checked that Ctrl+F opens the native find bar in a signed-out build. I
haven't checked Find with my phone paired or seen the update logo in an
offer from an installed copy of v0.5.5. See the
[v0.5.5 installed-build checklist](https://github.com/The-Minion-oOo/TextPier/issues/206).

A synthetic notification check confirmed that v0.5.4 hides the digits and
Copy code puts only the test code on the clipboard. The paired-phone check
is in the [v0.5.4 checklist](https://github.com/The-Minion-oOo/TextPier/issues/197).

The x64 MSI upgraded v0.5.2 to v0.5.3 on a signed-out Windows runner, opened
TextPier with WebView2 and kept one installed app entry and its saved settings.
See the [x64 upgrade check](https://github.com/The-Minion-oOo/TextPier/actions/runs/48926330904).

On a signed-out x64 Windows guest, I upgraded from v0.5.0 to v0.5.1 with the
MSI. The guest showed one installed app entry and TextPier started. The
portable build started with its own profile. An offline check of its Settings
page showed the Start at login warning when portable mode was on.

In a separate signed-out portable test build of v0.5.1, I checked the Start
at login warning in Settings. The 125% text size took effect. Ctrl+Plus and
Ctrl+Minus changed the zoom, and Ctrl+0 returned it to the saved size.

On v0.5.0 with my phone paired, I checked Windows Hello in Settings, the
notification mute picker and both taskbar preview buttons. Clearing the cache
and reloading kept my phone paired. See the
[v0.5.0 checklist](https://github.com/The-Minion-oOo/TextPier/issues/142).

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
