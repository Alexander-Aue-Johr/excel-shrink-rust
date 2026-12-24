param([string]$OutputRoot)
$ErrorActionPreference = 'Stop'
if (-not $OutputRoot) {
    $OutputRoot = Join-Path ([IO.Path]::GetTempPath()) ('privacy-native-dialog-' + [Guid]::NewGuid().ToString('N'))
}
if (Test-Path -LiteralPath $OutputRoot) { throw 'Fixture output must be new.' }
[void][IO.Directory]::CreateDirectory($OutputRoot)
$capture = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
Add-Type -Path @((Join-Path $capture 'CaptureProcesses.cs'), (Join-Path $capture 'CaptureDesktop.cs'))
Add-Type -Path (Join-Path $capture 'TargetedOpeningDialogs.cs')
$binary = Join-Path $OutputRoot 'OfficePrivacyDialog.exe'
Add-Type -Path (Join-Path $PSScriptRoot 'fixtures/OfficePrivacyDialog.cs') `
    -ReferencedAssemblies System.Windows.Forms, System.Drawing `
    -OutputAssembly $binary -OutputType WindowsApplication
$module = Import-Module (Join-Path $capture 'TargetedResident.psm1') -Force -PassThru
$records = @()
foreach ($mode in @('complete', 'incomplete')) {
    $session = Join-Path $OutputRoot $mode
    [void][IO.Directory]::CreateDirectory($session)
    $ready = Join-Path $session 'ready.txt'
    $accepted = Join-Path $session 'accepted.txt'
    $scope = New-Object CaptureProcesses
    $desktop = New-Object CaptureDesktop
    $process = $null
    $record = $null
    try {
        $arguments = '"{0}" "{1}" {2}' -f $ready, $accepted, $mode
        $process = $desktop.Start($binary, $arguments, $scope)
        $birth = ([DateTimeOffset]$process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while (-not (Test-Path -LiteralPath $ready)) {
            if ($process.HasExited -or $clock.Elapsed.TotalSeconds -gt 10) {
                throw 'Private fixture did not become ready.'
            }
            Start-Sleep -Milliseconds 50
        }
        if ([int](Get-Content -LiteralPath $ready -Raw) -ne $process.Id) { throw 'Unexpected fixture owner.' }
        $entry = @{ process=$process; launcher=$process; session=$session; desktop_name=$desktop.Name }
        $caught = $null
        try { & $module { param($Entry) Test-TargetedWorkbookBlocker $Entry 'opening' } $entry }
        catch { $caught = $_.Exception.Message }
        if (Test-Path -LiteralPath $accepted) { throw 'A consent button was clicked.' }
        if ($mode -eq 'complete') {
            if (-not $caught -or -not $caught.Contains('blocked [office_privacy_setup_required]')) {
                throw "Expected explicit native privacy blocker, got: $caught"
            }
            $evidence = Get-Content -LiteralPath (Join-Path $session 'blocking-dialog.json') -Raw | ConvertFrom-Json
            if ($evidence.pid -ne $process.Id -or $evidence.process_started_unix_ms -ne $birth -or
                $evidence.kind -ne 'office_privacy_setup_required' -or
                $evidence.action -ne 'skip_without_accepting_prompt' -or -not $process.WaitForExit(3000)) {
                throw 'Actual native blocker did not preserve ownership and confirmed exit.'
            }
        } else {
            if ($caught -or $process.HasExited -or
                (Test-Path -LiteralPath (Join-Path $session 'finish.json')) -or
                -not (Test-Path -LiteralPath (Join-Path $session 'unclassified-dialog.json'))) {
                throw "Incomplete native wording was incorrectly treated as a proven blocker: $caught"
            }
        }
        $record = @{ mode=$mode; pid=$process.Id; birth_ms=$birth; desktop=$desktop.Name; consent_clicked=$false }
    } finally {
        $closed = $scope.TerminateAndWait(3000)
        $scope.Dispose()
        $desktop.Dispose()
        if ($null -ne $process) { $process.Dispose() }
        if (-not $closed) { throw 'Owned native fixture job did not close.' }
    }
    $record.job_exit_confirmed = $closed
    $records += $record
}
@{status='two_actual_private_native_dialog_controls_passed';records=$records;
  scope='Inert native windows only; no Excel, WebView, Office account or registry changes.'} |
    ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputRoot 'proof.json') -Encoding UTF8
Write-Output 'PASS: actual owned private-desktop full wording blocks without a click; incomplete wording stays open; both owned jobs close.'
Write-Output "Fixtures: $OutputRoot"
