# Own one lazy helper per Excel session; only native chart scopes enable inspection.
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'TargetedSessionIdentity.psm1') -Force

function Get-TargetedChartWarningRecords {
    param($Monitor)
    foreach ($file in @(Get-ChildItem -LiteralPath $Monitor.directory -Filter 'acknowledgement-*.json' -File | Sort-Object Name)) {
        $record = [IO.File]::ReadAllText($file.FullName) | ConvertFrom-Json
        if ($record.kind -cne 'logarithmic_chart_nonpositive_values' -or
            $record.action -cne 'acknowledge_information' -or
            $record.pid -ne $Monitor.owner_pid -or
            $record.process_started_unix_ms -ne $Monitor.owner_started_ms) {
            throw 'Chart-warning evidence does not belong to this Excel session.'
        }
        $record
    }
}

function Read-TargetedChartWarningReady {
    param([string]$Path, $Helper, [double]$TimeoutSeconds = 8)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        if ($Helper.HasExited) { throw 'Chart-warning helper exited before readiness was read.' }
        if ([IO.File]::Exists($Path)) {
            try {
                return ([IO.File]::ReadAllText($Path) | ConvertFrom-Json)
            } catch [IO.IOException] {
                # Publication can be complete while another handle briefly denies reads.
                # Retry only Windows sharing/lock violations within the startup budget.
                $code = $_.Exception.GetBaseException().HResult -band 0xffff
                if ($code -notin @(32, 33)) { throw }
            }
        }
        if ($clock.Elapsed.TotalSeconds -ge $TimeoutSeconds) {
            throw 'Chart-warning helper readiness was not readable within the startup budget.'
        }
        Start-Sleep -Milliseconds 50
    }
}

function Start-TargetedChartWarningMonitor {
    param($Entry)
    if ($Entry.ContainsKey('chart_warning_monitor')) { return $Entry.chart_warning_monitor }
    $process = $Entry.process
    if ($null -eq $process -or $process.HasExited -or $process.ProcessName -ine 'EXCEL') {
        throw 'Chart monitoring requires an owned live Excel process.'
    }
    $desktop = Get-TargetedSessionDesktop $Entry
    $birth = ([DateTimeOffset]$process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
    $directory = Join-Path $Entry.session 'chart-warning-monitor'
    if ([IO.Directory]::Exists($directory)) { throw 'Refusing to reuse stale chart-monitor state.' }
    [void][IO.Directory]::CreateDirectory($directory)
    $scope = New-Object CaptureProcesses
    $helper = $null
    try {
        $shell = Join-Path ([Environment]::SystemDirectory) 'WindowsPowerShell\v1.0\powershell.exe'
        $arguments = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -ExcelProcessId {1} -ExpectedStartedMs {2} -DesktopName "{3}" -MonitorDirectory "{4}"' -f `
            (Join-Path $PSScriptRoot 'watch-targeted-chart-warnings.ps1'), $process.Id, $birth, $desktop, $directory
        $helper = [CaptureDesktop]::StartOnDesktop($desktop, $shell, $arguments, $scope)
        $readyPath = Join-Path $directory 'ready.json'
        $ready = Read-TargetedChartWarningReady -Path $readyPath -Helper $helper
        if ($ready.monitor_pid -ne $helper.Id -or $ready.owner_pid -ne $process.Id -or
            $ready.owner_started_ms -ne $birth -or $ready.desktop -cne $desktop) {
            throw 'Chart-warning readiness belongs to another process or desktop.'
        }
        $monitor = @{scope=$scope; process=$helper; directory=$directory; owner_pid=$process.Id; owner_started_ms=$birth}
        $Entry.chart_warning_monitor = $monitor
        return $monitor
    } catch {
        try {
            if (-not $scope.TerminateAndWait(2000)) { throw 'Failed chart-monitor startup left a live helper.' }
            if ($null -ne $helper -and -not $helper.WaitForExit(2000)) { throw 'Failed chart-monitor owner exit unconfirmed.' }
        } finally {
            $scope.Dispose()
            if ($null -ne $helper) { $helper.Dispose() }
        }
        throw
    }
}

function Enter-TargetedChartWarningScope {
    param($Entry)
    $monitor = Start-TargetedChartWarningMonitor $Entry
    if ($monitor.process.HasExited) { throw 'Chart-warning helper exited before the native operation.' }
    $before = @(Get-TargetedChartWarningRecords $monitor).Count
    $Entry.native_chart_warning_observations = @()
    [IO.File]::WriteAllText((Join-Path $monitor.directory 'active'), '')
    return @{monitor=$monitor; previous_records=$before}
}

function Exit-TargetedChartWarningScope {
    param($Entry, $Guard)
    $monitor = $Guard.monitor
    $active = Join-Path $monitor.directory 'active'
    if ([IO.File]::Exists($active)) { [IO.File]::Delete($active) }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ([IO.File]::Exists((Join-Path $monitor.directory 'probing'))) {
        if ($clock.Elapsed.TotalSeconds -ge 9) { throw 'Chart-warning probe did not finish its observation.' }
        Start-Sleep -Milliseconds 50
    }
    $failure = Join-Path $monitor.directory 'failure.json'
    if ([IO.File]::Exists($failure)) {
        $details = [IO.File]::ReadAllText($failure) | ConvertFrom-Json
        throw "Chart-warning monitoring failed: $($details.message)"
    }
    if ($monitor.process.HasExited -and -not $Entry.process.HasExited) { throw 'Chart-warning helper exited unexpectedly.' }
    $records = @(Get-TargetedChartWarningRecords $monitor)
    $Entry.native_chart_warning_observations = @($records | Select-Object -Skip $Guard.previous_records)
}

function Stop-TargetedChartWarningMonitor {
    param($Entry)
    if (-not $Entry.ContainsKey('chart_warning_monitor')) { return }
    $monitor = $Entry.chart_warning_monitor
    try {
        [IO.File]::WriteAllText((Join-Path $monitor.directory 'stop'), '')
        [void]$monitor.process.WaitForExit(2000)
        if (-not $monitor.scope.TerminateAndWait(2000)) { throw 'Chart-warning helper job exit unconfirmed.' }
        if (-not $monitor.process.WaitForExit(2000)) { throw 'Chart-warning helper owner exit unconfirmed.' }
    } finally {
        $monitor.scope.Dispose()
        $monitor.process.Dispose()
        $null = $Entry.Remove('chart_warning_monitor')
    }
}

Export-ModuleMember -Function Enter-TargetedChartWarningScope, Exit-TargetedChartWarningScope, Stop-TargetedChartWarningMonitor
