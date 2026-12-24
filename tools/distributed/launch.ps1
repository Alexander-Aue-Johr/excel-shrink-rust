[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Machine,
    [Parameter(Mandatory = $true)][ValidateSet("destatis", "datagov")][string]$CorpusName,
    [string]$WorkRoot,
    [switch]$ValidateOnly,
    [switch]$NoOpen
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$bundle = $PSScriptRoot
if ([IO.File]::Exists((Join-Path $bundle '.incomplete'))) { throw 'Transfer package creation is incomplete.' }

function Read-JsonFile([string]$Path) {
    return [IO.File]::ReadAllText($Path) | ConvertFrom-Json
}

function Get-ContentHash([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($algorithm.ComputeHash($stream))).Replace('-', '').ToLowerInvariant() }
    finally { $algorithm.Dispose(); $stream.Dispose() }
}

function Write-JsonFile([string]$Path, $Value) {
    $pending = $Path + '.pending'
    [IO.File]::WriteAllText($pending, ($Value | ConvertTo-Json -Depth 20), [Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $pending -Destination $Path -Force
}

function Copy-VerifiedFile([string]$Source, [string]$Target, [string]$Expected) {
    if ([IO.File]::Exists($Target)) {
        if ((Get-ContentHash $Target) -ne $Expected) { throw "Existing file differs. Preserve it and inspect $Target" }
        return
    }
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Target))
    $pending = $Target + '.copying'
    [IO.File]::Copy($Source, $pending, $true)
    if ((Get-ContentHash $pending) -ne $Expected) { throw "Copied file failed verification: $pending" }
    Move-Item -LiteralPath $pending -Destination $Target
}

function Resolve-BundleFile([string]$Relative) {
    $root = [IO.Path]::GetFullPath($bundle).TrimEnd('\') + '\'
    $path = [IO.Path]::GetFullPath((Join-Path $bundle $Relative))
    if (-not $path.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) { throw 'Bundle path escapes its root.' }
    return $path
}

function Find-WorkingRoot([long]$RequiredBytes) {
    $sourceDrive = [IO.Path]::GetPathRoot($bundle).TrimEnd('\')
    $drives = @(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType = 3' |
        Where-Object { $_.DeviceID -ne $sourceDrive -and $_.DeviceID -ne 'C:' -and $_.FreeSpace -ge $RequiredBytes } |
        Sort-Object FreeSpace -Descending)
    if ($drives.Count) { return Join-Path ($drives[0].DeviceID + '\') 'SheetShrinkStudies' }
    $system = Get-CimInstance Win32_LogicalDisk -Filter "DeviceID = 'C:'"
    if ($system -and $system.FreeSpace -ge ($RequiredBytes + 64GB)) { return 'C:\SheetShrinkStudies' }
    throw 'No local drive has enough free space. Start with -WorkRoot on a suitable working drive.'
}

$plan = Read-JsonFile (Join-Path $bundle 'plan.json')
if ($plan.version -ne 1 -or $plan.kind -ne 'offline-corpus-plan') { throw 'Unsupported offline plan.' }
if (-not $ValidateOnly -and -not $plan.ready_to_run) { throw 'This planning bundle is awaiting release acceptance. No corpus run was started.' }
$profiles = @($plan.machines | Where-Object id -eq $Machine)
if ($profiles.Count -ne 1) { throw "Unknown or duplicate machine role: $Machine" }
$profile = $profiles[0]
$runtimeManifest = Read-JsonFile (Join-Path $bundle 'runtime\release-manifest.json')
if ([IO.File]::Exists((Join-Path $bundle 'runtime\.incomplete'))) { throw 'Runtime package creation is incomplete.' }
if ($runtimeManifest.version -ne 1 -or $runtimeManifest.kind -ne 'deltasieve-runtime') { throw 'Unsupported runtime package.' }
foreach ($required in @('deltasieve.exe', 'excel-shrink-cli.exe',
    'office-capture/run-targeted-comparison.ps1', 'office-capture/targeted-comparison-host.ps1',
    'office-capture/control-room/sheet-scope.html', 'src/regression/archive_processes.ps1', 'src/regression/ArchiveProcesses.cs')) {
    if ($runtimeManifest.files.PSObject.Properties.Name -notcontains $required) { throw "Runtime package is missing $required" }
}
$planHash = Get-ContentHash (Join-Path $bundle 'plan.json')
$releaseHash = Get-ContentHash (Join-Path $bundle 'runtime\release-manifest.json')
$bundleId = $planHash.Substring(0, 12) + '-' + $releaseHash.Substring(0, 12)
$mutex = [Threading.Mutex]::new($false, "Local\SheetShrink-$bundleId-$Machine")
$entered = $false
try {
    try { $entered = $mutex.WaitOne(0) } catch [Threading.AbandonedMutexException] { $entered = $true }
    if (-not $entered) { throw 'This machine role is already being started or run by this launcher.' }
    foreach ($corpus in @($plan.corpora | Where-Object { $_.name -eq $CorpusName })) {
        $archive = Resolve-BundleFile ('data\' + $corpus.archive_name)
        if (-not [IO.File]::Exists($archive)) { throw "Missing supplied archive: $archive" }
        if ((Get-Item -LiteralPath $archive).Length -ne $corpus.archive_bytes) { throw "Archive size differs: $archive" }
        if ($ValidateOnly -and (Get-ContentHash $archive) -ne $corpus.sha256) { throw "Archive checksum differs: $archive" }
        $selection = $corpus.assignments.$Machine
        if ((Get-ContentHash (Resolve-BundleFile $selection.selection)) -ne $selection.selection_sha256) { throw 'Workbook selection has changed.' }
    }
    foreach ($entry in $runtimeManifest.files.PSObject.Properties) {
        if ([IO.Path]::IsPathRooted($entry.Name) -or $entry.Name -match '[:\\]' -or
            @($entry.Name.Split('/') | Where-Object { $_ -in @('', '.', '..') }).Count) { throw 'Invalid runtime member path.' }
        $source = Resolve-BundleFile ('runtime\' + $entry.Name)
        if ((Get-Item -LiteralPath $source).Length -ne $entry.Value.bytes) { throw "Runtime member size changed: $($entry.Name)" }
        if ((Get-ContentHash $source) -ne $entry.Value.sha256) { throw "Runtime member changed: $($entry.Name)" }
    }
    if ($ValidateOnly) {
        Write-Host "Bundle verified for $($profile.name). No files copied or Excel processes started."
        return
    }
    $archiveBytes = [long](($plan.corpora | Where-Object { $_.name -eq $CorpusName } | Measure-Object archive_bytes -Sum).Sum)
    if (-not $WorkRoot) { $WorkRoot = Find-WorkingRoot ([Math]::Max(80GB, $archiveBytes * 3 + 16GB)) }
    $root = [IO.Path]::GetFullPath((Join-Path $WorkRoot "$bundleId\$Machine"))
    [void][IO.Directory]::CreateDirectory($root)
    $runtime = Join-Path $root 'runtime'
    foreach ($entry in $runtimeManifest.files.PSObject.Properties) {
        Copy-VerifiedFile (Resolve-BundleFile ('runtime\' + $entry.Name)) (Join-Path $runtime $entry.Name) $entry.Value.sha256
    }
    Copy-VerifiedFile (Resolve-BundleFile 'runtime\release-manifest.json') (Join-Path $runtime 'release-manifest.json') $releaseHash
    $exe = Join-Path $runtime 'deltasieve.exe'
    if (-not [IO.File]::Exists($exe)) { throw 'Runtime lacks deltasieve.exe.' }
    $cpu = @(Get-CimInstance Win32_Processor)
    $computer = Get-CimInstance Win32_ComputerSystem
    if ($computer.TotalPhysicalMemory -lt ($profile.ram_gib * 0.8GB)) {
        throw 'This computer has substantially less RAM than the selected role. Choose the appropriate machine starter.'
    }
    $excel = $null
    foreach ($registryPath in @('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\excel.exe',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\excel.exe')) {
        $key = Get-Item -LiteralPath $registryPath -ErrorAction SilentlyContinue
        if ($key) {
            $candidate = [string]$key.GetValue('')
            if ([IO.File]::Exists($candidate)) { $excel = Get-Item -LiteralPath $candidate; break }
        }
    }
    if (-not $excel) { throw 'Installed desktop Excel was not found. Install and activate Excel before starting this role.' }
    $os = Get-CimInstance Win32_OperatingSystem
    $environment = @{
        captured_utc = [DateTime]::UtcNow.ToString('o')
        role = $Machine
        logical_processors = [int](($cpu | Measure-Object NumberOfLogicalProcessors -Sum).Sum)
        cpu = @($cpu | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors)
        ram_bytes = [long]$computer.TotalPhysicalMemory
        plan_sha256 = $planHash
        runtime_manifest_sha256 = $releaseHash
        excel_file_version = $excel.VersionInfo.FileVersion
        excel_sha256 = Get-ContentHash $excel.FullName
        os_version = $os.Version
        os_build = $os.BuildNumber
    }
    $environmentPath = Join-Path $root 'machine-environment.json'
    if ([IO.File]::Exists($environmentPath)) {
        $previous = Read-JsonFile $environmentPath
        if ($previous.excel_sha256 -ne $environment.excel_sha256 -or $previous.os_build -ne $environment.os_build) {
            throw 'Excel or Windows changed since this run started. Preserve the results and review environment compatibility before resuming.'
        }
    } else { Write-JsonFile $environmentPath $environment }
    $temp = Join-Path $root 'temp'
    [void][IO.Directory]::CreateDirectory($temp)
    $env:TEMP = $temp
    $env:TMP = $temp
    $env:EXCEL_SHRINK_LOG_DIR = Join-Path $root 'logs'
    $env:EXCEL_SHRINK_VISUAL_LOG_DIR = $env:EXCEL_SHRINK_LOG_DIR
    $env:EXCEL_SHRINK_CAPTURE_DIR = Join-Path $runtime 'office-capture'
    $env:EXCEL_SHRINK_REPOSITORY_ROOT = $runtime
    foreach ($corpus in @($plan.corpora | Where-Object { $_.name -eq $CorpusName })) {
        $port = 18810
        if ($CorpusName -eq "datagov") { $port = 18811 }
        $selection = $corpus.assignments.$Machine
        if ($selection.workbooks -eq 0) { continue }
        $archive = Join-Path $root ('data\' + $corpus.archive_name)
        Copy-VerifiedFile (Resolve-BundleFile ('data\' + $corpus.archive_name)) $archive $corpus.sha256
        $selected = Join-Path $root ($corpus.name + '-workbooks.json')
        Copy-VerifiedFile (Resolve-BundleFile $selection.selection) $selected $selection.selection_sha256
        $run = Join-Path $root $corpus.name
        [void][IO.Directory]::CreateDirectory($run)
        $completion = Join-Path $run 'launcher-completed.json'
        if ([IO.File]::Exists($completion)) { Write-Host "$($corpus.name) already finished for this bundle."; continue }
        $receipt = Join-Path $run 'launch.json'
        if (-not [IO.File]::Exists($receipt)) {
            $request = Join-Path $run 'request.json'
            Write-JsonFile $request @{corpora=@(@{name=$corpus.name;id=$corpus.sha256;url=$archive;total_workbooks=$corpus.workbooks})}
            $arguments = @('regression','study','--request-file',$request,'--output-root',$run,
                '--download-root',(Join-Path $root 'data'),'--workbook-list',$selected,
                '--resident-capture','--targeted-comparison','--targeted-skip-check-performance',
                '--control-room','--control-room-port',"$port",'--comparison-workers',"$($profile.groups)",
                '--order','size-asc','--startup-timeout-seconds','180','--workbook-timeout-seconds','900',
                '--retain-equal-images','false','--hide-excel')
            $controls = Join-Path $run 'control-room'
            [void][IO.Directory]::CreateDirectory($controls)
            Write-JsonFile (Join-Path $controls 'control.json') @{
                target_groups=$profile.groups;paused=$false;prepare_processes=[Math]::Min($environment.logical_processors,$profile.groups*2)
                conversion_processes=1;shrink_threads=1;system_reserve_mib=512;open_timeout_seconds=180;job_timeout_seconds=900
                geometry_batch_ranges=256;capture_batch_ranges=8;capture_batch_megapixels=256;equal_preview_width=0
            }
            $childEnvironment = @{
                EXCEL_SHRINK_SQLITE_METADATA='1';EXCEL_SHRINK_CAPTURE_HOST=$exe
                EXCEL_SHRINK_CAPTURE_DIR=$env:EXCEL_SHRINK_CAPTURE_DIR;EXCEL_SHRINK_REPOSITORY_ROOT=$runtime
                EXCEL_SHRINK_SYSTEM_RESERVE_MIB='512';EXCEL_SHRINK_RESIDENT_VISIBLE='0'
                TEMP=$temp;TMP=$temp;EXCEL_SHRINK_LOG_DIR=$env:EXCEL_SHRINK_LOG_DIR
            }
            Write-JsonFile $receipt @{Executable=$exe;BinarySha256=(Get-ContentHash $exe);OutputRoot=$run;
                RequestFile=$request;Arguments=$arguments;Environment=$childEnvironment;
                ControlRoom="http://observatory.deltasieve.localhost:$port/"}
            $lockFile = [IO.File]::Create((Join-Path $run '.run.lock'))
            $lockFile.Dispose()
        }
        Write-Host "Starting or resuming $($corpus.name) for $($profile.name) in $run"
        $studyArguments = @('study', '--resume', $receipt)
        if ($NoOpen) { $studyArguments += '--no-open' }
        & $exe @studyArguments
        if ($LASTEXITCODE -ne 0) { throw "Run stopped with exit code $LASTEXITCODE. Results remain in $run. Double-click again to resume after inspection." }
        Write-JsonFile $completion @{finished_utc=[DateTime]::UtcNow.ToString('o');exit_code=0;selection_sha256=$selection.selection_sha256}
    }
    Write-Host "Assigned runs finished. Preserve $root for result collection."
} finally {
    if ($entered) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
}
