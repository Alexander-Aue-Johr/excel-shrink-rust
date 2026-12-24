$ErrorActionPreference = 'Stop'
$setup = Import-Module (Join-Path $PSScriptRoot '../CaptureSetup.psm1') -Force -PassThru -DisableNameChecking
& $setup { function script:Remove-MissingCaptureRegistrations { param($key, $roots, $backupDirectory) } }
Import-Module (Join-Path $PSScriptRoot '../TargetedResidentCleanup.psm1') -Force
$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temporaryRoot ('registration-owner-test-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$owner = [Guid]::NewGuid().ToString('N')
$otherOwner = [Guid]::NewGuid().ToString('N')
$previousOwner = $env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER
$identities = @()
$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\Microsoft\Office\16.0\WEF\Developer', $true)

function Add-OwnedFixture([string]$lane, [string]$token, [string]$previous = '') {
    $identity = [Guid]::NewGuid().ToString()
    $script:identities += $identity
    if ($previous) { $key.SetValue($identity, $previous, [Microsoft.Win32.RegistryValueKind]::String) }
    $session = Join-Path $root ("resident-$lane/session")
    [void][IO.Directory]::CreateDirectory($session)
    $manifest = Join-Path $session 'one-manifest.xml'
    $env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER = $token
    $null = Register-AddIn $identity $manifest $session
    $journal = Get-ChildItem -LiteralPath $session -File -Filter 'addin-registration-*.json'
    $entry = [IO.File]::ReadAllText($journal.FullName) | ConvertFrom-Json
    if ([string]$entry.registration_owner -cne $token) { throw 'Journal lost its registration owner.' }
    return [pscustomobject]@{ id=$identity; manifest=$manifest; journal=$journal.FullName }
}

try {
    $own = Add-OwnedFixture 'O' $owner 'previous-own-manifest'
    $other = Add-OwnedFixture 'SD' $otherOwner
    $legacy = Add-OwnedFixture 'legacy' ''
    $rejected = $false
    try { $null = Restore-TargetedOwnedRegistrationJournals -Output $root -OwnerToken $owner }
    catch { $rejected = $_.Exception.Message -match 'whole-job exit' }
    if (-not $rejected -or $key.GetValue($own.id) -cne $own.manifest) { throw 'Unconfirmed exit changed a registration.' }
    $rejected = $false
    try { $null = Restore-TargetedOwnedRegistrationJournals -Output $root -OwnerToken 'invalid' -WholeJobExitConfirmed }
    catch { $rejected = $_.Exception.Message -match 'owner token' }
    if (-not $rejected) { throw 'Invalid owner token accepted.' }

    # There is deliberately no profile pool/lease at all in this fixture.
    $result = Restore-TargetedOwnedRegistrationJournals -Output $root -OwnerToken $owner -WholeJobExitConfirmed
    if ($result.matching_journals -ne 1 -or $key.GetValue($own.id) -cne 'previous-own-manifest') { throw 'Own previous state not restored without a profile lease.' }
    if ($key.GetValue($other.id) -cne $other.manifest -or $key.GetValue($legacy.id) -cne $legacy.manifest) { throw 'Another owner or legacy registration changed.' }
    $null = Restore-TargetedOwnedRegistrationJournals -Output $root -OwnerToken $owner -WholeJobExitConfirmed
    if ($key.GetValue($own.id) -cne 'previous-own-manifest') { throw 'Repeated recovery was not idempotent.' }

    $changed = Add-OwnedFixture 'changed' $owner
    $key.SetValue($changed.id, 'later-registration')
    $null = Restore-TargetedOwnedRegistrationJournals -Output $root -OwnerToken $owner -WholeJobExitConfirmed
    if ($key.GetValue($changed.id) -cne 'later-registration') { throw 'Recovery overwrote a later registration.' }
    $result = Restore-TargetedOwnedRegistrationJournals -Output $root -OwnerToken $otherOwner -WholeJobExitConfirmed
    if ($result.matching_journals -ne 1 -or $null -ne $key.GetValue($other.id)) { throw 'Second owner did not restore previous absence.' }

    $outside = Join-Path $root 'outside'
    [void][IO.Directory]::CreateDirectory((Join-Path $outside 'session'))
    $null = New-Item -ItemType Junction -Path (Join-Path $root 'resident-alias') -Target $outside
    $rejected = $false
    try { $null = Restore-TargetedOwnedRegistrationJournals -Output $root -OwnerToken $owner -WholeJobExitConfirmed }
    catch { $rejected = $_.Exception.Message -match 'reparse point' }
    if (-not $rejected) { throw 'Recovery followed a junction.' }
    if ($key.GetValue($legacy.id) -cne $legacy.manifest) { throw 'Legacy registration changed after junction refusal.' }
    Write-Output 'PASS: owner separation, missing/invalid ownership refusal, no-lease recovery, idempotency, newer-value protection, previous absence and junction refusal.'
} finally {
    $env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER = $previousOwner
    foreach ($identity in $identities) { $key.DeleteValue($identity, $false) }
    $key.Dispose()
    $resolved = [IO.Path]::GetFullPath($root)
    if (-not $resolved.StartsWith($temporaryRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notmatch '^registration-owner-test-[0-9a-f]{32}$') {
        throw 'Unexpected registration fixture cleanup path.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
