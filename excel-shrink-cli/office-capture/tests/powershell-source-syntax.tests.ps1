$ErrorActionPreference = 'Stop'

$sourceRoot = Split-Path -Parent $PSScriptRoot
$testDirectory = [IO.Path]::DirectorySeparatorChar + 'tests' + [IO.Path]::DirectorySeparatorChar
$files = @(Get-ChildItem -LiteralPath $sourceRoot -Recurse -File |
    Where-Object {
        $_.Extension -in @('.ps1', '.psm1') -and
        -not $_.FullName.Contains($testDirectory)
    })
if (-not $files.Count) { throw 'No production capture PowerShell files were found.' }
$failures = [Collections.Generic.List[string]]::new()

foreach ($file in $files) {
    $tokens = $null
    $parseErrors = $null
    $null = [Management.Automation.Language.Parser]::ParseFile(
        $file.FullName, [ref]$tokens, [ref]$parseErrors)
    foreach ($parseError in $parseErrors) {
        $failures.Add(('{0}:{1}: {2}' -f
            $file.FullName, $parseError.Extent.StartLineNumber, $parseError.Message))
    }
}

if ($failures.Count) {
    throw ('Capture PowerShell source does not parse:' + [Environment]::NewLine +
        ($failures -join [Environment]::NewLine))
}

Write-Output "PASS: all $($files.Count) production capture PowerShell files parse."
