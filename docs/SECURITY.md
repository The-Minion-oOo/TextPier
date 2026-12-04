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

## Google sign-in

WebView2 loads Google's sign-in page at `https://accounts.google.com`. The
page script exits unless it's in the top-level `https://messages.google.com`
page. Sign-in pages have no permission to call TextPier commands. TextPier
runs no server and makes no network requests of its own.

An app that hosts a web page could read what you type into it. Signing in
inside TextPier means you trust the installed program. Install from
[GitHub Releases](https://github.com/The-Minion-oOo/TextPier/releases) and
compare the installer's SHA-256 with `SHA256SUMS.txt` using the
[install guide](INSTALL.md#download-and-check). Copies from other sources
could be modified. Use [2-Step Verification](https://support.google.com/accounts/answer/185839)
or a [passkey](https://support.google.com/accounts/answer/13548313) on your
Google Account.

Google can [refuse sign-in in an embedded browser](https://support.google.com/accounts/answer/7675428).
If you see **This browser or app may not be secure**, open a
[bug report](https://github.com/The-Minion-oOo/TextPier/issues/new/choose)
without including account details.

## Navigation

The main WebView2 window accepts HTTPS destinations on
`messages.google.com`, `accounts.google.com` and its subdomains,
`accounts.youtube.com`, and `consent.google.com`. New-window requests follow
the same rules and reuse the main window for allowed destinations.

For HTTPS follow-ups on `gds.google.com`, `myaccount.google.com`,
`www.google.com/accounts/` paths, and country-specific `accounts.google`
hosts such as `accounts.google.co.in` and `accounts.google.com.au`, TextPier
cancels the request and returns the main window to Messages. After three
returns within 60 seconds, TextPier opens the next follow-up in your default
browser so you can finish a required Google step. Other HTTPS links open
in the default browser. TextPier drops requests with other schemes.

Report a problem through the [private security reporting instructions](../SECURITY.md).
