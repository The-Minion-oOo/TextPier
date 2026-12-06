param(
    [Parameter(Mandatory)]
    [string]$Executable,
    [Parameter(Mandatory)]
    [string]$Archive
)

$ErrorActionPreference = 'Stop'
$exe = Get-Item -LiteralPath $Executable
if ($exe.PSIsContainer -or $exe.Name -cne 'textpier.exe') {
    throw 'Supply the built textpier.exe.'
}

$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Archive)
$zip = [IO.Compression.ZipFile]::Open($output, [IO.Compression.ZipArchiveMode]::Create)
try {
    $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
        $zip,
        $exe.FullName,
        'textpier.exe',
        [IO.Compression.CompressionLevel]::Optimal
    )
    $null = $zip.CreateEntry('portable.txt')
} finally {
    $zip.Dispose()
}

$zip = [IO.Compression.ZipFile]::OpenRead($output)
try {
    if ($zip.Entries.Count -ne 2 -or
        $zip.GetEntry('textpier.exe').Length -ne $exe.Length -or
        $zip.GetEntry('portable.txt').Length -ne 0) {
        throw 'The portable ZIP does not contain the executable and empty marker.'
    }
} finally {
    $zip.Dispose()
}
