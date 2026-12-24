$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSHOME 'Modules/Microsoft.PowerShell.Utility/Microsoft.PowerShell.Utility.psd1') -Force
Import-Module (Join-Path $PSScriptRoot '../TargetedPerformanceCache.psm1') -Force

foreach ($changes in @(
    @{ Records = @() }
    @{ Records = @(@{ worksheet_part = 'xl/worksheets/sheet1.xml'; break_id = 37; minimum = 73; maximum = 16383 }) }
)) {
    $edited = $changes.Records.Count -gt 0
    $evidence = [pscustomobject]@{
        version = 1
        policy = 'missing-manual-row-break-maximum-v1'
        scope = 'private-grid-capture-copy; print-layout equivalence not established'
        source_sha256 = $(if ($edited) { 'a' * 64 } else { $null })
        prepared_sha256 = $(if ($edited) { 'b' * 64 } else { $null })
        changes = @($changes.Records)
    }
    $metrics = [pscustomobject]@{ clients = [pscustomobject]@{ one = [pscustomobject]@{ row_break_span_preparation = $evidence } } }
    $before = $metrics | ConvertTo-Json -Depth 10 -Compress
    $sample = Get-TargetedWorkbookMeasurements -Session $PSScriptRoot -ExistingMetrics $metrics
    if (($sample.row_break_span_preparation | ConvertTo-Json -Depth 10 -Compress) -cne
        ($evidence | ConvertTo-Json -Depth 10 -Compress)) { throw 'Preparation evidence was lost or changed in transport.' }
    if (($metrics | ConvertTo-Json -Depth 10 -Compress) -cne $before) { throw 'Sampling mutated resident evidence.' }
}
$legacy = [pscustomobject]@{ clients = [pscustomobject]@{ one = [pscustomobject]@{} } }
$sample = Get-TargetedWorkbookMeasurements -Session $PSScriptRoot -ExistingMetrics $legacy
if ($sample.ContainsKey('row_break_span_preparation')) { throw 'Legacy metrics acquired fabricated preparation evidence.' }
Write-Output 'PASS: row-break edit/no-op transport preserves evidence; absent legacy evidence remains absent.'
