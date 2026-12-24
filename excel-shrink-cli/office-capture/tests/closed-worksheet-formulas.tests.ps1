$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -Path @((Join-Path $PSScriptRoot '../ClosedWorkbookFormula.cs'),
    (Join-Path $PSScriptRoot '../ClosedWorksheetFormulas.cs')) -ReferencedAssemblies @('System.Xml', 'System.Core')
$sheets = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
[void]$sheets.Add('Sheet1')

function Inspect-Body([string]$body) {
    $xml = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1">' + $body + '</row></sheetData></worksheet>'
    $stream = [IO.MemoryStream]::new([Text.Encoding]::UTF8.GetBytes($xml))
    try { return [ClosedWorksheetFormulas]::Inspect($stream, $sheets) }
    finally { $stream.Dispose() }
}
function Expect-Rejected([string]$body) {
    try { [void](Inspect-Body $body) }
    catch {
        if ($_.Exception.ToString().Contains('InvalidDataException')) { return }
        throw
    }
    throw "Unknown dependency accepted: $body"
}

$shared = '<c r="A1"><f t="shared" si="0" ref="A1:A2">SUM(B1:C1)</f><v>1</v></c><c r="A2"><f t="shared" si="0"/><v>2</v></c>'
$observed = Inspect-Body $shared
if ($observed.CellFormulas -ne 2 -or $observed.SharedMasters -ne 1 -or $observed.SharedFollowers -ne 1) {
    throw 'Shared formula evidence incomplete'
}
# Followers may precede their master in XML; closure must be checked at EOF.
[void](Inspect-Body '<c r="A2"><f t="shared" si="0"/></c><c r="A1"><f t="shared" si="0" ref="A1:A2">B1</f></c>')
$array = Inspect-Body '<c r="A1"><f t="array" ref="A1:A2">IF(B1:B2&gt;0,B1:B2)</f></c>'
if ($array.ArrayMasters -ne 1) { throw 'Array master not recorded' }
[void](Inspect-Body '<c r="A1"><f>SUM(B1:C1)</f></c>')

$rejected = @(
    '<c r="A1"><f t="shared" si="0"/></c>',
    '<c r="A1"><f t="shared" si="0" ref="A1:A2">B1</f></c><c r="A3"><f t="shared" si="0"/></c>',
    '<c r="A1"><f t="shared" si="0" ref="A1:A2">B1</f></c><c r="A2"><f t="shared" si="0" ref="A2:A2">B2</f></c>',
    '<c r="A1"><f t="shared" si="0" ref="A1">MyUdf()</f></c>',
    '<c r="A1"><f t="shared" si="-1" ref="A1">B1</f></c>',
    '<c r="A1"><f t="shared" si="0" ref="B1:B2">B1</f></c>',
    '<c r="A1"><f t="shared" si="0" ref="A1">B1</f></c><c r="A2"><f t="shared" si="1"/></c>',
    '<c r="A1"><f t="array" ref="B1">B1</f></c>',
    '<c r="A1"><f t="array" ref="A1:A2">CELL("filename")</f></c>',
    '<c r="A1"><f t="dataTable" ref="A1">B1</f></c>',
    '<c r="A1"><f ca="1">B1</f></c>',
    '<c r="A1"><f xmlns:q="urn:unknown" q:mode="1">B1</f></c>',
    '<c r="XFE1"><f>B1</f></c>',
    '<c r="A1"><f>B1</f><f>B2</f></c>',
    '<c r="A1"><f><nested>B1</nested></f></c>',
    '<c r="A1"/><f>B1</f>',
    '<c r="A1"><wrapper><f>B1</f></wrapper></c>',
    '<c r="A1"><f xmlns="urn:unknown">B1</f></c>',
    '<extLst/>',
    '<formula1>SUM(A1)</formula1><formula2>INDIRECT("A1")</formula2>',
    '<cfvo type="formula" val="MyUdf()"/>'
)
foreach ($body in $rejected) { Expect-Rejected $body }
$auxiliary = Inspect-Body '<formula1>SUM(A1)</formula1><formula2>SUM(B1)</formula2><cfvo type="formula" val="SUM(C1)"/>'
if ($auxiliary.AuxiliaryFormulas -ne 3) { throw 'Adjacent auxiliary formulas were skipped' }
Write-Output "Closed worksheet formula tests passed: shared/array/ordinary positives and $($rejected.Count) rejections."
