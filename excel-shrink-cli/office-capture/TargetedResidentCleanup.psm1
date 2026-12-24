$ErrorActionPreference = 'Stop'

function Stop-TargetedResidentSessions {
    <# .SYNOPSIS
    Give this comparison's resident launchers a bounded opportunity to clean up.
    The caller retains its owned job as the final termination boundary.
    #>
    param([string]$Output, [int]$TimeoutMilliseconds = 30000)

    if (-not [IO.Directory]::Exists($Output)) { return }
    $root = Get-Item -LiteralPath $Output -Force
    if ($root.Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw 'Resident cleanup output cannot be a reparse point.'
    }
    $sessions = @()
    foreach ($directory in Get-ChildItem -LiteralPath $Output -Directory -Filter 'resident-*') {
        if ($directory.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Resident cleanup directory cannot be a reparse point.'
        }
        $session = Join-Path $directory.FullName 'session'
        if (-not [IO.Directory]::Exists($session)) { continue }
        if ((Get-Item -LiteralPath $session -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Resident session cannot be a reparse point.'
        }
        $sessions += $session
        [IO.File]::WriteAllText((Join-Path $session 'finish.json'), '{"complete":true,"reason":"launcher_cleanup"}')
    }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $pending = @()
        foreach ($session in $sessions) {
            $complete = $false
            if ([IO.File]::Exists((Join-Path $session 'launcher-result.json'))) {
                try {
                    $metrics = [IO.File]::ReadAllText((Join-Path $session 'metrics.json')) | ConvertFrom-Json
                    $complete = $metrics.profile_job_exit_confirmed -eq $true -or
                        $metrics.pool_lease_released -eq $true -or
                        $metrics.cleanup_completed_unix_ms -gt 0
                } catch [IO.IOException] { }
                  catch [ArgumentException] { }
            }
            if (-not $complete) { $pending += $session }
        }
        if ($pending.Count -eq 0) { break }
        Start-Sleep -Milliseconds 50
    } while ($clock.ElapsedMilliseconds -lt $TimeoutMilliseconds)

    if ($pending.Count -gt 0) {
        Write-Warning "Resident cleanup unconfirmed for $($pending.Count) sessions; owned job termination remains required."
    }
    return [pscustomobject]@{ sessions=$sessions.Count; unconfirmed=$pending.Count }
}

function Get-TargetedOwnedProfileLeases {
    param([string]$Output, [string]$PoolRoot, [int]$OwnerProcessId, [long]$OwnerStartedMs)

    if (-not $PoolRoot -or -not [IO.Directory]::Exists($PoolRoot)) { return }
    $outputRoot = [IO.Path]::GetFullPath($Output).TrimEnd('\')
    foreach ($slot in Get-ChildItem -LiteralPath $PoolRoot -Directory -Filter 'slot-*') {
        if ($slot.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
        $markerPath = Join-Path $slot.FullName 'in-use'
        if (-not [IO.File]::Exists($markerPath)) { continue }
        try {
            $marker = [IO.File]::ReadAllText($markerPath) | ConvertFrom-Json
            if ($marker.owner_pid -ne $OwnerProcessId -or $marker.owner_started_ms -ne $OwnerStartedMs) { continue }
            $session = [IO.Path]::GetFullPath([string]$marker.session)
            $resident = [IO.Path]::GetDirectoryName($session)
            if ([IO.Path]::GetDirectoryName($resident) -ne $outputRoot -or
                [IO.Path]::GetFileName($resident) -notlike 'resident-*' -or
                [IO.Path]::GetFileName($session) -ne 'session') { continue }
            $leaseId = [Guid]::Empty
            if (-not [Guid]::TryParse([string]$marker.lease_id, [ref]$leaseId)) { continue }
            [pscustomobject]@{profile_directory=$slot.FullName;session=$session;lease_id=[string]$marker.lease_id}
        } catch [IO.IOException] { }
          catch [ArgumentException] { }
    }
}

function Write-TargetedOwnedJobExit {
    param([string]$Output, [int]$OwnerProcessId, [long]$OwnerStartedMs, [object[]]$ProfileLeases)

    if (-not $ProfileLeases.Count) { return }
    $path = Join-Path $Output "owned-job-exit-$OwnerProcessId-$OwnerStartedMs.json"
    $receipt = @{
        version=1
        owner_pid=$OwnerProcessId
        owner_started_ms=$OwnerStartedMs
        whole_job_exit_confirmed=$true
        profile_leases=@($ProfileLeases)
    }
    $pending = $path + '.pending'
    [IO.File]::WriteAllText($pending, ($receipt | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $pending -Destination $path -Force
}

function Write-TargetedRegistrationLaunchOwner {
    <# .SYNOPSIS
    Bind durable registration journals to this launcher's exact process identity.
    An external guard can use this record only after proving its whole job exited.
    #>
    param([string]$Output, [string]$OwnerToken, [string]$LauncherPath)

    $identity = [Guid]::Empty
    if (-not [Guid]::TryParseExact($OwnerToken, 'N', [ref]$identity)) {
        throw 'Invalid registration owner token.'
    }
    $resolvedOutput = [IO.Path]::GetFullPath($Output)
    $resolvedLauncher = [IO.Path]::GetFullPath($LauncherPath)
    if (-not [IO.File]::Exists($resolvedLauncher)) { throw 'Registration launcher source is missing.' }
    $caseDirectory = [IO.Path]::GetDirectoryName($resolvedOutput)
    if (-not [IO.Directory]::Exists($caseDirectory)) { throw 'Registration owner case directory is missing.' }
    foreach ($path in @($caseDirectory, $resolvedOutput)) {
        if ([IO.Directory]::Exists($path) -and
            ((Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Registration owner output cannot be a reparse point.'
        }
    }
    $hasher = [Security.Cryptography.SHA256]::Create()
    try {
        $launcherHash = [BitConverter]::ToString($hasher.ComputeHash([IO.File]::ReadAllBytes($resolvedLauncher)))
        $launcherHash = $launcherHash.Replace('-', '').ToLowerInvariant()
    } finally { $hasher.Dispose() }
    $owner = [Diagnostics.Process]::GetCurrentProcess()
    try {
        $record = @{
            schema='targeted-registration-launch-owner-v1'
            registration_owner=$OwnerToken
            owner_pid=$owner.Id
            owner_started_ms=([DateTimeOffset]$owner.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
            output=$resolvedOutput
            launcher=$resolvedLauncher
            launcher_sha256=$launcherHash
        }
    } finally { $owner.Dispose() }
    # The binary owns creation of Output; the identity must live beside it.
    $path = $resolvedOutput + '.registration-launch-' + $OwnerToken + '.json'
    $stream = [IO.File]::Open($path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::Read)
    try {
        $bytes = [Text.UTF8Encoding]::new($false).GetBytes(($record | ConvertTo-Json))
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally { $stream.Dispose() }
    return $path
}

function Restore-TargetedOwnedRegistrationJournals {
    <# .SYNOPSIS
    Restore this launcher's durable registration journals after its entire job exits.
    Registration ownership is independent of whether a profile lease was recovered.
    #>
    param([string]$Output, [string]$OwnerToken, [switch]$WholeJobExitConfirmed)

    if (-not $WholeJobExitConfirmed) { throw 'Registration recovery requires confirmed whole-job exit.' }
    $identity = [Guid]::Empty
    if (-not [Guid]::TryParseExact($OwnerToken, 'N', [ref]$identity)) {
        throw 'Invalid registration owner token.'
    }
    if (-not [IO.Directory]::Exists($Output)) { return }
    if ((Get-Item -LiteralPath $Output -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw 'Registration recovery output cannot be a reparse point.'
    }
    Import-Module (Join-Path $PSScriptRoot 'CaptureSetup.psm1') -DisableNameChecking
    $attempted = 0
    foreach ($resident in Get-ChildItem -LiteralPath $Output -Directory -Filter 'resident-*') {
        if ($resident.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Registration recovery resident cannot be a reparse point.'
        }
        $session = Join-Path $resident.FullName 'session'
        if (-not [IO.Directory]::Exists($session)) { continue }
        if ((Get-Item -LiteralPath $session -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Registration recovery session cannot be a reparse point.'
        }
        $journals = Get-ChildItem -LiteralPath $session -File -Filter 'addin-registration-*.json' |
            Sort-Object LastWriteTimeUtc -Descending
        foreach ($journal in $journals) {
            if ($journal.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw 'Registration recovery journal cannot be a reparse point.'
            }
            $entry = [IO.File]::ReadAllText($journal.FullName) | ConvertFrom-Json
            if ($entry.registration_owner -cne $OwnerToken) { continue }
            # The restore performs its own compare-and-restore, preserving any
            # later registration. The durable journal is its pre-change backup.
            Restore-CaptureRegistrationJournal $journal.FullName
            $attempted++
        }
    }
    return [pscustomobject]@{ matching_journals=$attempted }
}

Export-ModuleMember -Function Stop-TargetedResidentSessions, Get-TargetedOwnedProfileLeases, Write-TargetedOwnedJobExit, Restore-TargetedOwnedRegistrationJournals, Write-TargetedRegistrationLaunchOwner
