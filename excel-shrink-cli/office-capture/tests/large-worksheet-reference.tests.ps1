$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSHOME 'Modules/Microsoft.PowerShell.Utility/Microsoft.PowerShell.Utility.psd1') -Force
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path @((Join-Path $PSScriptRoot '../UnusedPrintAliases.cs'), (Join-Path $PSScriptRoot '../EmbeddedWordCaptureScope.cs'), (Join-Path $PSScriptRoot '../DuplicateSheetIdCopies.cs')) -ReferencedAssemblies @('System.IO.Compression','System.IO.Compression.FileSystem','System.Xml')

function Identity([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $hash = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($hash.ComputeHash($stream)).Replace('-','').ToLowerInvariant() }
    finally { $hash.Dispose(); $stream.Dispose() }
}
function Read-Part([string]$Path, [string]$Part) {
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry($Part).Open())
        try { return $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
}
function Assert-Equal($Actual, $Expected, [string]$Message) {
    if ($Actual -cne $Expected) { throw "${Message}: expected $Expected, got $Actual" }
}
function New-Fixture([string]$Path, [bool]$Chain = $true, [hashtable]$Extra = @{}, [string]$SecondId = '7') {
    $chainOverride = if ($Chain) { '<Override PartName="/xl/calcChain.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml"/>' } else { '' }
    $chainRelationship = if ($Chain) { '<Relationship Id="chain" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/calcChain" Target="calcChain.xml"/>' } else { '' }
    $parts = @{
        '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/>' + $chainOverride + '</Types>'
        'xl/workbook.xml' = '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="7" r:id="r1"/><sheet name="Two" sheetId="' + $SecondId + '" r:id="r2"/></sheets><definedNames><definedName name="Local" localSheetId="0">One!$A$1</definedName></definedNames></workbook>'
        'xl/_rels/workbook.xml.rels' = '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="r2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/>' + $chainRelationship + '</Relationships>'
        'xl/worksheets/sheet1.xml' = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><f>1+2</f><v>999999</v></c></row></sheetData></worksheet>'
        'xl/worksheets/sheet2.xml' = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>'
    }
    if ($Chain) { $parts['xl/calcChain.xml'] = '<calcChain xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><c r="A1" i="7"/></calcChain>' }
    foreach ($key in $Extra.Keys) { $parts[$key] = $Extra[$key] }
    $zip = [IO.Compression.ZipFile]::Open($Path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($key in $parts.Keys) {
            $stream = $zip.CreateEntry($key).Open()
            try {
                $bytes = [Text.Encoding]::UTF8.GetBytes([string]$parts[$key])
                $stream.Write($bytes, 0, $bytes.Length)
            } finally { $stream.Dispose() }
        }
    } finally { $zip.Dispose() }
}

$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $tempRoot ('streaming-fixtures-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$main = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
$padding = ' ' * (9 * 1024 * 1024)
$valid = '<worksheet xmlns="' + $main + '"><!--' + $padding + '--><sheetData/></worksheet>'
$path = Join-Path $root 'valid-large.xlsx'
New-Fixture $path $true @{'xl/worksheets/sheet1.xml'=$valid}
$result = [DuplicateSheetIdCopies]::Prepare($path)
Assert-Equal $result.Status 'normalized_private_sheet_ids' 'Known large worksheet streamed'
Assert-Equal (Read-Part $path 'xl/worksheets/sheet1.xml') $valid 'Large payload preserved verbatim'
$identity = Identity $path
Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'not_applicable' 'Large preparation idempotent'
Assert-Equal (Identity $path) $identity 'No-op archive unchanged'
# Cross the former aggregate limit without materializing worksheet XML as a DOM.
foreach ($megabytes in @(33, 76)) {
    $largeXml = '<worksheet xmlns="' + $main + '"><!--' + (' ' * ($megabytes * 1024 * 1024)) + '--><sheetData/></worksheet>'
    $largePath = Join-Path $root ('valid-' + $megabytes + '.xlsx')
    New-Fixture $largePath $true @{'xl/worksheets/sheet1.xml'=$largeXml}
    $largeResult = [DuplicateSheetIdCopies]::Prepare($largePath)
    Assert-Equal $largeResult.Status 'normalized_private_sheet_ids' 'Large aggregate inspection completed'
    Assert-Equal ($largeResult.InspectedXmlBytes -gt (32 * 1024 * 1024)) $true 'Explicit large-inspection count'
    Assert-Equal (Read-Part $largePath 'xl/worksheets/sheet1.xml') $largeXml 'Large XML preserved'
}
# DOM parts still reject above 8 MiB, even with the larger streamed budget.
$domPath = Join-Path $root 'oversize-dom.xlsx'
New-Fixture $domPath $true @{'xl/sharedStrings.xml'=('<sst xmlns="' + $main + '"><!--' + $padding + '--></sst>')}
$domHash = Identity $domPath
Assert-Equal ([DuplicateSheetIdCopies]::Prepare($domPath)).Status 'rejected' 'DOM budget unchanged'
Assert-Equal (Identity $domPath) $domHash 'DOM rejection preserves source'
$invalid = @(
    $valid.Replace('<sheetData/>','<sheetData sheetId="7"/>'),
    $valid.Replace('<sheetData/>','<sheetData><sheetId/></sheetData>'),
    $valid.Replace('<sheetData/>','<x:element xmlns:x="urn:unknown"/>'),
    $valid.Replace('<sheetData/>','<sheetData xmlns:x="urn:unknown" x:pointer="7"/>'),
    $valid.Replace('<sheetData/>','<x:relSizeAnchor xmlns:x="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing"/>'),
    $valid.Replace('<sheetData/>','<x:pivotTableDefinition16 xmlns:x="http://schemas.microsoft.com/office/spreadsheetml/2016/pivotdefaultlayout"/>'),
    $valid.Replace('<worksheet','<wrong').Replace('</worksheet>','</wrong>'),
    ($valid + '<worksheet/>'),
    ('<!DOCTYPE worksheet [<!ENTITY x "unexpected">]>' + $valid),
    $valid.Replace('</worksheet>','<broken></worksheet>'),
    $valid.Replace('<sheetData/>','<sheetData xmlns:x="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing" x:pointer="7"/>'),
    $valid.Replace('<sheetData/>','<sheetData xmlns:x="http://schemas.microsoft.com/office/spreadsheetml/2016/pivotdefaultlayout" x:pointer="7"/>'),
    ('<worksheet xmlns="' + $main + '"><!--' + (' ' * (129 * 1024 * 1024)) + '--><sheetData/></worksheet>')
)
$index = 0
foreach ($xml in $invalid) {
    $path = Join-Path $root ('invalid-' + $index + '.xlsx')
    New-Fixture $path $true @{'xl/worksheets/sheet1.xml'=$xml}
    $identity = Identity $path
    Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Invalid large worksheet rejected'
    Assert-Equal (Identity $path) $identity 'Rejected archive unchanged'
    $index++
}
[IO.File]::WriteAllText((Join-Path $root 'result.json'), ('{"positive_large":1,"negative_large":' + $index + ',"aggregate_budget_bytes":134217728,"native_claim":false}'))
Write-Output "Streaming fixtures passed: 1 preservation/idempotence control, $index rejections."

$resolved = [IO.Path]::GetFullPath($root)
if (-not $resolved.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe fixture cleanup path.' }
[IO.Directory]::Delete($resolved, $true)
