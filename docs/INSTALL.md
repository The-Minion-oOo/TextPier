# Install TextPier

## Download and check

You need x64 Windows 10 version 1809 or later, or Windows 11. The installer
downloads the Microsoft Edge WebView2 Runtime if it is missing.

Download `SHA256SUMS.txt` and one installer from the
[latest release](https://github.com/The-Minion-oOo/TextPier/releases/latest).
Choose the setup executable for a current-user install or the MSI for a
Windows Installer deployment.

In PowerShell, run `Get-FileHash` from the folder with your download. For
v0.1.0, use the command that matches your download.

```powershell
Get-FileHash .\TextPier_0.1.0_x64-setup.exe -Algorithm SHA256
Get-FileHash .\TextPier_0.1.0_x64_en-US.msi -Algorithm SHA256
```

Open `SHA256SUMS.txt` and compare the hash next to your installer's file name
with the `Hash` from PowerShell. Letter case can differ. If the hashes differ,
download the installer again from GitHub Releases.

## Install and pair

Run the installer and open **TextPier** from the Start menu. If SmartScreen
shows **Windows protected your PC**, select **More info**. Choose **Run anyway**
if you verified the download and want to install it.

On your Android phone, open Google Messages and choose **Device pairing**.
Sign in with the same Google Account on your phone and in TextPier. Tap the
emoji on your phone that matches the one in the TextPier window. Where Google
still offers QR pairing, choose it on both devices and use your phone to scan
the QR code in TextPier. See [Google’s pairing guide](https://support.google.com/messages/answer/7611075).

## Update

Quit TextPier from the tray and install the newer version over your current
copy. Use the same installer type. The WebView2 profile keeps your pairing
across the update while the Google session is valid.

## Uninstall and remove local data

Turn off **Start at login** if you enabled it, then quit from the tray.
In Windows Settings, open **Apps**, find **TextPier**, and choose **Uninstall**.

To clear the saved pairing and logs, delete
`%LOCALAPPDATA%\io.github.theminionooo.textpier`. To clear settings and window
placement, delete `%APPDATA%\io.github.theminionooo.textpier`. You can also
remove the paired device in Google Messages. See [Privacy](../PRIVACY.md).
