param(
    [Parameter(Mandatory=$true)][int]$ExcelProcessId,
    [Parameter(Mandatory=$true)][long]$ExpectedStartedMs,
    [Parameter(Mandatory=$true)][long]$Handle,
    [Parameter(Mandatory=$true)][string]$Output,
    [Parameter(Mandatory=$true)][string]$DesktopName
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'TargetedSessionIdentity.psm1') -Force
if (-not (Test-TargetedChartWarningDesktop -DesktopName $DesktopName)) { throw 'Unexpected chart-monitor desktop.' }
$assets = $PSScriptRoot
$process = [Diagnostics.Process]::GetProcessById($ExcelProcessId)
try {
    [void]$process.Handle
    $birth = ([DateTimeOffset]$process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
    if ($process.ProcessName -ine 'EXCEL' -or $birth -ne $ExpectedStartedMs -or $process.HasExited) { throw 'Owned Excel changed.' }
    Add-Type -Path (Join-Path $assets 'TargetedOpeningDialogs.cs')
    $dialog = [TargetedOpeningDialogs]::Inspect($ExcelProcessId, $DesktopName) |
        Where-Object { $_.Handle -eq $Handle -and $_.IsModal -and $_.ClassName -eq 'NUIDialog' }
    if ($null -eq $dialog) {
        $result = @{status='dialog_disappeared'; warning=$null; ui_acknowledgements=0}
        [IO.File]::WriteAllText($Output, ($result | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))
        return
    }
    Import-Module (Join-Path $assets 'TargetedChartWarnings.psm1') -Force
    $warning = Confirm-TargetedLogChartWarning $dialog $ExcelProcessId
    $result = @{status='unrecognized_dialog_untouched'; warning=$null; ui_acknowledgements=0}
    if ($null -ne $warning) {
        $warning.process_started_unix_ms = $ExpectedStartedMs
        $result = @{status='exact_log_warning_acknowledged'; warning=$warning; ui_acknowledgements=1}
    }
    [IO.File]::WriteAllText($Output, ($result | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))
} finally { $process.Dispose() }
