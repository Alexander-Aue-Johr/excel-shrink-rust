$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../CaptureWorkbook.cs') `
    -ReferencedAssemblies @('System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml')
Import-Module (Join-Path $PSScriptRoot '../TargetedPerformanceCache.psm1') -Force -DisableNameChecking

function Assert-Equal($actual, $expected, [string]$message) {
    if ($actual -cne $expected) { throw "$message`: expected '$expected', got '$actual'" }
}

function Get-TestSha256([string]$path) {
    $stream = [IO.File]::OpenRead($path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($stream)) }
    finally { $sha.Dispose(); $stream.Dispose() }
}

function New-Fixture([string]$path, [string]$cell, [string]$padding = '') {
    $parts = @{
        '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>'
        'xl/worksheets/sheet1.xml' = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="4">' + $cell + '</row></sheetData>' + $padding + '</worksheet>'
        'xl/calcChain.xml' = '<calcChain xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><c r="J4" i="1"/></calcChain>'
        'retained.bin' = 'unchanged payload'
    }
    $archive = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in $parts.Keys) {
            $stream = $archive.CreateEntry($name).Open()
            try {
                $bytes = [Text.Encoding]::UTF8.GetBytes($parts[$name])
                $stream.Write($bytes, 0, $bytes.Length)
            } finally { $stream.Dispose() }
        }
    } finally { $archive.Dispose() }
}

function Read-Part([string]$path, [string]$part) {
    $archive = [IO.Compression.ZipFile]::OpenRead($path)
    try {
        $reader = New-Object IO.StreamReader($archive.GetEntry($part).Open())
        try { return $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $archive.Dispose() }
}

$root = Join-Path ([IO.Path]::GetTempPath()) ('xll-hints-test-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$cell = '<c r="J4" s="2" t="e"><f ca="1">_xll.CODPREM($B$4,$C$4,$D$4,$D$4,$E$4,$F$4,$H$4)</f><v>#NAME?</v></c>'
try {
    $path = Join-Path $root 'eligible.xlsx'
    New-Fixture $path $cell
    $chain = Read-Part $path 'xl/calcChain.xml'
    [xml]$expected = Read-Part $path 'xl/worksheets/sheet1.xml'
    $expected.DocumentElement.sheetData.row.c.f.RemoveAttribute('ca')
    $result = [CaptureWorkbook]::PrepareKnownXllErrorHints($path)
    Assert-Equal $result.ClearedHints 1 'One known hint removed'
    Assert-Equal $result.InspectedWorksheets 1 'Worksheet inspected'
    Assert-Equal $result.BudgetSkippedWorksheets 0 'No budget skip'
    [xml]$after = Read-Part $path 'xl/worksheets/sheet1.xml'
    Assert-Equal $after.DocumentElement.OuterXml $expected.DocumentElement.OuterXml 'Only formula hint changed'
    Assert-Equal (Read-Part $path 'xl/calcChain.xml') $chain 'Calculation chain retained'
    Assert-Equal (Read-Part $path 'retained.bin') 'unchanged payload' 'Other payload retained'
    $hash = Get-TestSha256 $path
    Assert-Equal ([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints 0 'Idempotent preparation'
    Assert-Equal (Get-TestSha256 $path) $hash 'No-op keeps package bytes'

    $path = Join-Path $root 'cod.xlsx'
    New-Fixture $path ($cell.Replace('CODPREM', 'COD').Replace('$H$4)', '$G$4,$H$4,K$2)'))
    Assert-Equal ([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints 1 'Nine-argument COD hint removed'

    $path = Join-Path $root 'collision.xlsx'
    New-Fixture $path $cell
    $hash = Get-TestSha256 $path
    [IO.File]::WriteAllText(($path + '.xll-prepared'), 'existing preparation marker')
    $failed = $false
    try { [void][CaptureWorkbook]::PrepareKnownXllErrorHints($path) }
    catch { $failed = $true }
    Assert-Equal $failed $true 'Existing pending file prevents replacement'
    Assert-Equal (Get-TestSha256 $path) $hash 'Collision preserves source package'
    Assert-Equal ([IO.File]::ReadAllText(($path + '.xll-prepared'))) 'existing preparation marker' 'Collision does not delete another pending file'

    $rejected = @(
        $cell.Replace('t="e"', 't="n"').Replace('#NAME?', '777'),
        $cell.Replace('#NAME?', '#VALUE!'),
        $cell.Replace('ca="1"', 'ca="0"'),
        $cell.Replace('ca="1"', 'ca="1" t="shared" si="0"'),
        $cell.Replace('ca="1"', 'ca="1" t="array" ref="J4:J5"'),
        $cell.Replace('CODPREM', 'OTHER'),
        $cell.Replace('CODPREM', 'COD'),
        $cell.Replace('$H$4)', '$G$4,$H$4,K$2)'),
        $cell.Replace('$B$4', 'Other!$B$4'),
        $cell.Replace('$B$4', '$B$4+1'),
        $cell.Replace('$B$4', 'XFE4'),
        $cell.Replace('$B$4', 'B1048577'),
        $cell.Replace('$B$4', 'B0'),
        $cell.Replace(' s="2"', ' s="2" cm="1"'),
        $cell.Replace('</c>', '<extLst/></c>'),
        $cell.Replace('ca="1"', 'xmlns:q="urn:unknown" q:ca="1"'),
        $cell.Replace('</f>', '</f><f ca="1">1</f>')
    )
    $index = 0
    foreach ($candidate in $rejected) {
        $path = Join-Path $root ("rejected-$index.xlsx")
        New-Fixture $path $candidate
        $hash = Get-TestSha256 $path
        Assert-Equal ([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints 0 "Rejected case $index"
        Assert-Equal (Get-TestSha256 $path) $hash "Rejected package $index unchanged"
        $index++
    }

    $path = Join-Path $root 'oversized.xlsx'
    New-Fixture $path $cell ('<!--' + ('x' * (1024 * 1024)) + '-->')
    $hash = Get-TestSha256 $path
    $result = [CaptureWorkbook]::PrepareKnownXllErrorHints($path)
    Assert-Equal $result.ClearedHints 0 'Oversized part not inspected'
    Assert-Equal $result.BudgetSkippedWorksheets 1 'Budget skip reported'
    Assert-Equal (Get-TestSha256 $path) $hash 'Oversized package unchanged'

    $evidence = [pscustomobject]@{
        version = 1
        policy = 'known-xll-error-ca-v1'
        cleared_hints = 1965
        inspected_worksheets = 3
        budget_skipped_worksheets = 0
    }
    $metrics = [pscustomobject]@{clients=[pscustomobject]@{one=[pscustomobject]@{xll_error_hint_preparation=$evidence}}}
    $sample = Get-TargetedWorkbookMeasurements -Session $root -ExistingMetrics $metrics
    Assert-Equal $sample.xll_error_hint_preparation.cleared_hints 1965 'Preparation evidence reaches measurements'
    $metrics = [pscustomobject]@{clients=[pscustomobject]@{one=[pscustomobject]@{}}}
    $sample = Get-TargetedWorkbookMeasurements -Session $root -ExistingMetrics $metrics
    Assert-Equal $sample.ContainsKey('xll_error_hint_preparation') $false 'Old metrics do not invent XLL evidence'
    'XLL recalculation-hint package tests passed (no native Excel claim).'
} finally {
    $resolvedRoot = [IO.Path]::GetFullPath($root)
    $expectedParent = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ([IO.Path]::GetDirectoryName($resolvedRoot) -ne $expectedParent -or
        [IO.Path]::GetFileName($resolvedRoot) -notmatch '^xll-hints-test-[0-9a-f]{32}$' -or
        ((Get-Item -LiteralPath $resolvedRoot).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Refusing cleanup outside the allocated fixture directory.'
    }
    Remove-Item -LiteralPath $resolvedRoot -Recurse -Force
}
