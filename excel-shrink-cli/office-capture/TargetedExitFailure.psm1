function Get-TargetedExitFailure {
    param(
        [Parameter(Mandatory=$true)][string]$Output,
        [Parameter(Mandatory=$true)][int]$ExitCode,
        [switch]$ReferenceMode
    )

    $failure = @{
        status = 'failed'
        kind = 'comparison_process_exit'
        stop_queue = $true
        exit_code = $ExitCode
        error = 'Comparison process exited without a failure receipt; queue admission must stop.'
    }
    if (-not $ReferenceMode) { return $failure }

    # Reference comparisons publish their terminal error in reference.json.
    # Preserve that error without guessing whether the next file is safe to run.
    $referencePath = [IO.Path]::Combine($Output, 'reference.json')
    if (-not [IO.File]::Exists($referencePath)) { return $failure }
    try {
        $referenceBytes = [IO.File]::ReadAllBytes($referencePath)
        $reference = [Text.Encoding]::UTF8.GetString($referenceBytes) | ConvertFrom-Json
        if ($reference.status -ne 'failed' -or
            $reference.error -isnot [string] -or
            [string]::IsNullOrWhiteSpace($reference.error)) {
            return $failure
        }
        $hasher = [Security.Cryptography.SHA256]::Create()
        try {
            $referenceHash = [BitConverter]::ToString($hasher.ComputeHash($referenceBytes)).Replace('-', '').ToLowerInvariant()
        } finally {
            $hasher.Dispose()
        }
        $failure.kind = 'reference_comparison_failed'
        $failure.error = $reference.error
        $failure.reference_receipt = 'reference.json'
        $failure.reference_receipt_sha256 = $referenceHash
    } catch {
        $failure.reference_receipt_read_error = $_.Exception.Message
    }
    return $failure
}

Export-ModuleMember -Function Get-TargetedExitFailure
