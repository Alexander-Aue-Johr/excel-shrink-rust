$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSHOME 'Modules/Microsoft.PowerShell.Utility/Microsoft.PowerShell.Utility.psd1') -Force

# Reuse the package fixtures and also check that the existing preparation and
# chart-only selection behavior is preserved after the shared graph change.
. (Join-Path $PSScriptRoot 'workbook-selection.tests.ps1')

function Pivot-Relationships([string]$officeNamespace, [string]$target = '../pivotTables/pivotTable1.xml') {
    return '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="pivot" Type="' +
        $officeNamespace + '/pivotTable" Target="' + $target + '"/></Relationships>'
}

function Assert-StartupChoice($parts, [int]$preferred, [int]$selected, [string]$reason, [string]$label,
    [string]$additionalRelationshipEntry = '') {
    $path = Join-Path $script:startupRoot ($label + '.xlsx')
    New-Workbook $path $parts
    if ($additionalRelationshipEntry) {
        # PowerShell hashtables ignore key case; insert the second ZIP member
        # directly so this fixture really contains both colliding names.
        $archive = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Update)
        try {
            $entry = $archive.CreateEntry($additionalRelationshipEntry)
            $writer = New-Object IO.StreamWriter($entry.Open())
            try { $writer.Write('<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>') }
            finally { $writer.Dispose() }
        } finally { $archive.Dispose() }
    }
    $before = [IO.File]::ReadAllBytes($path)
    $choice = [CaptureWorkbook]::ChooseStartupWorksheet($path, $preferred)
    Assert-Equal $choice.SelectedIndex $selected ($label + ' selected index')
    Assert-Equal $choice.Reason $reason ($label + ' reason')
    if ($choice.InspectedMetadataParts -gt 128 -or $choice.InspectedMetadataBytes -gt 8MB) {
        throw 'Startup metadata inspection exceeded its bounds.'
    }
    $after = [IO.File]::ReadAllBytes($path)
    if ([Convert]::ToBase64String($before) -cne [Convert]::ToBase64String($after)) {
        throw 'Read-only startup selection changed the workbook.'
    }
}

$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
$script:startupRoot = Join-Path $temporaryRoot ('startup-selection-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($startupRoot)
try {
    foreach ($namespace in @('http://schemas.openxmlformats.org/spreadsheetml/2006/main', 'http://purl.oclc.org/ooxml/spreadsheetml/main')) {
        foreach ($prefix in @('', 'x')) {
            $office = if ($namespace.StartsWith('http://purl.')) {
                'http://purl.oclc.org/ooxml/officeDocument/relationships'
            } else { 'http://schemas.openxmlformats.org/officeDocument/2006/relationships' }
            $label = ([Guid]::NewGuid().ToString('N'))
            $parts = Fixture $namespace $prefix
            Assert-StartupChoice $parts 2 2 'preferred_without_pivot' ($label + '-ordinary')

            $parts['xl/worksheets/_rels/alpha.xml.rels'] = Pivot-Relationships $office
            Assert-StartupChoice $parts 2 3 'alternative_without_pivot' ($label + '-pivot')
            Assert-StartupChoice $parts 3 3 'preferred_without_pivot' ($label + '-keep-preferred')

            $parts['xl/worksheets/_rels/custom-name.xml.rels'] = Pivot-Relationships $office
            Assert-StartupChoice $parts 2 2 'no_alternative_without_pivot' ($label + '-all-pivot')
            $parts.Remove('xl/worksheets/_rels/custom-name.xml.rels')

            $parts['xl/worksheets/_rels/alpha.xml.rels'] = '<Relationships xmlns="urn:unknown"/>'
            Assert-StartupChoice $parts 2 2 'unsupported_metadata' ($label + '-unknown-namespace')
            $parts['xl/worksheets/_rels/alpha.xml.rels'] = '<Relationships'
            Assert-StartupChoice $parts 2 2 'unsupported_metadata' ($label + '-malformed-relationships')
            $parts['xl/worksheets/_rels/alpha.xml.rels'] = (Pivot-Relationships $office).Replace('</Relationships>',
                '<Relationship Id="pivot" Type="' + $office + '/drawing" Target="drawing.xml"/></Relationships>')
            Assert-StartupChoice $parts 2 2 'unsupported_metadata' ($label + '-duplicate-id')
            $parts['xl/worksheets/_rels/alpha.xml.rels'] = Pivot-Relationships 'urn:unknown'
            Assert-StartupChoice $parts 2 2 'unsupported_metadata' ($label + '-unknown-pivot-type')
            $parts['xl/worksheets/_rels/alpha.xml.rels'] = (Pivot-Relationships $office) + (' ' * 1MB)
            Assert-StartupChoice $parts 2 2 'inspection_limit' ($label + '-oversize-part')

            $parts['xl/worksheets/_rels/alpha.xml.rels'] = Pivot-Relationships $office
            Assert-StartupChoice $parts 2 2 'ambiguous_metadata' ($label + '-case-collision') 'xl/worksheets/_rels/ALPHA.xml.rels'
            Assert-StartupChoice $parts 2 2 'ambiguous_metadata' ($label + '-duplicate-member') 'xl/worksheets/_rels/alpha.xml.rels'
        }
    }

    # Absolute workbook positions include chart sheets. Never select one of
    # those, or a hidden worksheet, as a nonpivot worksheet alternative.
    $namespace = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
    $office = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships'
    $parts = Fixture $namespace ''
    $parts['xl/worksheets/_rels/alpha.xml.rels'] = Pivot-Relationships $office
    $parts['[Content_Types].xml'] = $parts['[Content_Types].xml'].Replace('</Types>',
        '<Override PartName="/xl/chartsheets/view.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml"/></Types>')
    $parts['xl/workbook.xml'] = $parts['xl/workbook.xml'].Replace('<sheet name="Target"', '<sheet name="Chart" sheetId="20" rel:id="chart"/><sheet name="Target"')
    $parts['xl/_rels/workbook.xml.rels'] = $parts['xl/_rels/workbook.xml.rels'].Replace('</Relationships>',
        '<Relationship Id="chart" Target="chartsheets/view.xml" Type="' + $office + '/chartsheet"/></Relationships>')
    $parts['xl/chartsheets/view.xml'] = '<chartsheet xmlns="' + $namespace + '"/>'
    Assert-StartupChoice $parts 2 4 'alternative_without_pivot' 'chart-is-not-a-worksheet'
    $parts['xl/workbook.xml'] = $parts['xl/workbook.xml'].Replace('name="Target" sheetId="97"', 'name="Target" state="veryHidden" sheetId="97"')
    Assert-StartupChoice $parts 2 2 'no_alternative_without_pivot' 'hidden-is-not-an-alternative'

    # The complete graph still rejects invalid caller indices and hidden starts.
    $path = Join-Path $startupRoot 'invalid-index.xlsx'
    New-Workbook $path (Fixture $namespace '')
    foreach ($index in @(0, 1, 99)) {
        $rejected = $false
        try { [void][CaptureWorkbook]::ChooseStartupWorksheet($path, $index) }
        catch { $rejected = $true }
        if (-not $rejected) { throw "Invalid preferred index accepted: $index" }
    }

    # Cumulative limits must also retain the preferred sheet; a later clean
    # candidate cannot turn an incomplete inspection into a qualified choice.
    foreach ($configuration in @(
        @{ label='part-budget'; count=126; padding=0 },
        @{ label='byte-budget'; count=9; padding=900KB }
    )) {
        $parts = Fixture $namespace ''
        $relations = (Pivot-Relationships $office) + (' ' * $configuration.padding)
        $parts['xl/worksheets/_rels/alpha.xml.rels'] = $relations
        $parts['xl/worksheets/_rels/custom-name.xml.rels'] = $relations
        for ($index = 0; $index -lt $configuration.count; $index++) {
            $part = 'xl/worksheets/extra-' + $index + '.xml'
            $id = 'extra' + $index
            $parts[$part] = '<worksheet xmlns="' + $namespace + '"><sheetData/></worksheet>'
            $parts['xl/worksheets/_rels/extra-' + $index + '.xml.rels'] = $relations
            $parts['xl/workbook.xml'] = $parts['xl/workbook.xml'].Replace('</sheets>',
                '<sheet name="Extra' + $index + '" sheetId="' + (100 + $index) + '" rel:id="' + $id + '"/></sheets>')
            $parts['xl/_rels/workbook.xml.rels'] = $parts['xl/_rels/workbook.xml.rels'].Replace('</Relationships>',
                '<Relationship Id="' + $id + '" Type="' + $office + '/worksheet" Target="worksheets/extra-' + $index + '.xml"/></Relationships>')
            $parts['[Content_Types].xml'] = $parts['[Content_Types].xml'].Replace('</Types>',
                '<Override PartName="/' + $part + '" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>')
        }
        Assert-StartupChoice $parts 2 2 'inspection_limit' $configuration.label
    }

    $parts = Fixture $namespace ''
    for ($index = 0; $index -lt 8192; $index++) { $parts['unrelated/' + $index + '.txt'] = '' }
    Assert-StartupChoice $parts 2 2 'inspection_limit' 'package-entry-budget'

    'Startup worksheet selection controls passed; all inputs remain byte-identical.'
} finally {
    $resolved = [IO.Path]::GetFullPath($startupRoot)
    if (-not $resolved.StartsWith($temporaryRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notmatch '^startup-selection-[0-9a-f]{32}$') {
        throw 'Refusing cleanup outside the owned fixture directory.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
