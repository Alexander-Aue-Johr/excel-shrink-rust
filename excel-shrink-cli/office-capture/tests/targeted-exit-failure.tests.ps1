$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../TargetedExitFailure.psm1') -Force
$root = Join-Path ([IO.Path]::GetTempPath()) ('targeted-exit-failure-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$path = Join-Path $root 'reference.json'

function Assert-Fallback {
    param($Failure)
    if ($Failure.kind -ne 'comparison_process_exit' -or -not $Failure.stop_queue -or $Failure.exit_code -ne 9) {
        throw 'Missing or invalid reference receipt must retain the conservative queue stop.'
    }
}

Assert-Fallback (Get-TargetedExitFailure -Output $root -ExitCode 9 -ReferenceMode)
foreach ($content in @('{', '{"status":"completed","error":"not a failure"}', '{"status":"failed","error":""}', '{"status":"failed","error":7}')) {
    [IO.File]::WriteAllText($path, $content)
    Assert-Fallback (Get-TargetedExitFailure -Output $root -ExitCode 9 -ReferenceMode)
}
$message = 'GetBarDialog measure_batch: InvalidArgument; no image uploaded.'
[IO.File]::WriteAllText($path, (@{status='failed';error=$message} | ConvertTo-Json))
$before = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
Assert-Fallback (Get-TargetedExitFailure -Output $root -ExitCode 9)
$result = Get-TargetedExitFailure -Output $root -ExitCode 9 -ReferenceMode
if ($result.kind -ne 'reference_comparison_failed' -or $result.error -cne $message -or
    $result.reference_receipt_sha256 -cne $before -or $result.reference_receipt -ne 'reference.json' -or
    -not $result.stop_queue -or $result.exit_code -ne 9) {
    throw 'Actual failed reference receipt was not preserved with its content hash and queue stop.'
}
if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -cne $before) {
    throw 'Failure adaptation mutated the original native receipt.'
}
Write-Output 'PASS: missing, malformed, nonfailed, empty, nonstring and wrong-mode receipts remain stopped; native error and exact receipt hash preserved.'
Write-Output "Fixtures: $root"
