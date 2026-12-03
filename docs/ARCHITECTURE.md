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
| TextPier | Window creation, single-instance focus, link routing and local diagnostics |
| Default browser | HTTPS links routed out of TextPier |

Both top-level navigation and new-window requests go through the same
[security rules](SECURITY.md). A new-window request for an allowed destination
navigates the main window. The Rust host is the only layer that can ask the OS
to open an external link.
