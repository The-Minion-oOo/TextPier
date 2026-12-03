# Security boundaries

## Data and storage

The official page handles message traffic. TextPier uses no private messaging
APIs and runs no proxy or backend. WebView2 stores the local session under
`%LOCALAPPDATA%\io.github.theminionooo.textpier`. The app writes warnings to
the `logs` subfolder and omits requested URLs and account data.

## Page access

The scaffold has no injected script, page-callable app commands or remote
capability grants. The Rust host opens external links through the Tauri opener
crate without exposing an opener command to the page.

## Navigation

The main WebView2 window accepts HTTPS destinations on
`messages.google.com`, `accounts.google.com` and its subdomains,
`accounts.youtube.com`, and `consent.google.com`. New-window requests follow
the same rules and reuse the main window for allowed destinations. Other HTTPS
links open in the default browser. Requests with other schemes are dropped.

Report a problem through the [private security reporting instructions](../SECURITY.md).
