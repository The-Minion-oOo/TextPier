# Security boundaries

## Data and storage

The official page handles message traffic. TextPier uses no private messaging
APIs and runs no proxy or backend. WebView2 stores the local session under
`%LOCALAPPDATA%\io.github.theminionooo.textpier`. The app writes warnings to
the `logs` subfolder and omits requested URLs and account data.

The second account uses `profiles/second` inside the local app data directory
for its own WebView2 session. **Remove second account data…** closes that
window and deletes only its profile after confirmation.

## Page access

The [Messages capability](../src-tauri/capabilities/remote.json) grants
`allow-set-unread` and `allow-notify` to `https://messages.google.com/*` in the
`main` and `second` windows. Each command also checks the window label and
the current webview origin. The injected script watches the page title and
forwards notifications the page
already requests.

The app caps the unread count at 999, the notification title at 120 characters
and the body at 400. It strips control characters except newlines in the body.
It shows up to 10 message notifications in any 10-second window and suppresses
them while TextPier is visible and focused.

Rust hashes the cleaned sender title and account slot with a random
32-byte salt from local settings to group Windows notifications. The tag
covers up to 1,000 characters of the title. Choosing **Mute** saves the sender
tag, the first 64 characters of the cleaned title, the account slot and the
selected end time in local settings.
TextPier omits sender titles and tags from its logs. When the page's unread
count drops to zero, Rust clears notification history for TextPier's app ID only.

When an unread count rises in the background and no page notification covers
it, TextPier can show a generic toast. Rust uses the count alone, with the
same origin check, quiet hours and rate limit. The toast has no sender, text
or Copy code action.

When previews are on, Rust can offer **Copy code** for a single one-time code
in the sanitized notification body. It looks for a code keyword in the same
sentence, up to 120 characters before the digits or 60 after. TextPier masks
the code digits in the toast to prevent Windows from adding a second copy
button. If a message has more than one likely code, it masks each of them and
omits **Copy code**. Clicking **Copy code** writes the code to the Windows clipboard with history and sync
disabled for that copy. TextPier clears the clipboard after 60 seconds only
if its copy is still current.
The action arguments carry no code, and the app omits codes from its logs.
TextPier denies web page permission requests, including programmatic
clipboard reads. You can still paste with Ctrl+V. The app sends
notifications through its Rust bridge.

The page has no permissions for Tauri core commands, plugins, files, the shell
or events. Rust handles external links, Windows notifications, the Settings window
and Start at login. Rust also checks for and installs updates through a native
dialog. The webview has no updater permission.

## Windows Hello lock

On Windows 11, **Lock with Windows Hello** uses the Windows consent dialog
before showing a locked TextPier window. Every enabled mode verifies at
launch and when TextPier creates a new account window. You can also require
verification after 5 or 15 minutes with the window hidden or the PC idle,
or whenever the window is hidden. The time away includes time asleep. Canceling verification leaves the window
hidden. Settings and the tray's Second account toggle require verification
when an account window is locked. Compact window and Keep on top apply to
visible, unlocked windows.
**Lock now** in the tray menu hides every account window, closes Settings and
requires verification for the next opening in any enabled mode.
Settings closes when an account window locks or Windows locks. In the 5 and
15 minute modes, it also closes after that time away when the account window
was already locked. Verify each locked account window before changing the lock
mode.

Windows handles PINs and biometrics. TextPier saves the selected lock setting
and keeps no verification record. While the setting is on, new toasts omit
the sender, message text, Copy code and Mute actions. The unread count and
quiet hours still work. If Windows Hello is unavailable at launch, TextPier
keeps the lock on. Check **Accounts → Sign-in options** in Windows Settings
and open TextPier again to retry. A portable copy with the lock enabled
needs a Windows 11 PC with Windows Hello set up. If you can no longer use
Windows Hello, see [Windows Hello recovery](INSTALL.md#windows-hello-recovery).

If the settings file is damaged, TextPier keeps the settings it can read and
saves the original as `settings.json.bad`. If the lock setting is unreadable,
TextPier locks at launch and turns previews off. If it can't open the
file at all, it does the same and leaves the file unchanged for that session.
Restart TextPier after restoring access. If a later write fails, Settings
shows a warning until **Retry** or another change saves all current settings.
Quitting before then can bring back the previous choices.

The lock controls the TextPier window. The WebView2 profile stays on disk
under the current Windows account's existing protections. The lock adds no
encryption and does not protect against someone who can edit that account's files.

A portable copy takes its permissions from the folder that holds it. Outside
your user folder, other Windows accounts may be able to read the profile or
replace `textpier.exe`. TextPier warns once when it finds itself there.

## Dropped files and lost pairing

WebView2 passes files dropped on a Messages window to the page. TextPier reads
neither the files nor their names. If the page ignores a drop and the webview
tries to open the file, the navigation check cancels it.

TextPier compares the window's address with the Messages pairing page. After
the address stays there for 20 seconds, it shows one notification for an
account that was paired before. It reads no page content and logs no address.

## Settings window

The `settings` window loads bundled assets through its own local protocol and
serves them only to that window. It has no Tauri capability or commands. Its
content security policy allows local scripts and styles and local or data
images. It keeps its own WebView2 folder under the app's profile directory.
For portable copies, that directory is the adjacent `data` folder.

Rust sends saved preferences, unread counts, version, update status and
diagnostic fields, including the titles, tags and end times of active
mutes. The snapshot omits message text and Google account identifiers.

Rust cancels navigation after the initial local page loads. Settings changes
use fixed custom-protocol URLs. Rust matches only known actions and values with
no extra path components, query or fragment. Individual unmute actions carry a
16-character hexadecimal tag. Rust sends the updated state back to the window
as JSON. HTTPS links use the same rate-limited browser opener as Messages.

The About tab is part of this window, so opening it from the tray asks for
Windows Hello when an account window is locked. The `textpier-settings://refresh-details`
action reads diagnostics for About in the background. The exact
`textpier-settings://copy-details` action copies the diagnostics, which contain
the app and Windows versions, edition, build, architecture, WebView2 version and
memory in use. They omit paths, Windows user names and account details. The fixed
`textpier-settings://open-logs` action opens the log folder resolved by Rust.
`textpier-settings://check-now` runs the existing update check and confirmation
flow from **Check now** or **Install**.

## Clear cache and reload

Settings asks for confirmation before clearing the selected account's
WebView2 disk cache and Cache Storage. It keeps cookies, local storage,
IndexedDB and service worker registrations. On success, TextPier loads
the official Messages page in the same window with the saved pairing.

## Updates

TextPier checks the manifest at this project's GitHub Releases endpoint with
one request on startup, at most every 24 hours, or when you choose
**Check for updates**. GitHub receives your IP address and TextPier version.
Turn off **Check for updates automatically** in Settings to use manual
checks only.

The update dialog shows the release's change list as plain text. It never
opens links from the manifest. **Release notes** opens the project's GitHub
release page using the new version number.

TextPier offers only newer versions. After you choose **Install**, it downloads
the setup executable from the matching GitHub release. The updater refuses to
run it unless its signature matches the public key built into TextPier.
`requireSignedVersion` also requires the signed version to match the
version in the update manifest.
GitHub Actions builds the installers without the updater key. A separate job
signs the two setup executables and has no access to the repository. The
release job checks both signatures against the public key before it writes
the update manifest.

## Google sign-in

WebView2 loads Google's sign-in page at `https://accounts.google.com`. The
page script exits unless it's in the top-level `https://messages.google.com`
page. Sign-in pages have no permission to call TextPier commands. TextPier
runs no server. WebView2 can contact
Microsoft for services such as SmartScreen and runtime updates. The installer
can download the WebView2 bootstrapper from Microsoft.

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

Top-level WebView2 navigations use HTTPS on the default port for
`messages.google.com`, `accounts.google.com` and its subdomains,
`accounts.youtube.com`, and `consent.google.com`. This rule applies to
top-level navigation and new windows. Google controls frames inside its page.
New-window requests reuse the requesting window for allowed destinations. If a
disallowed top-level page starts loading, TextPier sends the window to Messages.
TextPier cancels top-level navigations to addresses it can't parse, including
in the Settings window.

When a top-level request comes from a Google sign-in page, TextPier returns
to Messages for these HTTPS destinations on the default port:

- `gds.google.com` and `myaccount.google.com`.
- `accounts.google` hosts with a country suffix, such as `accounts.google.co.in`.
- Paths starting with `/accounts/` on `www.google.com` and on country domains
  such as `www.google.co.uk` and `www.google.com.au`.

After three returns within 60 seconds, TextPier opens a fixed
`https://myaccount.google.com/` URL once. The browser receives no parameters
from the original link.

Other external HTTPS links open in the default browser. TextPier opens up to
five browser links in ten seconds and drops extra requests and other schemes.

Report a problem through the [private security reporting instructions](../SECURITY.md).
