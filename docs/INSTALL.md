# Install TextPier

## Download and check

You need Windows 10 version 1809 or later, or Windows 11. The installer
downloads the Microsoft Edge WebView2 Runtime if it is missing.

Choose a file with `x64` in its name for an Intel or AMD PC. On Windows 11
on Arm, use an `arm64` file when the release offers one. The native build
avoids x64 emulation for better performance and battery life. The x64
build also runs under emulation on Windows 11 on Arm.

Download `SHA256SUMS.txt` and one installer from the
[latest release](https://github.com/The-Minion-oOo/TextPier/releases/latest).
Choose the setup executable for a current-user install or the MSI for a
Windows Installer deployment.

In PowerShell, run `Get-FileHash` from the folder with your download. Use
the command that matches the file you downloaded.

```powershell
Get-FileHash .\TextPier_0.4.0_x64-setup.exe -Algorithm SHA256
Get-FileHash .\TextPier_0.4.0_x64_en-US.msi -Algorithm SHA256
Get-FileHash .\TextPier_0.4.0_arm64_portable.zip -Algorithm SHA256
```

Open `SHA256SUMS.txt` and compare the hash next to your installer's file name
with the `Hash` from PowerShell. Letter case can differ. If the hashes differ,
download the installer again from GitHub Releases.

The checksums detect corrupted downloads. A modified release could contain
new installers and matching checksums. Starting with v0.1.1, verify the
installer's build provenance with the [GitHub CLI](https://cli.github.com/).
Use the path to the installer you downloaded.

```powershell
gh attestation verify .\TextPier_0.4.0_x64-setup.exe --repo The-Minion-oOo/TextPier
```

The attestation ties the file to the TextPier release workflow.

## Install

Run the installer and open **TextPier** from the Start menu. If SmartScreen
shows **Windows protected your PC**, select **More info**. Choose **Run anyway**
if you verified the download and want to install it.

## Install with WinGet

Run this in PowerShell to install the version listed in the WinGet catalog.

```powershell
winget install TextPier.TextPier
```

You can update TextPier before the new version reaches WinGet. Right-click
the TextPier tray icon, choose **Check for updates** and select **Install**
if an update is available. You can also download the latest installers from
[GitHub Releases](https://github.com/The-Minion-oOo/TextPier/releases/latest).

## Portable ZIP

When a release includes portable downloads, choose the ZIP for your PC's
architecture and verify it against the release's `SHA256SUMS.txt`. Extract
it to a folder inside your own user folder, such as `Documents`. In a shared
folder or on a removable drive, other people may be able to open your saved
pairing or replace the app. TextPier warns once if it runs from another
place. If another copy of TextPier is running, quit it
from the tray. Open `textpier.exe` next to `portable.txt`. Install the
[WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/)
if Windows does not already have it.

TextPier keeps its pairing, settings and logs in `data` beside the
executable. To update, choose **Install** in the update dialog to open the
release page. Quit TextPier, download and verify the new ZIP, then extract
it into the same folder without deleting `data`. If you move the folder,
turn **Start at login** on again so Windows uses the new path.

## Scoop

Once the release's portable ZIPs are in the bucket, install from
[Scoop](https://scoop.sh/).

```powershell
scoop bucket add textpier https://github.com/The-Minion-oOo/TextPier
scoop install textpier/textpier
scoop update textpier
```

Scoop keeps `data` between updates. Use `scoop uninstall textpier` to remove
the app or `scoop uninstall textpier --purge` to remove its saved data too.

## Windows Hello recovery

If TextPier stays locked, check **Accounts → Sign-in options** in Windows
Settings. Open TextPier again to retry. If the settings file is unreadable,
restore access to it and restart TextPier first.

TextPier can also start locked after recovering damaged settings. If your PC
can't use Windows Hello and you own the Windows account, you can turn off
the app lock while keeping previews hidden.

1. Choose **Quit** in the tray. Open `%APPDATA%\io.github.theminionooo.textpier`
   in File Explorer, or `data` beside the portable app.
2. Keep a private copy of `settings.json`. Leave `settings.json.bad` alone.
3. In Notepad, open `settings.json`. Change the value of `show_message_previews`
   to `false` and the value of `hello_lock` to `"off"`. Keep the commas and
   other settings. Save and reopen TextPier.

This removes the lock for both windows. Only do this on a PC you control.

## Pair your phone

On your Android phone, open Google Messages, tap your profile picture and
choose **Device pairing**. In TextPier, sign in with the same Google Account
you use in Messages on your phone. WebView2 loads Google's own sign-in page
at `https://accounts.google.com`. Tap the emoji on your phone that matches
the one in the TextPier window. See [Google’s pairing guide](https://support.google.com/messages/answer/7611075)
and [how TextPier handles sign-in](SECURITY.md#google-sign-in).

If the window doesn't show Messages after you sign in, use **Reload** in the
tray menu.

If Messages for Web still offers QR pairing in your region, choose it in
TextPier. On your phone, open Messages, tap your profile picture, choose
**Device pairing**, switch to QR pairing and open **QR code scanner**. Scan the
code in TextPier. This path doesn't ask for a password in TextPier. Google is
phasing out QR pairing and [no longer offers it in the US](https://support.google.com/messages/answer/9077245?co=GENIE.Platform%3DDesktop&hl=en-GB).

If you see **Remember this computer**, leave it on to save the pairing.
TextPier keeps the WebView2 profile across restarts and updates. Pair again
if you unpair the computer from your phone, delete the local app data folder,
or Google unpairs the device. Google says it can unpair devices after a few
weeks of inactivity.

## Updating

TextPier v0.2.0 and later check GitHub Releases when the app starts, at most
once every 24 hours. Right-click the tray icon and choose **Check for updates**
to check manually. Turn off **Check for updates automatically** in Settings
to turn off the startup check.

The Windows update offer shows the TextPier logo and what's new. Choose **Release
notes** to open the full notes, **Install** to download and verify the update,
or **Later** to keep using the current version. **Install** updates TextPier in
place, shows installation progress and restarts the app without asking for
setup choices.

If you have v0.1.x, download and run the latest installer manually. For a
manual update, quit TextPier from the tray first. The v0.2.1 and later setup
executables update an older setup installation in the same folder without
offering to uninstall it. Use the MSI for managed Windows Installer
deployments. Your WebView2 profile and pairing stay in place while the Google
session is valid.

## Uninstall and remove local data

Turn off **Start at login** in TextPier Settings if you enabled it, then quit from the tray.
In Windows Settings, open **Apps**, find **TextPier**, and choose **Uninstall**.

The setup uninstaller keeps your pairing by default. Select **Delete app
data** to remove it.

The setup executable removes the current user's **Start at login** entry on
uninstall. Windows Installer can leave that entry behind. If it is still
present after uninstalling the MSI, remove it in PowerShell.

```powershell
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v TextPier /f
```

To clear the saved pairing and logs, delete
`%LOCALAPPDATA%\io.github.theminionooo.textpier`. To clear settings and window
placement, delete `%APPDATA%\io.github.theminionooo.textpier`. You can also
remove the paired device in Google Messages. See [Privacy](../PRIVACY.md).
