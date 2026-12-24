$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'TargetedResidentCleanup.psm1') -Force

function Get-RegistrationRecoveryFileHash([string]$Path) {
    $hasher = [Security.Cryptography.SHA256]::Create()
    try {
        return [BitConverter]::ToString($hasher.ComputeHash([IO.File]::ReadAllBytes($Path))).Replace('-', '').ToLowerInvariant()
    } finally { $hasher.Dispose() }
}

function Test-PositiveRegistrationRecoveryNumber($Value) {
    return (($Value -is [int] -or $Value -is [long] -or $Value -is [double] -or $Value -is [decimal]) -and
        -not [double]::IsNaN([double]$Value) -and
        -not [double]::IsInfinity([double]$Value) -and $Value -gt 0)
}

function Assert-RegistrationRecoveryRegularPath([string]$Path) {
    if ((Get-Item -LiteralPath $Path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw 'Registration recovery cannot follow a reparse point.'
    }
}

function Get-ClosedRegistrationRecoveryContext {
    param([string]$Output, [string]$ResourceStopProof, [string]$LauncherPath)
    $outputPath = [IO.Path]::GetFullPath($Output)
    $stopPath = [IO.Path]::GetFullPath($ResourceStopProof)
    $launcher = [IO.Path]::GetFullPath($LauncherPath)
    if ([IO.Path]::GetFileName($stopPath) -cne 'native-control-resource-stop.json' -or
        [IO.Path]::GetDirectoryName($stopPath) -ine [IO.Path]::GetDirectoryName($outputPath)) {
        throw 'Resource-stop proof does not belong to this exact output case.'
    }
    foreach ($path in @([IO.Path]::GetDirectoryName($outputPath), $outputPath, $stopPath, $launcher)) {
        Assert-RegistrationRecoveryRegularPath $path
    }
    $stop = [IO.File]::ReadAllText($stopPath) | ConvertFrom-Json
    $active = $stop.job_counters_after_cleanup.active_processes
    if (($active -isnot [int] -and $active -isnot [long]) -or $active -ne 0 -or
        $null -ne $stop.membership_sampling_error -or
        -not (Test-PositiveRegistrationRecoveryNumber $stop.started) -or
        -not (Test-PositiveRegistrationRecoveryNumber $stop.finished) -or
        $stop.finished -lt $stop.started) {
        throw 'External whole-job exit is not proven.'
    }
    $command = @($stop.command)
    foreach ($argument in @('-File', '-Output')) {
        if (@($command | Where-Object { $_ -ceq $argument }).Count -ne 1) {
            throw 'External command has ambiguous launcher/output arguments.'
        }
    }
    $fileIndex = [Array]::IndexOf($command, '-File')
    $outputIndex = [Array]::IndexOf($command, '-Output')
    if ($fileIndex + 1 -ge $command.Count -or $outputIndex + 1 -ge $command.Count -or
        [IO.Path]::GetFullPath($command[$fileIndex + 1]) -ine $launcher -or
        [IO.Path]::GetFullPath($command[$outputIndex + 1]) -ine $outputPath) {
        throw 'External command differs from the expected launcher/output.'
    }
    return [pscustomobject]@{
        output=$outputPath; case=[IO.Path]::GetDirectoryName($outputPath)
        stop_path=$stopPath; stop_hash=(Get-RegistrationRecoveryFileHash $stopPath)
        stop=$stop; launcher=$launcher; launcher_hash=(Get-RegistrationRecoveryFileHash $launcher)
        launcher_name=[IO.Path]::GetFileName($command[0])
    }
}

function Get-ClosedRegistrationLaunchOwners($Context) {
    $owners = @{}
    $prefix = [IO.Path]::GetFileName($Context.output) + '.registration-launch-'
    foreach ($file in Get-ChildItem -LiteralPath $Context.case -File) {
        if (-not $file.Name.StartsWith($prefix, [StringComparison]::Ordinal)) { continue }
        if (-not $file.Name.EndsWith('.json', [StringComparison]::Ordinal)) { continue }
        Assert-RegistrationRecoveryRegularPath $file.FullName
        $owner = [IO.File]::ReadAllText($file.FullName) | ConvertFrom-Json
        $token = [string]$owner.registration_owner
        $identity = [Guid]::Empty
        if ($owner.schema -cne 'targeted-registration-launch-owner-v1' -or
            -not [Guid]::TryParseExact($token, 'N', [ref]$identity) -or
            $file.Name -cne ($prefix + $token + '.json') -or
            [IO.Path]::GetFullPath([string]$owner.output) -ine $Context.output -or
            [IO.Path]::GetFullPath([string]$owner.launcher) -ine $Context.launcher -or
            $owner.launcher_sha256 -cne $Context.launcher_hash) {
            throw 'Registration launch identity does not match this source/output.'
        }
        if (($owner.owner_pid -isnot [int] -and $owner.owner_pid -isnot [long]) -or
            ($owner.owner_started_ms -isnot [int] -and $owner.owner_started_ms -isnot [long]) -or
            $owner.owner_pid -le 0 -or $owner.owner_started_ms -le 0) {
            throw 'Registration launch process identity is not typed.'
        }
        $members = @($Context.stop.owned_processes | Where-Object {
            ($_.pid -is [int] -or $_.pid -is [long]) -and
            $_.pid -eq $owner.owner_pid -and $_.name -ieq $Context.launcher_name -and
            (Test-PositiveRegistrationRecoveryNumber $_.birth) -and
            [Math]::Abs(([double]$_.birth * 1000) - $owner.owner_started_ms) -lt 1.01
        })
        if ($members.Count -ne 1) { throw 'Registration launcher is not a member of the closed external job.' }
        $process = $null
        try {
            try { $process = [Diagnostics.Process]::GetProcessById([int]$owner.owner_pid) }
            catch [ArgumentException] { }
            if ($null -ne $process -and -not $process.HasExited) {
                $birth = ([DateTimeOffset]$process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
                if ($birth -eq $owner.owner_started_ms) { throw 'Exact registration launcher is still alive.' }
            }
        } finally { if ($null -ne $process) { $process.Dispose() } }
        if ($owners.ContainsKey($token)) { throw 'Duplicate registration launch ownership.' }
        $owners[$token] = $owner
    }
    return $owners
}

function Get-RegistrationRecoveryJournals([string]$Output) {
    foreach ($resident in Get-ChildItem -LiteralPath $Output -Directory -Filter 'resident-*') {
        Assert-RegistrationRecoveryRegularPath $resident.FullName
        $session = Join-Path $resident.FullName 'session'
        if (-not [IO.Directory]::Exists($session)) { continue }
        Assert-RegistrationRecoveryRegularPath $session
        foreach ($journal in Get-ChildItem -LiteralPath $session -File -Filter 'addin-registration-*.json') {
            Assert-RegistrationRecoveryRegularPath $journal.FullName
            [pscustomobject]@{ path=$journal.FullName; session=$session; hash=(Get-RegistrationRecoveryFileHash $journal.FullName) }
        }
    }
}

function Assert-RegistrationRecoveryManifestId([string]$Path, [string]$ExpectedId) {
    $settings = [Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $reader = [Xml.XmlReader]::Create($Path, $settings)
    try {
        $document = [Xml.XmlDocument]::new()
        $document.XmlResolver = $null
        $document.Load($reader)
    } finally { $reader.Dispose() }
    $namespaces = [Xml.XmlNamespaceManager]::new($document.NameTable)
    $namespaces.AddNamespace('o', 'http://schemas.microsoft.com/office/appforoffice/1.1')
    $identities = $document.SelectNodes('/o:OfficeApp/o:Id', $namespaces)
    if ($identities.Count -ne 1 -or $identities[0].InnerText -cne $ExpectedId) {
        throw 'Manifest XML identity differs from its owned registration journal.'
    }
}

function Test-RegistrationRecoveryAlreadyAbsent($Entry) {
    if ($Entry.previous_exists) { return $false }
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Microsoft\Office\16.0\WEF\Developer', $false)
    if ($null -eq $key) { return $true }
    try {
        return ($key.GetValueNames() -notcontains [string]$Entry.id)
    } finally { $key.Dispose() }
}

function Assert-RegistrationRecoveryJournalOwned($Journal, $Owners, $Context) {
    $entry = [IO.File]::ReadAllText($Journal.path) | ConvertFrom-Json
    if (-not $Owners.ContainsKey([string]$entry.registration_owner)) {
        throw 'Registration journal has no proven closed launcher owner.'
    }
    $identity = [Guid]::Empty
    if (-not [Guid]::TryParse([string]$entry.id, [ref]$identity) -or $entry.previous_exists -isnot [bool]) {
        throw 'Registration journal identity/previous state is invalid.'
    }
    $manifest = [IO.Path]::GetFullPath([string]$entry.manifest)
    $stage = [IO.Path]::GetDirectoryName($manifest)
    if ([IO.Path]::GetFileName($manifest) -cne 'one-manifest.xml' -or
        [IO.Path]::GetFileName($stage) -notlike 'es-office-capture-*' -or
        [IO.Path]::GetDirectoryName($stage) -ine (Join-Path $Context.case 'temp')) {
        throw 'Registration manifest lies outside this exact case staging directory.'
    }
    $ownerPath = Join-Path $stage 'one.xlsx.taskpane-owner.json'
    $hostPath = Join-Path $stage 'host.json'
    # Resident cleanup can restore a new registration and remove its stage before
    # the outer job records its exit. An already-absent value requires no write.
    # Closed-launch ownership, typed journal identity and case path were checked above.
    if (Test-RegistrationRecoveryAlreadyAbsent $entry) { return }
    foreach ($path in @($stage, $manifest, $ownerPath, $hostPath)) { Assert-RegistrationRecoveryRegularPath $path }
    Assert-RegistrationRecoveryManifestId $manifest ([string]$entry.id)
    $owner = [IO.File]::ReadAllText($ownerPath) | ConvertFrom-Json
    $hostBinding = [IO.File]::ReadAllText($hostPath) | ConvertFrom-Json
    if ($owner.manifest_id -cne $entry.id -or
        [IO.Path]::GetFullPath([string]$hostBinding.session) -ine $Journal.session) {
        throw 'Manifest ownership or host session differs from its registration journal.'
    }
}

function Restore-TargetedExternallyDrainedRegistrations {
    <# .SYNOPSIS
    Recover exact token-owned journals after an independently recorded outer job exit.
    Unknown ownership stops recovery; later registry values retain precedence.
    #>
    param([string]$Output, [string]$ResourceStopProof, [string]$LauncherPath)
    $context = Get-ClosedRegistrationRecoveryContext $Output $ResourceStopProof $LauncherPath
    $journals = @(Get-RegistrationRecoveryJournals $context.output)
    if (-not $journals.Count) { return [pscustomobject]@{ owners=0; matching_journals=0 } }
    $owners = Get-ClosedRegistrationLaunchOwners $context
    foreach ($journal in $journals) { Assert-RegistrationRecoveryJournalOwned $journal $owners $context }
    if ((Get-RegistrationRecoveryFileHash $context.stop_path) -cne $context.stop_hash) {
        throw 'External stop proof changed during recovery inspection.'
    }
    foreach ($journal in $journals) {
        if ((Get-RegistrationRecoveryFileHash $journal.path) -cne $journal.hash) {
            throw 'Registration journal changed during recovery inspection.'
        }
    }
    $count = 0
    foreach ($token in $owners.Keys) {
        $result = Restore-TargetedOwnedRegistrationJournals -Output $context.output -OwnerToken $token -WholeJobExitConfirmed
        $count += $result.matching_journals
    }
    return [pscustomobject]@{ owners=$owners.Count; matching_journals=$count }
}

Export-ModuleMember -Function Restore-TargetedExternallyDrainedRegistrations
