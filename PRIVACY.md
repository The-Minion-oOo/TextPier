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
- The remote page has no access to TextPier commands. External HTTPS links
  open in your default browser.

To remove the local profile and logs, close TextPier and delete its app data
folder. Do this separately after uninstalling if you want the saved data
removed too. To revoke pairing, unpair the device from Google Messages.
