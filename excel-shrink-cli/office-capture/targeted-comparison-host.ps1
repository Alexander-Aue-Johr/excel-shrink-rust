# Persistent Excel sessions for the targeted comparison CLI. One process per lane.
$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -Path @((Join-Path $PSScriptRoot 'CaptureProcesses.cs'), (Join-Path $PSScriptRoot 'CaptureDesktop.cs'))
Add-Type -Path (Join-Path $PSScriptRoot 'ExcelProcessId.cs')

Import-Module (Join-Path $PSScriptRoot 'CheckPerformance.psm1') -Force

Import-Module (Join-Path $PSScriptRoot 'TargetedResident.psm1') -Force -DisableNameChecking
Import-Module (Join-Path $PSScriptRoot 'TargetedPerformanceCache.psm1') -Force -DisableNameChecking
$ownedExcel = New-Object CaptureProcesses
try {
    while ($null -ne ($line = [Console]::ReadLine())) {
        try {
            $command = $line | ConvertFrom-Json
            $timer = [Diagnostics.Stopwatch]::StartNew()
            $before = Get-TargetedOperationSample $command
            $result = switch ($command.kind) {
                'cache_environment' { Get-TargetedCacheEnvironment }
                'open' { Open-TargetedWorkbook $command $ownedExcel }
                'open_batch' { Open-TargetedWorkbooks $command $ownedExcel }
                'close' { Close-TargetedWorkbook $command.lane }
                'capture_batch' { Invoke-TargetedCaptureBatch $command }
                'optimize' { Optimize-TargetedWorkbook $command }
                'save_as' { SaveAs-TargetedWorkbook $command }
                'move_lane' { Move-TargetedWorkbookLane $command }
                default { Invoke-TargetedJob $command }
            }
            $after = Get-TargetedOperationSample $command
            [Console]::WriteLine((@{ok=$true; result=$result; operation_measurements=@{
                kind=$command.kind; lane=$command.lane; elapsed_seconds=$timer.Elapsed.TotalSeconds
                path=$command.path; output=$command.output
                before=$before; after=$after
            }} | ConvertTo-Json -Depth 16 -Compress))
        } catch {
            $failure = $_.Exception.Message + ' ' + $_.ScriptStackTrace
            $errorCode = if ($command.kind -eq 'capture_batch' -and $_.Exception.Data['CapturePngInvalid'] -eq $true) {
                'invalid_capture_png'
            } else { $null }
            [Console]::WriteLine((@{ok=$false; error=$failure; error_code=$errorCode; operation_measurements=@{
                kind=$command.kind; lane=$command.lane; elapsed_seconds=$timer.Elapsed.TotalSeconds
                path=$command.path; output=$command.output
                before=$before; after=(Get-TargetedOperationSample $command); error=$failure
            }} | ConvertTo-Json -Depth 16 -Compress))
        }
    }
} finally {
    $ownedExcel.Dispose()
}
