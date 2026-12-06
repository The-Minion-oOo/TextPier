#Requires -Version 7.4
[CmdletBinding(DefaultParameterSetName = 'Setup')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Setup')]
    [string]$Installer,
    [Parameter(Mandatory, ParameterSetName = 'Setup')]
    [string]$Output,
    [Parameter(Mandatory, ParameterSetName = 'Setup')]
    [ValidateSet('windows-latest', 'windows-11-arm')]
    [string]$Runner,
    [Parameter(Mandatory, ParameterSetName = 'Running')]
    [switch]$Running
)

$ErrorActionPreference = 'Stop'
$messagesUrl = 'https://messages.google.com/web'
# Chromium's app ID for the public Messages manifest ID, /web/.
$messagesAppId = 'hpfldicfbfomlpcikngkocigghgafkph'

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

public static class MemoryWindows
{
    private delegate bool EnumWindow(IntPtr hwnd, IntPtr state);
    [DllImport("user32.dll")]
    private static extern bool EnumWindows(EnumWindow callback, IntPtr state);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")]
    public static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")]
    public static extern bool ShowWindowAsync(IntPtr hwnd, int command);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint process);

    [StructLayout(LayoutKind.Sequential)]
    private struct PropertyKey { public Guid Format; public uint Id; }
    [StructLayout(LayoutKind.Explicit, Size = 24)]
    private struct PropertyValue
    {
        [FieldOffset(0)] public ushort Type;
        [FieldOffset(8)] public IntPtr Text;
    }
    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IPropertyStore
    {
        void GetCount(out uint count);
        void GetAt(uint index, out PropertyKey key);
        void GetValue(ref PropertyKey key, out PropertyValue value);
    }
    [DllImport("shell32.dll")]
    private static extern int SHGetPropertyStoreForWindow(IntPtr hwnd, ref Guid iid, out IPropertyStore store);
    [DllImport("ole32.dll")]
    private static extern int PropVariantClear(ref PropertyValue value);

    public static string[] VisibleAppIds(uint process)
    {
        var ids = new List<string>();
        EnumWindows((hwnd, state) => {
            GetWindowThreadProcessId(hwnd, out uint id);
            if (id == process && IsWindowVisible(hwnd)) ids.Add(AppId(hwnd));
            return true;
        }, IntPtr.Zero);
        return ids.ToArray();
    }

    private static string AppId(IntPtr hwnd)
    {
        var iid = typeof(IPropertyStore).GUID;
        if (SHGetPropertyStoreForWindow(hwnd, ref iid, out var store) < 0) return "";
        var key = new PropertyKey { Format = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), Id = 5 };
        var value = new PropertyValue();
        try
        {
            store.GetValue(ref key, out value);
            return value.Type == 31 ? Marshal.PtrToStringUni(value.Text) : "";
        }
        catch (COMException) { return ""; }
        finally
        {
            PropVariantClear(ref value);
            Marshal.ReleaseComObject(store);
        }
    }
}
'@

function Get-Tree {
    param([int]$Root, [object[]]$Processes)
    $included = [Collections.Generic.HashSet[int]]::new()
    $pending = [Collections.Generic.Queue[int]]::new()
    $pending.Enqueue($Root)
    while ($pending.Count) {
        $parent = $pending.Dequeue()
        if (!$included.Add($parent)) { continue }
        foreach ($child in $Processes.Where({ $_.ParentProcessId -eq $parent })) {
            $pending.Enqueue($child.ProcessId)
        }
    }
    $Processes.Where({ $included.Contains($_.ProcessId) })
}

function Get-Median {
    param([double[]]$Values)
    if (!$Values.Count) { throw 'No samples were collected.' }
    $sorted = @($Values | Sort-Object)
    $middle = [int][Math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { return $sorted[$middle] }
    ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

function Get-EdgeRoot {
    $roots = @(Get-CimInstance Win32_Process -Filter "Name = 'msedge.exe'" |
        Where-Object CommandLine -NotMatch '(?:^|\s)--type=')
    $matchingWindows = foreach ($root in $roots) {
        foreach ($appId in [MemoryWindows]::VisibleAppIds($root.ProcessId)) {
            if ($appId -notmatch [regex]::Escape($messagesAppId)) { return $null }
            $root
        }
    }
    $ids = @($matchingWindows | Select-Object -ExpandProperty ProcessId -Unique)
    if ($ids.Count -eq 1) { return $ids[0] }
    $null
}

function Read-Sample {
    param([int]$Root, [ValidateSet('TextPier', 'Edge')][string]$Application)
    $processes = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name)
    $tree = @(Get-Tree $Root $processes)
    $browser = if ($Application -eq 'TextPier') { 'msedgewebview2.exe' } else { 'msedge.exe' }
    $tree = @($tree.Where({ $_.ProcessId -eq $Root -or $_.Name -eq $browser }))
    if (!$tree.Where({ $_.ProcessId -eq $Root }) -or !$tree.Where({ $_.Name -eq $browser })) {
        throw "$Application process tree was unavailable."
    }
    $counters = @{}
    $filter = ($tree | ForEach-Object { 'IDProcess = ' + $_.ProcessId }) -join ' OR '
    foreach ($row in (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter $filter)) {
        $counters[[int]$row.IDProcess] = [double]$row.WorkingSetPrivate
    }
    if (!$counters.ContainsKey($Root)) { throw "$Application memory counter was unavailable." }
    $browserBytes = 0.0
    foreach ($child in $tree.Where({ $_.ProcessId -ne $Root })) {
        if ($counters.ContainsKey([int]$child.ProcessId)) { $browserBytes += $counters[[int]$child.ProcessId] }
        elseif (Get-Process -Id $child.ProcessId -ErrorAction SilentlyContinue) {
            throw "$Application memory counter was unavailable for a running child."
        }
    }
    $rootBytes = $counters[$Root]
    [pscustomobject]@{
        totalMB = ($rootBytes + $browserBytes) / 1e6
        appMB = $rootBytes / 1e6
        childMB = $browserBytes / 1e6
        processes = $counters.Count
    }
}

function Read-Samples {
    param([int]$Root, [string]$Application, [switch]$VerifyEdgeWindow)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $samples = for ($sample = 0; $sample -lt 10; $sample++) {
        $delay = 3000 * $sample - $clock.ElapsedMilliseconds
        if ($delay -gt 0) { Start-Sleep -Milliseconds $delay }
        if ($VerifyEdgeWindow -and (Get-EdgeRoot) -ne $Root) { return $null }
        Read-Sample $Root $Application
    }
    [ordered]@{
        totalMB = [Math]::Round((Get-Median $samples.totalMB), 1)
        appMB = [Math]::Round((Get-Median $samples.appMB), 1)
        childMB = [Math]::Round((Get-Median $samples.childMB), 1)
        processes = Get-Median $samples.processes
    }
}

if ($Running) {
    $textpier = @(Get-Process -Name textpier -ErrorAction SilentlyContinue)
    if ($textpier.Count -ne 1) { throw 'Start one instance of TextPier before measuring.' }
    $textpierStats = Read-Samples $textpier[0].Id 'TextPier'
    'TextPier: {0:0} MB' -f $textpierStats.totalMB
    $edgeRoot = Get-EdgeRoot
    if ($edgeRoot) {
        $edgeStats = Read-Samples $edgeRoot 'Edge' -VerifyEdgeWindow
        if ($edgeStats) { 'Edge app: {0:0} MB' -f $edgeStats.totalMB; return }
    }
    Write-Warning 'Open the Messages Edge app by itself to measure it without other Edge windows.'
    return
}

function Read-PageState {
    param([uri]$Endpoint)
    if ($Endpoint.Host -ne '127.0.0.1' -or $Endpoint.Scheme -ne 'ws') { return $null }
    $client = [Net.WebSockets.ClientWebSocket]::new()
    $timeout = [Threading.CancellationTokenSource]::new([TimeSpan]::FromSeconds(3))
    try {
        $client.ConnectAsync($Endpoint, $timeout.Token).GetAwaiter().GetResult() | Out-Null
        $command = @{
            id = 1
            method = 'Runtime.evaluate'
            params = @{
                expression = 'document.readyState === "complete" && location.origin === "https://messages.google.com" && /^\/web(?:\/(?:authentication|welcome))?\/?$/.test(location.pathname) && performance.getEntriesByType("navigation")[0]?.loadEventEnd || 0'
                returnByValue = $true
            }
        } | ConvertTo-Json -Depth 4 -Compress
        $bytes = [ArraySegment[byte]]::new([Text.Encoding]::UTF8.GetBytes($command))
        $client.SendAsync($bytes, 'Text', $true, $timeout.Token).GetAwaiter().GetResult() | Out-Null
        $buffer = [ArraySegment[byte]]::new([byte[]]::new(4096))
        $message = [IO.MemoryStream]::new()
        try {
            do {
                $part = $client.ReceiveAsync($buffer, $timeout.Token).GetAwaiter().GetResult()
                $message.Write($buffer.Array, 0, $part.Count)
            } while (!$part.EndOfMessage -and $message.Length -lt 65536)
            $result = [Text.Encoding]::UTF8.GetString($message.ToArray()) | ConvertFrom-Json
            $result.result.result.value
        } finally { $message.Dispose() }
    } catch {
        $null
    } finally {
        $timeout.Dispose()
        $client.Dispose()
    }
}

function Wait-ForPairingPage {
    param([Diagnostics.Process]$Process, [int]$Port, [Diagnostics.Stopwatch]$Clock, [string]$Application)
    $debug = 'the debug endpoint did not respond'
    while ($Clock.Elapsed.TotalSeconds -lt 90) {
        if ($Process.HasExited) { throw "$Application exited before loading the pairing page." }
        try {
            $targets = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/json/list" -NoProxy -TimeoutSec 2
            $debug = 'the debug endpoint had no Messages page target'
            $page = $targets | Where-Object { $_.type -eq 'page' -and $_.url -like "$messagesUrl*" } |
                Select-Object -First 1
            if ($page) {
                $state = Read-PageState $page.webSocketDebuggerUrl
                if ($state -gt 0) { return $Clock.ElapsedMilliseconds }
                if ($null -eq $state) {
                    $debug = 'the Messages page did not report a loading state'
                } elseif (([uri]$page.url).AbsolutePath -notmatch '^/web(?:/(?:authentication|welcome))?/?$') {
                    $debug = 'Messages did not reach a signed-out route'
                } else {
                    $debug = 'the signed-out route opened but did not report a completed load'
                }
            }
        } catch {
            # The endpoint may appear after the browser process starts.
        }
        Start-Sleep -Milliseconds 250
    }
    throw "$Application did not finish loading the signed-out page in 90 seconds ($debug)."
}

function Stop-MeasuredProcess {
    param([Diagnostics.Process]$Process)
    if ($Process -and !$Process.HasExited) {
        $Process.Kill($true)
        $Process.WaitForExit()
    }
}

function Measure-Application {
    param([string]$Executable, [string]$Application, [string]$Directory)
    $launches = @()
    $engineVersion = ''
    for ($attempt = 1; $attempt -le 3; $attempt++) {
        $profile = Join-Path $Directory "$Application-$attempt"
        New-Item -ItemType Directory -Path $profile | Out-Null
        $process = $null
        $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
        $listener.Start()
        try { $port = $listener.LocalEndpoint.Port } finally { $listener.Stop() }
        try {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            if ($Application -eq 'TextPier') {
                $process = Start-Process -FilePath $Executable -PassThru -Environment @{
                    APPDATA = $profile
                    LOCALAPPDATA = $profile
                    WEBVIEW2_USER_DATA_FOLDER = $profile
                    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$port --remote-debugging-address=127.0.0.1"
                }
            } else {
                $process = Start-Process -FilePath $Executable -PassThru -ArgumentList @(
                    "--app=$messagesUrl", ('--user-data-dir="' + $profile + '"'),
                    '--no-first-run', '--no-default-browser-check',
                    "--remote-debugging-port=$port", '--remote-debugging-address=127.0.0.1'
                )
            }
            $launches += Wait-ForPairingPage $process $port $clock $Application
            if ($attempt -ne 3) { continue }
            if ($Application -eq 'TextPier') {
                $snapshot = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, ExecutablePath)
                $webview = Get-Tree $process.Id $snapshot | Where-Object Name -eq 'msedgewebview2.exe' | Select-Object -First 1
                if (!$webview.ExecutablePath) { throw 'The WebView2 version was unavailable.' }
                $engineVersion = [Diagnostics.FileVersionInfo]::GetVersionInfo($webview.ExecutablePath).ProductVersion
            } else {
                $engineVersion = [Diagnostics.FileVersionInfo]::GetVersionInfo($Executable).ProductVersion
            }
            Start-Sleep -Seconds 60
            $open = Read-Samples $process.Id $Application
            $process.Refresh()
            $window = $process.MainWindowHandle
            if (!$window) { throw "$Application window was unavailable." }
            if ($Application -eq 'TextPier') {
                if (!$process.CloseMainWindow()) { throw 'Could not hide TextPier in the tray.' }
            } elseif (![MemoryWindows]::ShowWindowAsync($window, 6)) {
                throw 'Could not minimize the Edge app.'
            }
            Start-Sleep -Seconds 60
            $hidden = if ($Application -eq 'TextPier') { ![MemoryWindows]::IsWindowVisible($window) } else { [MemoryWindows]::IsIconic($window) }
            if (!$hidden -or $process.HasExited) { throw "$Application did not stay open in the background." }
            $background = Read-Samples $process.Id $Application
        } finally {
            Stop-MeasuredProcess $process
        }
    }
    [ordered]@{
        engineVersion = $engineVersion
        launchMS = Get-Median $launches
        open = $open
        background = $background
    }
}

$setup = Get-Item -LiteralPath $Installer
if ($setup.Name -cnotmatch '^TextPier_(\d+\.\d+\.\d+)_(x64|arm64)-setup\.exe$') {
    throw 'Use a TextPier x64 or ARM64 setup executable.'
}
$version, $arch = $Matches[1], $Matches[2]
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or !$env:RUNNER_TEMP -or
    ($Runner -eq 'windows-latest' -and $arch -ne 'x64') -or
    ($Runner -eq 'windows-11-arm' -and $arch -ne 'arm64') -or
    $env:RUNNER_ARCH -ne $arch) {
    throw 'Use a Windows runner with the same architecture as the setup.'
}
$profiles = foreach ($folder in @('LocalApplicationData', 'ApplicationData')) {
    Join-Path ([Environment]::GetFolderPath($folder)) 'io.github.theminionooo.textpier'
}
$registration = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\TextPier'
if ((Get-Process -Name textpier -ErrorAction SilentlyContinue) -or
    (Test-Path -LiteralPath @("HKCU:\$registration", "HKLM:\$registration") | Where-Object { $_ }) -or
    (Test-Path -LiteralPath $profiles | Where-Object { $_ })) {
    throw 'Use a fresh Windows runner without a TextPier installation or existing profile.'
}
$edge = @(
    (Join-Path ${env:ProgramFiles(x86)} 'Microsoft/Edge/Application/msedge.exe'),
    (Join-Path $env:ProgramFiles 'Microsoft/Edge/Application/msedge.exe')
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (!$edge) { throw 'Microsoft Edge is required for the comparison.' }

$temporary = (Resolve-Path -LiteralPath $env:RUNNER_TEMP).Path
$root = Join-Path $temporary ("textpier-memory-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$install = Join-Path $root 'install'
try {
    $setupRun = Start-Process -FilePath $setup.FullName -ArgumentList '/S', '/NS', "/D=$install" -WindowStyle Hidden -Wait -PassThru
    if ($setupRun.ExitCode -ne 0) { throw 'The TextPier setup did not finish successfully.' }
    $installedBytes = (Get-ChildItem -LiteralPath $install -Recurse -Force -File | Measure-Object Length -Sum).Sum
    $textpier = Measure-Application (Join-Path $install 'textpier.exe') 'TextPier' $root
    $edgeApp = Measure-Application $edge 'Edge' $root
    $record = [ordered]@{
        version = "v$version"
        architecture = $arch
        runner = $Runner
        runnerImage = $env:ImageOS
        runnerImageVersion = $env:ImageVersion
        windowsBuild = [Environment]::OSVersion.Version.Build
        setupMB = [Math]::Round($setup.Length / 1e6, 2)
        installedMB = [Math]::Round($installedBytes / 1e6, 2)
        textpier = $textpier
        edge = $edgeApp
    }
    $record | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $Output -Encoding utf8
} finally {
    try {
        $uninstaller = Join-Path $install 'uninstall.exe'
        if (Test-Path -LiteralPath $uninstaller) {
            $removed = Start-Process -FilePath $uninstaller -ArgumentList '/S', '/DELETEAPPDATA', "_?=$install" -WindowStyle Hidden -Wait -PassThru
            if ($removed.ExitCode -ne 0) { throw 'The temporary TextPier uninstall failed.' }
        }
    } finally {
        if ((Split-Path -Parent (Resolve-Path -LiteralPath $root).Path) -eq $temporary -and
            (Split-Path -Leaf $root) -like 'textpier-memory-*') {
            for ($try = 0; $try -lt 10 -and (Test-Path -LiteralPath $root); $try++) {
                try {
                    Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop
                } catch {
                    # Windows can briefly hold the uninstaller or a browser cache file open.
                    if ($try -eq 9) { throw 'Could not remove the temporary benchmark folder.' }
                    Start-Sleep -Seconds 1
                }
            }
        }
    }
}
