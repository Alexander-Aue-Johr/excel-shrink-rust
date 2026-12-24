$ErrorActionPreference = 'Stop'
$capture = Split-Path -Parent $PSScriptRoot
$module = Import-Module (Join-Path $capture 'TargetedResident.psm1') -Force -PassThru -DisableNameChecking
& $module {
    $root = [IO.Path]::GetTempPath().TrimEnd('\')
    $entry = @{path=(Join-Path $root 'book.xlsx'); launcher=@{HasExited=$false}}
    $script:sessions = @{OR=$entry; SDR=$entry}
    $script:responseWatcher = @{Path=$root}
    $script:observedReplies = New-Object 'Collections.Generic.List[string]'
    function Start-TargetedJob($Command, $Index) {
        return @{command=$Command; entry=$script:sessions[$Command.lane]; index=$Index;
            response=$Command.lane; timer=[Diagnostics.Stopwatch]::StartNew()}
    }
    function Read-TargetedJson($Path) {
        $script:observedReplies.Add($Path)
        if ($Path -eq 'SDR') {
            return @{ok=$true; diagnostic_error=@{code='DIAGNOSIS_FAILED';
                message='/diagnosis-image/one/targeted-24?index=0: HTTP 400 {"error":"INVALID_CAPTURE_PNG: Truncated PNG chunk."}'}}
        }
        return @{ok=$true; non_rendering=$true; reason='zero-area-range';
            geometry=@{top=0;left=0;width=10;height=0};timings_ms=@{}}
    }
    $caught = $null
    try {
        $null = Invoke-TargetedJobs @(@{kind='capture';lane='OR'}, @{kind='capture';lane='SDR'})
    } catch { $caught = $_.Exception }
    if ($null -eq $caught -or $caught.Data['CapturePngInvalid'] -ne $true) {
        throw 'Invalid PNG response did not retain its recovery classification.'
    }
    if ($script:observedReplies.Count -ne 2 -or $script:observedReplies[0] -ne 'SDR' -or $script:observedReplies[1] -ne 'OR') {
        throw 'A failed image left a dispatched sibling response unsettled.'
    }
    $ordinary = $null
    try {
        $null = Resolve-TargetedResponse @{command=@{kind='capture'};entry=$entry} @{
            ok=$false;diagnostic_error=@{code='DIAGNOSIS_FAILED';message='HTTP 500 unrelated failure'}}
    } catch { $ordinary = $_.Exception }
    if ($null -eq $ordinary -or $ordinary.Data['CapturePngInvalid'] -eq $true) {
        throw 'An unrelated failure was incorrectly classified as an invalid PNG.'
    }
}
Write-Output 'PASS invalid PNG classification, sibling response drain, unrelated failure rejection'
