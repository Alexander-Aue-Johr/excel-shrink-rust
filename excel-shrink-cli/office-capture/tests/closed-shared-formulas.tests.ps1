$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../UnusedPrintAliases.cs') -ReferencedAssemblies @('System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml')
$method = [UnusedPrintAliases].GetMethod('IndependentSharedFormulaNodes', [Reflection.BindingFlags]'Static,NonPublic')
$namespace = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
$script:tested = 0

function Assert-Group([string]$body, [int]$expected, [string]$part = 'xl/worksheets/sheet1.xml') {
    $document = New-Object Xml.XmlDocument
    $document.LoadXml('<worksheet xmlns="' + $namespace + '"><sheetData>' + $body + '</sheetData></worksheet>')
    $result = $method.Invoke($null, @($document.PSObject.BaseObject, $part))
    if ($result.Count -ne $expected) { throw "Unexpected shared-group closure ($expected): $body" }
    $script:tested++
}

$vertical = '<row r="1"><c r="A1"><f t="shared" si="0" ref="A1:A2">B1+B2</f></c></row><row r="2"><c r="A2"><f t="shared" si="0"/></c></row>'
$horizontal = '<row r="1"><c r="A1"><f t="shared" si="0" ref="A1:B1">ROUND(A3/A4*100,1)</f></c><c r="B1"><f t="shared" si="0"/></c></row>'
Assert-Group $vertical 2
Assert-Group $horizontal 2
Assert-Group ($vertical.Replace('si="0"', 'si="4294967295"')) 2
Assert-Group ($vertical.Replace('B1+B2', 'SUM(B1:B2)')) 2
Assert-Group '' 0
Assert-Group $vertical 0 'xl/charts/chart1.xml'
Assert-Group ($vertical.Replace('B1+B2', 'Print_Area')) 0
Assert-Group ($vertical.Replace('B1+B2', 'INDIRECT("B1")')) 0
Assert-Group ($vertical.Replace('B1+B2', 'Sheet2!B1')) 0
Assert-Group ($vertical.Replace('B1+B2', '')) 0
Assert-Group ($vertical.Replace('ref="A1:A2"', '')) 0
# Empty gaps do not introduce name dependencies; stored values or formulas do.
Assert-Group ($vertical.Replace('ref="A1:A2"', 'ref="A1:B2"')) 2
Assert-Group ($vertical.Replace('ref="A1:A2"', 'ref="A1:A3"')) 2
$withGap = $vertical.Replace('ref="A1:A2"', 'ref="A1:A3"')
Assert-Group ($withGap + '<row r="3"><c r="A3" s="0"/></row>') 2
Assert-Group ($withGap + '<row r="3"><c r="A3"><v>1</v></c></row>') 0
Assert-Group ($withGap + '<row r="3"><c r="A3"><f>Print_Area</f></c></row>') 0
Assert-Group ($withGap + '<row r="3"><c r="A3" t="inlineStr"><is><t>value</t></is></c></row>') 0
Assert-Group ($withGap + '<row r="3"><c r="A3" unknown="1"/></row>') 0
Assert-Group ($vertical.Replace('ref="A1:A2"', 'ref="A2:A1"')) 0
Assert-Group ($vertical.Replace('ref="A1:A2"', 'ref="A1:A1048577"')) 0
Assert-Group ($vertical.Replace('ref="A1:A2"', 'ref="XFE1:XFE2"')) 0
Assert-Group ($vertical.Replace('r="A2"', 'r="A1"')) 0
Assert-Group ($vertical.Replace('r="A2"', 'r="A3"')) 0
Assert-Group ($vertical.Replace('r="A1"', 'r="A2"').Replace('r="A2"><f t="shared" si="0"/>', 'r="A1"><f t="shared" si="0"/>')) 0
Assert-Group ($vertical.Replace('si="0"', 'si="-1"')) 0
Assert-Group ($vertical.Replace('si="0"', 'si="4294967296"')) 0
Assert-Group ($vertical.Replace('si="0"', 'si=" 0"')) 0
Assert-Group ($vertical.Replace('si="0"', '')) 0
Assert-Group ($vertical.Replace('ref="A1:A2"', 'ref="A1:A2" unknown="1"')) 0
Assert-Group ($vertical.Replace('<f t="shared" si="0"/>', '<f t="shared" si="0" ref="A1:A2"/>')) 0
Assert-Group ($vertical.Replace('<f t="shared" si="0"/>', '<f t="shared" si="0">B2</f>')) 0
Assert-Group ($vertical.Replace('<f t="shared" si="0"/>', '<f t="shared" si="1"/>')) 0
Assert-Group ($vertical.Replace('B1+B2', '<unknown/>')) 0
Assert-Group ($vertical.Replace('</c>', '<f>1</f></c>')) 0
Assert-Group ($vertical.Replace('<row ', '<extension><row ').Replace('</row>', '</row></extension>')) 0

Assert-Group ($vertical.Replace('<row r="2">', '<row r="3">')) 0
Assert-Group ($vertical.Replace('<row r="2">', '<row>')) 0
Assert-Group ($vertical.Replace('<row r="2">', '<row r=" 2">')) 0

$members = New-Object Text.StringBuilder
for ($row = 1; $row -le 4096; $row++) {
    if ($row -eq 1) { $formula = '<f t="shared" si="0" ref="A1:A4096">B1</f>' }
    else { $formula = '<f t="shared" si="0"/>' }
    [void]$members.Append('<row r="' + $row + '"><c r="A' + $row + '">' + $formula + '</c></row>')
}
Assert-Group $members.ToString() 4096
Assert-Group ($members.ToString().Replace('ref="A1:A4096"', 'ref="A1:A4097"') + '<row r="4097"><c r="A4097"><f t="shared" si="0"/></c></row>') 0

Write-Output ("Shared-group controls passed: " + $script:tested)
