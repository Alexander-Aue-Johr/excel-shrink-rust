$ErrorActionPreference = 'Stop'
$source = Join-Path $PSScriptRoot 'watch-opening.ps1'
$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($source, [ref]$tokens, [ref]$errors)
if ($errors.Count -ne 0) { throw 'Opening monitor has PowerShell parse errors.' }
$function = $ast.Find({
    param($node)
    $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
        $node.Name -eq 'Read-WorkerJson'
}, $true)
if ($null -eq $function) { throw 'Read-WorkerJson was not found.' }
Invoke-Expression $function.Extent.Text
$root = Join-Path ([IO.Path]::GetTempPath()) ('opening-json-test-' + [guid]::NewGuid())
[IO.Directory]::CreateDirectory($root) | Out-Null
$path = Join-Path $root 'active.json'
[IO.File]::WriteAllText($path, '{"sequence":0}')
if ((Read-WorkerJson $path).sequence -ne 0) { throw 'Valid JSON could not be read.' }
if ($null -ne (Read-WorkerJson (Join-Path $root 'missing.json'))) { throw 'Missing status must be absent.' }
$clock = [Diagnostics.Stopwatch]::StartNew()
$denied = $false
try { Read-WorkerJson $root | Out-Null }
catch [UnauthorizedAccessException] { $denied = $true }
if (-not $denied -or $clock.Elapsed.TotalSeconds -gt 5) { throw 'Persistent access error was hidden or unbounded.' }
$writer = [PowerShell]::Create()
$writer.AddScript({
    param($path)
    $ErrorActionPreference = 'Stop'
    $retries = 0
    for ($sequence = 1; $sequence -le 2000; $sequence++) {
        $pending = $path + '.pending'
        [IO.File]::WriteAllText($pending, ('{"sequence":' + $sequence + '}'))
        $published = $false
        for ($attempt = 0; $attempt -lt 100 -and -not $published; $attempt++) {
            try {
                [IO.File]::Replace($pending, $path, ($path + '.backup'))
                $published = $true
            } catch [IO.IOException] {
                $lastError = $_.Exception.Message
                $retries++
                Start-Sleep -Milliseconds 1
            } catch [UnauthorizedAccessException] {
                $lastError = $_.Exception.Message
                $retries++
                Start-Sleep -Milliseconds 1
            }
        }
        if (-not $published) { throw ('Atomic test writer could not publish: ' + $lastError) }
    }
    return $retries
}).AddArgument($path) | Out-Null
$operation = $writer.BeginInvoke()
$reads = 0
$clock.Restart()
try {
    do {
        $value = Read-WorkerJson $path
        if ($null -ne $value) {
            if ($null -eq $value.sequence -or $value.sequence -lt 0 -or $value.sequence -gt 2000) { throw 'Partial or invalid status observed.' }
            $reads++
        }
        if ($clock.Elapsed.TotalSeconds -gt 30) { throw 'Concurrent read test timed out.' }
    } while (-not $operation.IsCompleted -or $reads -lt 250)
    try {
        $retries = $writer.EndInvoke($operation)
    } catch {
        Write-Output ($writer.Streams.Error | Out-String)
        throw
    }
    if ($writer.HadErrors) { throw ($writer.Streams.Error | Out-String) }
    if ((Read-WorkerJson $path).sequence -ne 2000) { throw 'Final published status is missing.' }
    [pscustomobject]@{
        atomic_replacements = 2000
        complete_json_reads = $reads
        writer_retries = @($retries)
        persistent_access_error_preserved = $denied
        result = 'passed'
    } | ConvertTo-Json -Depth 4
} finally {
    $writer.Dispose()
    # Leave this unique tiny JSON fixture directory available for inspection.
}
