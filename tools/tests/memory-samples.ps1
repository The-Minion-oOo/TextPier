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

function Measure-Fixture([double[]]$Series, [switch]$Running, [switch]$ProfileOpen) {
    $script:values = [Collections.Generic.Queue[double]]::new($Series)
    Read-Samples 1 TextPier 6>$null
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

if (!(Test-StableWindow (100,100,100,100,150,100,100,100,100,100))) {
    throw 'Rejected a single spike.'
}
$normal = Measure-Fixture $falling
if ($normal.totalMB -ne 74 -or $normal.samples) { throw 'Changed the release reading.' }
$trace = Measure-Fixture ($falling + $high) -ProfileOpen
if ($trace.totalMB -ne 74 -or $trace.childMB -ne 71 -or $trace.initialStable -or
    !$trace.laterStable -or $trace.samples.Count -ne 10 -or $trace.laterSamples[0].totalMB -ne 110) {
    throw 'Did not preserve both windows.'
}
$reverse = Measure-Fixture ($high + $falling) -ProfileOpen
if ($reverse.totalMB -ne 110 -or !$reverse.initialStable -or $reverse.laterStable -or $values.Count) {
    throw 'Skipped the second window after a stable first reading.'
}
$runningResult = Measure-Fixture $falling -Running
if ($runningResult.totalMB -ne 74 -or $runningResult.samples) { throw 'Changed the running app reading.' }
