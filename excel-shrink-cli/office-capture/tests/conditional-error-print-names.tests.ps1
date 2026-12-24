$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../UnusedPrintAliases.cs') -ReferencedAssemblies @('System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml')
$predicate = [UnusedPrintAliases].GetMethod('IsIndependentErrorPredicate', [Reflection.BindingFlags]'Static,NonPublic')
if ($null -eq $predicate) { throw 'Private predicate missing.' }
$ns = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
$script:tested = 0

function New-FormulaNode([string]$text, [string]$type = 'containsErrors') {
    $document = New-Object Xml.XmlDocument
    $formatting = $document.CreateElement('conditionalFormatting', $ns)
    [void]$document.AppendChild($formatting)
    $rule = $document.CreateElement('cfRule', $ns)
    $rule.SetAttribute('type', $type)
    [void]$formatting.AppendChild($rule)
    $formula = $document.CreateElement('formula', $ns)
    $formula.InnerText = $text
    [void]$rule.AppendChild($formula)
    return ,$formula
}

function Assert-Predicate($node, [bool]$expected, [string]$description, [string]$part = 'xl/worksheets/sheet1.xml') {
    $actual = [bool]$predicate.Invoke($null, @($node.PSObject.BaseObject, $part))
    if ($actual -ne $expected) { throw "Unexpected closure for $description" }
    $script:tested++
}

foreach ($cell in @('A1', '$C$5', '$XFD1048576', 'XFD$1048576')) {
    Assert-Predicate (New-FormulaNode "ISERROR($cell)") $true "valid local cell $cell"
}
foreach ($formula in @('ISERROR(Print_Area)', 'ISERROR(INDIRECT("A1"))', 'ISERROR(Sheet1!A1)', 'ISERROR([1]Sheet1!A1)', 'ISERROR(A1:B2)', 'ISERROR(A0)', 'ISERROR(A1048577)', 'ISERROR(XFE1)', 'ISERROR(AAAA1)', 'ISERROR(A1)+1', 'ISERROR(A1) ', 'iserror(A1)', 'ISERROR(A1,A2)', 'ISERROR()', 'ISERROR(_x0050_rint_Area)')) {
    Assert-Predicate (New-FormulaNode $formula) $false $formula
}
Assert-Predicate (New-FormulaNode 'ISERROR(A1)' 'expression') $false 'different CF rule type'
Assert-Predicate (New-FormulaNode 'ISERROR(A1)') $false 'chart part' 'xl/charts/chart1.xml'
$node = New-FormulaNode 'ISERROR(A1)'
$node.SetAttribute('unknown', '1')
Assert-Predicate $node $false 'unknown formula attribute'
$node = New-FormulaNode 'ISERROR(A1)'
[void]$node.AppendChild($node.OwnerDocument.CreateElement('child', $ns))
Assert-Predicate $node $false 'non-text formula child'
$document = New-Object Xml.XmlDocument
$document.LoadXml('<conditionalFormatting><cfRule type="containsErrors"><formula>ISERROR(A1)</formula></cfRule></conditionalFormatting>')
Assert-Predicate $document.DocumentElement.FirstChild.FirstChild $false 'unknown namespace'
$document.LoadXml('<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><formula>ISERROR(A1)</formula></worksheet>')
Assert-Predicate $document.DocumentElement.FirstChild $false 'wrong owner'
Write-Output ("Conditional error-name predicate controls passed: " + $script:tested)
