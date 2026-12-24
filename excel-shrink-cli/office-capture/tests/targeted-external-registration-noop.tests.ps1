$ErrorActionPreference = 'Stop'
$module = Import-Module (Join-Path $PSScriptRoot '../TargetedExternalRegistrationRecovery.psm1') -Force -PassThru -DisableNameChecking
$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temporaryRoot ('registration-noop-test-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
$identity = [Guid]::NewGuid().ToString()
$token = [Guid]::NewGuid().ToString('N')
$owners = @{}
$owners[$token] = @{ closed = $true }
$context = @{ case = $root; output = (Join-Path $root 'comparison') }
$stage = Join-Path (Join-Path $root 'temp') ('es-office-capture-' + [Guid]::NewGuid().ToString('N'))
$journal = @{ path = (Join-Path $root 'journal.json') }
$entry = @{ id = $identity; manifest = (Join-Path $stage 'one-manifest.xml'); previous_exists = $false; registration_owner = $token }
$key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Microsoft\Office\16.0\WEF\Developer', $true)
if ($null -eq $key) { throw 'This integration fixture requires the existing Office developer registration key.' }
$fixtureValue = 'registration-noop-negative-control'

function Write-FixtureJournal {
    [IO.File]::WriteAllText($journal.path, ($entry | ConvertTo-Json))
}

function Invoke-JournalAssertion {
    & $module { param($journal, $owners, $context)
        Assert-RegistrationRecoveryJournalOwned $journal $owners $context
    } $journal $owners $context
}

function Assert-Rejected([string]$ExpectedMessage) {
    $rejected = $false
    try { Invoke-JournalAssertion }
    catch {
        if ($_.Exception.Message -notlike $ExpectedMessage) { throw }
        $rejected = $true
    }
    if (-not $rejected) { throw "Expected journal rejection: $ExpectedMessage" }
}

try {
    if ($key.GetValueNames() -contains $identity) { throw 'Fixture GUID already exists.' }
    Write-FixtureJournal
    Invoke-JournalAssertion
    if ($key.GetValueNames() -contains $identity -or (Test-Path -LiteralPath $stage)) {
        throw 'An already-absent registration must not recreate registry data or staging.'
    }

    $key.SetValue($identity, $fixtureValue, [Microsoft.Win32.RegistryValueKind]::String)
    Assert-Rejected '*Cannot find path*'
    if ($key.GetValue($identity) -cne $fixtureValue) { throw 'A present later registration was changed.' }
    $key.DeleteValue($identity)

    $entry.previous_exists = $true
    Write-FixtureJournal
    Assert-Rejected '*Cannot find path*'
    $entry.previous_exists = $false

    $entry.registration_owner = [Guid]::NewGuid().ToString('N')
    Write-FixtureJournal
    Assert-Rejected '*no proven closed launcher owner*'
    $entry.registration_owner = $token

    $entry.manifest = Join-Path $root 'outside-case-staging/one-manifest.xml'
    Write-FixtureJournal
    Assert-Rejected '*outside this exact case staging directory*'
    Write-Output 'PASS: already-absent no-op; present registration, previous-existing state, unknown owner and outside-stage path remain rejected.'
} finally {
    if ($key.GetValueNames() -contains $identity) {
        if ($key.GetValue($identity) -cne $fixtureValue) {
            throw 'Fixture value changed externally; preserve it for inspection.'
        }
        $key.DeleteValue($identity)
    }
    $key.Dispose()
    $resolved = [IO.Path]::GetFullPath($root)
    $prefix = $temporaryRoot.TrimEnd('\') + '\'
    if (-not $resolved.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notlike 'registration-noop-test-*' -or
        ((Get-Item -LiteralPath $resolved -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Unexpected fixture cleanup path.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
