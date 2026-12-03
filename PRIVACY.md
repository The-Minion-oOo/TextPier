# Privacy

TextPier collects no analytics, telemetry or crash reports. I run no backend for
the app.

- WebView2 loads the official Google Messages for Web page and supported Google
  sign-in pages. Your use of the service is covered by
  [Google’s Privacy Policy](https://policies.google.com/privacy).
- WebView2 saves the pairing session, cookies and other browsing data under
  `%LOCALAPPDATA%\io.github.theminionooo.textpier` on Windows. TextPier writes
  local diagnostic logs in the `logs` subfolder. Its log messages omit URLs
  and message contents.
- Only the official Messages for Web origin can update the unread count or pass
  a notification to TextPier. The app sends notifications to Windows locally
  and omits their contents from its logs. Windows may retain them in
  Notification Center.
- Previews are on by default. Turn off **Show message previews** in the tray
  menu to show only **TextPier** and **New message** in future message
  notifications. TextPier saves the preference in
  `%APPDATA%\io.github.theminionooo.textpier\settings.json`.
- External HTTPS links open in your default browser.

To remove the local profile and logs, quit TextPier from the tray and delete
its local app data folder. Delete the settings file separately to clear your
notification preference. To revoke pairing, unpair the device from Google
Messages.
