$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../CaptureWorkbook.cs') `
    -ReferencedAssemblies @('System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml')
Import-Module (Join-Path $PSScriptRoot '../TargetedPerformanceCache.psm1') -Force -DisableNameChecking

function Assert-Equal($actual, $expected, [string]$message) {
    if ($actual -cne $expected) { throw "$message`: expected '$expected', got '$actual'" }
}

function New-Fixture([string]$path, [string]$headerRelationship) {
    $parts = @{
        '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>'
        'xl/workbook.xml' = '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="sheet"/></sheets></workbook>'
        'xl/_rels/workbook.xml.rels' = '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="sheet" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>' + $headerRelationship + '</Relationships>'
        'xl/worksheets/sheet1.xml' = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><f>1+2</f><v>3</v></c></row></sheetData></worksheet>'
        'xl/revisions/revisionHeaders.xml' = '<headers xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"/>'
        'xl/revisions/userNames.xml' = '<users>retained diagnostic payload</users>'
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

$root = Join-Path ([IO.Path]::GetTempPath()) ('legacy-sharing-test-' + [Guid]::NewGuid().ToString('N'))
if (Test-Path -LiteralPath $root) { throw 'Fixture directory already exists.' }
[void][IO.Directory]::CreateDirectory($root)
$header = '<Relationship Id="history" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/revisionHeaders" Target="revisions/revisionHeaders.xml"/>'
try {
    $path = Join-Path $root 'shared.xlsx'
    New-Fixture $path $header
    Assert-Equal ([CaptureWorkbook]::HasLegacySharedHeaderLink($path)) $true 'Detect legacy header'
    $revision = Read-Part $path 'xl/revisions/revisionHeaders.xml'
    $users = Read-Part $path 'xl/revisions/userNames.xml'
    [xml]$before = Read-Part $path 'xl/worksheets/sheet1.xml'
    [CaptureWorkbook]::HideErrorIndicators($path)
    Assert-Equal ([CaptureWorkbook]::HasLegacySharedHeaderLink($path)) $true 'Error-indicator preparation preserves sharing'
    [CaptureWorkbook]::PrepareCapture($path, 1, $true, $true)
    Assert-Equal ([CaptureWorkbook]::HasLegacySharedHeaderLink($path)) $false 'Capture copy unlinks header'
    [xml]$after = Read-Part $path 'xl/worksheets/sheet1.xml'
    Assert-Equal $after.DocumentElement.sheetData.OuterXml $before.DocumentElement.sheetData.OuterXml 'Formula and cached value preserved'
    Assert-Equal (Read-Part $path 'xl/revisions/revisionHeaders.xml') $revision 'Revision payload retained'
    Assert-Equal (Read-Part $path 'xl/revisions/userNames.xml') $users 'User payload retained'
    [xml]$relationships = Read-Part $path 'xl/_rels/workbook.xml.rels'
    Assert-Equal $relationships.DocumentElement.ChildNodes.Count 1 'Worksheet relationship retained'
    Assert-Equal $relationships.DocumentElement.FirstChild.GetAttribute('Id') 'sheet' 'Worksheet identity retained'
    $preparedRelationships = Read-Part $path 'xl/_rels/workbook.xml.rels'
    [CaptureWorkbook]::PrepareCapture($path, 1, $true, $true)
    Assert-Equal (Read-Part $path 'xl/_rels/workbook.xml.rels') $preparedRelationships 'Header unlinking is idempotent'

    foreach ($case in @('external', 'missing', 'duplicate')) {
        $invalid = switch ($case) {
            'external' { $header.Replace('Target="revisions/revisionHeaders.xml"', 'Target="https://example.invalid/header.xml" TargetMode="External"') }
            'missing' { $header.Replace('revisions/revisionHeaders.xml', 'revisions/missing.xml') }
            'duplicate' { $header + $header.Replace('Id="history"', 'Id="history2"') }
        }
        $bad = Join-Path $root ($case + '.xlsx')
        New-Fixture $bad $invalid
        $hash = (Get-FileHash -LiteralPath $bad -Algorithm SHA256).Hash
        $rejected = $false
        try { [CaptureWorkbook]::PrepareCapture($bad, 1, $true, $true) } catch { $rejected = $true }
        Assert-Equal $rejected $true 'Invalid header must fail explicitly'
        Assert-Equal (Get-FileHash -LiteralPath $bad -Algorithm SHA256).Hash $hash 'Rejected preparation leaves source intact'
    }

    $plain = Join-Path $root 'plain.xlsx'
    New-Fixture $plain ''
    $plainRelationships = Read-Part $plain 'xl/_rels/workbook.xml.rels'
    [CaptureWorkbook]::PrepareCapture($plain, 1, $true, $true)
    Assert-Equal (Read-Part $plain 'xl/_rels/workbook.xml.rels') $plainRelationships 'Unshared relationship bytes unchanged'

    foreach ($flag in @($true, $false)) {
        $metrics = [pscustomobject]@{clients=[pscustomobject]@{one=[pscustomobject]@{legacy_shared_revision_headers_unlinked=$flag}}}
        $sample = Get-TargetedWorkbookMeasurements -Session $root -ExistingMetrics $metrics
        Assert-Equal $sample.legacy_shared_revision_headers_unlinked $flag 'Measured preparation provenance retained'
    }
    $metrics = [pscustomobject]@{clients=[pscustomobject]@{one=[pscustomobject]@{}}}
    $sample = Get-TargetedWorkbookMeasurements -Session $root -ExistingMetrics $metrics
    Assert-Equal $sample.ContainsKey('legacy_shared_revision_headers_unlinked') $false 'Old metrics do not invent provenance'
    'Legacy shared-workbook preparation tests passed.'
} finally {
    # This exact newly allocated fixture directory contains only this test's files.
    $resolvedRoot = [IO.Path]::GetFullPath($root)
    $expectedParent = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ([IO.Path]::GetDirectoryName($resolvedRoot) -ne $expectedParent -or
        [IO.Path]::GetFileName($resolvedRoot) -notmatch '^legacy-sharing-test-[0-9a-f]{32}$' -or
        ((Get-Item -LiteralPath $resolvedRoot).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Refusing cleanup outside the allocated fixture directory.'
    }
    Remove-Item -LiteralPath $root -Recurse -Force
}
