$ErrorActionPreference = 'Stop'
$assets = Split-Path $PSScriptRoot -Parent
Import-Module (Join-Path $assets 'TargetedSessionIdentity.psm1') -Force
$beforeManual = $env:EXCEL_SHRINK_MANUAL_PRIVACY_HANDOFF
$beforeDesktop = $env:EXCEL_SHRINK_EXPECTED_DESKTOP
try {
    $private = 'es-capture-' + ('a' * 32)
    foreach ($manual in @('', '0', '1')) {
        $env:EXCEL_SHRINK_MANUAL_PRIVACY_HANDOFF = $manual
        foreach ($expected in @('', 'Default', $private)) {
            $env:EXCEL_SHRINK_EXPECTED_DESKTOP = $expected
            if (-not (Test-TargetedChartWarningDesktop $private)) { throw 'Private capture desktop rejected.' }
            $allowed = $manual -ceq '1' -and $expected -ceq 'Default'
            if ((Test-TargetedChartWarningDesktop 'Default') -ne $allowed) { throw 'Visible desktop opt-in mismatch.' }
            foreach ($invalid in @('', 'default', 'OtherDesktop', 'es-capture-short', 'Default;unknown')) {
                if (Test-TargetedChartWarningDesktop $invalid) { throw 'Unexpected desktop accepted.' }
            }
        }
    }
    foreach ($name in @('watch-targeted-chart-warnings.ps1', 'acknowledge-targeted-chart-warning.ps1')) {
        $tokens = $null
        $errors = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $assets $name), [ref]$tokens, [ref]$errors)
        if ($errors.Count) { throw "Script parse failed: $name" }
        $guards = @($ast.FindAll({
            param($node)
            $node -is [Management.Automation.Language.CommandAst] -and
                $node.GetCommandName() -eq 'Test-TargetedChartWarningDesktop'
        }, $true))
        if ($guards.Count -ne 1 -or $guards[0].Extent.Text -cne 'Test-TargetedChartWarningDesktop -DesktopName $DesktopName') {
            throw "Helper does not use the shared desktop guard: $name"
        }
    }
} finally {
    $env:EXCEL_SHRINK_MANUAL_PRIVACY_HANDOFF = $beforeManual
    $env:EXCEL_SHRINK_EXPECTED_DESKTOP = $beforeDesktop
}
'Nine environment combinations and invalid-desktop controls passed; both helper scripts use the shared guard.'
