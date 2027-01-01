#Requires -Version 7.4
param(
    [Parameter(Mandatory)]
    [ValidatePattern('\Av[0-9]+\.[0-9]+\.[0-9]+\z', Options = 'None')]
    [string]$Tag,
    [Parameter(Mandatory)]
    [ValidateSet('x64', 'arm64')]
    [string]$Architecture
)

$ErrorActionPreference = 'Stop'
$version = $Tag.Substring(1)
$base = "https://github.com/$env:GITHUB_REPOSITORY/releases/download/$tag"
$name = "TextPier_${version}_$($Architecture)-setup.exe"
$checksums = Join-Path $env:RUNNER_TEMP 'textpier-memory-checksums.txt'
$file = Join-Path $env:RUNNER_TEMP $name
Invoke-WebRequest "$base/SHA256SUMS.txt" -OutFile $checksums
$match = @(Get-Content -LiteralPath $checksums |
  Where-Object { $_ -cmatch ('^[a-fA-F0-9]{64}\s+\*?' + [regex]::Escape($name) + '$') })
if ($match.Count -ne 1) { throw 'The release is missing a unique setup checksum.' }
Invoke-WebRequest "$base/$name" -OutFile $file
if ((Get-FileHash -LiteralPath $file).Hash -ne $match[0].Substring(0, 64)) {
  throw 'The published setup checksum does not match.'
}
$file
