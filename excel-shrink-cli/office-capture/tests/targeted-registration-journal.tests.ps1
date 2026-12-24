$ErrorActionPreference = 'Stop'
$module = Import-Module (Join-Path $PSScriptRoot '../CaptureSetup.psm1') -Force -PassThru -DisableNameChecking
# Journal tests exercise only their own GUID, without scanning unrelated registrations.
& $module { function script:Remove-MissingCaptureRegistrations { param($key, $roots, $backupDirectory) } }
$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temporaryRoot ('registration-journal-test-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
$identity = [Guid]::NewGuid().ToString()
$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\Microsoft\Office\16.0\WEF\Developer', $true)
try {
    foreach ($case in @('new', 'existing', 'later-change')) {
        $key.DeleteValue($identity, $false)
        if ($case -eq 'existing') { $key.SetValue($identity, 'previous-manifest', [Microsoft.Win32.RegistryValueKind]::String) }
        $directory = Join-Path $root $case
        $manifest = Join-Path $directory 'one-manifest.xml'
        $null = Register-AddIn $identity $manifest $directory
        $journal = Get-ChildItem -LiteralPath $directory -File -Filter 'addin-registration-*.json'
        if ($null -eq $journal -or $key.GetValue($identity) -cne $manifest) {
            throw 'Registration was not preceded by its recovery journal.'
        }
        if ($case -eq 'later-change') { $key.SetValue($identity, 'newer-registration') }
        Restore-CaptureRegistrationJournal $journal.FullName
        $expected = switch ($case) { 'existing' { 'previous-manifest' }; 'later-change' { 'newer-registration' }; default { $null } }
        if ($key.GetValue($identity) -cne $expected) { throw "Incorrect journal restore for $case." }
    }
    $blocked = Join-Path $root 'not-a-directory'
    [IO.File]::WriteAllText($blocked, 'block recovery directory')
    $key.SetValue($identity, 'preserve-on-backup-failure')
    $failed = $false
    try { $null = Register-AddIn $identity 'must-not-be-registered' $blocked }
    catch { $failed = $true }
    if (-not $failed -or $key.GetValue($identity) -cne 'preserve-on-backup-failure') {
        throw 'A failed durable journal must prevent registry mutation.'
    }
    $journalNameLength = ('addin-registration-' + ('0' * 32) + '.json').Length
    foreach ($pathLength in @(259, 260)) {
        $directoryLength = $pathLength - 1 - $journalNameLength
        $directory = Join-Path $root ('j' * ($directoryLength - $root.Length - 1))
        $manifest = Join-Path $root 'boundary-manifest.xml'
        $key.SetValue($identity, 'preserve-at-path-boundary')
        if ($pathLength -eq 259) {
            $null = Register-AddIn $identity $manifest $directory
            $journal = Get-ChildItem -LiteralPath $directory -File -Filter 'addin-registration-*.json'
            if ($journal.FullName.Length -ne 259 -or $key.GetValue($identity) -cne $manifest) {
                throw 'The supported journal path boundary must remain usable.'
            }
            Restore-CaptureRegistrationJournal $journal.FullName
        } else {
            $failed = $false
            try { $null = Register-AddIn $identity $manifest $directory }
            catch {
                if ($_.Exception.Message -notlike 'Capture recovery journal path is too long*') { throw }
                $failed = $true
            }
            if (-not $failed -or (Test-Path -LiteralPath $directory)) {
                throw 'An oversized journal path must fail before directory creation.'
            }
        }
        if ($key.GetValue($identity) -cne 'preserve-at-path-boundary') {
            throw 'Journal path handling must preserve the previous registration.'
        }
    }
    Write-Output 'PASS: registration restore, newer-value protection, backup failure, 259-character journal and 260-character preflight refusal.'
} finally {
    $key.DeleteValue($identity, $false)
    $key.Dispose()
    $resolved = [IO.Path]::GetFullPath($root)
    if (-not $resolved.StartsWith($temporaryRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notlike 'registration-journal-test-*') {
        throw 'Unexpected fixture cleanup path.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
