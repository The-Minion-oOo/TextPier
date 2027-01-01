# Changelog

## Next release

## v0.6.1 — 2027-01-01

- Warn when settings changes haven't been saved and let you retry before quitting.
- Keep TextPier locked if Windows Hello is unavailable. Open TextPier again to retry.
- Remove second account mutes from the settings recovery copy when you confirm account removal.
- Read memory use in the background only when you open About, return to it or copy details.

## v0.6.0 — 2026-12-30

- Give Settings a new look with tabs, an overview and switches, in light and dark.
- Open About as a tab in Settings. If TextPier is locked, About now asks for Windows Hello.
- Pause or resume notifications from Settings.
- See unread counts, muted conversations and today's quiet hours in one place.
- Redraw the TextPier logo and tray icon so they stay clear at small sizes.

## v0.5.9 — 2026-12-29

- Let Messages take files dropped on the window.
- Add Lock now to the tray menu while the Windows Hello lock is on.
- Show a notification when a paired phone is no longer paired.
- Add a setting to flash the taskbar button for new messages.
- Warn once when a portable copy runs outside your user folder.

## v0.5.8 — 2026-12-23

- Make buttons and lists in Settings easier to see, and match the About window colors.
- Explain why message previews are off while the Windows Hello lock is on.
- Give the Ctrl+F tip its own place in Settings.
- Keep long choices readable in a narrow Settings window.

## v0.5.7 — 2026-12-23

- Block malformed web addresses that skipped the allowed site check.
- Keep Windows Hello lock settings when the settings file is damaged.
- Close Settings after the chosen time away, even if messages stay locked.
- Count time asleep toward the 5 and 15 minute lock.
- Hide every likely one-time code in a notification.
- Clear a copied code when an update installs.
- Mute long group names separately when they start the same way.
- Fix update checks and pauses after the PC clock was wrong.

## v0.5.6 — 2026-12-18

- Use Jiff to calculate quiet hours and mute expiry in the local time zone.
- Update Tauri, Serde and Tokio.

## v0.5.5 — 2026-12-16

- Find text in the open conversation with Ctrl+F.
- Show the TextPier logo in the Windows update offer.

## v0.5.4 — 2026-12-14

- Mask one-time code digits in notifications to prevent a duplicate Copy code button.

## v0.5.3 — 2026-12-11

- Fix JSON parser vulnerabilities in serde_json.
- Update the Windows bindings and random number library.

## v0.5.2 — 2026-12-09

- Find one-time codes in longer messages.
- Show memory in use in About TextPier.

## v0.5.1 — 2026-12-06

- Ask for Windows Hello at launch in every enabled lock mode.
- Keep window mode actions from showing hidden or locked windows.
- Deny web page clipboard reads and fix clearing copied codes.
- Keep the portable About window's files in the portable data folder.
- Protect notification and mute tags with a random per-installation salt.
- Sign setup executables after the build and require release tags on main.

## v0.5.0 — 2026-12-06

- Move preferences into a Settings window.
- Choose mute durations and unmute in Settings.
- Pause notifications or switch size from the taskbar preview.
- Clear the cache and reload while keeping your pairing.
- Open the log folder from About TextPier.

## v0.4.0 — 2026-12-06

- Lock TextPier with Windows Hello and hide message previews while the lock is on.
- Open a second Messages account with its own window and pairing profile.
- Install the native ARM64 build on Windows 11 on Arm.
- Run TextPier from a portable ZIP and keep its data beside the executable.

## v0.3.5 — 2026-12-06

- Show a fallback notification when unread messages rise while TextPier is hidden.
- Keep the latest toast per sender title and clear toasts when everything is read.
- Mute a conversation for one hour from its notification.
- Choose your text size and notification sound from the tray.
- Show an unread dot on the tray icon and add shortcuts to the taskbar menu.
- Hide TextPier when Windows locks.
- Show updates, settings and copyable details in a themed About window.

## v0.3.4 — 2026-12-06

- Use the Windows 11 Mica look for the title bar.
- Copy one-time codes from the notification.

## v0.3.3 — 2026-12-05

- Show TextPier branding in the installer and uninstaller.

## v0.3.2 — 2026-12-05

- Switch the tray icon as soon as the Windows theme changes.

## v0.3.1 — 2026-12-05

- Return to Messages after signing in through a country Google address.

## v0.3.0 — 2026-12-05

- Schedule quiet hours or pause Windows notifications.
- Choose a global shortcut to show or hide TextPier.
- Match the tray icon to the Windows taskbar theme.
- Keep a compact, resizable window on top.
- Show TextPier menus, dialogs and notifications in nine languages.

## v0.2.2 — 2026-12-04

- Show what's new in the update dialog.

## v0.2.1 — 2026-12-04

- Install newer versions in place without offering to uninstall first.

## v0.2.0 — 2026-12-04

- Offer signed updates from GitHub Releases and install them after you choose Install.
- Point the installer's homepage link to textpier.com.

## v0.1.1 — 2026-12-03

- Return to Messages after Google sign-in instead of opening the browser.
- Document Google sign-in, pairing and how the sign-in page is isolated.
- Show the About box and Windows toasts from Rust without adding scripts to the page.
- Limit browser opens and return the window to Messages if a disallowed page starts loading.
- Limit the sign-in return to the main window and use a fixed Google My Account page as the fallback.
- Strip invisible direction and formatting controls from toast previews.
- Quote the TextPier path in the current user's Start at login entry.
- Add build provenance to release installers.

## v0.1.0 — 2026-12-03

- Open Google Messages for Web in a dedicated Windows window.
- Keep the WebView2 pairing profile between launches.
- Open external HTTPS links in the default browser.
- Focus the existing TextPier window on a second launch.
- Keep TextPier running in the tray when you close the window.
- Show an unread badge on the taskbar and the count in the tray tooltip.
- Show Windows notifications in the background and let you hide message previews.
- Toggle the window with Ctrl+Alt+Shift+M and choose whether TextPier starts at login.
- Restore window placement and follow the Windows light or dark theme.
- Add Reload and About to the tray menu.
- Draw an app icon that stays clear at tray size.
- Build Windows MSI and NSIS installers.
