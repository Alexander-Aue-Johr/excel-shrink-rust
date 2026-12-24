# Session-owned helper: inspect dialogs only while a native chart operation is active.
param(
    [Parameter(Mandatory=$true)][int]$ExcelProcessId,
    [Parameter(Mandatory=$true)][long]$ExpectedStartedMs,
    [Parameter(Mandatory=$true)][string]$DesktopName,
    [Parameter(Mandatory=$true)][string]$MonitorDirectory
)
$ErrorActionPreference = 'Stop'
$excel = $null
$encoding = [Text.UTF8Encoding]::new($false)
$active = Join-Path $MonitorDirectory 'active'
$stop = Join-Path $MonitorDirectory 'stop'
$probing = Join-Path $MonitorDirectory 'probing'
try {
    Import-Module (Join-Path $PSScriptRoot 'TargetedSessionIdentity.psm1') -Force
    if (-not (Test-TargetedChartWarningDesktop -DesktopName $DesktopName)) { throw 'Unexpected chart-monitor desktop.' }
    $excel = [Diagnostics.Process]::GetProcessById($ExcelProcessId)
    [void]$excel.Handle
    $birth = ([DateTimeOffset]$excel.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
    if ($excel.ProcessName -ine 'EXCEL' -or $birth -ne $ExpectedStartedMs -or $excel.HasExited) {
        throw 'Chart-monitor Excel identity changed.'
    }
    Add-Type -Path @((Join-Path $PSScriptRoot 'CaptureProcesses.cs'), (Join-Path $PSScriptRoot 'CaptureDesktop.cs'))
    Add-Type -Path (Join-Path $PSScriptRoot 'TargetedOpeningDialogs.cs')
    $ready = @{monitor_pid=$PID; owner_pid=$ExcelProcessId; owner_started_ms=$birth; desktop=$DesktopName}
    $readyPath = Join-Path $MonitorDirectory 'ready.json'
    [IO.File]::WriteAllText(($readyPath + '.pending'), ($ready | ConvertTo-Json -Compress), $encoding)
    [IO.File]::Move(($readyPath + '.pending'), $readyPath)
    $sequence = 0
    while (-not $excel.HasExited -and -not [IO.File]::Exists($stop)) {
        if (-not [IO.File]::Exists($active)) { Start-Sleep -Milliseconds 100; continue }
        foreach ($dialog in [TargetedOpeningDialogs]::Inspect($ExcelProcessId, $DesktopName)) {
            if (-not $dialog.IsModal -or $dialog.ClassName -ne 'NUIDialog' -or $dialog.HasProgressBar) { continue }
            $scope = New-Object CaptureProcesses
            $probe = $null
            $output = Join-Path $MonitorDirectory ('probe-{0:D6}.json' -f $sequence)
            [IO.File]::WriteAllText($probing, '', $encoding)
            try {
                $shell = Join-Path ([Environment]::SystemDirectory) 'WindowsPowerShell\v1.0\powershell.exe'
                $arguments = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -ExcelProcessId {1} -ExpectedStartedMs {2} -Handle {3} -Output "{4}" -DesktopName "{5}"' -f `
                    (Join-Path $PSScriptRoot 'acknowledge-targeted-chart-warning.ps1'), $ExcelProcessId, $birth, $dialog.Handle, $output, $DesktopName
                $probe = [CaptureDesktop]::StartOnDesktop($DesktopName, $shell, $arguments, $scope)
                if (-not $probe.WaitForExit(4000)) { throw 'Chart-warning accessibility probe exceeded four seconds.' }
                if ($probe.ExitCode -ne 0 -or -not [IO.File]::Exists($output)) { throw 'Chart-warning probe failed.' }
                $result = [IO.File]::ReadAllText($output) | ConvertFrom-Json
                if ($result.status -eq 'dialog_disappeared') { $sequence++; continue }
                if ($result.status -ne 'exact_log_warning_acknowledged' -or
                    $result.warning.pid -ne $ExcelProcessId -or
                    $result.warning.process_started_unix_ms -ne $birth -or
                    $result.warning.handle -ne $dialog.Handle) {
                    throw 'Unknown or unbound modal was left untouched.'
                }
                $event = Join-Path $MonitorDirectory ('acknowledgement-{0:D6}.json' -f $sequence)
                [IO.File]::WriteAllText($event, ($result.warning | ConvertTo-Json -Depth 6), $encoding)
                $sequence++
            } finally {
                try {
                    if (-not $scope.TerminateAndWait(2000)) { throw 'Chart-warning probe exit unconfirmed.' }
                    if ($null -ne $probe -and -not $probe.WaitForExit(2000)) { throw 'Chart-warning probe owner exit unconfirmed.' }
                } finally {
                    $scope.Dispose()
                    if ($null -ne $probe) { $probe.Dispose() }
                    if ([IO.File]::Exists($probing)) { [IO.File]::Delete($probing) }
                }
            }
        }
        Start-Sleep -Milliseconds 100
    }
} catch {
    $failure = @{message=$_.Exception.Message; stack=$_.ScriptStackTrace; observed_at=[DateTime]::UtcNow.ToString('o')}
    $failurePath = Join-Path $MonitorDirectory 'failure.json'
    [IO.File]::WriteAllText(($failurePath + '.pending'), ($failure | ConvertTo-Json -Depth 4), $encoding)
    [IO.File]::Move(($failurePath + '.pending'), $failurePath)
    exit 1
} finally {
    if ($null -ne $excel) { $excel.Dispose() }
}
