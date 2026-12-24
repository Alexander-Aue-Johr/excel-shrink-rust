param([switch]$DialogWorker, [string]$Text, [string]$Result)
$ErrorActionPreference = 'Stop'
if ($DialogWorker) {
    Add-Type -AssemblyName System.Windows.Forms
    $choice = [Windows.Forms.MessageBox]::Show($Text, 'Microsoft Excel', [Windows.Forms.MessageBoxButtons]::YesNo)
    [IO.File]::WriteAllText($Result, [string]$choice)
    return
}
$capture = Split-Path -Parent $PSScriptRoot
Add-Type -Path @((Join-Path $capture 'CaptureProcesses.cs'), (Join-Path $capture 'CaptureDesktop.cs'))
Add-Type -Path (Join-Path $capture 'TargetedOpeningDialogs.cs')
$known = "Excel couldn't start last time. Safe mode could help you troubleshoot the problem, but some features might not be available in this mode. Do you want to start in safe mode?"
$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temporaryRoot ('safe-mode-offer-test-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
try {
    foreach ($textCase in @($known, 'Excel found a problem. Do you want to repair the workbook?')) {
        $owned = New-Object CaptureProcesses
        $desktop = New-Object CaptureDesktop
        $child = $null
        try {
            $resultPath = Join-Path $root ([Guid]::NewGuid().ToString('N') + '.txt')
            $arguments = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -DialogWorker -Text "{1}" -Result "{2}"' -f $PSCommandPath, $textCase, $resultPath
            $child = $desktop.Start((Join-Path $PSHOME 'powershell.exe'), $arguments, $owned)
            $deadline = [DateTime]::UtcNow.AddSeconds(10)
            $dialog = $null
            do {
                $dialog = @([TargetedOpeningDialogs]::Inspect($child.Id, $desktop.Name)) | Select-Object -First 1
                if ($null -eq $dialog) { Start-Sleep -Milliseconds 50 }
            } while ($null -eq $dialog -and [DateTime]::UtcNow -lt $deadline)
            if ($null -eq $dialog) { throw 'Owned fixture dialog did not appear.' }
            if ($textCase -ceq $known) {
                $parent = [Diagnostics.Process]::GetCurrentProcess()
                try {
                    if ([TargetedOpeningDialogs]::DeclineSafeModeOffer($parent, $desktop.Name, $dialog)) {
                        throw 'A different process must not acknowledge the dialog.'
                    }
                } finally { $parent.Dispose() }
                if (-not [TargetedOpeningDialogs]::DeclineSafeModeOffer($child, $desktop.Name, $dialog)) {
                    throw 'Exact safe-mode offer was not declined.'
                }
                if (-not $child.WaitForExit(5000) -or [IO.File]::ReadAllText($resultPath) -ne 'No') {
                    throw 'Safe-mode recovery did not choose No.'
                }
            } else {
                if ([TargetedOpeningDialogs]::DeclineSafeModeOffer($child, $desktop.Name, $dialog)) {
                    throw 'Unrelated repair dialog was acknowledged.'
                }
                if ([IO.File]::Exists($resultPath)) { throw 'Unrelated dialog received a choice.' }
            }
        } finally {
            $null = $owned.TerminateAndWait(5000)
            $owned.Dispose()
            if ($null -ne $child) { $child.Dispose() }
            $desktop.Dispose()
        }
    }
    Write-Output 'PASS: exact safe-mode offer chooses No; wrong owner and unrelated repair dialogs remain untouched.'
} finally {
    $resolved = [IO.Path]::GetFullPath($root)
    if (-not $resolved.StartsWith($temporaryRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notlike 'safe-mode-offer-test-*') {
        throw 'Unexpected fixture cleanup path.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
