$ErrorActionPreference = 'Stop'
$assets = Split-Path $PSScriptRoot -Parent
Add-Type -Path @((Join-Path $assets 'CaptureProcesses.cs'), (Join-Path $assets 'CaptureDesktop.cs'))
$module = Import-Module (Join-Path $assets 'TargetedChartWarningMonitor.psm1') -Force -PassThru
$tokens = $null
$parseErrors = $null
$acknowledger = [Management.Automation.Language.Parser]::ParseFile(
    (Join-Path $assets 'acknowledge-targeted-chart-warning.ps1'), [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw 'Acknowledgement script has syntax errors.' }
$birthAssignments = @($acknowledger.FindAll({
    param($node)
    $node -is [Management.Automation.Language.AssignmentStatementAst] -and
        $node.Left.Extent.Text -eq '$birth'
}, $true))
if ($birthAssignments.Count -ne 1) { throw 'Expected one explicit process-birth conversion.' }
$birthConversion = [scriptblock]::Create($birthAssignments[0].Extent.Text)
$epoch = [DateTime]::SpecifyKind([DateTime]'1970-01-01', [DateTimeKind]::Utc)
foreach ($fraction in @(0, 1000, 4999, 5001, 7500, 9999)) {
    $process = @{StartTime=$epoch.AddTicks(17964352587610000L + $fraction)}
    $birth = & { param($convert, $process) . $convert; $birth } $birthConversion $process
    if ($birth -ne 1796435258761L) { throw 'Process birth rounded into another millisecond.' }
}
$root = Join-Path $env:TEMP ('chart-monitor-tests-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$current = [Diagnostics.Process]::GetCurrentProcess()
$entry = @{process=$current; session=(Join-Path $root 'rejected-owner')}
$rejected = $false
try { Enter-TargetedChartWarningScope $entry | Out-Null }
catch { $rejected = $_.Exception.Message -like '*owned live Excel*' }
if (!$rejected -or [IO.Directory]::Exists($entry.session)) { throw 'Unrelated process was accepted or acquired state.' }

$records = Join-Path $root 'binding-records'
[void][IO.Directory]::CreateDirectory($records)
$recordPath = Join-Path $records 'acknowledgement-000000.json'
$record = @{kind='logarithmic_chart_nonpositive_values'; action='acknowledge_information'; pid=123; process_started_unix_ms=456}
$monitor = @{directory=$records; owner_pid=123; owner_started_ms=456}
$record | ConvertTo-Json | Set-Content -LiteralPath $recordPath
$positive = & $module { param($value) @(Get-TargetedChartWarningRecords $value).Count } $monitor
if ($positive -ne 1) { throw 'Bound warning evidence rejected.' }
foreach ($field in @('pid','process_started_unix_ms','kind','action')) {
    $bad = $record.Clone()
    $bad[$field] = if ($field -in @('pid','process_started_unix_ms')) { 999 } else { 'unknown' }
    $bad | ConvertTo-Json | Set-Content -LiteralPath $recordPath
    $failed = $false
    try { & $module { param($value) Get-TargetedChartWarningRecords $value } $monitor | Out-Null }
    catch { $failed = $_.Exception.Message -like '*does not belong*' }
    if (!$failed) { throw "Foreign warning evidence accepted: $field" }
}

$desktop = New-Object CaptureDesktop
$scope = New-Object CaptureProcesses
$controlScope = New-Object CaptureProcesses
$owned = $null
$control = $null
$held = $null
try {
    $shell = Join-Path ([Environment]::SystemDirectory) 'WindowsPowerShell\v1.0\powershell.exe'
    $owned = $desktop.Start($shell, '-NoProfile -Command "Start-Sleep -Seconds 30"', $scope)
    $control = $desktop.Start($shell, '-NoProfile -Command "Start-Sleep -Seconds 30"', $controlScope)
    $held = [Diagnostics.Process]::GetProcessById($owned.Id)
    [void]$held.Handle
    $directory = Join-Path $root 'owned-helper'
    [void][IO.Directory]::CreateDirectory($directory)
    $entry = @{chart_warning_monitor=@{scope=$scope; process=$owned; directory=$directory}}
    Stop-TargetedChartWarningMonitor $entry
    if (!$held.WaitForExit(0)) { throw 'Owned helper remained alive after stop.' }
    if ($control.HasExited) { throw 'Other owned test helper was affected.' }
    if ($entry.ContainsKey('chart_warning_monitor')) { throw 'Closed monitor state remained attached.' }
    Stop-TargetedChartWarningMonitor $entry
    if (!$held.WaitForExit(0) -or $control.HasExited) { throw 'Repeated stop changed process ownership.' }
} finally {
    if (!$controlScope.TerminateAndWait(2000)) { throw 'Control helper cleanup unconfirmed.' }
    $controlScope.Dispose()
    $scope.Dispose()
    if ($null -ne $held) { $held.Dispose() }
    if ($null -ne $owned) { $owned.Dispose() }
    if ($null -ne $control) { $control.Dispose() }
    $desktop.Dispose()
    $current.Dispose()
}
'Unrelated owner rejected; four foreign warning bindings rejected; owned helper drained; other helper preserved; repeated stop safe.'
"Evidence directory: $root"
