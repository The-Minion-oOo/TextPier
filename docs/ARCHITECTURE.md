# Architecture

TextPier is a Rust and Tauri v2 host for the official Google Messages for Web
client. Google’s page handles sign-in, pairing and messaging. TextPier owns the
native window, profile location and navigation decisions.

Data flow: Phone ↔ Google Messages service ↔ official page in WebView2  
Local storage: WebView2 ↔ TextPier’s Windows app data folder

A portable copy selects `data` beside the executable when it finds
`portable.txt`. The settings store, WebView2 profiles and logs use that
directory. Portable updates open GitHub Releases for a replacement ZIP.

| Layer | Responsibility |
| --- | --- |
| Google web client | Sign-in, pairing, message UI and network traffic |
| WebView2 | Page rendering, cookies and local browsing data |
| TextPier | Window and tray, link routing, notification previews and local diagnostics |
| Default browser | HTTPS links routed out of TextPier |

Both top-level navigation and new-window requests go through the same
[security rules](SECURITY.md). A new-window request for an allowed destination
navigates the window that requested it. The Rust host is the only layer that can ask the OS
to open an external link.

## Account windows

`main` uses the existing WebView2 profile. `second` uses
`profiles/second` below the same application data directory. Each window
keeps its own navigation state, sign-in return limit and window layout. The
Windows Hello policy applies to both, and each window verifies its own opening.

Rust handles find shortcuts in the focused Messages window. The tray opens the
last-used window through the Windows Hello gate before opening the find bar.
WebView2 draws the bar and matches text within that window. TextPier keeps
no search terms or results. The tray item appears when the runtime provides
the WebView2 Find API.

The badge, tray icon and tooltip use the sum of both unread counts. The
tooltip also shows each count. The fallback notification waits independently
for each account. A second-account notification ends its title with ` (2)`
and opens that window when clicked. Quiet hours and the preview setting apply
to both. Sender tags keep mutes scoped to their account.

## Unread counts and notifications

```mermaid
flowchart LR
    A[Messages for Web] -->|Page title| B[Unread command]
    A -->|Web notification| C[Notification command]
    B --> D[Taskbar badge and tray tooltip]
    B -->|Uncovered unread rise| G[Generic notification]
    G --> E
    C -->|Outside quiet time| E[Windows toast]
    E -->|Banner click| F[Restore and focus TextPier]
```

| Module | Responsibility |
| --- | --- |
| `bridge` | Check the caller, validate the unread count and preview text, and rate-limit toasts |
| `badge` | Draw the Windows taskbar overlay |
| `tray` | Manage the tray menu, window visibility and unread and quiet time tooltip |
| `tray_theme` | Select the light or dark tray icon and draw an unread dot when the count is positive |
| `settings_window` | Serve the local Settings page, validate its actions and refresh controls |
| `settings` | Save preview, quiet hours and shortcut preferences and whether the tray hint has shown |
| `quiet` | Use Jiff to compare daily ranges with the local clock and calculate 8 a.m. pauses and mutes |
| `mutes` | Keep saved sender mutes and expire them at their UTC timestamps |
| `notify` | Skip toasts during quiet time, send native toasts and restore the window on a banner click |
| `unread_fallback` | Wait for a page toast before sending a generic notification for a rising unread count |
| `pairing` | Compare the window address with the pairing page and send one notification when a pairing is lost |
| `shortcut` | Register the saved shortcut and share the tray's window toggle |
| `placement` | Restore window geometry and match the Windows theme before showing the window |
| `hello` | Keep an account window hidden until Windows verifies an opening that requires the lock |

Rust sends Windows toasts using the name and icon registered by the installer.
Windows reports clicks on visible banners to TextPier. Clicks in Notification
Center do not reach the app.

Settings is one window with tabs, including Overview and About. It loads
bundled HTML, CSS and JavaScript through its own local protocol. Rust supplies
the preferences, unread counts, last successful update check and diagnostics,
and sends them again when they change or the window gets focus. The page has no
command access. It asks for changes through fixed links that Rust checks.
**Settings…** and **About TextPier** in the tray menu open the same window on
different tabs, so both use the Windows Hello gate.

The main window listens for lock events from its Windows session. With
**Hide when Windows locks** on, a lock event hides both account windows. They stay hidden
when you return to Windows, and the background notification paths stay active.

When the Windows Hello lock is enabled, the tray, shortcut, second launch,
taskbar tasks and notification clicks share the same Rust window-opening
gate. The pending check runs through the Windows consent dialog. Settings uses the same gate when an account window is locked. The
WebView2 session and saved pairing are independent of this gate.

Page toasts use a hash of the sanitized sender title as the Windows tag. A
new toast with the same title from the same account replaces the previous one,
even with previews off. Two conversations with the same title in one account
share a tag. When the combined unread count drops to zero, Rust clears
TextPier's notification history.

**Mute** uses the same tag. The notification offers one hour, eight hours,
08:00 the next morning or a permanent mute. Rust keeps the tag, sender title,
account slot and expiry in settings across restarts. Muting suppresses the
sender's toast and leaves the unread count alone. Settings shows the active
mutes and offers **Unmute** and **Unmute all**.

The WebView2 notification event covers page notifications created with
`Notification()`. It does not expose persistent notifications created with
`ServiceWorkerRegistration.showNotification()` inside a service worker.
The page bridge can forward page calls, including calls to
`showNotification()` made by the page. See the
[WebView2 feature request](https://github.com/MicrosoftEdge/WebView2Feedback/issues/5800).

The window can be minimized or hidden without suspending WebView2. The title
watcher keeps sending unread counts. When the count rises in the background,
Rust waits three seconds for a page notification. A notification from a muted
sender still covers the rise. If no page notification covers it, TextPier
shows a generic notification that replaces the previous generic one. With no
sender or message text, this notification can still appear while a conversation
is muted. Both paths respect quiet time and share the same rate limit. The
unread badge and tray tooltip keep updating during quiet time.

The saved **Notification sound** setting applies to page and generic toasts.
**Silent** sends the same toast with audio muted. Quiet hours still suppress
the toast itself. With **Flash the taskbar button** on, an accepted toast also
flashes the button of an open window.

A lost pairing notification waits for quiet time to end. Opening the pairing
page in a focused window counts as noticing it.

Rust handles the global shortcut, autostart, window state and dialogs.
Settings reads start-at-login status from Windows. A startup launch passes `--minimized` so WebView2 loads with the
window hidden. Settings keep the normal and compact layouts separately.
TextPier reads the previous window-state file when no normal layout has been
saved in settings. An off-screen normal window moves to the primary display.

Rust applies the saved **Text size** preset through the webview's zoom API.
WebView2 handles zoom shortcuts directly. A shortcut changes the current
page's zoom. Settings shows the saved default.

Installed Windows builds publish five localized tasks on the taskbar button.
Each task launches TextPier with one fixed argument. The single-instance
handler routes that argument to the running app. It ignores unknown or
combined arguments.

Each Messages window also gets two thumbnail toolbar buttons. TextPier adds
them after Windows creates the taskbar button. A notification pause applies
to both windows, and compact mode applies to the selected preview's window.
Rust updates the buttons when either setting changes or the pause ends.
