param(
    [Parameter(Mandatory)]
    [string]$Installer
)

$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ARCH -ne 'ARM64' -or !$env:RUNNER_TEMP) {
    throw 'Run this check on an ARM64 Windows runner.'
}

$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$installDir = Join-Path $env:RUNNER_TEMP 'textpier-arm64-install'
if (Test-Path -LiteralPath $installDir) {
    throw 'The installer check needs a new directory.'
}

# NSIS requires /D to be the last argument, without quotes.
$setup = Start-Process -FilePath $installerPath -ArgumentList '/S', '/NS', "/D=$installDir" `
    -WindowStyle Hidden -Wait -PassThru
if ($setup.ExitCode -ne 0) { throw "ARM64 setup exited with $($setup.ExitCode)." }

$exe = Join-Path $installDir 'textpier.exe'
$reader = [IO.BinaryReader]::new([IO.File]::OpenRead($exe))
try {
    if ($reader.ReadUInt16() -ne 0x5a4d) { throw 'The installed file is missing its DOS header.' }
    $reader.BaseStream.Position = 0x3c
    $reader.BaseStream.Position = $reader.ReadUInt32()
    if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0xaa64) {
        throw 'The setup did not install a native ARM64 executable.'
    }
} finally {
    $reader.Dispose()
}

$process = Start-Process -FilePath $exe -ArgumentList '--minimized' -WindowStyle Hidden -PassThru
try {
    $profile = Join-Path $env:LOCALAPPDATA 'io.github.theminionooo.textpier/EBWebView/Local State'
    for ($attempt = 0; $attempt -lt 30; $attempt++) {
        if ($process.HasExited) { throw "TextPier exited with $($process.ExitCode)." }
        if (Test-Path -LiteralPath $profile) {
            'ARM64 setup installed and started TextPier with WebView2.'
            return
        }
        Start-Sleep -Seconds 1
    }
    throw 'TextPier did not initialize its WebView2 profile.'
} finally {
    if (!$process.HasExited) {
        Stop-Process -Id $process.Id
    }
}
