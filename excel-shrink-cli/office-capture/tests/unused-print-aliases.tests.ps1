$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSHOME 'Modules/Microsoft.PowerShell.Utility/Microsoft.PowerShell.Utility.psd1') -Force
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../UnusedPrintAliases.cs') -ReferencedAssemblies @('System.IO.Compression','System.IO.Compression.FileSystem','System.Xml')
Import-Module (Join-Path $PSScriptRoot '../TargetedPerformanceCache.psm1') -Force -DisableNameChecking

function Assert-Equal($actual, $expected, [string]$message) {
    if ($actual -cne $expected) { throw "$message`: expected '$expected', got '$actual'" }
}
function Get-TestSha256([string]$path) {
    $stream = [IO.File]::OpenRead($path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant() }
    finally { $sha.Dispose(); $stream.Dispose() }
}
function Read-Part([string]$path, [string]$part) {
    $archive = [IO.Compression.ZipFile]::OpenRead($path)
    try {
        $reader = New-Object IO.StreamReader($archive.GetEntry($part).Open())
        try { return $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $archive.Dispose() }
}
function Get-PartSha256([string]$path, [string]$part) {
    $archive = [IO.Compression.ZipFile]::OpenRead($path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = $archive.GetEntry($part).Open()
        try { return [BitConverter]::ToString($sha.ComputeHash($stream)) }
        finally { $stream.Dispose() }
    } finally { $archive.Dispose(); $sha.Dispose() }
}
function New-Fixture([string]$path, [string]$names, [string]$body, [hashtable]$extra = @{}) {
    $parts = @{
        '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="bin" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.printerSettings"/></Types>'
        'xl/workbook.xml' = '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets><sheet name="Sheet1" sheetId="1"/><sheet name="Sheet2" sheetId="2"/></sheets><definedNames>' + $names + '</definedNames></workbook>'
        'xl/worksheets/sheet1.xml' = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1">' + $body + '</row></sheetData></worksheet>'
        'xl/styles.xml' = '<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"/>'
    }
    foreach ($key in $extra.Keys) { $parts[$key] = $extra[$key] }
    $archive = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($key in $parts.Keys) {
            $stream = $archive.CreateEntry($key).Open()
            try {
                $bytes = if ($parts[$key] -is [byte[]]) { $parts[$key] } else { [Text.Encoding]::UTF8.GetBytes([string]$parts[$key]) }
                $stream.Write($bytes,0,$bytes.Length)
            } finally { $stream.Dispose() }
        }
    } finally { $archive.Dispose() }
}

$root = Join-Path ([IO.Path]::GetTempPath()) ('unused-alias-test-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$names = '<definedName name="Print_Area" localSheetId="0">Sheet1!$A$1:$C$10</definedName><definedName name="_xlnm.Print_Area" localSheetId="0">Sheet1!$A$1:$D$20</definedName><definedName name="Print_Titles" localSheetId="0">Sheet1!$A:$C,Sheet1!$1:$5</definedName><definedName name="_xlnm.Print_Titles" localSheetId="0">Sheet1!$1:$8</definedName>'
$cell = '<c r="A1"><f>0.5*100</f><v>50</v></c>'
$rejected = 0
try {
    $path = Join-Path $root 'literal-na-name.xlsx'
    $errorNames = $names + '<definedName name="LegacyError">#N/A</definedName>'
    New-Fixture $path $errorNames $cell
    $worksheetBefore = Read-Part $path 'xl/worksheets/sheet1.xml'
    $result = [UnusedPrintAliases]::Prepare($path)
    Assert-Equal $result.Status 'renamed_unused_aliases' 'Literal #N/A cannot reference an alias'
    Assert-Equal $result.Renames.Count 2 'Both unused aliases remain eligible with an error-valued name'
    Assert-Equal (Read-Part $path 'xl/worksheets/sheet1.xml') $worksheetBefore 'Error-valued name preparation preserves cell payload'
    [xml]$errorWorkbook = Read-Part $path 'xl/workbook.xml'
    $errorName = @($errorWorkbook.workbook.definedNames.definedName | Where-Object name -eq 'LegacyError')
    Assert-Equal $errorName.Count 1 'Error-valued name is retained'
    Assert-Equal $errorName[0].InnerText '#N/A' 'Error-valued name expression is retained exactly'
    $errorIndex = 0
    foreach ($expression in @('#N/A+Print_Area', '#N/A+0', 'NA()', '[1]Sheet1!$A$1', '_x0023_N/A', '#n/a', ' #N/A', '#N/A ')) {
        $errorIndex++
        $path = Join-Path $root ('nonliteral-error-' + $errorIndex + '.xlsx')
        New-Fixture $path ($names + '<definedName name="LegacyError">' + $expression + '</definedName>') $cell
        $beforeHash = Get-TestSha256 $path
        Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Status 'rejected' 'Nonliteral or differently encoded error expression remains blocked'
        Assert-Equal (Get-TestSha256 $path) $beforeHash 'Rejected error expression preserves package bytes'
    }

    $path = Join-Path $root 'eligible.xlsx'
    $printer = New-Object byte[] 228
    $printer[68] = 220
    $printer[70] = 8
    New-Fixture $path $names $cell @{'xl/printerSettings/printerSettings1.bin'=$printer}
    $hash = Get-TestSha256 $path
    $worksheet = Read-Part $path 'xl/worksheets/sheet1.xml'
    $styles = Read-Part $path 'xl/styles.xml'
    $printerHash = Get-PartSha256 $path 'xl/printerSettings/printerSettings1.bin'
    [xml]$before = Read-Part $path 'xl/workbook.xml'
    $result = [UnusedPrintAliases]::Prepare($path)
    Assert-Equal $result.Status 'renamed_unused_aliases' 'Qualified package'
    Assert-Equal $result.Renames.Count 2 'Both reserved aliases renamed'
    Assert-Equal $result.SourceSha256 $hash 'Source hash binds exact private bytes'
    Assert-Equal $result.PreparedSha256 (Get-TestSha256 $path) 'Prepared hash binds exact output'
    Assert-Equal $result.ConstantFormulas 1 'Constant formula inspected'
    [xml]$after = Read-Part $path 'xl/workbook.xml'
    $beforeNodes = @($before.workbook.definedNames.definedName)
    $afterNodes = @($after.workbook.definedNames.definedName)
    for ($index=0; $index -lt $beforeNodes.Count; $index++) {
        Assert-Equal $afterNodes[$index].InnerText $beforeNodes[$index].InnerText 'Every expression retained'
        if ($beforeNodes[$index].name.StartsWith('_xlnm.')) {
            Assert-Equal $afterNodes[$index].OuterXml $beforeNodes[$index].OuterXml 'Builtin names retained exactly'
        }
    }
    Assert-Equal (Read-Part $path 'xl/worksheets/sheet1.xml') $worksheet 'Worksheet payload unchanged'
    Assert-Equal (Read-Part $path 'xl/styles.xml') $styles 'Style payload unchanged'
    Assert-Equal (Get-PartSha256 $path 'xl/printerSettings/printerSettings1.bin') $printerHash 'Driver bytes retained'
    $hash = Get-TestSha256 $path
    Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Status 'not_applicable' 'Preparation is idempotent'
    Assert-Equal (Get-TestSha256 $path) $hash 'No-op preserves ZIP bytes'

    $app = '<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><TitlesOfParts><vt:vector size="1" baseType="lpstr"><vt:lpstr>Sheet1!Print_Area</vt:lpstr></vt:vector></TitlesOfParts></Properties>'
    $safeNames = $names + '<definedName name="error">#REF!</definedName><definedName name="bad_range">Sheet1!#REF!</definedName><definedName name="text">&quot;unchanged&quot;</definedName>'
    $path = Join-Path $root 'static-metadata.xlsx'
    New-Fixture $path $safeNames $cell @{'docProps/app.xml'=$app}
    Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Renames.Count 2 'Closed static metadata does not bind aliases'
    Assert-Equal (Read-Part $path 'docProps/app.xml') $app 'Saved part-title inventory retained'
    $path = Join-Path $root 'whitespace-metadata.xlsx'
    New-Fixture $path $names $cell @{'docProps/app.xml'=$app.Replace('><', ">`n<")}
    Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Renames.Count 2 'Whitespace does not turn an inventory into a binding'
    $path = Join-Path $root 'quoted-sheet-name.xlsx'
    $quotedNames = $names.Replace('Sheet1!', "'O''Brien, East'!")
    $quotedWorkbook = '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets><sheet name="O&apos;Brien, East" sheetId="1"/><sheet name="Sheet2" sheetId="2"/></sheets><definedNames>' + $quotedNames + '</definedNames></workbook>'
    New-Fixture $path $quotedNames $cell @{'xl/workbook.xml'=$quotedWorkbook}
    Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Renames.Count 2 'Quoted comma/apostrophe sheet names resolve exactly'

    foreach ($formula in @('87743+18558', '-100', '5*-2+3', '2-7')) {
        $path = Join-Path $root ('literal-' + [Guid]::NewGuid().ToString('N') + '.xlsx')
        $literalCell = $cell.Replace('0.5*100', $formula)
        New-Fixture $path $names $literalCell
        Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Renames.Count 2 'Literal arithmetic cannot bind an alias'
        Assert-Equal (Read-Part $path 'xl/worksheets/sheet1.xml') ('<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1">' + $literalCell + '</row></sheetData></worksheet>') 'Arithmetic expression retained'
    }
    $chart = '<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:numRef><c:f>Sheet1!$A$1:$A$3</c:f></c:numRef></c:chart></c:chartSpace>'
    $path = Join-Path $root 'direct-chart-range.xlsx'
    New-Fixture $path $names $cell @{'xl/charts/chart1.xml'=$chart}
    Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Renames.Count 2 'Direct local chart range cannot bind an alias'
    Assert-Equal (Read-Part $path 'xl/charts/chart1.xml') $chart 'Chart payload retained exactly'
    foreach ($invalid in @(
        $chart.Replace('Sheet1!', 'Unknown!'),
        $chart.Replace('Sheet1!$A$1:$A$3', 'Sheet1!Print_Area'),
        $chart.Replace('Sheet1!$A$1:$A$3', '[Other.xlsx]Sheet1!$A$1'),
        $chart.Replace('Sheet1!$A$1:$A$3', 'SUM(Sheet1!$A$1:$A$3)'),
        $chart.Replace('c:numRef', 'c:unknown'),
        $chart.Replace('drawingml/2006/chart', 'drawingml/unknown/chart')
    )) {
        $path = Join-Path $root ('chart-rejected-' + [Guid]::NewGuid().ToString('N') + '.xlsx')
        New-Fixture $path $names $cell @{'xl/charts/chart1.xml'=$invalid}
        $chartBeforeSha = Get-TestSha256 $path
        Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Status 'rejected' 'Unresolved or foreign chart expression rejected'
        Assert-Equal (Get-TestSha256 $path) $chartBeforeSha 'Rejected chart package not rewritten'
        $rejected++
    }

    $badCases = @(
        @{ names=$names; body=$cell.Replace('0.5*100','Print_Area'); extra=@{} },
        @{ names=$names; body=$cell.Replace('0.5*100','INDIRECT(&quot;Print_&quot;&amp;&quot;Area&quot;)'); extra=@{} },
        @{ names=$names; body=$cell.Replace('<f>','<f ca="1">'); extra=@{} },
        @{ names=$names; body=$cell.Replace('0.5*100','1.2.3'); extra=@{} },
        @{ names=$names+'<definedName name="indirect">INDIRECT(&quot;Print_&quot;&amp;&quot;Area&quot;)</definedName>'; body=$cell; extra=@{} },
        @{ names=$names+'<definedName name="reference">Print_Area</definedName>'; body=$cell; extra=@{} },
        @{ names=$names; body='<c r="A1" t="inlineStr"><is><t>Pr_x0069_nt_Area</t></is></c>'; extra=@{} },
        @{ names=$names.Replace('localSheetId="0"','localSheetId="2"'); body=$cell; extra=@{} },
        @{ names=$names.Replace('Sheet1!$A$1:$C$10','Sheet2!$A$1:$C$10'); body=$cell; extra=@{} },
        @{ names=$names.Replace('Sheet1!$A$1:$C$10','Sheet1!$XFE$1'); body=$cell; extra=@{} },
        @{ names=$names.Replace('Sheet1!$A$1:$C$10','Sheet1!$A$1048577'); body=$cell; extra=@{} },
        @{ names=$names.Replace('name="Print_Area"','name="Print_Area" hidden="1"'); body=$cell; extra=@{} },
        @{ names=$names+'<definedName name="Print_Area" localSheetId="0">Sheet1!A1</definedName>'; body=$cell; extra=@{} },
        @{ names=$names; body=$cell; extra=@{'xl/embeddings/oleObject1.bin'=[byte[]](1,2,3)} },
        @{ names=$names; body=$cell; extra=@{'xl/activeX/activeX1.xml'='<ocx/>'} },
        @{ names=$names; body=$cell; extra=@{'customXml/item1.xml'='<item/>'} },
        @{ names=$names; body=$cell; extra=@{'unknown.bin'=[byte[]](1,2,3)} },
        @{ names=$names; body=$cell; extra=@{'xl/printerSettings/printerSettings1.bin'=(New-Object byte[] 228)} },
        @{ names=$names; body=$cell; extra=@{'xl/_rels/workbook.xml.rels'='<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/externalLink" TargetMode="External" Target="http://example.test/book.xlsx"/></Relationships>'} },
        @{ names=$names; body=$cell; extra=@{'docProps/app.xml'=$app.Replace('baseType="lpstr"','baseType="variant"')} },
        @{ names=$names; body=$cell; extra=@{'docProps/app.xml'=$app.Replace('size="1"','size="2"')} },
        @{ names=$names; body=$cell; extra=@{'docProps/app.xml'=$app.Replace('/docPropsVTypes','/unknownTypes')} }
    )
    foreach ($case in $badCases) {
        $path = Join-Path $root ("rejected-$rejected.xlsx")
        New-Fixture $path $case.names $case.body $case.extra
        $hash = Get-TestSha256 $path
        Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Status 'rejected' "Counterexample $rejected rejected"
        Assert-Equal (Get-TestSha256 $path) $hash "Counterexample $rejected unchanged"
        $rejected++
    }

    $navigationCases = @(
        @{ name='file'; target='file:///C:/missing.xlsx'; accepted=$true },
        @{ name='file-uppercase'; target='FILE:///C:/missing.xlsx'; accepted=$true },
        @{ name='file-unc'; target='file://missing-host.invalid/share/missing.xlsx'; accepted=$true },
        @{ name='encoded-file-name'; target='file:///C:/missing%23name.xlsx'; accepted=$true },
        @{ name='file-fragment'; target='file:///C:/missing.xlsx#Sheet1'; accepted=$false },
        @{ name='file-query'; target='file:///C:/missing.xlsx?x=1'; accepted=$false },
        @{ name='dos-path'; target='C:\missing.xlsx'; accepted=$false },
        @{ name='relative-file'; target='../missing.xlsx'; accepted=$false },
        @{ name='file-data-binding'; target='file:///C:/missing.xlsx'; accepted=$false; type='externalLinkPath' }
    )
    foreach ($case in $navigationCases) {
        $path = Join-Path $root ('navigation-' + $case.name + '.xlsx')
        $kind = if ($case.ContainsKey('type')) { $case.type } else { 'hyperlink' }
        $relationship = '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdLink" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/' + $kind + '" TargetMode="External" Target="' + $case.target + '"/></Relationships>'
        $worksheet = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData><row r="1"><c r="A1"><v>50</v></c></row></sheetData><hyperlinks><hyperlink ref="A1" r:id="rIdLink"/></hyperlinks></worksheet>'
        New-Fixture $path $names '' @{'xl/worksheets/sheet1.xml'=$worksheet; 'xl/worksheets/_rels/sheet1.xml.rels'=$relationship}
        $hash = Get-TestSha256 $path
        $worksheetHash = Get-PartSha256 $path 'xl/worksheets/sheet1.xml'
        $relationshipHash = Get-PartSha256 $path 'xl/worksheets/_rels/sheet1.xml.rels'
        $result = [UnusedPrintAliases]::Prepare($path)
        $expected = if ($case.accepted) { 'renamed_unused_aliases' } else { 'rejected' }
        Assert-Equal $result.Status $expected ('Navigation case ' + $case.name)
        Assert-Equal (Get-PartSha256 $path 'xl/worksheets/sheet1.xml') $worksheetHash 'Navigation cell and owner preserved'
        Assert-Equal (Get-PartSha256 $path 'xl/worksheets/_rels/sheet1.xml.rels') $relationshipHash 'Navigation URI preserved without activation'
        if (-not $case.accepted) {
            Assert-Equal (Get-TestSha256 $path) $hash 'Rejected navigation package unchanged'
        }
    }

    $path = Join-Path $root 'pending-collision.xlsx'
    New-Fixture $path $names $cell
    $hash = Get-TestSha256 $path
    [IO.File]::WriteAllText(($path + '.unused-aliases-prepared'),'owned elsewhere')
    $failed = $false
    try { [void][UnusedPrintAliases]::Prepare($path) } catch { $failed = $true }
    Assert-Equal $failed $true 'Existing pending file prevents overwrite'
    Assert-Equal (Get-TestSha256 $path) $hash 'Collision preserves package'
    Assert-Equal ([IO.File]::ReadAllText(($path + '.unused-aliases-prepared'))) 'owned elsewhere' 'Foreign pending file retained'

    $path = Join-Path $root 'oversized-part.xlsx'
    # Worksheet XML has a separate 64 MiB limit. Exercise the metadata limit here.
    $oversizedStyles = '<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><!--' +
        ('x' * [int]([UnusedPrintAliases]::MetadataXmlPartBudgetBytes + 1)) + '--></styleSheet>'
    New-Fixture $path $names $cell @{'xl/styles.xml' = $oversizedStyles}
    $hash = Get-TestSha256 $path
    $result = [UnusedPrintAliases]::Prepare($path)
    Assert-Equal $result.Status 'rejected' 'Oversized XML is not inspected'
    Assert-Equal $result.Reason 'inspection_budget_exceeded' 'Budget skip explained'
    Assert-Equal (Get-TestSha256 $path) $hash 'Budget skip preserves package'

    $evidence = [pscustomobject]@{policy='unused-reserved-print-names-v1'; renamed_names=2}
    $metrics = [pscustomobject]@{clients=[pscustomobject]@{one=[pscustomobject]@{unused_print_alias_preparation=$evidence}}}
    $sample = Get-TargetedWorkbookMeasurements -Session $root -ExistingMetrics $metrics
    Assert-Equal $sample.unused_print_alias_preparation.renamed_names 2 'Evidence reaches measurements'
    $sample = Get-TargetedWorkbookMeasurements -Session $root -ExistingMetrics ([pscustomobject]@{clients=[pscustomobject]@{one=[pscustomobject]@{}}})
    Assert-Equal $sample.ContainsKey('unused_print_alias_preparation') $false 'Legacy metrics do not invent preparation'
    "Unused print alias package controls passed; $rejected rejected counterexamples. No native Excel claim."
} finally {
    $resolved = [IO.Path]::GetFullPath($root)
    $parent = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ([IO.Path]::GetDirectoryName($resolved) -cne $parent -or [IO.Path]::GetFileName($resolved) -notmatch '^unused-alias-test-[0-9a-f]{32}$' -or
        ((Get-Item -LiteralPath $resolved).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Refusing fixture cleanup outside the allocated directory.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
