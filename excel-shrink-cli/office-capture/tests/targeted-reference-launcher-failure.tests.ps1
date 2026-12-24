$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('reference-launcher-test-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$binary = Join-Path $root 'reference-failure.exe'
$source = @'
using System;
using System.IO;
public static class ReferenceFailureFixture
{
    public static int Main(string[] args)
    {
        int outputIndex = Array.IndexOf(args, "--output");
        int planIndex = Array.IndexOf(args, "--plan");
        if (outputIndex < 0 || planIndex < 0) return 20;
        string output = args[outputIndex + 1];
        Directory.CreateDirectory(output);
        File.WriteAllText(Path.Combine(output, "reference.json"),
            "{\"status\":\"failed\",\"error\":\"fixture measure_batch InvalidArgument\"}");
        return 9;
    }
}
'@
Add-Type -TypeDefinition $source -OutputAssembly $binary -OutputType ConsoleApplication
$plan = Join-Path $root 'plan.json'
[IO.File]::WriteAllText($plan, '[]')
$output = Join-Path $root 'comparison'
$launcher = Join-Path $PSScriptRoot '../run-targeted-comparison.ps1'
$failed = $false
try {
    & $launcher -Binary $binary -Original 'unused-original.xlsx' -Default 'unused-default.xlsx' `
        -Output $output -ObservatoryGroup (Join-Path $root 'observatory') -ReferencePlan $plan
} catch {
    $failed = $true
}
if (-not $failed) { throw 'Nonzero reference comparison unexpectedly succeeded.' }
$reference = Join-Path $output 'reference.json'
$failure = Get-Content -LiteralPath (Join-Path $output 'failure.json') -Raw | ConvertFrom-Json
if ($failure.kind -ne 'reference_comparison_failed' -or
    $failure.error -cne 'fixture measure_batch InvalidArgument' -or
    -not $failure.stop_queue -or $failure.exit_code -ne 9 -or
    $failure.reference_receipt_sha256 -cne (Get-FileHash -LiteralPath $reference -Algorithm SHA256).Hash.ToLowerInvariant()) {
    throw 'Launcher did not preserve the actual failed reference receipt.'
}
Write-Output 'PASS: private-desktop launcher preserves failed reference receipt through owned cleanup; no Excel or WebView launched.'
Write-Output "Fixtures: $root"
