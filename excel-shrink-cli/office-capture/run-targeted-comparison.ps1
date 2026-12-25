<#
.SYNOPSIS
Runs the targeted comparison on an owned private desktop.
.DESCRIPTION
Both the CLI and its Excel hosts inherit this desktop. The expected-desktop
guard prevents visible Excel on the user's desktop. Closing the cleanup job
releases only this comparison's processes, including interrupted runs.
#>
param(
    [Parameter(Mandatory=$true)][string]$Binary,
    [Parameter(Mandatory=$true)][string]$Original,
    [Parameter(Mandatory=$true)][string]$Default,
    [Parameter(Mandatory=$true)][string]$Output,
    [string]$XmlScratchRoot,
    [Parameter(Mandatory=$true)][string]$ObservatoryGroup,
    [string]$ReferencePlan,
    [switch]$SavedState,
    [switch]$ObserveHiddenTailAliases,
    [string]$WorksheetView,
    [switch]$SkipCheckPerformance,
    [switch]$CheckPerformance,
    [switch]$SerialCaptures,
    [ValidateSet('conservative', 'deterministic')][string]$ChartCaptureMode = 'deterministic',
    [switch]$PrepareArtifactsOnly,
    [ValidateRange(1, 86400)][int]$OperationTimeoutSeconds = 120,
    [ValidateRange(1, 86400)][int]$CaptureIdleTimeoutSeconds = 120
)
$ErrorActionPreference = 'Stop'
if ($SavedState -and -not $ReferencePlan) {
    throw 'Saved-state observations require an explicit reference plan.'
}
if ($ObserveHiddenTailAliases -and -not $ReferencePlan) {
    throw 'Hidden-tail observations require an explicit reference plan.'
}
$resolvedWorksheetView = $null
if ($WorksheetView) {
    if ($ReferencePlan -or $CheckPerformance) { throw 'Worksheet views require the standard two-input targeted comparison.' }
    $resolvedWorksheetView = [IO.Path]::GetFullPath($WorksheetView)
    if ($resolvedWorksheetView.Contains('"') -or -not [IO.File]::Exists($resolvedWorksheetView)) {
        throw 'Worksheet-view request must be an existing JSON file.'
    }
}
$resolvedXmlScratchRoot = $null
if ($XmlScratchRoot) {
    if ($ReferencePlan) { throw 'XmlScratchRoot is available for targeted comparisons only.' }
    $resolvedXmlScratchRoot = [IO.Path]::GetFullPath($XmlScratchRoot)
    if ($resolvedXmlScratchRoot.Contains('"')) { throw 'Invalid XML scratch directory path.' }
    # A trailing backslash must not escape the closing native argument quote.
    if ($resolvedXmlScratchRoot.EndsWith('\')) { $resolvedXmlScratchRoot += '.' }
}
Import-Module (Join-Path $PSScriptRoot 'TargetedProcessObservation.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedCapturePlan.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedExitFailure.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedResidentCleanup.psm1') -Force
Add-Type -Path @((Join-Path $PSScriptRoot 'CaptureProcesses.cs'), (Join-Path $PSScriptRoot 'CaptureDesktop.cs'))
$desktop = New-Object CaptureDesktop
$owned = New-Object CaptureProcesses
$process = $null
$nativeStartedMs = 0L
$outputExistedBefore = [IO.Directory]::Exists($Output)
$captureIdleTimedOut = $false
$capturePlanFailure = $null
$planStamp = 0L
$registrationOwner = [Guid]::NewGuid().ToString('N')
$previousRegistrationOwner = $env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER
try {
    $env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER = $registrationOwner
    $null = Write-TargetedRegistrationLaunchOwner -Output $Output `
        -OwnerToken $registrationOwner -LauncherPath $PSCommandPath
    $env:EXCEL_SHRINK_EXPECTED_DESKTOP = $desktop.Name
    if ($ReferencePlan) {
        if ($CheckPerformance -or $SerialCaptures -or $PrepareArtifactsOnly) {
            throw 'Reference plans require the original/default reference comparison mode.'
        }
        $arguments = 'regression reference-compare --original "{0}" --default "{1}" --output "{2}" --plan "{3}"' -f `
            $Original, $Default, $Output, $ReferencePlan
        if ($SavedState) { $arguments += ' --saved-state' }
        if ($ObserveHiddenTailAliases) { $arguments += ' --observe-hidden-tail-aliases' }
    } else {
        $arguments = 'regression targeted-compare --original "{0}" --default "{1}" --output "{2}" --observatory-group-dir "{3}" --host-script "{4}"' -f `
            $Original, $Default, $Output, $ObservatoryGroup, (Join-Path $PSScriptRoot 'targeted-comparison-host.ps1')
        $arguments += ' --chart-capture-mode ' + $ChartCaptureMode
    }
    if ($resolvedWorksheetView) { $arguments += ' --worksheet-view "' + $resolvedWorksheetView + '"' }
    $arguments += ' --operation-timeout-seconds ' + $OperationTimeoutSeconds
    if ($resolvedXmlScratchRoot) { $arguments += ' --xml-scratch-root "' + $resolvedXmlScratchRoot + '"' }
    if ($SkipCheckPerformance -and $CheckPerformance) { throw 'Choose CheckPerformance or SkipCheckPerformance.' }
    if ($CheckPerformance) { $arguments += ' --check-performance' }
    if ($SerialCaptures) { $arguments += ' --serial-captures' }
    if ($PrepareArtifactsOnly) { $arguments += ' --prepare-artifacts-only' }
    $idle = [Diagnostics.Stopwatch]::StartNew()
    $lastCaptureSequence = 0L
    $lastProgressSequence = 0L
    $process = $desktop.Start($Binary, $arguments, $owned)
    $nativeStartedMs = ([DateTimeOffset]$process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
    while (-not $process.WaitForExit(500)) {
        $planPath = [IO.Path]::Combine($Output, 'capture-regions.jsonl')
        if ([IO.File]::Exists($planPath)) {
            $stamp = [IO.File]::GetLastWriteTimeUtc($planPath).Ticks
            if ($stamp -ne $planStamp) {
                try { $capturePlanFailure = Get-TargetedFullGridPlanFailure $planPath }
                catch [IO.FileNotFoundException] { continue }
                $planStamp = $stamp
                if ($null -ne $capturePlanFailure) { throw $capturePlanFailure.error }
            }
        }
        $telemetryPath = [IO.Path]::Combine($Output, 'telemetry.json')
        if ([IO.File]::Exists($telemetryPath)) {
            # A transient read or ordinary heartbeat must never extend the deadline.
            try {
                $progress = [IO.File]::ReadAllText($telemetryPath) | ConvertFrom-Json
                $sequence = [long]$progress.capture_success_sequence
                $workSequence = [long]$progress.capture_progress_sequence
                if ($sequence -gt $lastCaptureSequence -or $workSequence -gt $lastProgressSequence) {
                    $lastCaptureSequence = [Math]::Max($lastCaptureSequence, $sequence)
                    $lastProgressSequence = [Math]::Max($lastProgressSequence, $workSequence)
                    $idle.Restart()
                }
            } catch [System.IO.IOException] { }
              catch [System.ArgumentException] { }
        }
        if ($idle.Elapsed.TotalSeconds -ge $CaptureIdleTimeoutSeconds) {
            $captureIdleTimedOut = $true
            throw "No verified validation progress for $CaptureIdleTimeoutSeconds seconds; stopping this attempt."
        }
    }
    if ($process.ExitCode -ne 0) {
        $failurePath = [IO.Path]::Combine($Output, 'failure.json')
        if (-not $outputExistedBefore -and -not [IO.File]::Exists($failurePath)) {
            [void][IO.Directory]::CreateDirectory($Output)
            $failure = Get-TargetedExitFailure -Output $Output -ExitCode $process.ExitCode `
                -ReferenceMode:([bool]$ReferencePlan)
            [IO.File]::WriteAllText($failurePath, ($failure | ConvertTo-Json))
        }
        throw "Targeted comparison failed; inspect $Output/failure.json."
    }
} finally {
    $profileLeases = @()
    if ($null -ne $process) {
        try {
            $profileLeases = @(Get-TargetedOwnedProfileLeases -Output $Output `
                -PoolRoot $env:EXCEL_SHRINK_WEBVIEW_PROFILE_POOL `
                -OwnerProcessId $process.Id -OwnerStartedMs $nativeStartedMs)
        } catch { Write-Warning "Cannot capture profile recovery identities: $($_.Exception.Message)" }
        try {
            $cleanup = Stop-TargetedResidentSessions -Output $Output
            if (-not $process.HasExited) { $null = $process.WaitForExit(5000) }
        } catch {
            Write-Warning "Graceful resident cleanup failed: $($_.Exception.Message)"
        }
    }
    try {
        try {
            if (-not $owned.TerminateAndWait(10000)) { throw 'Owned comparison job exit remains unconfirmed.' }
            if ($null -ne $process) {
                if (-not $env:EXCEL_SHRINK_WORKBOOK_POOL_CONNECTION) {
                    $null = Restore-TargetedOwnedRegistrationJournals -Output $Output `
                        -OwnerToken $registrationOwner -WholeJobExitConfirmed
                }
                Write-TargetedOwnedJobExit -Output $Output -OwnerProcessId $process.Id `
                    -OwnerStartedMs $nativeStartedMs -ProfileLeases $profileLeases
            }
        } finally { $owned.Dispose() }
    } finally {
        $env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER = $previousRegistrationOwner
        if ($null -ne $process) { $process.Dispose() }
        $desktop.Dispose()
        if ($captureIdleTimedOut -or $null -ne $capturePlanFailure) {
            # The CLI was terminated before it could publish a failure. Keep the
            # durable error and live mirror consistent with the launcher result.
            try {
                $message = if ($capturePlanFailure) { $capturePlanFailure.error } else { "No verified validation progress for $CaptureIdleTimeoutSeconds seconds; stopping this attempt." }
                [void][IO.Directory]::CreateDirectory($Output)
                $failure = if ($capturePlanFailure) { $capturePlanFailure } else { @{status='failed';error=$message;kind='capture_idle_timeout';timeout_seconds=$CaptureIdleTimeoutSeconds} }
                [IO.File]::WriteAllText(([IO.Path]::Combine($Output, 'failure.json')),($failure|ConvertTo-Json))
                $local = [IO.Path]::Combine($Output, 'telemetry.json')
                if ([IO.File]::Exists($local)) {
                    $state = [IO.File]::ReadAllText($local) | ConvertFrom-Json
                    if ($state.PSObject.Properties['_metadata_store']) {
                        $resolved = & $Binary metadata-store read $local
                        if ($LASTEXITCODE -ne 0) { throw 'Cannot resolve SQLite telemetry during timeout cleanup.' }
                        $state = ($resolved -join "`n") | ConvertFrom-Json
                    }
                    $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
                    $state.status = 'failed'
                    $state.error = $message
                    $state.finished_at = $now
                    $state.updated_at = $now
                    $state | Add-Member -NotePropertyName revision -NotePropertyValue ([long]$state.revision + 1) -Force
                    $cleanupConfirmed = $true
                    foreach ($lane in $state.lanes) {
                        if ($lane.pid) {
                            $alive = Get-TargetedProcessAlive -ProcessId $lane.pid -StartedAt $lane.process_started_at
                            $lane.process_alive = $alive
                            $lane.lifecycle = if ($alive -eq $false) { 'closed' } else { 'failed' }
                            if ($alive -ne $false) { $cleanupConfirmed = $false }
                        }
                        foreach ($step in $lane.steps.PSObject.Properties) {
                            if ($step.Value -eq 'running') { $step.Value = 'failed' }
                        }
                    }
                    if (-not $cleanupConfirmed) { $state.status = 'cleanup_unconfirmed' }
                    $json = $state | ConvertTo-Json -Depth 20
                    [IO.File]::WriteAllText($local,$json)
                    [IO.File]::WriteAllText(([IO.Path]::Combine($ObservatoryGroup, 'targeted-comparison.json')),$json)
                    if ($state.run_id) {
                        $controlRoot = [IO.Path]::GetDirectoryName([IO.Path]::GetDirectoryName($ObservatoryGroup))
                        $registry = [IO.Path]::Combine($controlRoot, 'targeted-comparisons', ($state.run_id + '.json'))
                        if ([IO.File]::Exists($registry)) { [IO.File]::WriteAllText($registry,$json) }
                    }
                }
            } catch { Write-Warning "Could not publish timeout evidence: $($_.Exception.Message)" }
        }
    }
}
