$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path @((Join-Path $PSScriptRoot '../ClosedWorkbookFormula.cs'),
    (Join-Path $PSScriptRoot '../ClosedWorksheetFormulas.cs'),
    (Join-Path $PSScriptRoot '../MarkedFinalCopies.cs')) -ReferencedAssemblies @(
        'System.Xml', 'System.Core', 'System.IO.Compression', 'System.IO.Compression.FileSystem')

function Get-Sha([string]$path) {
    $stream = [IO.File]::OpenRead($path)
    $hash = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($hash.ComputeHash($stream)) }
    finally { $stream.Dispose(); $hash.Dispose() }
}
function Get-PayloadHashes([string]$path) {
    $archive = [IO.Compression.ZipFile]::OpenRead($path)
    $result = @{}
    try {
        foreach ($entry in $archive.Entries) {
            $stream = $entry.Open()
            $hash = [Security.Cryptography.SHA256]::Create()
            try { $result[$entry.FullName] = [BitConverter]::ToString($hash.ComputeHash($stream)) }
            finally { $stream.Dispose(); $hash.Dispose() }
        }
    } finally { $archive.Dispose() }
    return $result
}
function New-Fixture([string]$path, [string]$body, [string]$names = '', [hashtable]$extra = @{}, [string]$workbookSuffix = '') {
    $parts = @{
        '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/docProps/custom.xml" ContentType="application/vnd.openxmlformats-officedocument.custom-properties+xml"/></Types>'
        '_rels/.rels' = '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="book" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/><Relationship Id="props" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties" Target="docProps/custom.xml"/></Relationships>'
        'xl/workbook.xml' = '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="sheet"/></sheets><definedNames>' + $names + '</definedNames>' + $workbookSuffix + '</workbook>'
        'xl/_rels/workbook.xml.rels' = '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="sheet" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>'
        'xl/worksheets/sheet1.xml' = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1">' + $body + '</row></sheetData></worksheet>'
        'docProps/custom.xml' = '<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="2" name="_MarkAsFinal"><vt:bool>true</vt:bool></property></Properties>'
    }
    foreach ($key in $extra.Keys) { $parts[$key] = $extra[$key] }
    $archive = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($key in $parts.Keys) {
            $stream = $archive.CreateEntry($key).Open()
            try {
                $bytes = [Text.Encoding]::UTF8.GetBytes([string]$parts[$key])
                $stream.Write($bytes, 0, $bytes.Length)
            } finally { $stream.Dispose() }
        }
    } finally { $archive.Dispose() }
}

$temporary = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = [IO.Path]::GetFullPath((Join-Path $temporary ('marked-final-tests-' + [Guid]::NewGuid().ToString('N'))))
[void][IO.Directory]::CreateDirectory($root)
$cell = '<c r="A1"><f>SUM(B1:C1)</f><v>2</v></c>'
$counter = 0
try {
    $path = Join-Path $root 'eligible.xlsx'
    New-Fixture $path $cell '<definedName name="_xlnm.Print_Area" localSheetId="0">Sheet1!$A$1:$C$2</definedName>'
    $before = Get-Sha $path
    $inspected = [MarkedFinalCopies]::Inspect($path)
    if ($inspected.Status -ne 'qualified_private_final' -or (Get-Sha $path) -ne $before) { throw 'Read-only inspection changed the package or failed' }
    $payloads = Get-PayloadHashes $path
    $prepared = [MarkedFinalCopies]::Prepare($path)
    if ($prepared.Status -ne 'cleared_private_final' -or $prepared.CellFormulas -ne 1 -or
        $prepared.SourceSha256 -ne $before.Replace('-', '').ToLowerInvariant()) { throw 'Preparation evidence incomplete' }
    $afterPayloads = Get-PayloadHashes $path
    $changed = @($payloads.Keys | Where-Object { $payloads[$_] -ne $afterPayloads[$_] })
    if ($changed.Count -ne 1 -or $changed[0] -ne 'docProps/custom.xml') { throw 'Preparation changed a non-property payload' }
    if ($prepared.PreparedSha256 -ne (Get-Sha $path).Replace('-', '').ToLowerInvariant()) { throw 'Prepared identity incorrect' }
    $before = Get-Sha $path
    if (([MarkedFinalCopies]::Prepare($path)).Status -ne 'not_applicable' -or (Get-Sha $path) -ne $before) { throw 'Preparation is not idempotent' }

    $cases = @(
        @{ body='<c r="A1"><f>CELL("filename")</f></c>' },
        @{ body='<c r="A1"><f>MyUdf()</f></c>' },
        @{ body='<c r="A1"><f t="shared" si="0"/></c>' },
        @{ names='<definedName name="Custom">SUM(A1)</definedName>' },
        @{ names='<definedName name="_xlnm.Print_Area" localSheetId="0">INDIRECT("A1")</definedName>' },
        @{ names='<definedName name="_xlnm.Print_Area" localSheetId="0" function="1">Sheet1!A1</definedName>' },
        @{ names='<definedName xmlns="urn:unknown" name="Custom">MyUdf()</definedName>' },
        @{ suffix='<workbookProtection lockStructure="1"/>' },
        @{ suffix='<fileSharing reservationPassword="FFFF"/>' },
        @{ suffix='<extLst><ext uri="unknown"><unknown xmlns="urn:unknown"/></ext></extLst>' },
        @{ extra=@{'xl/vbaProject.bin'='opaque'} },
        @{ extra=@{'customXml/item1.xml'='<unknown/>'} },
        @{ extra=@{'_xmlsignatures/sig1.xml'='<unknown/>'} },
        @{ extra=@{'xl/externalLinks/externalLink1.xml'='<unknown/>'} },
        @{ extra=@{'xl/_rels/workbook.xml.rels'='<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="sheet" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="https://example.com/data.xlsx" TargetMode="External"/></Relationships>'} },
        @{ extra=@{'xl/_rels/workbook.xml.rels'='<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="other" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>'} },
        @{ extra=@{'xl/worksheets/_rels/sheet1.xml.rels'='<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="link" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="file:///C:/other.xlsx" TargetMode="External"/></Relationships>'} },
        @{ extra=@{'docProps/custom.xml'='<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="2" name="_MarkAsFinal"><vt:bool>true</vt:bool></property><property pid="3" name="Binding"><vt:lpwstr>opaque</vt:lpwstr></property></Properties>'} }
    )
    foreach ($case in $cases) {
        $counter++
        $path = Join-Path $root ("rejected-$counter.xlsx")
        $body = if ($case.ContainsKey('body')) { $case.body } else { $cell }
        $names = if ($case.ContainsKey('names')) { $case.names } else { '' }
        $suffix = if ($case.ContainsKey('suffix')) { $case.suffix } else { '' }
        $extra = if ($case.ContainsKey('extra')) { $case.extra } else { @{} }
        New-Fixture $path $body $names $extra $suffix
        $before = Get-Sha $path
        $result = [MarkedFinalCopies]::Prepare($path)
        if ($result.Status -ne 'rejected' -or (Get-Sha $path) -ne $before) { throw "Unsafe preparation accepted case $counter`: $($result.Status) $($result.Reason)" }
    }
    $path = Join-Path $root 'passive-hyperlink.xlsx'
    New-Fixture $path $cell '' @{
        'xl/worksheets/_rels/sheet1.xml.rels' = '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="link" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://doi.org/10.1021/example" TargetMode="External"/></Relationships>'
    }
    if (([MarkedFinalCopies]::Prepare($path)).Status -ne 'cleared_private_final') { throw 'Passive HTTPS hyperlink treated as a calculation link' }
    Write-Output "Marked-final private-copy tests passed: read-only inspection, exact payload preservation, idempotency, passive hyperlink and $counter rejections."
} finally {
    if (-not $root.StartsWith($temporary, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($root) -notlike 'marked-final-tests-*') { throw 'Unsafe fixture cleanup path' }
    Remove-Item -LiteralPath $root -Recurse -Force
}
