# Bound the accessibility provider independently of the resident host.
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'TargetedSessionIdentity.psm1') -Force

function Confirm-TargetedSingleOkNotice {
    <# .SYNOPSIS Acknowledge only the observed single-OK notice in the exact owned Excel process. #>
    param(
        $Entry,
        $Dialog,
        [Parameter(Mandatory=$true)]
        [ValidateSet('external_range_layout_notice', 'formula_reference_notice')]
        [string]$NoticeKind
    )
    if (-not $Dialog.IsModal -or $Dialog.ClassName -ne 'NUIDialog' -or
        $Dialog.HasPasswordInput -or $Dialog.HasProgressBar) { return $null }
    $birth = ([DateTimeOffset]$Entry.process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
    $output = Join-Path $Entry.session ($NoticeKind + '-action.json')
    if ([IO.File]::Exists($output)) { [IO.File]::Delete($output) }
    $desktop = Get-TargetedSessionDesktop $Entry
    $arguments = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -ExcelProcessId {1} -ExcelBirthUnixMs {2} -Handle {3} -Output "{4}" -DesktopName "{5}" -NoticeKind "{6}"' -f `
        (Join-Path $PSScriptRoot 'acknowledge-single-ok-notice.ps1'), $Entry.process.Id, $birth, $Dialog.Handle, $output, $desktop, $NoticeKind
    $scope = New-Object CaptureProcesses
    $probe = $null
    try {
        $shell = Join-Path ([Environment]::SystemDirectory) 'WindowsPowerShell/v1.0/powershell.exe'
        $probe = [CaptureDesktop]::StartOnDesktop($desktop, $shell, $arguments, $scope)
        if (-not $probe.WaitForExit(4000)) {
            $probe.Kill()
            return $null
        }
        if ($probe.ExitCode -ne 0 -or -not [IO.File]::Exists($output)) { return $null }
        $result = [IO.File]::ReadAllText($output) | ConvertFrom-Json
        if ($result.kind -cne $NoticeKind -or $result.pid -ne $Entry.process.Id -or $result.handle -ne $Dialog.Handle -or
            $result.process_birth_unix_ms -ne $birth) { throw 'Unexpected notice acknowledgement owner.' }
        return $result
    } finally {
        $scope.Dispose()
        if ($null -ne $probe) { $probe.Dispose() }
    }
}

Export-ModuleMember -Function Confirm-TargetedSingleOkNotice
