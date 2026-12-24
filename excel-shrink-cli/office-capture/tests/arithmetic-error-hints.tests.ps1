$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../CaptureWorkbook.cs') `
    -ReferencedAssemblies @('System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml')

function New-ArithmeticFixture([string]$path, [string]$formula, [string]$attributes = 'ca="1"',
    [string]$cached = '#NAME?') {
    $escaped = [Security.SecurityElement]::Escape($formula)
    $parts = @{
        '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>'
        'xl/workbook.xml' = '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets><sheet name="Sheet1"/><sheet name="Joe&apos;s sheet"/></sheets></workbook>'
        'xl/worksheets/sheet1.xml' = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="2"><c r="M2" t="e"><f ' + $attributes + '>' + $escaped + '</f><v>' + $cached + '</v></c></row></sheetData></worksheet>'
        'retained.bin' = 'unchanged'
    }
    $archive = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in $parts.Keys) {
            $stream = $archive.CreateEntry($name).Open()
            try {
                $bytes = [Text.Encoding]::UTF8.GetBytes($parts[$name])
                $stream.Write($bytes, 0, $bytes.Length)
            } finally { $stream.Dispose() }
        }
    } finally { $archive.Dispose() }
}

function Read-ArithmeticPart([string]$path, [string]$part) {
    $archive = [IO.Compression.ZipFile]::OpenRead($path)
    try {
        $reader = [IO.StreamReader]::new($archive.GetEntry($part).Open())
        try { $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $archive.Dispose() }
}

$root = Join-Path ([IO.Path]::GetTempPath()) ('arithmetic-hints-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
try {
    $index = 0
    foreach ($formula in @('J2-K2+0.01', '(J2-K2+Sheet1!N2)/3',
        "'Joe''s sheet'!`$A`$1+-2", 'A1*2/3', 'A1+1.5E-3', '-(A1+2)', 'XFD1048576-A1')) {
        $path = Join-Path $root ((++$index).ToString() + '.xlsx')
        New-ArithmeticFixture $path $formula
        [xml]$expected = Read-ArithmeticPart $path 'xl/worksheets/sheet1.xml'
        $expected.worksheet.sheetData.row.c.f.RemoveAttribute('ca')
        $result = [CaptureWorkbook]::PrepareKnownXllErrorHints($path)
        if ($result.ClearedHints -ne 1 -or $result.ArithmeticHints -ne 1) { throw "Not prepared: $formula" }
        [xml]$actual = Read-ArithmeticPart $path 'xl/worksheets/sheet1.xml'
        if ($actual.OuterXml -cne $expected.OuterXml) { throw "Unexpected XML changes: $formula" }
        if ((Read-ArithmeticPart $path 'retained.bin') -cne 'unchanged') { throw 'Other payload changed' }
        $before = [IO.File]::ReadAllBytes($path)
        if (([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints -ne 0) { throw 'Not idempotent' }
        if ([Convert]::ToBase64String($before) -cne [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))) { throw 'No-op rewrote package' }
    }
    foreach ($formula in @('RAND()', 'NOW()', 'A1+RAND()', 'INDIRECT("A1")', 'SUM(A1)',
        '_xll.EURO(A1,A2,A3,A4,A5,A6,A7,A8)', 'Unknown!A1', '[x.xlsx]Sheet1!A1',
        'A1:B2', 'A1 A2', 'A1+', '(A1', 'A1)', 'A1&"text"', 'A1;A2', '1+2',
        'XFE1', 'A1048577', 'A0', '*A1', 'A1(2)', '', ('(' * 65 + 'A1' + ')' * 65))) {
        $path = Join-Path $root ((++$index).ToString() + '.xlsx')
        New-ArithmeticFixture $path $formula
        $before = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
        if (([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints -ne 0) { throw "Unexpected preparation: $formula" }
        if ($before -cne [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))) { throw 'Rejected input changed' }
    }
    foreach ($attributes in @('ca="0"', 'ca="1" t="shared" si="0"', 'ca="1" t="array" ref="M2:M3"')) {
        $path = Join-Path $root ((++$index).ToString() + '.xlsx')
        New-ArithmeticFixture $path 'A1+2' $attributes
        if (([CaptureWorkbook]::PrepareKnownXllErrorHints($path)).ClearedHints -ne 0) { throw "Unexpected attributes accepted: $attributes" }
    }
    Write-Output "Arithmetic error-hint fixtures passed ($index cases). FullRebuild remains independently required."
} finally {
    $resolvedRoot = [IO.Path]::GetFullPath($root)
    $resolvedTemp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
    if (-not $resolvedRoot.StartsWith($resolvedTemp, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolvedRoot) -notmatch '^arithmetic-hints-[0-9a-f]{32}$') {
        throw 'Fixture cleanup target escaped its temporary directory.'
    }
    [IO.Directory]::Delete($root, $true)
}
