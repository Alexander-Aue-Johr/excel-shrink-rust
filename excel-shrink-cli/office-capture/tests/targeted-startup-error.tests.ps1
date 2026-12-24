$ErrorActionPreference = 'Stop'
$capture = Split-Path -Parent $PSScriptRoot
$module = Import-Module (Join-Path $capture 'TargetedResident.psm1') -Force -PassThru -DisableNameChecking
$root = Join-Path ([IO.Path]::GetTempPath()) ('targeted-startup-error-' + [Guid]::NewGuid().ToString('N'))
$session = Join-Path $root 'session'
$null = [IO.Directory]::CreateDirectory($session)
try {
    [IO.File]::WriteAllText((Join-Path $root 'stderr.log'), '')
    [IO.File]::WriteAllText((Join-Path $session 'metrics.json'),
        '{"status":"failed","error":"Resident client error GeneralException during workbook verification"}')
    $failure = $null
    try {
        & $module {
            param($Path)
            Wait-TargetedWorkbook @{lane='O'} @{session=$Path;launcher=@{HasExited=$true}}
        } $session
    } catch { $failure = $_.Exception.Message }
    if ($failure -notmatch 'GeneralException' -or $failure -notmatch 'metrics.json') {
        throw "Startup failure lost the resident error when stderr was empty: $failure"
    }
    [IO.File]::Delete((Join-Path $session 'metrics.json'))
    [IO.File]::WriteAllText((Join-Path $root 'stderr.log'), 'Native launcher failure detail')
    $failure = $null
    try {
        & $module {
            param($Path)
            Wait-TargetedWorkbook @{lane='O'} @{session=$Path;launcher=@{HasExited=$true}}
        } $session
    } catch { $failure = $_.Exception.Message }
    if ($failure -notmatch 'Native launcher failure detail') {
        throw "Startup failure lost stderr without metrics: $failure"
    }
    Write-Output 'PASS resident startup error context and stderr fallback'
} finally {
    # This fixture owns exactly these files and the newly created directories.
    foreach ($path in @((Join-Path $session 'metrics.json'), (Join-Path $root 'stderr.log'))) {
        if ([IO.File]::Exists($path)) { [IO.File]::Delete($path) }
    }
    [IO.Directory]::Delete($session)
    [IO.Directory]::Delete($root)
}
