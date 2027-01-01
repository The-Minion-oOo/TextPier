function Get-Median {
    param([double[]]$Values)
    if (!$Values.Count) { throw 'No samples were collected.' }
    $sorted = @($Values | Sort-Object)
    $middle = [int][Math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { return $sorted[$middle] }
    ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

function Test-StableWindow {
    param([double[]]$Values)
    if ($Values.Count -ne 10 -or $Values.Where({ $_ -le 0 }).Count) { return $false }
    # A median in each part tolerates a lone spike without hiding a steady climb or fall.
    $parts = @(
        Get-Median $Values[0..2]
        Get-Median $Values[3..6]
        Get-Median $Values[7..9]
    )
    $bounds = $parts | Measure-Object -Minimum -Maximum
    $bounds.Maximum -le 1.02 * $bounds.Minimum
}

function Read-Samples {
    param([int]$Root, [string]$Application, [switch]$VerifyEdgeWindow)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $samples = @()
    for ($sample = 0; $sample -lt 50; $sample++) {
        $delay = 3000 * $sample - $clock.ElapsedMilliseconds
        if ($delay -gt 0) { Start-Sleep -Milliseconds $delay }
        if ($VerifyEdgeWindow -and (Get-EdgeRoot).root -ne $Root) { return $null }
        $samples += Read-Sample $Root $Application -Details:$ProfileOpen
        if ($samples.Count -lt 10) { continue }
        if ($sample -eq 9 -and $ProfileOpen) { $initial = $samples }
        if ($Running -or (Test-StableWindow $samples.totalMB)) { break }
        $samples = $samples[1..9]
    }
    if ($samples.Count -ne 10) {
        throw "$Application memory did not settle during sampling."
    }
    $result = [ordered]@{
        totalMB = [Math]::Round((Get-Median $samples.totalMB), 1)
        appMB = [Math]::Round((Get-Median $samples.appMB), 1)
        childMB = [Math]::Round((Get-Median $samples.childMB), 1)
        processes = Get-Median $samples.processes
    }
    if ($ProfileOpen) {
        $result.initialSamples = $initial
        $result.samples = $samples
        $result.readings = $sample + 1
    }
    $result
}
