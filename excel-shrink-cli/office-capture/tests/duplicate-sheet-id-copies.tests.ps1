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
$root = [IO.Path]::GetFullPath((Join-Path $tempRoot ('duplicate-sheet-ids-' + [Guid]::NewGuid().ToString('N'))))
if (-not $root.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase)) { throw 'Fixture root escaped temp.' }
[void][IO.Directory]::CreateDirectory($root)
$rejections = 0
try {
    foreach ($chain in @($true, $false)) {
        $path = Join-Path $root ('eligible-' + $chain + '.xlsx')
        New-Fixture $path $chain
        $sourceHash = Identity $path
        $sheetBytes = Read-Part $path 'xl/worksheets/sheet1.xml'
        $result = [DuplicateSheetIdCopies]::Prepare($path)
        Assert-Equal $result.Status 'normalized_private_sheet_ids' 'Duplicate IDs qualified'
        Assert-Equal $result.SourceSha256 $sourceHash 'Exact source binding'
        Assert-Equal $result.PreparedSha256 (Identity $path) 'Exact prepared binding'
        Assert-Equal $result.CalcChainRemoved $chain 'Only an existing complete chain is removed'
        Assert-Equal $result.Sheets.Count 2 'Ordered map retained'
        Assert-Equal $result.Sheets[0].OriginalId 7 'First duplicate retained in evidence'
        Assert-Equal $result.Sheets[1].OriginalId 7 'Second duplicate retained in evidence'
        [xml]$workbook = Read-Part $path 'xl/workbook.xml'
        Assert-Equal $workbook.workbook.sheets.sheet[0].sheetId '1' 'First ID normalized'
        Assert-Equal $workbook.workbook.sheets.sheet[1].sheetId '2' 'Second ID normalized'
        Assert-Equal $workbook.workbook.definedNames.definedName.localSheetId '0' 'Scope INDEX unchanged'
        Assert-Equal (Read-Part $path 'xl/worksheets/sheet1.xml') $sheetBytes 'Formula and stale cache untouched'
        $hash = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'not_applicable' 'Idempotent'
        Assert-Equal (Identity $path) $hash 'No-op preserves ZIP bytes'
    }
    $external = '<externalLink xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><externalBook><sheetNames><sheetName val="External"/></sheetNames><sheetDataSet><sheetData sheetId="0"/></sheetDataSet></externalBook></externalLink>'
    $path = Join-Path $root 'external-index.xlsx'
    New-Fixture $path $true @{'xl/externalLinks/externalLink1.xml'=$external}
    $result = [DuplicateSheetIdCopies]::Prepare($path)
    Assert-Equal $result.Status 'normalized_private_sheet_ids' 'External cache index is a separate context'
    Assert-Equal $result.ExternalCacheIndices 1 'External context inspected'
    Assert-Equal (Read-Part $path 'xl/externalLinks/externalLink1.xml') $external 'External index zero retained verbatim'

    $adversarialSeed = Join-Path $root 'adversarial-seed.xlsx'
    New-Fixture $adversarialSeed
    $fixtureWorkbookText = Read-Part $adversarialSeed 'xl/workbook.xml'
    $fixtureRelationshipsText = Read-Part $adversarialSeed 'xl/_rels/workbook.xml.rels'
    $fixtureTypesText = Read-Part $adversarialSeed '[Content_Types].xml'
    $badCases = @(
        @{'xl/_rels/workbook.xml.rels'=$fixtureRelationshipsText.Replace('Target="worksheets/sheet2.xml"','Target="worksheets/sheet1.xml"')},
        @{'xl/workbook.xml'=$fixtureWorkbookText.Replace('r:id="r2"','r:id="missing"')},
        @{'xl/workbook.xml'=$fixtureWorkbookText.Replace('localSheetId="0"','localSheetId="2"')},
        @{'xl/_rels/workbook.xml.rels'=$fixtureRelationshipsText.Replace('Id="chain"','Id="chain" unknown="value"')},
        @{'[Content_Types].xml'=$fixtureTypesText.Replace('PartName="/xl/calcChain.xml"','PartName="/xl/calcChain.xml" unknown="value"')},
        @{'xl/workbook.xml'='<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets><sheet name="One" sheetId="0"/></sheets></workbook>'},
        @{'xl/worksheets/sheet2.xml'='<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" activeSheetId="7"><sheetData/></worksheet>'},
        @{'xl/worksheets/sheet2.xml'='<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/><extension xmlns="urn:unknown"/></worksheet>'},
        @{'xl/embeddings/object.bin'='opaque'},
        @{'customXml/item1.xml'='<private/>'},
        @{'xl/calcChain.xml'='<calcChain xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><realData>must not discard</realData></calcChain>'},
        @{'xl/calcChain.xml'='<calcChain xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" realData="keep"><c r="A1" i="7"/></calcChain>'},
        @{'xl/worksheets/sheet2.xml'='<!DOCTYPE worksheet [<!ENTITY x "value">]><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>'}
    )
    foreach ($extra in $badCases) {
        $path = Join-Path $root ('rejected-' + $rejections + '.xlsx')
        New-Fixture $path $true $extra
        $hash = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Unresolved metadata rejected'
        Assert-Equal (Identity $path) $hash 'Rejection preserves input bytes'
        if ([IO.File]::Exists($path + '.sheet-ids-prepared')) { throw 'Rejected case left a pending file.' }
        $rejections++
    }
    $chartShapes = '<c:userShapes xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing"><cdr:relSizeAnchor><cdr:from><cdr:x>0</cdr:x><cdr:y>0</cdr:y></cdr:from><cdr:to><cdr:x>1</cdr:x><cdr:y>1</cdr:y></cdr:to><cdr:sp><cdr:nvSpPr><cdr:cNvPr id="7" name="Shape 7"/><cdr:cNvSpPr txBox="1"/></cdr:nvSpPr><cdr:spPr/><cdr:txBody/></cdr:sp></cdr:relSizeAnchor></c:userShapes>'
    $path = Join-Path $root 'chart-shape-object-id.xlsx'
    New-Fixture $path $true @{'xl/drawings/drawing1.xml'=$chartShapes}
    Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'normalized_private_sheet_ids' 'Known chart-local shapes accepted'
    Assert-Equal (Read-Part $path 'xl/drawings/drawing1.xml') $chartShapes 'Object ID7 and whole chart shape payload preserved'
    [xml]$workbook = Read-Part $path 'xl/workbook.xml'
    Assert-Equal $workbook.workbook.sheets.sheet[0].sheetId '1' 'Workbook ID7 independently remapped'
    $chartRejections = @(
        @{'xl/worksheets/sheet2.xml'='<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing" cdr:tabPointer="7"><sheetData/></worksheet>'},
        @{'xl/drawings/drawing1.xml'=$chartShapes.Replace('<cdr:spPr/>','<cdr:sheetPointer/>')},
        @{'xl/drawings/drawing1.xml'=$chartShapes.Replace('name="Shape 7"','name="Shape 7" sheetPointer="7"')},
        @{'xl/drawings/drawing1.xml'=$chartShapes.Replace('name="Shape 7"','name="Shape 7" sheetId="7"')},
        @{'xl/drawings/drawing1.xml'=$chartShapes.Replace('id="7"','id="not-an-object-id"')},
        @{'xl/drawings/drawing1.xml'=$chartShapes.Replace('c:userShapes','c:chartSpace')},
        @{'xl/worksheets/sheet2.xml'=$chartShapes},
        @{'xl/drawings/drawing1.xml'=$chartShapes.Replace('<cdr:spPr/>','<cdr:pic><cdr:cNvPr id="7" name="Wrong parent"/></cdr:pic>')}
    )
    foreach ($extra in $chartRejections) {
        $path = Join-Path $root ('chart-rejected-' + $rejections + '.xlsx')
        New-Fixture $path $true $extra
        $hash = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Unknown chart context rejected'
        Assert-Equal (Identity $path) $hash 'Chart rejection preserves exact input bytes'
        $rejections++
    }
    $layoutNamespace = 'http://schemas.microsoft.com/office/spreadsheetml/2016/pivotdefaultlayout'
    $pivotPrefix = '<pivotTableDefinition xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><extLst><ext uri="{747A6164-185A-40DC-8AA5-F01512510D54}">'
    $pivotSuffix = '</ext></extLst></pivotTableDefinition>'
    $layoutLeaf = '<p:pivotTableDefinition16 xmlns:p="' + $layoutNamespace + '" EnabledSubtotalsDefault="0" SubtotalsOnTopDefault="1" InsertBlankRowDefault="false"/>'
    $pivotXml = $pivotPrefix + $layoutLeaf + $pivotSuffix
    foreach ($boolean in @('0', '1', 'true', 'false')) {
        $xml = $pivotXml.Replace('EnabledSubtotalsDefault="0"', ('EnabledSubtotalsDefault="' + $boolean + '"'))
        $path = Join-Path $root ('pivot-default-' + $boolean + '.xlsx')
        New-Fixture $path $true @{'xl/pivotTables/pivotTable1.xml'=$xml}
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'normalized_private_sheet_ids' 'Known Boolean layout leaf accepted'
        Assert-Equal (Read-Part $path 'xl/pivotTables/pivotTable1.xml') $xml 'Pivot layout XML unchanged'
        $hash = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'not_applicable' 'Pivot layout preparation is idempotent'
        Assert-Equal (Identity $path) $hash 'Pivot no-op preserves exact package'
    }
    $layoutBad = @(
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('EnabledSubtotalsDefault="0"','EnabledSubtotalsDefault="7"')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('EnabledSubtotalsDefault="0"','EnabledSubtotalsDefault="TRUE"')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('EnabledSubtotalsDefault="0"','EnabledSubtotalsDefault=" 0 "')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('EnabledSubtotalsDefault="0"','EnabledSubtotalsDefault="0" sheetId="7"')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('EnabledSubtotalsDefault="0"','EnabledSubtotalsDefault="0" unknown="value"')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('EnabledSubtotalsDefault="0"','EnabledSubtotalsDefault="0" p:pointer="7"')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('/></ext>', '><p:tabPointer/></p:pivotTableDefinition16></ext>')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('{747A6164-185A-40DC-8AA5-F01512510D54}','{00000000-0000-0000-0000-000000000000}')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('pivotTableDefinition16','unknownLayout')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('<extLst>','<extLst><extra/>')},
        @{'xl/pivotTables/pivotTable1.xml'=$pivotXml.Replace('<pivotTableDefinition ', '<worksheet ').Replace('</pivotTableDefinition>','</worksheet>')},
        @{'xl/worksheets/sheet2.xml'=$pivotXml},
        @{'xl/worksheets/sheet2.xml'='<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:p="' + $layoutNamespace + '" p:pointer="7"><sheetData/></worksheet>'}
    )
    foreach ($extra in $layoutBad) {
        $path = Join-Path $root ('pivot-layout-rejected-' + $rejections + '.xlsx')
        New-Fixture $path $true $extra
        $hash = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Unknown pivot layout context rejected'
        Assert-Equal (Identity $path) $hash 'Rejected pivot layout package unchanged'
        $rejections++
    }
    $button = '<formControlPr xmlns="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" objectType="Button" lockText="1"/>'
    foreach ($value in @('0', '1', 'true', 'false')) {
        $xml = $button.Replace('lockText="1"', ('lockText="' + $value + '"'))
        $path = Join-Path $root ('button-' + $value + '.xlsx')
        New-Fixture $path $true @{'xl/ctrlProps/ctrlProp1.xml'=$xml}
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'normalized_private_sheet_ids' 'Closed Button properties accepted'
        Assert-Equal (Read-Part $path 'xl/ctrlProps/ctrlProp1.xml') $xml 'Control properties unchanged'
        $hash = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'not_applicable' 'Button preparation idempotent'
        Assert-Equal (Identity $path) $hash 'Button no-op retains exact ZIP'
    }
    $buttonBad = @(
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('Button','Radio')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('objectType="Button"','')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('lockText="1"','lockText="7"')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('lockText="1"','lockText="1" sheetId="7"')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('lockText="1"','lockText="1" tabPointer="7"')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('lockText="1"','lockText="1" fmlaLink="One!A1"')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('/>','><itemLst/></formControlPr>')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('formControlPr','unknownProperties')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('/2009/9/main','/unknown')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('/>','>7</formControlPr>')},
        @{'xl/ctrlProps/ctrlProp1.xml'=$button.Replace('lockText="1"','lockText="1" xmlns:p="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" p:pointer="7"')}
    )
    foreach ($extra in $buttonBad) {
        $path = Join-Path $root ('button-rejected-' + $rejections + '.xlsx')
        New-Fixture $path $true $extra
        $hash = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Unknown Button context rejected'
        Assert-Equal (Identity $path) $hash 'Rejected Button package unchanged'
        $rejections++
    }
    $unboundBase = Read-Part $adversarialSeed 'xl/workbook.xml'
    $ghost = '<sheet name="Ghost" sheetId="7" state="veryHidden" r:id=""/>'
    $path = Join-Path $root 'unbound-veryhidden.xlsx'
    New-Fixture $path $true @{'xl/workbook.xml'=$unboundBase.Replace('</sheets>',($ghost + '</sheets>'))}
    $sheetBytes = Read-Part $path 'xl/worksheets/sheet1.xml'
    $result = [DuplicateSheetIdCopies]::Prepare($path)
    Assert-Equal $result.Status 'normalized_private_sheet_ids' 'Closed unbound declaration accepted'
    Assert-Equal $result.UnboundVeryHiddenIndices.Count 1 'One explicit unbound declaration'
    Assert-Equal $result.UnboundVeryHiddenIndices[0] 2 'Unbound declaration order retained'
    Assert-Equal $result.Sheets[2].RelationshipId '' 'Missing binding is not invented'
    Assert-Equal (Read-Part $path 'xl/worksheets/sheet1.xml') $sheetBytes 'Unbound preparation preserves cells'
    Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'not_applicable' 'Unbound preparation idempotent'
    $invalidDeclarations = @(
        $ghost.Replace('veryHidden','visible'),
        $ghost.Replace('veryHidden','hidden'),
        $ghost.Replace('veryHidden','VeryHidden'),
        $ghost.Replace(' state="veryHidden"',''),
        $ghost.Replace(' r:id=""',''),
        $ghost.Replace('r:id=""','r:id="missing"'),
        $ghost.Replace('/>',' unknown="value"/>'),
        $ghost.Replace('/>',' xmlns:x="urn:unknown" x:pointer="7"/>'),
        $ghost.Replace('/>','>text</sheet>'),
        $ghost.Replace('/>','><element/></sheet>'),
        $ghost.Replace('name="Ghost"','name="One"')
    )
    foreach ($declaration in $invalidDeclarations) {
        $path = Join-Path $root ('unbound-rejected-' + $rejections + '.xlsx')
        New-Fixture $path $true @{'xl/workbook.xml'=$unboundBase.Replace('</sheets>',($declaration + '</sheets>'))}
        $identity = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Ambiguous unbound declaration rejected'
        Assert-Equal (Identity $path) $identity 'Rejected unbound declaration preserves source'
        $rejections++
    }
    # Typed extension metadata has no local workbook sheet-ID fields.
    $urls = '<alternateUrls xmlns="http://schemas.microsoft.com/office/spreadsheetml/2021/extlinks2021" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><relativeUrl r:id="rId2"/></alternateUrls>'
    $external = '<externalLink xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><externalBook>' + $urls + '</externalBook></externalLink>'
    $switch = '<showLeaderLines xmlns="http://schemas.microsoft.com/office/drawing/2012/chart" val="0"/>'
    $chart = '<chartSpace xmlns="http://schemas.openxmlformats.org/drawingml/2006/chart"><chart><plotArea><lineChart><ser><dLbls><extLst><ext uri="{CE6537A1-D6FC-4f65-9D91-7224C49458BB}">' + $switch + '</ext></extLst></dLbls></ser></lineChart></plotArea></chart></chartSpace>'
    $typedPositives = @(
        @{'xl/externalLinks/externalLink1.xml'=$external},
        @{'xl/charts/chart1.xml'=$chart},
        @{'xl/externalLinks/externalLink1.xml'=$external; 'xl/charts/chart1.xml'=$chart}
    )
    $typedPositiveCount = 0
    foreach($extra in $typedPositives) {
        $path = Join-Path $root ('typed-valid-' + $typedPositiveCount + '.xlsx')
        New-Fixture $path $true $extra
        $result = [DuplicateSheetIdCopies]::Prepare($path)
        Assert-Equal $result.Status 'normalized_private_sheet_ids' 'Known typed metadata permits normalization'
        foreach($part in $extra.Keys) { Assert-Equal (Read-Part $path $part) $extra[$part] 'Typed metadata preserved byte-for-byte' }
        $typedPositiveCount++
    }
    $badUrls = @(
        $urls.Replace('r:id="rId2"','id="rId2"'),
        $urls.Replace('r:id="rId2"','r:id=""'),
        $urls.Replace('r:id="rId2"','r:id="rId2" localSheetId="7"'),
        $urls.Replace('r:id="rId2"','r:id="rId2" xmlns:u="urn:unknown" u:sheetId="7"'),
        $urls.Replace('<relativeUrl r:id="rId2"/>','<relativeUrl r:id="rId2"/><relativeUrl r:id="rId3"/>'),
        $urls.Replace('<relativeUrl r:id="rId2"/>','<relativeUrl r:id="rId2"/><absoluteUrl r:id="rId3"/>'),
        $urls.Replace('<relativeUrl r:id="rId2"/>','<relativeUrl r:id="rId2">7</relativeUrl>'),
        $urls.Replace('<relativeUrl r:id="rId2"/>','<unknown r:id="rId2"/>'),
        $urls.Replace('<relativeUrl r:id="rId2"/>','<relativeUrl r:id="rId2"><nested/></relativeUrl>'),
        $urls.Replace('<relativeUrl r:id="rId2"/>','7<relativeUrl r:id="rId2"/>'),
        $urls.Replace('<relativeUrl','<relativeUrl sheetId="7"')
    )
    $typedNegatives = @($badUrls | ForEach-Object { @{'xl/externalLinks/externalLink1.xml'=$external.Replace($urls,$_)} })
    $typedNegatives += @{'xl/externalLinks/externalLink1.xml'=$external.Replace('externalBook','wrongParent')}
    $typedNegatives += @{'xl/worksheets/sheet1.xml'=$external}
    $typedNegatives += @{'xl/charts/chart1.xml'=$chart.Replace('dLbls','unknownLabels')}
    $typedNegatives += @{'xl/charts/chart1.xml'=$chart.Replace('CE6537A1','00000000')}
    $typedNegatives += @{'xl/charts/chart1.xml'=$chart.Replace('val="0"','val="2"')}
    $typedNegatives += @{'xl/charts/chart1.xml'=$chart.Replace('val="0"','val="0" sheetId="7"')}
    $typedNegatives += @{'xl/charts/chart1.xml'=$chart.Replace('val="0"/>','val="0"><nested/></showLeaderLines>')}
    $typedNegatives += @{'xl/charts/chart1.xml'=$chart.Replace('showLeaderLines','unknownSwitch')}
    $typedNegatives += @{'xl/worksheets/sheet1.xml'=$chart}
    foreach($extra in $typedNegatives) {
        $path = Join-Path $root ('typed-rejected-' + $rejections + '.xlsx')
        New-Fixture $path $true $extra
        $identity = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Ambiguous typed metadata rejected'
        Assert-Equal (Identity $path) $identity 'Rejected typed metadata preserves package'
        $rejections++
    }
    $checkableControls = @(
        '<formControlPr xmlns="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" objectType="Radio" checked="Checked" firstButton="1" lockText="true" noThreeD="0"/>',
        '<formControlPr xmlns="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" objectType="CheckBox" checked="Checked" lockText="1" noThreeD="false"/>',
        '<formControlPr xmlns="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" objectType="CheckBox" checked="Mixed"/>'
    )
    $checkablePositiveCount = 0
    foreach($control in $checkableControls) {
        $path = Join-Path $root ('checkable-valid-' + $checkablePositiveCount + '.xlsx')
        New-Fixture $path $true @{'xl/ctrlProps/ctrlProp1.xml'=$control}
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'normalized_private_sheet_ids' 'Typed selected-state control accepted'
        Assert-Equal (Read-Part $path 'xl/ctrlProps/ctrlProp1.xml') $control 'Control payload preserved'
        $checkablePositiveCount++
    }
    $radio = $checkableControls[0]
    $checkbox = $checkableControls[1]
    $badCheckables = @(
        $radio.Replace(' checked="Checked"',''),
        $radio.Replace('checked="Checked"','checked="checked"'),
        $radio.Replace('checked="Checked"','checked="Mixed"'),
        $checkbox.Replace('checked="Checked"','checked="Checked" firstButton="1"'),
        $radio.Replace('firstButton="1"','firstButton="2"'),
        $radio.Replace('lockText="true"','lockText="yes"'),
        $radio.Replace('noThreeD="0"','noThreeD="2"'),
        $radio.Replace('/>',' fmlaLink="$A$1"/>'),
        $radio.Replace('/>',' fmlaGroup="7"/>'),
        $radio.Replace('/>',' xmlns:u="urn:unknown" u:sheetId="7"/>'),
        $radio.Replace('/>','><nested/></formControlPr>'),
        $radio.Replace('/>','>7</formControlPr>'),
        $radio.Replace('objectType="Radio"','objectType="Spin"')
    )
    foreach($control in $badCheckables) {
        $path = Join-Path $root ('checkable-rejected-' + $rejections + '.xlsx')
        New-Fixture $path $true @{'xl/ctrlProps/ctrlProp1.xml'=$control}
        $identity = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Ambiguous control remains rejected'
        Assert-Equal (Identity $path) $identity 'Rejected control package unchanged'
        $rejections++
    }
    $relations = Read-Part $adversarialSeed 'xl/_rels/workbook.xml.rels'
    $chartRelations = $relations.Replace('Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"','Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartsheet" Target="chartsheets/sheet2.xml"')
    if($relations -ceq $chartRelations) { throw 'Chart fixture relationship was not changed.' }
    $types = Read-Part $adversarialSeed '[Content_Types].xml'
    $chartTypes = $types.Replace('</Types>','<Override PartName="/xl/chartsheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml"/></Types>')
    $chartSheet = '<chartsheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"/></sheetViews></chartsheet>'
    $chartExtra = @{'xl/_rels/workbook.xml.rels'=$chartRelations; '[Content_Types].xml'=$chartTypes; 'xl/chartsheets/sheet2.xml'=$chartSheet}
    $path = Join-Path $root 'chartsheet-valid.xlsx'
    New-Fixture $path $true $chartExtra
    Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'normalized_private_sheet_ids' 'Typed chartsheet target accepted'
    Assert-Equal (Read-Part $path 'xl/chartsheets/sheet2.xml') $chartSheet 'Chartsheet data preserved'
    $badChartParts = @(
        @{'xl/_rels/workbook.xml.rels'=$chartRelations; '[Content_Types].xml'=$types; 'xl/chartsheets/sheet2.xml'=$chartSheet},
        @{'xl/_rels/workbook.xml.rels'=$chartRelations; '[Content_Types].xml'=$chartTypes; 'xl/chartsheets/sheet2.xml'=$chartSheet.Replace('chartsheet','worksheet')},
        @{'xl/_rels/workbook.xml.rels'=$chartRelations.Replace('/chartsheet"','/xlMacrosheet"'); '[Content_Types].xml'=$chartTypes; 'xl/chartsheets/sheet2.xml'=$chartSheet},
        @{'xl/_rels/workbook.xml.rels'=$chartRelations.Replace('chartsheets/sheet2.xml','worksheets/sheet2.xml'); '[Content_Types].xml'=$chartTypes; 'xl/chartsheets/sheet2.xml'=$chartSheet},
        @{'xl/_rels/workbook.xml.rels'=$chartRelations; '[Content_Types].xml'=$chartTypes; 'xl/chartsheets/sheet2.xml'=$chartSheet.Replace('<sheetViews>','<sheetViews sheetId="7">')},
        @{'xl/_rels/workbook.xml.rels'=$chartRelations; '[Content_Types].xml'=$chartTypes; 'xl/chartsheets/sheet2.xml'=$chartSheet; 'xl/chartsheets/_rels/sheet2.xml.rels'='<wrong xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>'}
    )
    foreach($extra in $badChartParts) {
        $path = Join-Path $root ('chartsheet-rejected-' + $rejections + '.xlsx')
        New-Fixture $path $true $extra
        $identity = Identity $path
        Assert-Equal ([DuplicateSheetIdCopies]::Prepare($path)).Status 'rejected' 'Unknown chartsheet context rejected'
        Assert-Equal (Identity $path) $identity 'Rejected chartsheet package unchanged'
        $rejections++
    }
    $path = Join-Path $root 'pending-collision.xlsx'
    New-Fixture $path
    $hash = Identity $path
    [IO.File]::WriteAllText($path + '.sheet-ids-prepared', 'existing-owner')
    $failed = $false
    try { [void][DuplicateSheetIdCopies]::Prepare($path) } catch { $failed = $true }
    if (-not $failed) { throw 'Existing pending file was overwritten.' }
    Assert-Equal (Identity $path) $hash 'Collision preserves source'
    Assert-Equal ([IO.File]::ReadAllText($path + '.sheet-ids-prepared')) 'existing-owner' 'Collision preserves other pending owner'
    "Private ID-copy fixtures passed; $rejections rejected packages; no native Excel claim."
} finally {
    $resolved = [IO.Path]::GetFullPath($root)
    if ($resolved -ne $root -or -not $resolved.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe fixture cleanup path.' }
    [IO.Directory]::Delete($resolved, $true)
}
