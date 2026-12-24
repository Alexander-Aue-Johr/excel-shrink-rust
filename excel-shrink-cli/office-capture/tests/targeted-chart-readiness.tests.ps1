$ErrorActionPreference = 'Stop'
$assets = Split-Path $PSScriptRoot -Parent
$module = Import-Module (Join-Path $assets 'TargetedChartWarningMonitor.psm1') -Force -PassThru
$root = Join-Path $env:TEMP ('chart-readiness-tests-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$path = Join-Path $root 'ready.json'
$helper = @{HasExited=$false}

Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Threading;

public sealed class ChartReadinessDelayedLock : IDisposable
{
    private readonly Thread release;

    public ChartReadinessDelayedLock(string path)
    {
        var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.None);
        release = new Thread(() => {
            Thread.Sleep(300);
            stream.Dispose();
        });
        release.Start();
    }

    public void Dispose()
    {
        release.Join();
    }
}
'@

[IO.File]::WriteAllText($path, '{"monitor_pid":123,"owner_pid":456}')
$held = [ChartReadinessDelayedLock]::new($path)
$clock = [Diagnostics.Stopwatch]::StartNew()
try {
    $ready = & $module { param($path, $helper) Read-TargetedChartWarningReady $path $helper 2 } $path $helper
    if ($ready.monitor_pid -ne 123 -or $ready.owner_pid -ne 456) { throw 'Readiness payload changed.' }
    if ($clock.Elapsed.TotalMilliseconds -lt 200) { throw 'Exclusive lock was not exercised.' }
} finally {
    $held.Dispose()
}

$held = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::None)
$clock.Restart()
try {
    $failed = $false
    try { & $module { param($path, $helper) Read-TargetedChartWarningReady $path $helper 0.15 } $path $helper | Out-Null }
    catch { $failed = $_.Exception.Message -like '*startup budget*' }
    if (!$failed -or $clock.Elapsed.TotalSeconds -gt 2) { throw 'Persistent lock escaped the deadline.' }
} finally {
    $held.Dispose()
}

$failed = $false
try { & $module { param($path) Read-TargetedChartWarningReady $path @{HasExited=$true} 2 } $path | Out-Null }
catch { $failed = $_.Exception.Message -like '*exited before readiness*' }
if (!$failed) { throw 'Exited helper readiness was accepted.' }

[IO.File]::WriteAllText($path, 'not JSON')
$clock.Restart()
$failed = $false
try { & $module { param($path, $helper) Read-TargetedChartWarningReady $path $helper 2 } $path $helper | Out-Null }
catch { $failed = $_.Exception.Message -notlike '*startup budget*' }
if (!$failed -or $clock.Elapsed.TotalSeconds -ge 1) { throw 'Malformed JSON was retried or accepted.' }

$failed = $false
try { & $module { param($path, $helper) Read-TargetedChartWarningReady $path $helper 0.15 } (Join-Path $root 'missing.json') $helper | Out-Null }
catch { $failed = $_.Exception.Message -like '*startup budget*' }
if (!$failed) { throw 'Missing readiness did not reach its bounded failure.' }

'Five readiness controls passed: released lock, persistent lock, exited helper, malformed JSON, missing publication.'
"Evidence directory: $root"
