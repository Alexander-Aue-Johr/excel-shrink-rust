# Reuse the package fixtures and run the unchanged arithmetic regression cases.
. (Join-Path $PSScriptRoot 'arithmetic-error-hints.tests.ps1')
$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temporaryRoot ('legacy-date-hints-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$index = 0
try {
    foreach ($formula in @('_xludf.EOMONTH(A1,0)+1', '_xludf.EOMONTH(B38,0)-B38+1',
        '_xludf.EOMONTH($A$1,0)-$A$1+1', '_xludf.EOMONTH(XFD1048576,0)+1')) {
        $path = Join-Path $root ((++$index).ToString() + '.xlsx')
        New-ArithmeticFixture $path $formula
        [xml]$expected = Read-ArithmeticPart $path 'xl/worksheets/sheet1.xml'
        $expected.worksheet.sheetData.row.c.f.RemoveAttribute('ca')
        $result = [CaptureWorkbook]::PrepareKnownXllErrorHints($path)
        if ($result.ClearedHints -ne 1 -or $result.LegacyDateHints -ne 1 -or $result.ArithmeticHints -ne 0) {
            throw "Incorrect date/arithmetic preparation counts: $formula"
        }
        [xml]$actual = Read-ArithmeticPart $path 'xl/worksheets/sheet1.xml'
        if ($actual.OuterXml -cne $expected.OuterXml) { throw 'Date preparation changed more than ca.' }
        if ((Read-ArithmeticPart $path 'retained.bin') -cne 'unchanged') { throw 'Other payload changed.' }
        $before = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
        if (([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints -ne 0) { throw 'Date preparation not idempotent.' }
        if ($before -cne [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))) { throw 'No-op rewrote package.' }
    }
    foreach ($formula in @('_xludf.EOMONTH(A1,1)+1', '_xludf.EOMONTH(A1,0)',
        '_xludf.EOMONTH(A1,0)+2', '_xludf.EOMONTH(A1,0)-B1+1',
        '_xludf.EOMONTH(Sheet1!A1,0)+1', '_xludf.EOMONTH([other.xlsx]Sheet1!A1,0)+1',
        '_xludf.EOMONTH(A1+RAND(),0)+1', '_xludf.EOMONTH(A1,0)+1+RAND()',
        '_xludf.EOMONTH(XFE1,0)+1', '_xludf.EOMONTH(A1048577,0)+1',
        '_xludf.EOMONTH(A0,0)+1', 'EOMONTH(A1,0)+1', '_xludf.OTHER(A1,0)+1')) {
        $path = Join-Path $root ((++$index).ToString() + '.xlsx')
        New-ArithmeticFixture $path $formula
        $before = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
        if (([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints -ne 0) { throw "Unknown date expression accepted: $formula" }
        if ($before -cne [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))) { throw 'Rejected expression changed.' }
    }
    foreach ($attributes in @('ca="0"', 'ca="1" t="shared" si="0"', 'ca="1" t="array" ref="M2:M3"')) {
        $path = Join-Path $root ((++$index).ToString() + '.xlsx')
        New-ArithmeticFixture $path '_xludf.EOMONTH(A1,0)+1' $attributes
        if (([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints -ne 0) { throw 'Unsupported date formula attributes accepted.' }
    }
    $path = Join-Path $root ((++$index).ToString() + '.xlsx')
    New-ArithmeticFixture $path '_xludf.EOMONTH(A1,0)+1' 'ca="1"' '#VALUE!'
    if (([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints -ne 0) { throw 'Different cached error accepted.' }
    Write-Output "PASS: $index legacy date package cases; only two exact local expressions, no native calculation claim."
} finally {
    $resolved = [IO.Path]::GetFullPath($root)
    if (-not $resolved.StartsWith($temporaryRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notmatch '^legacy-date-hints-[0-9a-f]{32}$') {
        throw 'Unexpected date fixture cleanup target.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
