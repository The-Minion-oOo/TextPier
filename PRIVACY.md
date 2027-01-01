# Privacy

TextPier collects no analytics, telemetry or crash reports. I run no backend for
the app.

- WebView2 loads the official Google Messages for Web page and supported Google
  sign-in pages. Your use of the service is covered by
  [Google’s Privacy Policy](https://policies.google.com/privacy).
- WebView2 saves the pairing session, cookies and other browsing data under
  `%LOCALAPPDATA%\io.github.theminionooo.textpier` on Windows. TextPier writes
  local diagnostic logs in the `logs` subfolder. A log entry contains a
  timestamp, severity, component and a short description of an app warning or
  error. Some Windows failures include a numeric error code. Logs omit message
  text, sender titles, one-time codes, URLs, pairing data, device details and
  local paths. Choose **Open log folder** in **About TextPier** to find them.
- A portable copy keeps its settings, WebView2 profiles and logs in the
  `data` folder beside `textpier.exe`. Quit TextPier and delete that
  folder to remove its local data. Keep the copy inside your own user folder.
  In a shared folder or on a removable drive, other people may be able to
  open the saved pairing.
- **Second account** uses a separate WebView2 profile under
  `%LOCALAPPDATA%\io.github.theminionooo.textpier\profiles\second`.
  Turning off the second account keeps that profile. Choose
  **Remove second account data…** and confirm to delete it. The first
  account's pairing and browsing data stay in place.
- Only the official Messages for Web origin can update the unread count or pass
  a notification to TextPier. The app sends notifications to Windows locally
  and omits their contents from its logs. Windows may show previews on the
  lock screen or retain them in Notification Center. TextPier clears its
  notifications when the unread count drops to zero.
- TextPier compares the window's address with the Messages pairing page to
  notice a lost pairing. It saves only whether each account was paired, and
  keeps no address.
- Find in conversation searches stay in the WebView2 window. TextPier saves
  no search terms.
- **Hide when Windows locks** hides the window and leaves notifications on.
  Windows notification settings still control what appears on the lock screen.
- **Lock with Windows Hello** keeps the TextPier window hidden until Windows
  verifies you. Each enabled mode verifies when TextPier starts or opens a
  new account window. Windows handles the PIN and biometrics. TextPier saves
  the lock setting and hides previews and notification actions while it is on.
  If Windows Hello is unavailable, the lock stays on. Check your Windows
  sign-in options and open TextPier again to retry. If your PC can't use
  Windows Hello, see [Windows Hello recovery](docs/INSTALL.md#windows-hello-recovery).
- Previews are on by default. Turn off **Show message previews** in Settings
  to show only **TextPier** and **New message** in future message
  notifications. TextPier saves the preference in
  `%APPDATA%\io.github.theminionooo.textpier\settings.json`. If that file is
  damaged, TextPier keeps the original beside it as `settings.json.bad` until
  you delete it or another damaged file replaces it.
  If a save fails, Settings shows a warning. Your changes still apply until
  you quit. Choose **Retry** before quitting to keep them for the next start.
- Muting a conversation saves a sender tag, the sender title with up to
  64 characters, the account slot and the end time or **Always** in local
  settings. TextPier saves the title without control characters and omits
  the message text. A random salt in the settings file protects the sender
  tags. On upgrade, TextPier replaces old tags and drops mutes saved without
  a sender title. Settings removes mutes when you unmute or they expire.
  **Remove second account data…** also clears mutes for that account.
  TextPier needs to save these changes before it can remove the profile.
  If Windows keeps the profile open, the mutes are already gone. Retry
  removal before reopening the account.
  If a recovery copy exists, the confirmation includes removing that account's
  mutes from `settings.json.bad`. TextPier keeps the other recovery data and
  warns you if it can't identify or remove all the names.
- TextPier masks recognized one-time code digits in the toast. **Copy code**
  copies only the code and asks Windows to keep it out of clipboard history
  and sync. TextPier clears its copy after 60 seconds if you
  haven't replaced the clipboard contents. The code stays on your PC.
  Web pages in the app cannot request clipboard reads. You can paste with Ctrl+V.
- **Quiet hours** also saves the selected schedule and the end of any one-off
  pause in the local settings file. These settings stay on your PC. TextPier
  skips toasts during quiet time and keeps the unread count up to date.
- External HTTPS links open in your default browser. Recognized Google
  sign-in follow-ups return the window to Messages. See the
  [navigation rules](docs/SECURITY.md#navigation).
- TextPier requests the latest update manifest from GitHub Releases on startup,
  at most once every 24 hours, and when you choose **Check for updates**. GitHub
  receives your IP address and TextPier version. Turn off **Check for updates
  automatically** in Settings to check only on request. TextPier downloads
  an installer after you choose **Install** and checks its signature against
  the key built into the app before running it.

To remove the local profile and logs, quit TextPier from the tray and delete
its local app data folder. Delete the settings file, and
`settings.json.bad` if it exists, separately to clear your preferences and the
last update check time. To revoke pairing, unpair the
device from Google Messages.

## Google sign-in

WebView2 opens Google's own sign-in page at `https://accounts.google.com`.
TextPier's page script exits before it reads the sign-in page or changes
notifications. Sign-in pages have no permission to call TextPier commands.
TextPier runs no server. WebView2 can
contact Microsoft for services such as SmartScreen and runtime updates. The
installer can download the WebView2 bootstrapper from Microsoft.

An app that hosts a web page could read what you type, so sign in only if you
trust the installed program. Install from
[GitHub Releases](https://github.com/The-Minion-oOo/TextPier/releases) and
check the installer's SHA-256 against `SHA256SUMS.txt`. Copies from other
sources could be modified. Use 2-Step Verification or a passkey on your
Google Account.

Google may refuse sign-in and show **This browser or app may not be secure**.
See the [sign-in notes](docs/SECURITY.md#google-sign-in) to report it.
