# Security boundaries

## Data and storage

The official page handles message traffic. TextPier uses no private messaging
APIs and runs no proxy or backend. WebView2 stores the local session under
`%LOCALAPPDATA%\io.github.theminionooo.textpier`. The app writes warnings to
the `logs` subfolder and omits requested URLs and account data.

## Page access

The [Messages capability](../src-tauri/capabilities/remote.json) grants
`allow-set-unread` and `allow-notify` to `https://messages.google.com/*` in the
`main` window. Each command also checks the current webview origin. The
injected script watches the page title and forwards notifications the page
already requests.

The app caps the unread count at 999, the notification title at 120 characters
and the body at 400. It strips control characters except newlines in the body.
It shows up to 10 message notifications in any 10-second window and suppresses
them while TextPier is visible and focused.

The page has no permissions for Tauri core commands, plugins, files, the shell
or events. The Rust host handles external links and Windows notifications.
The global shortcut, autostart, window-state and dialog plugins are Rust-only.
The Messages capability stays limited to the same two commands.

## Navigation

The main WebView2 window accepts HTTPS destinations on
`messages.google.com`, `accounts.google.com` and its subdomains,
`accounts.youtube.com`, and `consent.google.com`. New-window requests follow
the same rules and reuse the main window for allowed destinations. Other HTTPS
links open in the default browser. Requests with other schemes are dropped.

Report a problem through the [private security reporting instructions](../SECURITY.md).
