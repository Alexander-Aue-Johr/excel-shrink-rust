$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../TargetedResidentCleanup.psm1') -Force
$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temporaryRoot ('registration-launch-owner-test-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$launcher = Join-Path $root 'launcher.ps1'
[IO.File]::WriteAllText($launcher, '# isolated launch identity fixture')
$token = [Guid]::NewGuid().ToString('N')
$output = Join-Path $root 'output'
$path = Write-TargetedRegistrationLaunchOwner -Output $output -OwnerToken $token -LauncherPath $launcher
if ([IO.Directory]::Exists($output)) { throw 'Launch identity pre-created the binary-owned output directory.' }
$record = [IO.File]::ReadAllText($path) | ConvertFrom-Json
$owner = [Diagnostics.Process]::GetCurrentProcess()
try {
    $birth = ([DateTimeOffset]$owner.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
    if ($record.owner_pid -ne $owner.Id -or $record.owner_started_ms -ne $birth) {
        throw 'Launch identity does not match the actual current process.'
    }
} finally { $owner.Dispose() }
if ($record.schema -cne 'targeted-registration-launch-owner-v1' -or $record.registration_owner -cne $token) {
    throw 'Launch schema/token binding was lost.'
}
$expectedHash = '96c704ae2d2fbf154d392269496944ba78c51343fe8f78ea0895a765fb78702a'
if ($record.launcher -cne [IO.Path]::GetFullPath($launcher) -or $record.launcher_sha256 -cne $expectedHash) {
    throw 'Launch source identity was lost.'
}
if ($record.output -cne [IO.Path]::GetFullPath($output)) { throw 'Output identity was lost.' }
if ($path -cne ($output + '.registration-launch-' + $token + '.json')) {
    throw 'Launch filename does not bind its token.'
}
$before = [IO.File]::ReadAllText($path)
$rejected = $false
try { $null = Write-TargetedRegistrationLaunchOwner -Output $output -OwnerToken $token -LauncherPath $launcher }
catch [IO.IOException] { $rejected = $true }
if (-not $rejected -or [IO.File]::ReadAllText($path) -cne $before) {
    throw 'A duplicate launch replaced its existing identity record.'
}
$invalidOutput = Join-Path $root 'invalid-token'
$rejected = $false
try { $null = Write-TargetedRegistrationLaunchOwner -Output $invalidOutput -OwnerToken 'invalid' -LauncherPath $launcher }
catch { $rejected = $_.Exception.Message -match 'Invalid registration owner token' }
if (-not $rejected -or [IO.Directory]::Exists($invalidOutput)) { throw 'Invalid ownership wrote output.' }
$missingOutput = Join-Path $root 'missing-source'
$rejected = $false
try { $null = Write-TargetedRegistrationLaunchOwner -Output $missingOutput -OwnerToken $token -LauncherPath ($launcher + '.missing') }
catch { $rejected = $_.Exception.Message -match 'launcher source is missing' }
if (-not $rejected -or [IO.Directory]::Exists($missingOutput)) { throw 'Missing launcher source wrote output.' }
$other = [Guid]::NewGuid().ToString('N')
$otherPath = Write-TargetedRegistrationLaunchOwner -Output $output -OwnerToken $other -LauncherPath $launcher
if (-not [IO.File]::Exists($otherPath) -or [IO.File]::ReadAllText($path) -cne $before) {
    throw 'Another token changed the first launch identity.'
}
$target = Join-Path $root 'junction-target'
$alias = Join-Path $root 'junction-output'
[void][IO.Directory]::CreateDirectory($target)
$null = New-Item -ItemType Junction -Path $alias -Target $target
try {
    $rejected = $false
    try { $null = Write-TargetedRegistrationLaunchOwner -Output $alias -OwnerToken $token -LauncherPath $launcher }
    catch { $rejected = $_.Exception.Message -match 'reparse point' }
    if (-not $rejected -or @(Get-ChildItem -LiteralPath $target -Force).Count) {
        throw 'Launch identity followed a junction.'
    }
} finally {
    if ([IO.Path]::GetDirectoryName([IO.Path]::GetFullPath($alias)) -cne [IO.Path]::GetFullPath($root)) {
        throw 'Fixture junction lies outside its own test root.'
    }
    [IO.Directory]::Delete($alias)
}
Write-Output 'PASS: actual PID/birth, schema/token, launcher hash, output, filename, duplicate refusal, invalid token/source refusal, owner separation and junction refusal.'
