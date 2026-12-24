param([switch]$NativeHelper)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

if ($NativeHelper) {
    Add-Type -Path (Join-Path $root 'CaptureProcesses.cs')
    $reason = $null
    $rejected = $false
    try {
        [void][CaptureErrorChecking]::TryDisable(
            [Diagnostics.Process]::GetCurrentProcess(), 'fixture-desktop', [ref]$reason)
    } catch {
        $rejected = $_.Exception.GetBaseException() -is [ArgumentException]
    }
    if (-not $rejected) { throw 'A non-Excel process was accepted.' }

    $method = [CaptureErrorChecking].GetMethod('BusyReason', [Reflection.BindingFlags]'NonPublic,Static')
    $busy = [Runtime.InteropServices.COMException]::new('Fixture busy', -2147418111)
    $diagnostic = $method.Invoke($null, @($busy))
    if ($diagnostic -notlike '*0x80010001*') { throw 'COM HRESULT was lost.' }
    'Native helper compiled, rejected a foreign process and preserved the COM HRESULT.'
    return
}

# A fresh test process isolates this stand-in from the actual native helper.
Add-Type -TypeDefinition @'
using System;
public sealed class CaptureErrorChecking : IDisposable
{
    public static bool Available;
    public static int Acquisitions;
    public static int Disposals;
    public static object Application;

    public static CaptureErrorChecking TryDisable(object process, string desktop, out string reason)
    {
        Acquisitions++;
        reason = Available ? null : "Owned Excel COM acquisition was unavailable with HRESULT 0x80010001.";
        return Available ? new CaptureErrorChecking() : null;
    }

    public object GetOwnedApplication() { return Application; }
    public void Dispose() { Disposals++; }
}
'@

$module = Import-Module (Join-Path $root 'TargetedChartSheets.psm1') -Force -PassThru
& $module {
    # This fixture isolates COM borrowing; the separate monitor test owns real helpers.
    $script:warningEntries = 0
    $script:warningExits = 0
    function Enter-TargetedChartWarningScope {
        param($Entry)
        $script:warningEntries++
        $Entry.native_chart_warning_observations = @()
        return @{fixture=$true}
    }
    function Exit-TargetedChartWarningScope {
        param($Entry, $Guard)
        if (-not $Guard.fixture) { throw 'Unexpected warning scope.' }
        $script:warningExits++
    }
    $entry = @{ process = [Diagnostics.Process]::GetCurrentProcess(); desktop_name = 'fixture-desktop'; staged = 'fixture.xlsx' }
    $script:operations = 0
    $failed = $false
    try {
        Invoke-OwnedChartOperation $entry { $script:operations++ }
    } catch {
        $failed = $_.Exception.Message -like '*0x80010001*'
    }
    if (-not $failed -or $script:operations -ne 0) {
        throw 'An unavailable application lost its diagnostic or executed the chart operation.'
    }

    [CaptureErrorChecking]::Available = $true
    [CaptureErrorChecking]::Application = [pscustomobject]@{
        ActiveWorkbook = [pscustomobject]@{ FullName = 'fixture.xlsx'; Charts = @() }
    }
    Invoke-OwnedChartOperation $entry { $script:operations++ }
    if ($script:operations -ne 1 -or [CaptureErrorChecking]::Disposals -ne 1) {
        throw 'Successful acquisition did not execute exactly once and dispose its scope.'
    }

    [CaptureErrorChecking]::Application.ActiveWorkbook.FullName = 'other.xlsx'
    $failed = $false
    try {
        Invoke-OwnedChartOperation $entry { $script:operations++ }
    } catch {
        $failed = $_.Exception.Message -like '*Unexpected chart-sheet workbook*'
    }
    if (-not $failed -or $script:operations -ne 1 -or [CaptureErrorChecking]::Disposals -ne 2) {
        throw 'Workbook identity rejection failed or leaked the acquired scope.'
    }
    if ($script:warningEntries -ne 3 -or $script:warningExits -ne 3) {
        throw 'Chart warning scopes were not closed on every acquisition outcome.'
    }
    'Chart acquisition reports unavailable COM, executes once and retains workbook identity checks.'
}
