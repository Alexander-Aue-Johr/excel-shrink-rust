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
$root = Join-Path $tempRoot ('local-dropdown-fixtures-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$drop = '<formControlPr xmlns="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" objectType="Drop" dropLines="6" dropStyle="combo" dx="22" fmlaLink="$B$83" fmlaRange="$A$84:$A$89" sel="1" val="0"/>'
$part = 'xl/ctrlProps/ctrlProp1.xml'
$positive = @(
    $drop,
    $drop.Replace('sel="1"', 'sel="0"'),
    $drop.Replace('dropLines="6"', 'dropLines="30000"'),
    $drop.Replace('$B$83', '$XFD$1048576').Replace('$A$84:$A$89', '$XFD$1048576:$XFD$1048576'),
    '<formControlPr xmlns="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" objectType="Button" lockText="1"/>'
)
$index = 0
foreach ($xml in $positive) {
    $path = Join-Path $root ('positive-' + $index + '.xlsx')
    New-Fixture $path $true @{$part=$xml}
    $result = [DuplicateSheetIdCopies]::Prepare($path)
    Assert-Equal $result.Status 'normalized_private_sheet_ids' 'Known control is ID-independent'
    Assert-Equal (Read-Part $path $part) $xml 'Control payload preserved verbatim'
    $identity = Identity $path
    Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'not_applicable' 'Preparation idempotent'
    Assert-Equal (Identity $path) $identity 'No-op preserves archive'
    $index++
}
$invalid = @(
    $drop.Replace('objectType="Drop"','objectType="List"'),
    $drop.Replace('dropStyle="combo"','dropStyle="simple"'),
    $drop.Replace('dropLines="6"','dropLines="30001"'),
    $drop.Replace('dropLines="6"','dropLines="-1"'),
    $drop.Replace('dx="22"','dx="4294967296"'),
    $drop.Replace('sel="1"','sel="7"'),
    $drop.Replace('val="0"','val="7"'),
    $drop.Replace('sel="1"','sel="-1"'),
    $drop.Replace('dx="22"','dx="+22"'),
    $drop.Replace('dx="22"','dx=" 22"'),
    $drop.Replace('$B$83','B83'),
    $drop.Replace('$B$83','$b$83'),
    $drop.Replace('$B$83','$B$0'),
    $drop.Replace('$B$83','$B$1048577'),
    $drop.Replace('$B$83','$XFE$1'),
    $drop.Replace('$B$83','Sheet1!$B$83'),
    $drop.Replace('$B$83','[1]Sheet1!$B$83'),
    $drop.Replace('$B$83','INDIRECT(&quot;B83&quot;)'),
    $drop.Replace('$B$83','DefinedName'),
    $drop.Replace('$B$83','$B$83:$B$84'),
    $drop.Replace('$A$84:$A$89','$A$89:$A$84'),
    $drop.Replace('$A$84:$A$89','$A$84:$B$89'),
    $drop.Replace('$A$84:$A$89','$A$84'),
    $drop.Replace('$A$84:$A$89','$A$84:$A$89:$A$90'),
    $drop.Replace(' val="0"',''),
    $drop.Replace(' fmlaLink="$B$83"',''),
    $drop.Replace(' objectType="Drop"',' objectType="Drop" sheetId="7"'),
    $drop.Replace(' objectType="Drop"',' objectType="Drop" fmlaGroup="$B$83"'),
    $drop.Replace('/>','><itemLst/></formControlPr>'),
    $drop.Replace('/>','><extLst/></formControlPr>'),
    $drop.Replace('/>','>unresolved</formControlPr>'),
    $drop.Replace('objectType="Drop"','objectType="Drop" xmlns:x="urn:unknown" x:sheetId="7"'),
    $drop.Replace('http://schemas.microsoft.com/office/spreadsheetml/2009/9/main','urn:unknown'),
    ('<!DOCTYPE formControlPr [<!ENTITY x "unexpected">]>' + $drop)
)
$negativeCount = 0
foreach ($xml in $invalid) {
    $path = Join-Path $root ('negative-' + $negativeCount + '.xlsx')
    New-Fixture $path $true @{$part=$xml}
    $identity = Identity $path
    Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Unclosed control rejected'
    Assert-Equal (Identity $path) $identity 'Rejected archive unchanged'
    $negativeCount++
}
$large = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><!--' + (' ' * (76 * 1024 * 1024)) + '--><sheetData/></worksheet>'
$largePath = Join-Path $root 'large-local-drop.xlsx'
New-Fixture $largePath $true @{$part=$drop; 'xl/worksheets/sheet1.xml'=$large}
$largeResult = [DuplicateSheetIdCopies]::Prepare($largePath)
Assert-Equal $largeResult.Status 'normalized_private_sheet_ids' 'Large worksheet and local dropdown compose'
Assert-Equal ($largeResult.InspectedXmlBytes -gt (32 * 1024 * 1024)) $true 'Explicit large inspection count'
Assert-Equal (Read-Part $largePath $part) $drop 'Large-case dropdown payload preserved'
Write-Output "Passed $index small preservation/idempotence controls, $negativeCount unchanged-source rejections and one large composition control."
$resolved = [IO.Path]::GetFullPath($root)
if (-not $resolved.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe fixture cleanup path.' }
[IO.Directory]::Delete($resolved, $true)
