$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../TargetedResidentCleanup.psm1') -Force
$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temporaryRoot ('resident-cleanup-test-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
try {
    $pool = Join-Path $root 'profiles'
    $slot = Join-Path $pool 'slot-000'
    $null = New-Item -ItemType Directory -Path $slot -Force
    $legacy = Join-Path $pool 'slot-001'
    $null = New-Item -ItemType Directory -Path $legacy -Force
    [IO.File]::WriteAllText((Join-Path $legacy 'in-use'), 'unconfirmed legacy marker')
    $leaseId = [Guid]::NewGuid().ToString()
    $marker = @{owner_pid=1234;owner_started_ms=5678;lease_id=$leaseId;session=(Join-Path $root 'resident-O/session')}
    [IO.File]::WriteAllText((Join-Path $slot 'in-use'), ($marker | ConvertTo-Json))
    $leases = @(Get-TargetedOwnedProfileLeases -Output $root -PoolRoot $pool -OwnerProcessId 1234 -OwnerStartedMs 5678)
    if ($leases.Count -ne 1) { throw 'Owned lease identity was not collected.' }
    $wrongBirth = @(Get-TargetedOwnedProfileLeases -Output $root -PoolRoot $pool -OwnerProcessId 1234 -OwnerStartedMs 9999)
    if ($wrongBirth.Count -ne 0) { throw 'A reused PID cannot claim an old profile lease.' }
    Write-TargetedOwnedJobExit -Output $root -OwnerProcessId 1234 -OwnerStartedMs 5678 -ProfileLeases $leases
    $receipt = Get-Content -LiteralPath (Join-Path $root 'owned-job-exit-1234-5678.json') -Raw | ConvertFrom-Json
    if ($receipt.profile_leases[0].lease_id -ne $leaseId -or -not $receipt.whole_job_exit_confirmed) {
        throw 'Outer job proof lost its exact profile lease identity.'
    }
    foreach ($lane in @('O', 'SD')) {
        $session = Join-Path $root "resident-$lane/session"
        $null = New-Item -ItemType Directory -Path $session -Force
        [IO.File]::WriteAllText((Join-Path $session 'launcher-result.json'), '{}')
        $metrics = if ($lane -eq 'O') { '{"profile_job_exit_confirmed":true}' } else { '{"pool_lease_released":true}' }
        [IO.File]::WriteAllText((Join-Path $session 'metrics.json'), $metrics)
    }
    $result = Stop-TargetedResidentSessions -Output $root -TimeoutMilliseconds 100
    if ($result.sessions -ne 2 -or $result.unconfirmed -ne 0) {
        throw 'Confirmed resident and warm-pool cleanup must both complete.'
    }
    foreach ($lane in @('O', 'SD')) {
        if (-not [IO.File]::Exists((Join-Path $root "resident-$lane/session/finish.json"))) {
            throw 'Every resident must receive its finish request.'
        }
    }
    $session = Join-Path $root 'resident-incomplete/session'
    $null = New-Item -ItemType Directory -Path $session -Force
    [IO.File]::WriteAllText((Join-Path $session 'metrics.json'), '{"status":"running"}')
    $result = Stop-TargetedResidentSessions -Output $root -TimeoutMilliseconds 50
    if ($result.unconfirmed -ne 1) { throw 'An unfinished resident cannot be certified clean.' }
    $outside = Join-Path $root 'unrelated'
    $null = New-Item -ItemType Directory -Path (Join-Path $outside 'session') -Force
    $null = New-Item -ItemType Junction -Path (Join-Path $root 'resident-alias') -Target $outside
    $rejected = $false
    try { $null = Stop-TargetedResidentSessions -Output $root -TimeoutMilliseconds 50 }
    catch { $rejected = $_.Exception.Message -match 'reparse point' }
    if (-not $rejected) { throw 'Resident cleanup must reject junctions.' }
    if ([IO.File]::Exists((Join-Path $outside 'session/finish.json'))) {
        throw 'Resident cleanup traversed a junction.'
    }
    Write-Output 'PASS: finish requests, confirmed native/pool cleanup, bounded incomplete cleanup, junction isolation.'
} finally {
    $resolved = [IO.Path]::GetFullPath($root)
    if (-not $resolved.StartsWith($temporaryRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notlike 'resident-cleanup-test-*') {
        throw 'Unexpected fixture cleanup path.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
