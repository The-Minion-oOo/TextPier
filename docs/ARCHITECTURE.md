# Architecture

TextPier is a Rust and Tauri v2 host for the official Google Messages for Web
client. Google’s page handles sign-in, pairing and messaging. TextPier owns the
native window, profile location and navigation decisions.

Data flow: Phone ↔ Google Messages service ↔ official page in WebView2  
Local storage: WebView2 ↔ TextPier’s Windows app data folder

| Layer | Responsibility |
| --- | --- |
| Google web client | Sign-in, pairing, message UI and network traffic |
| WebView2 | Page rendering, cookies and local browsing data |
| TextPier | Window and tray, link routing, notification previews and local diagnostics |
| Default browser | HTTPS links routed out of TextPier |

Both top-level navigation and new-window requests go through the same
[security rules](SECURITY.md). A new-window request for an allowed destination
navigates the main window. The Rust host is the only layer that can ask the OS
to open an external link.

## Unread counts and notifications

```mermaid
flowchart LR
    A[Messages for Web] -->|Page title| B[Unread command]
    A -->|Web notification| C[Notification command]
    B --> D[Taskbar badge and tray tooltip]
    C -->|Outside quiet time| E[Windows toast]
    E -->|Banner click| F[Restore and focus TextPier]
```

| Module | Responsibility |
| --- | --- |
| `bridge` | Check the caller, validate the unread count and preview text, and rate-limit toasts |
| `badge` | Draw the Windows taskbar overlay |
| `tray` | Manage the menu, window visibility, startup option and unread and quiet time tooltip |
| `settings` | Save preview, quiet hours and shortcut preferences and whether the tray hint has shown |
| `quiet` | Compare daily ranges with the local clock and one-off pauses with their saved end time |
| `notify` | Skip toasts during quiet time, send native toasts and restore the window on a banner click |
| `shortcut` | Register the saved shortcut and share the tray's window toggle |
| `placement` | Restore window geometry and match the Windows theme before showing the window |

I use the Tauri notification plugin from Rust. The Windows installer registers
the TextPier name and icon for notifications. The plugin reports clicks while
the toast banner is on screen. It does not report clicks in Notification Center.
The bridge checks quiet time before spending a rate-limit token. Missed toasts
are dropped. The unread badge and tray tooltip keep updating during quiet time.

The global shortcut, autostart, window-state and dialog plugins run from Rust.
The tray reads start-at-login status from the autostart plugin each time the
menu opens. A startup launch passes `--minimized` so WebView2 loads with the
window hidden. Settings keep the normal and compact layouts separately.
TextPier reads the previous window-state file when no normal layout has been
saved in settings. An off-screen normal window moves to the primary display.
