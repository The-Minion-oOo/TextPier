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
    # Keep the release reading at its original time. A trace repeats it 90 seconds later.
    $offsets = 0..9
    if ($ProfileOpen) { $offsets += 30..39 }
    $readings = foreach ($sample in $offsets) {
        $delay = 3000 * $sample - $clock.ElapsedMilliseconds
        if ($delay -gt 0) { Start-Sleep -Milliseconds $delay }
        if ($VerifyEdgeWindow -and (Get-EdgeRoot).root -ne $Root) { return $null }
        Read-Sample $Root $Application -Details:$ProfileOpen
    }
    $samples = $readings[0..9]
    if (!$Running -and !(Test-StableWindow $samples.totalMB)) {
        Write-Host "::notice::$Application memory moved by more than 2% during sampling. Check both releases on the same runners."
    }
    $result = [ordered]@{
        totalMB = [Math]::Round((Get-Median $samples.totalMB), 1)
        appMB = [Math]::Round((Get-Median $samples.appMB), 1)
        childMB = [Math]::Round((Get-Median $samples.childMB), 1)
        processes = Get-Median $samples.processes
    }
    if ($ProfileOpen) {
        $result.samples = $samples
        $result.laterSamples = $readings[10..19]
        $result.initialStable = Test-StableWindow $samples.totalMB
        $result.laterStable = Test-StableWindow $result.laterSamples.totalMB
    }
    $result
}
