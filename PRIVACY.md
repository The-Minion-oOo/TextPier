# Privacy

TextHarbor is built to collect nothing.

- **No telemetry or analytics.** The app sends no usage data, crash reports or identifiers anywhere.
- **No servers.** The project runs no backend. The app talks only to the Google Messages for Web page you see in the window, and to Google's own sign-in pages when you use them.
- **Local data only.** Your pairing session and the page's cookies are kept in the app's own WebView2 data folder on your computer (`%APPDATA%\TextHarbor` on Windows), just as a browser would keep them. Uninstalling the app and deleting that folder removes them.
- **Limited page access.** The Messages page inside the app can call only two app functions: updating the unread count and showing a notification. It has no access to your files, shell or other apps.
- **Notifications** are shown by Windows on your computer and are not sent anywhere else.

Your use of Google Messages itself is covered by [Google's Privacy Policy](https://policies.google.com/privacy).
