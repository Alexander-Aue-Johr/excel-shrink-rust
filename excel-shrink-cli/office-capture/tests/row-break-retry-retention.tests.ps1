$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../resident/Opening.ps1')

$noOp = [pscustomobject]@{ SourceSha256 = $null; PreparedSha256 = $null; Changes = @() }
$edit = [pscustomobject]@{
    SourceSha256 = 'a' * 64
    PreparedSha256 = 'b' * 64
    Changes = @([pscustomobject]@{
        WorksheetPart = 'xl/worksheets/sheet1.xml'
        BreakId = 37
        Minimum = 73
        Maximum = 16383
    })
}
$client = [ordered]@{}
Save-ResidentRowBreakPreparation $client $noOp
if ($client.row_break_span_preparation.changes.Count -ne 0) { throw 'No-op acquired edits.' }
Save-ResidentRowBreakPreparation $client $edit
$first = $client.row_break_span_preparation | ConvertTo-Json -Depth 10 -Compress

# Model successful preparation followed by failure in the later preparation step.
# Retrying must retain the successful edit even though preparation is now a no-op.
for ($attempt = 0; $attempt -lt 12; $attempt++) {
    Save-ResidentRowBreakPreparation $client $noOp
    $actual = $client.row_break_span_preparation | ConvertTo-Json -Depth 10 -Compress
    if ($actual -cne $first) { throw 'Retry lost the original edit evidence.' }
}
if ($client.row_break_span_preparation.source_sha256 -cne ('a' * 64) -or
    $client.row_break_span_preparation.changes[0].minimum -ne 73) {
    throw 'Initial edit hashes or decisions were not recorded.'
}
$rejected = $false
try { Save-ResidentRowBreakPreparation $client $edit }
catch {
    if ($_.Exception.Message -notlike '*new preparation evidence chain*') { throw }
    $rejected = $true
}
if (-not $rejected) { throw 'A second edit silently overwrote the first transition.' }
if (($client.row_break_span_preparation | ConvertTo-Json -Depth 10 -Compress) -cne $first) {
    throw 'Rejected second edit changed the original evidence.'
}
$otherClient = [ordered]@{}
Save-ResidentRowBreakPreparation $otherClient $noOp
if ($otherClient.row_break_span_preparation.source_sha256 -ne $null) {
    throw 'Preparation evidence leaked between clients.'
}
Write-Output 'PASS: no-op, first edit, twelve no-op retries, second-edit rejection and client isolation.'
