$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../UnusedPrintAliases.cs') -ReferencedAssemblies @('System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml')
$reader = [UnusedPrintAliases].GetNestedType(
    'LocalExpressionReader', [Reflection.BindingFlags]'NonPublic'
)
$accepts = $reader.GetMethod('Accepts', [Reflection.BindingFlags]'Public,Static')
if ($null -eq $accepts) { throw 'Private dependency reader missing.' }
$script:positiveCount = 0
$script:negativeCount = 0

function Assert-Expression([string]$expression, [bool]$expected) {
    $actual = [bool]$accepts.Invoke($null, @($expression))
    if ($actual -ne $expected) {
        throw "Unexpected name-dependency closure: $expression"
    }
    if ($expected) { $script:positiveCount++ } else { $script:negativeCount++ }
}

$positive = @(
    '+G12+H12+I12',
    'SUM(D5:D20)',
    'SUM(G83-N83)',
    'ROUND(C11/C17*100,1)',
    'IF(LEFT(A1967,9)="Landkreis","Wahr",IF(LEFT(A1967,9)="Kreisfrei","WAHR","FALSCH"))',
    'IF(ISERROR(C5),"a""b",LEFT(D5,9))',
    'ISERROR($XFD$1048576)',
    '1.2E-3*(A1+B2)',
    '"Print_"&"Area"',
    '(A1-B2)^2%',
    'SUM(A1,A2,A3,4)',
    'IF(A1<>B1,2,3)',
    'IF(A1>=B1,2)',
    ' SUM ( A1 : B2 ) ',
    '""""'
)
foreach ($expression in $positive) { Assert-Expression $expression $true }

$negative = @(
    'Print_Area', '_x0050_rint_Area', 'ISERROR(Print_Area)',
    'INDIRECT("A1")', 'EVALUATE("A1")', 'OFFSET(A1,0,0)',
    'CELL("filename")', 'NOW()', 'RAND()', "'Sheet1'!A1",
    '[1]Sheet1!A1', 'Table1[Column]', 'XFE1', 'A1048577',
    'A0', '$A$0', 'AAAA1', '1A1', 'C5C6',
    'SUM()', 'ROUND(A1)', 'ISERROR(A1,A2)', 'IF(A1,1,2,3)',
    'LEFT(A1,1,2)', 'UNKNOWN(A1)', 'ROUND(A1,)', 'SUM(A1,)',
    'SUM(A1:B2:C3)', 'A1 B1', 'SUM(A1;;B1)', 'A1++',
    '(A1', 'A1)', 'SUM(A1))', 'A1..2', '1.2.3',
    'SUM(A1)&INDIRECT("B1")', 'IF(1,INDIRECT("Print_"&"Area"),0)',
    'sum(A1:A2)', '\Foo', '"abc', '"""', ''
)
foreach ($expression in $negative) { Assert-Expression $expression $false }

Assert-Expression (('(' * 64) + 'A1' + (')' * 64)) $true
Assert-Expression (('(' * 65) + 'A1' + (')' * 65)) $false
Assert-Expression ('"' + ('a' * 65535) + '"') $false
Assert-Expression ([string]::Join('+', [string[]](1..2048 | ForEach-Object { 'A1' }))) $true
Assert-Expression ([string]::Join('+', [string[]](1..2049 | ForEach-Object { 'A1' }))) $false
Assert-Expression ('SUM(' + [string]::Join(',', [string[]](1..255 | ForEach-Object { 'A1' })) + ')') $true
Assert-Expression ('SUM(' + [string]::Join(',', [string[]](1..256 | ForEach-Object { 'A1' })) + ')') $false


$predicate = [UnusedPrintAliases].GetMethod('IsIndependentLocalFormula', [Reflection.BindingFlags]'Static,NonPublic')
$planType = [UnusedPrintAliases].GetNestedType('Plan', [Reflection.BindingFlags]'NonPublic')
$plan = [Activator]::CreateInstance($planType, $true)
$script:tested = 0
$namespace = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'

function Assert-Owner([string]$xml, [bool]$expected, [string]$part = 'xl/worksheets/sheet1.xml') {
    $document = New-Object Xml.XmlDocument
    $document.LoadXml($xml)
    $node = $document.SelectSingleNode('//*[local-name()="f" or local-name()="formula"]')
    $actual = [bool]$predicate.Invoke($null, @($node.PSObject.BaseObject, $part, $plan))
    if ($actual -ne $expected) { throw "Unexpected formula owner closure: $xml" }
    $script:tested++
}

$cell = '<worksheet xmlns="' + $namespace + '"><sheetData><row r="1"><c r="A1"><f>SUM(B1:C1)</f></c></row></sheetData></worksheet>'
Assert-Owner $cell $true
Assert-Owner ($cell.Replace('<f>', '<f t="shared" si="0" ref="A1:A2">')) $false
Assert-Owner ($cell.Replace('<f>', '<f unknown="1">')) $false
Assert-Owner ($cell.Replace('SUM(B1:C1)', 'Print_Area')) $false
Assert-Owner ($cell.Replace('SUM(B1:C1)', 'INDIRECT("B1")')) $false
Assert-Owner ($cell.Replace('SUM(B1:C1)', 'SUM(Sheet2!B1:C1)')) $false
Assert-Owner ($cell.Replace('SUM(B1:C1)', '<unknown/>')) $false
Assert-Owner ($cell.Replace('<sheetData>', '<extension><sheetData>').Replace('</sheetData>', '</sheetData></extension>')) $false
Assert-Owner ($cell.Replace($namespace, 'urn:unknown')) $false
Assert-Owner ($cell.Replace('<worksheet ', '<chartsheet ').Replace('</worksheet>', '</chartsheet>')) $false
Assert-Owner $cell $false 'xl/charts/chart1.xml'
Assert-Owner $cell $false 'xl/workbook.xml'

foreach ($type in @('expression', 'cellIs', 'containsErrors')) {
    $cf = '<worksheet xmlns="' + $namespace + '"><conditionalFormatting sqref="A1"><cfRule type="' + $type + '"><formula>IF(LEFT(A1,9)="Landkreis",1,0)</formula></cfRule></conditionalFormatting></worksheet>'
    Assert-Owner $cf $true
    Assert-Owner ($cf.Replace('<formula>', '<formula unknown="1">')) $false
    Assert-Owner ($cf.Replace('type="' + $type + '"', 'type="unknown"')) $false
    Assert-Owner ($cf.Replace('<conditionalFormatting ', '<extension><conditionalFormatting ').Replace('</conditionalFormatting>', '</conditionalFormatting></extension>')) $false
}


Write-Output ("Local expression controls passed: " + $script:positiveCount + " positive, " + $script:negativeCount + " negative, " + $script:tested + " owner cases.")
