$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSHOME 'Modules/Microsoft.PowerShell.Utility/Microsoft.PowerShell.Utility.psd1') -Force

# The legacy preparation checks must keep passing, including prefixed/strict XML,
# selected-window consistency, unchanged cells and opaque package members.
. (Join-Path $PSScriptRoot 'workbook-selection.tests.ps1')

$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('row-break-spans-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($testRoot)
$main = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
$cases = @(
    @{ Name = 'positive-minimum'; Break = '<brk id="37" min="73" man="1"/>'; Expected = 1 }
    @{ Name = 'lower-bound'; Break = '<brk id="1" min="1" man="true"/>'; Expected = 1 }
    @{ Name = 'upper-bound'; Break = '<brk id="1048575" min="16383" man="1"/>'; Expected = 1 }
    @{ Name = 'zero-minimum'; Break = '<brk id="37" min="0" man="1"/>'; Expected = 0 }
    @{ Name = 'missing-minimum'; Break = '<brk id="37" man="1"/>'; Expected = 0 }
    @{ Name = 'existing-maximum'; Break = '<brk id="37" min="73" max="100" man="1"/>'; Expected = 0 }
    @{ Name = 'empty-maximum'; Break = '<brk id="37" min="73" max="" man="1"/>'; Expected = 0 }
    @{ Name = 'outside-column-grid'; Break = '<brk id="37" min="16384" man="1"/>'; Expected = 0 }
    @{ Name = 'invalid-minimum'; Break = '<brk id="37" min="-1" man="1"/>'; Expected = 0 }
    @{ Name = 'zero-break-id'; Break = '<brk id="0" min="73" man="1"/>'; Expected = 0 }
    @{ Name = 'outside-row-grid'; Break = '<brk id="1048576" min="73" man="1"/>'; Expected = 0 }
    @{ Name = 'automatic-break'; Break = '<brk id="37" min="73"/>'; Expected = 0 }
    @{ Name = 'pivot-break'; Break = '<brk id="37" min="73" man="1" pt="1"/>'; Expected = 0 }
    @{ Name = 'nonempty-break'; Break = '<brk id="37" min="73" man="1"></brk>'; Expected = 0 }
    @{ Name = 'foreign-break'; Break = '<brk xmlns="urn:foreign" id="37" min="73" man="1"/>'; Expected = 0 }
)
$checked = 0
try {
    foreach ($case in $cases) {
        $parts = Fixture $main ''
        $sheetNames = @($parts.Keys | Where-Object { $_ -like 'xl/worksheets/*.xml' })
        foreach ($name in $sheetNames) {
            $breaks = '<rowBreaks count="1" manualBreakCount="1">' + $case.Break + '</rowBreaks>'
            $parts[$name] = $parts[$name].Replace('</worksheet>', $breaks + '</worksheet>')
        }
        $path = Join-Path $testRoot ($case.Name + '.xlsx')
        New-Workbook $path $parts
        $sourceHash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        $before = Read-Parts $path
        $result = Set-InitialWorksheet $path 3 $true $true -ReportRowBreakSpans
        Assert-Equal $result.Changes.Count (3 * $case.Expected) ($case.Name + ' decision count')
        if ($case.Expected) {
            Assert-Equal $result.SourceSha256 $sourceHash ($case.Name + ' source hash')
            Assert-Equal $result.PreparedSha256 (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() ($case.Name + ' prepared hash')
        }
        elseif ($result.SourceSha256 -or $result.PreparedSha256) { throw 'No row-break edit must not claim package hashes.' }
        $after = Read-Parts $path
        Assert-Equal $after['custom/payload.bin'] $before['custom/payload.bin'] ($case.Name + ' opaque payload')
        foreach ($name in $sheetNames) {
            $left = Parse-Xml $before[$name]
            $right = Parse-Xml $after[$name]
            $ns = [Xml.XmlNamespaceManager]::new($left.NameTable)
            $ns.AddNamespace('s', $main)
            Assert-Equal (Semantic-Xml $right.SelectSingleNode('/s:worksheet/s:sheetData', $ns)) `
                (Semantic-Xml $left.SelectSingleNode('/s:worksheet/s:sheetData', $ns)) ($case.Name + ' cells unchanged')
            $oldBreaks = $left.SelectSingleNode('/s:worksheet/s:rowBreaks', $ns)
            $newBreaks = $right.SelectSingleNode('/s:worksheet/s:rowBreaks', $ns)
            if ($case.Expected) {
                Assert-Equal $newBreaks.FirstChild.GetAttribute('max') '16383' ($case.Name + ' new maximum')
                $newBreaks.FirstChild.RemoveAttribute('max')
            }
            Assert-Equal (Semantic-Xml $newBreaks) (Semantic-Xml $oldBreaks) ($case.Name + ' other break metadata')
        }
        $again = Set-InitialWorksheet $path 3 $true $true -ReportRowBreakSpans
        Assert-Equal $again.Changes.Count 0 ($case.Name + ' idempotent decisions')
        if ($again.SourceSha256 -or $again.PreparedSha256) { throw 'Idempotent preparation claimed an edit.' }
        $checked++
    }

    foreach ($shape in @(
        @{ Name = 'prefixed-standard'; Namespace = $main; Prefix = 's'; Container = 'rowBreaks'; Expected = 3 }
        @{ Name = 'strict-xml'; Namespace = 'http://purl.oclc.org/ooxml/spreadsheetml/main'; Prefix = ''; Container = 'rowBreaks'; Expected = 0 }
        @{ Name = 'column-breaks'; Namespace = $main; Prefix = ''; Container = 'colBreaks'; Expected = 0 }
    )) {
        $parts = Fixture $shape.Namespace $shape.Prefix
        $prefix = if ($shape.Prefix) { $shape.Prefix + ':' } else { '' }
        $breaks = '<' + $prefix + $shape.Container + '><' + $prefix + 'brk id="37" min="73" man="1"/></' + $prefix + $shape.Container + '>'
        foreach ($name in @($parts.Keys | Where-Object { $_ -like 'xl/worksheets/*.xml' })) {
            $parts[$name] = $parts[$name].Replace('</' + $prefix + 'worksheet>', $breaks + '</' + $prefix + 'worksheet>')
        }
        $path = Join-Path $testRoot ($shape.Name + '.xlsx')
        New-Workbook $path $parts
        $result = Set-InitialWorksheet $path 3 $true $true -ReportRowBreakSpans
        Assert-Equal $result.Changes.Count $shape.Expected ($shape.Name + ' scope')
        $checked++
    }

    $parts = Fixture $main ''
    $parts['xl/worksheets/alpha.xml'] = $parts['xl/worksheets/alpha.xml'].Replace('</worksheet>',
        '<rowBreaks><brk id="37" min="73" man="1"/></rowBreaks></worksheet>')
    $path = Join-Path $testRoot 'legacy-unchanged.xlsx'
    New-Workbook $path $parts
    Set-InitialWorksheet $path 3 $true $true
    $after = Read-Parts $path
    if ($after['xl/worksheets/alpha.xml'] -match 'max="16383"') { throw 'Legacy API unexpectedly normalized page breaks.' }
    $checked++

    $parts = Fixture $main ''
    $many = '<brk id="37" min="73" man="1"/>' * 4097
    $parts['xl/worksheets/alpha.xml'] = $parts['xl/worksheets/alpha.xml'].Replace('</worksheet>', '<rowBreaks>' + $many + '</rowBreaks></worksheet>')
    $path = Join-Path $testRoot 'decision-budget.xlsx'
    New-Workbook $path $parts
    $before = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
    $failed = $false
    try { $null = Set-InitialWorksheet $path 3 $true $true -ReportRowBreakSpans }
    catch { $failed = $_.Exception.ToString().Contains('decision budget exceeded') }
    if (-not $failed) { throw 'Decision budget did not fail explicitly.' }
    Assert-Equal ([Convert]::ToBase64String([IO.File]::ReadAllBytes($path))) $before 'Budget refusal preserves source bytes'
    if (Test-Path -LiteralPath ($path + '.prepared')) { throw 'Failed preparation left a pending copy.' }
    $checked++
    Write-Output "PASS: $checked row-break controls; legacy worksheet preparation also passed."
}
finally {
    # This directory was created above with a fresh GUID and contains test fixtures only.
    $resolved = [IO.Path]::GetFullPath($testRoot)
    $temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
    if (-not $resolved.StartsWith($temporaryRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notmatch '^row-break-spans-[a-f0-9]{32}$') {
        throw 'Unexpected test cleanup path.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
