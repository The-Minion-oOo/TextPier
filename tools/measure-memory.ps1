#Requires -Version 7.4
[CmdletBinding(DefaultParameterSetName = 'Setup')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Setup')]
    [string]$Setup,
    [Parameter(ParameterSetName = 'Setup')]
    [string]$TrialsOutput,
    [Parameter(ParameterSetName = 'Setup')]
    [switch]$ProfileOpen,
    [string]$Output,
    [Parameter(Mandatory, ParameterSetName = 'Running')]
    [switch]$Running
)

$ErrorActionPreference = 'Stop'
$messagesUrl = 'https://messages.google.com/web'
# Chromium's app ID for the public Messages manifest ID, /web/.
$messagesAppId = 'hpfldicfbfomlpcikngkocigghgafkph'
# Newer Edge versions can name the installed app's window after its site instead.
$messagesAppPattern = [regex]::Escape($messagesAppId) + '|^messages\.google\.com-'

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class MemoryWindows
{
    private delegate bool EnumWindow(IntPtr hwnd, IntPtr state);
    [DllImport("user32.dll")]
    private static extern bool EnumWindows(EnumWindow callback, IntPtr state);
    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")]
    public static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")]
    public static extern bool ShowWindowAsync(IntPtr hwnd, int command);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint process);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string className, string title);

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

    public static bool HasTaskbar()
    {
        return FindWindow("Shell_TrayWnd", null) != IntPtr.Zero;
    }

    public static bool TextPierWindowIsVisible(uint process)
    {
        bool visible = false;
        EnumWindows((hwnd, state) => {
            GetWindowThreadProcessId(hwnd, out uint id);
            if (id != process || !IsWindowVisible(hwnd)) return true;
            var title = new StringBuilder(32);
            GetWindowText(hwnd, title, title.Capacity);
            visible = title.ToString() == "TextPier";
            return !visible;
        }, IntPtr.Zero);
        return visible;
    }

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
    $roots = @(Get-Process -Name msedge -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session)
    $matching = foreach ($root in $roots) {
        foreach ($appId in [MemoryWindows]::VisibleAppIds($root.Id)) {
            if ($appId -notmatch $messagesAppPattern) {
                return @{ reason = 'other Edge windows are open' }
            }
            $root.Id
        }
    }
    $ids = @($matching | Select-Object -Unique)
    if ($ids.Count -eq 1) { return @{ root = $ids[0] } }
    @{ reason = 'Messages is not open in a single Edge app process' }
}

function Get-MemoryBreakdown {
    param([int]$Root, [object[]]$Counters)
    $filter = ($Counters | ForEach-Object { 'ProcessId = ' + $_.IDProcess }) -join ' OR '
    $roles = @{}
    foreach ($process in (Get-CimInstance Win32_Process -Filter $filter -Property ProcessId, CommandLine)) {
        # Keep only known process roles. Never save command lines or process IDs.
        $roles[[int]$process.ProcessId] = if ($process.ProcessId -eq $Root) { 'app' }
        elseif (!$process.CommandLine) { 'unknown' }
        elseif ($process.CommandLine -match '(?:^|\s)--type=(renderer|gpu-process|utility)(?:\s|$)') { $Matches[1] }
        elseif ($process.CommandLine -match '(?:^|\s)--type=') { 'other' }
        else { 'browser' }
    }
    foreach ($row in $Counters) {
        [ordered]@{
            role = $roles[[int]$row.IDProcess] ?? 'unknown'
            privateBytes = [long]$row.PrivateBytes
            workingSetPrivate = [long]$row.WorkingSetPrivate
        }
    }
}

function Read-Sample {
    param([int]$Root, [ValidateSet('TextPier', 'Edge')][string]$Application, [switch]$Details)
    $processes = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name)
    $tree = @(Get-Tree $Root $processes)
    $browser = if ($Application -eq 'TextPier') { 'msedgewebview2.exe' } else { 'msedge.exe' }
    $tree = @($tree.Where({ $_.ProcessId -eq $Root -or $_.Name -eq $browser }))
    if (!$tree.Where({ $_.ProcessId -eq $Root }) -or !$tree.Where({ $_.Name -eq $browser })) {
        throw "$Application process tree was unavailable."
    }
    $counters = @{}
    $filter = ($tree | ForEach-Object { 'IDProcess = ' + $_.ProcessId }) -join ' OR '
    $rows = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter $filter)
    foreach ($row in $rows) {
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
    $sample = [ordered]@{
        totalMB = ($rootBytes + $browserBytes) / 1e6
        appMB = $rootBytes / 1e6
        childMB = $browserBytes / 1e6
        processes = $counters.Count
    }
    if ($Details) {
        $sample.breakdown = @(Get-MemoryBreakdown $Root $rows)
        $sample.availableMB = [Math]::Round((Get-CimInstance Win32_PerfRawData_PerfOS_Memory).AvailableBytes / 1e6)
    }
    [pscustomobject]$sample
}

function Read-Samples {
    param([int]$Root, [string]$Application, [switch]$VerifyEdgeWindow)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $samples = for ($sample = 0; $sample -lt 10; $sample++) {
        $delay = 3000 * $sample - $clock.ElapsedMilliseconds
        if ($delay -gt 0) { Start-Sleep -Milliseconds $delay }
        if ($VerifyEdgeWindow -and (Get-EdgeRoot).root -ne $Root) { return $null }
        Read-Sample $Root $Application -Details:$ProfileOpen
    }
    $result = [ordered]@{
        totalMB = [Math]::Round((Get-Median $samples.totalMB), 1)
        appMB = [Math]::Round((Get-Median $samples.appMB), 1)
        childMB = [Math]::Round((Get-Median $samples.childMB), 1)
        processes = Get-Median $samples.processes
    }
    if ($ProfileOpen) { $result.samples = $samples }
    $result
}

$session = [Diagnostics.Process]::GetCurrentProcess().SessionId

function Get-EngineVersion {
    param([int]$Root, [string]$Application)
    $snapshot = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, ExecutablePath)
    $engine = if ($Application -eq 'TextPier') {
        Get-Tree $Root $snapshot | Where-Object { $_.Name -eq 'msedgewebview2.exe' -and $_.ExecutablePath } |
            Select-Object -First 1
    } else {
        $snapshot | Where-Object ProcessId -eq $Root | Select-Object -First 1
    }
    if (!$engine.ExecutablePath) { throw "$Application engine version was unavailable." }
    [Diagnostics.FileVersionInfo]::GetVersionInfo($engine.ExecutablePath).ProductVersion
}

function Get-WindowsVersion {
    $version = [Environment]::OSVersion.Version
    if ($version.Build -ge 22000) { 'Windows 11' } else { 'Windows 10' }
}

function Get-BinaryArchitecture {
    param([string]$Executable)
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($Executable))
    try {
        $reader.BaseStream.Position = 0x3C
        $reader.BaseStream.Position = $reader.ReadInt32()
        if ($reader.ReadUInt32() -ne 0x4550) { throw 'Invalid Windows executable.' }
        switch ($reader.ReadUInt16()) {
            0x8664 { 'x64' }
            0xAA64 { 'arm64' }
            default { throw 'Unsupported TextPier executable architecture.' }
        }
    } finally {
        $reader.Dispose()
    }
}

function Write-Record {
    param([System.Collections.IDictionary]$Record)
    $json = $Record | ConvertTo-Json -Depth 8
    if ($Output) { $json | Set-Content -LiteralPath $Output -Encoding utf8 }
    elseif (!$Running) { $json }
}

if ($Running) {
    $textpier = @(Get-Process -Name textpier -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session)
    $record = $null
    $textpierLine = 'TextPier: skipped (one running instance is required)'
    if ($textpier.Count -eq 1) {
        try {
            $info = Get-CimInstance Win32_Process -Filter ('ProcessId = ' + $textpier[0].Id) -Property ExecutablePath
            $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($info.ExecutablePath)
            $textpierStats = Read-Samples $textpier[0].Id 'TextPier'
            $record = [ordered]@{
                version = 'v{0}.{1}.{2}' -f $version.ProductMajorPart, $version.ProductMinorPart, $version.ProductBuildPart
                architecture = Get-BinaryArchitecture $info.ExecutablePath
                windowsVersion = Get-WindowsVersion
                source = 'my PC, phone paired'
                textpier = [ordered]@{
                    engineVersion = Get-EngineVersion $textpier[0].Id 'TextPier'
                    open = $textpierStats
                }
            }
            $textpierLine = 'TextPier: {0:0} MB' -f $textpierStats.totalMB
        } catch {
            $record = $null
            $textpierLine = 'TextPier: skipped (process readings were unavailable)'
        }
    }

    $edgeLine = 'Edge app: skipped (window or process readings were unavailable)'
    try {
        $candidate = Get-EdgeRoot
        if (!$candidate.root) {
            $edgeLine = 'Edge app: skipped ({0})' -f $candidate.reason
        } else {
            $edgeStats = Read-Samples $candidate.root 'Edge' -VerifyEdgeWindow
            $edgeLine = 'Edge app: skipped (Edge windows changed during sampling)'
            if ($edgeStats) {
                if ($record) {
                    $record.edge = [ordered]@{
                        engineVersion = Get-EngineVersion $candidate.root 'Edge'
                        open = $edgeStats
                    }
                }
                $edgeLine = 'Edge app: {0:0} MB' -f $edgeStats.totalMB
            }
        }
    } catch {
        $edgeLine = 'Edge app: skipped (window or process readings were unavailable)'
    }
    $textpierLine
    $edgeLine
    if ($record) { Write-Record $record }
    return
}

function Wait-ForStableMemory {
    param([Diagnostics.Process]$Process, [string]$Application)
    Start-Sleep -Seconds 45
    $recent = [Collections.Generic.Queue[double]]::new()
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    $childName = if ($Application -eq 'TextPier') { 'msedgewebview2.exe' } else { 'msedge.exe' }
    while ($deadline.Elapsed.TotalSeconds -lt 120) {
        if ($Process.HasExited) { throw "$Application exited before memory settled." }
        $snapshot = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name)
        $candidateIds = @(Get-Tree $Process.Id $snapshot | Where-Object {
            $_.ProcessId -ne $Process.Id -and $_.Name -eq $childName
        } | Select-Object -ExpandProperty ProcessId)
        $renderer = if ($candidateIds.Count) {
            $filter = ($candidateIds | ForEach-Object { "ProcessId = $_" }) -join ' OR '
            Get-CimInstance Win32_Process -Filter $filter -Property CommandLine | Where-Object {
                $_.CommandLine -match '(?:^|\s)--type=renderer(?:\s|$)'
            } | Select-Object -First 1
        }
        if ($renderer) {
            try {
                $recent.Enqueue((Read-Sample $Process.Id $Application).totalMB)
                if ($recent.Count -gt 3) { $null = $recent.Dequeue() }
                if ($recent.Count -eq 3) {
                    $bounds = $recent | Measure-Object -Minimum -Maximum
                    if ($bounds.Minimum -gt 0 -and $bounds.Maximum -le 1.02 * $bounds.Minimum) { return }
                }
            } catch {
                $recent.Clear()
            }
        } else {
            $recent.Clear()
        }
        Start-Sleep -Seconds 3
    }
    throw "$Application did not reach a steady working set with a renderer."
}

function Measure-Application {
    param([string]$Executable, [string]$Application, [string]$Profile, [switch]$InTray)
    New-Item -ItemType Directory -Path $Profile | Out-Null
    $process = $null
    $profileLinks = [ordered]@{}
    try {
        if ($Application -eq 'TextPier') {
            # Tauri resolves Windows known folders. Redirect its fresh runner directories for this launch.
            foreach ($path in $profiles) {
                if (Test-Path -LiteralPath $path) { throw 'A TextPier data folder already exists on the runner.' }
                $target = Join-Path $Profile ('appdata-' + $profileLinks.Count)
                New-Item -ItemType Directory -Path $target | Out-Null
                '{"automatic_update_checks":false}' | Set-Content -LiteralPath (Join-Path $target 'settings.json') -Encoding utf8
                $link = New-Item -ItemType Junction -Path $path -Target $target
                $profileLinks[$link.FullName] = $target
            }
            $launch = @{}
            if ($InTray) { $launch.ArgumentList = '--minimized' }
            $process = Start-Process -FilePath $Executable -PassThru @launch -Environment @{
                WEBVIEW2_USER_DATA_FOLDER = (Join-Path $Profile 'WebView2')
                WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $null
            }
        } else {
            $process = Start-Process -FilePath $Executable -PassThru -ArgumentList @(
                "--app=$messagesUrl", ('--user-data-dir="' + $Profile + '"'),
                '--no-first-run', '--no-default-browser-check'
            )
        }

        if ($InTray) { Write-Host 'Sampling a fresh TextPier --minimized launch.' }
        else { Write-Host "Sampling $Application with its window open." }
        Wait-ForStableMemory $process $Application
        Start-Sleep -Seconds 60
        if ($Application -eq 'TextPier') {
            $visible = [MemoryWindows]::TextPierWindowIsVisible($process.Id)
            if ($visible -eq $InTray.IsPresent) {
                throw "TextPier window visibility was unexpected (minimized launch: $($InTray.IsPresent), taskbar available: $([MemoryWindows]::HasTaskbar()))."
            }
            $samples = Read-Samples $process.Id $Application
            if ($InTray) { return $samples }
            return [ordered]@{ engineVersion = Get-EngineVersion $process.Id $Application; open = $samples }
        }
        $open = Read-Samples $process.Id $Application
        $engineVersion = Get-EngineVersion $process.Id $Application
        $process.Refresh()
        $window = $process.MainWindowHandle
        if (!$window) { throw 'The Edge app window was unavailable.' }
        if (![MemoryWindows]::ShowWindowAsync($window, 6)) {
            throw 'Could not minimize the Edge app.'
        }
        Start-Sleep -Seconds 60
        if ($process.HasExited -or ![MemoryWindows]::IsIconic($window)) {
            throw 'The Edge app did not stay open in the background.'
        }
        [ordered]@{
            engineVersion = $engineVersion
            open = $open
            background = Read-Samples $process.Id $Application
        }
    } finally {
        try {
            if ($process -and !$process.HasExited) {
                $process.Kill($true)
                $process.WaitForExit()
            }
        } finally {
            if ($process) { $process.Dispose() }
            foreach ($path in $profileLinks.Keys) {
                $link = Get-Item -LiteralPath $path
                if ($link.LinkType -ne 'Junction' -or $link.Target -ne $profileLinks[$path]) {
                    throw 'A temporary TextPier data link changed during the benchmark.'
                }
                [IO.Directory]::Delete($path)
            }
        }
    }
}

if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows' -or
    $env:RUNNER_ARCH -notin @('X64', 'ARM64') -or !$env:RUNNER_TEMP -or $env:ImageOS -notmatch '^[a-z0-9-]+$') {
    throw 'Use the GitHub-hosted Windows memory workflow to measure a setup.'
}
$installer = Get-Item -LiteralPath $Setup
$architecture = $env:RUNNER_ARCH.ToLowerInvariant()
if ($installer.PSIsContainer -or $installer.Name -cnotmatch "^TextPier_(\d+\.\d+\.\d+)_$architecture-setup\.exe$") {
    throw 'Use a published TextPier setup for this runner architecture.'
}
$version = $Matches[1]
Write-Host "Windows taskbar available before setup: $([MemoryWindows]::HasTaskbar())."
$profiles = foreach ($folder in @('LocalApplicationData', 'ApplicationData')) {
    $directory = [Environment]::GetFolderPath($folder)
    if (!$directory) { throw 'The Windows runner has no application data directory.' }
    Join-Path $directory 'io.github.theminionooo.textpier'
}
$profiles = @($profiles | Select-Object -Unique)
$registration = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\TextPier'
$registrations = @("HKCU:\$registration", "HKLM:\$registration",
    'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\TextPier')
if ((Get-Process -Name textpier -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session) -or
    (Test-Path -LiteralPath $registrations | Where-Object { $_ }) -or
    (Test-Path -LiteralPath $profiles | Where-Object { $_ })) {
    throw 'The Windows runner already has a TextPier installation or profile.'
}
$edge = @(
    (Join-Path $([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft/Edge/Application/msedge.exe'),
    (Join-Path $env:ProgramFiles 'Microsoft/Edge/Application/msedge.exe')
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (!$edge) { throw 'Microsoft Edge is required for the comparison.' }

$temporary = (Resolve-Path -LiteralPath $env:RUNNER_TEMP).Path
$root = Join-Path $temporary ("textpier-memory-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$install = Join-Path $root 'install'
$record = $null
try {
    $setupRun = Start-Process -FilePath $installer.FullName -ArgumentList '/S', '/NS', "/D=$install" -WindowStyle Hidden -Wait -PassThru
    if ($setupRun.ExitCode -ne 0) { throw 'The TextPier setup did not finish successfully.' }
    $installedBytes = (Get-ChildItem -LiteralPath $install -Recurse -Force -File | Measure-Object Length -Sum).Sum
    $executable = Join-Path $install 'textpier.exe'
    if ((Get-BinaryArchitecture $executable) -ne $architecture) { throw 'Unexpected installed executable architecture.' }
    $record = [ordered]@{
        version = "v$version"
        architecture = $architecture
        runnerImage = $env:ImageOS
        source = 'clean install, signed out'
        setupMB = [Math]::Round($installer.Length / 1e6, 2)
        installedMB = [Math]::Round($installedBytes / 1e6, 2)
    }
    if ($ProfileOpen) {
        $record.textpier = Measure-Application $executable 'TextPier' (Join-Path $root 'Open')
    } else {
        $runs = for ($attempt = 1; $attempt -le 3; $attempt++) {
            Write-Host "Measuring run $attempt of 3."
            $textpierStats = Measure-Application $executable 'TextPier' (Join-Path $root "TextPier-$attempt")
            $textpierStats.background = Measure-Application $executable 'TextPier' (Join-Path $root "Tray-$attempt") -InTray
            $edgeStats = Measure-Application $edge 'Edge' (Join-Path $root "Edge-$attempt")
            [pscustomobject]@{ textpier = $textpierStats; edge = $edgeStats }
        }
        $median = ($runs | Sort-Object { $_.textpier.open.totalMB })[1]
        $record.textpier = $median.textpier
        $record.edge = $median.edge
    }
} finally {
    try {
        $uninstaller = Join-Path $install 'uninstall.exe'
        if (Test-Path -LiteralPath $uninstaller) {
            $removed = Start-Process -FilePath $uninstaller -ArgumentList '/S', "_?=$install" -WindowStyle Hidden -Wait -PassThru
            if ($removed.ExitCode -ne 0 -or (Test-Path -LiteralPath $registrations[0])) {
                throw 'The temporary TextPier uninstall did not clear its registration.'
            }
        }
    } finally {
        $resolvedRoot = (Resolve-Path -LiteralPath $root).Path
        if ((Split-Path -Parent $resolvedRoot) -ne $temporary -or
            (Split-Path -Leaf $resolvedRoot) -cnotmatch '^textpier-memory-[a-f0-9]{32}$') {
            throw 'The benchmark folder could not be verified for cleanup.'
        }
        for ($attempt = 1; $attempt -le 10 -and (Test-Path -LiteralPath $resolvedRoot); $attempt++) {
            try {
                Remove-Item -LiteralPath $resolvedRoot -Recurse -Force
            } catch {
                if ($attempt -eq 10) { throw 'Could not remove the temporary benchmark folder.' }
                Start-Sleep -Seconds 1
            }
        }
    }
}
if ($TrialsOutput -and !$ProfileOpen) {
    ConvertTo-Json -InputObject $runs -Depth 8 | Set-Content -LiteralPath $TrialsOutput -Encoding utf8
}
Write-Record $record
