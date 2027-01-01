#Requires -Version 7.4
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/../memory-samples.ps1"

function Start-Sleep([int]$Milliseconds) {}
function Read-Sample($Root, $Application, [switch]$Details) {
    $value = $script:values.Dequeue()
    [pscustomobject]@{
        totalMB = $value
        appMB = 3
        childMB = $value - 3
        processes = 8
    }
}

function Measure-Fixture([double[]]$Series, [switch]$Running) {
    $ProfileOpen = !$Running
    $script:values = [Collections.Generic.Queue[double]]::new($Series)
    Read-Samples 1 TextPier
}

$falling = 85,84,82,79,76,72,67,65,62,65
$high = @(110) * 10
foreach ($series in @($falling, (60..69), (100,100,100,108,109,109,108,100,100,100))) {
    if (Test-StableWindow $series) { throw 'Accepted an unsettled reading.' }
}
if (!(Test-StableWindow (100,100,100,100,100,100,100,102,102,102))) {
    throw 'Rejected a reading at the 2% boundary.'
}
if (Test-StableWindow (100,100,100,0,100,100,100,100,100,100)) {
    throw 'Accepted a zero reading.'
}

$stable = Measure-Fixture $high
if ($stable.readings -ne 10 -or $stable.totalMB -ne 110) { throw 'Skipped a stable high reading.' }
$later = Measure-Fixture ($falling + $high)
if ($later.totalMB -ne 110 -or $later.childMB -ne 107 -or $later.readings -le 10 -or
    $later.samples.Count -ne 10 -or $later.initialSamples[0].totalMB -ne 85) {
    throw 'Did not keep the settled samples and original trace.'
}
$runningResult = Measure-Fixture $falling -Running
if ($runningResult.totalMB -ne 74 -or $runningResult.samples) { throw 'Changed the running app reading.' }
try {
    Measure-Fixture (10..59)
    throw 'Accepted a continuous rise.'
} catch {
    if ($_.Exception.Message -ne 'TextPier memory did not settle during sampling.') { throw }
}
if ($values.Count -ne 0) { throw 'Stopped before the last allowed reading.' }
