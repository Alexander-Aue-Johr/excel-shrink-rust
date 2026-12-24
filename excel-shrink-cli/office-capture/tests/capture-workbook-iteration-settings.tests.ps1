$ErrorActionPreference = 'Stop'
Add-Type -Path (Join-Path $PSScriptRoot '../CaptureWorkbookSession.cs') -ReferencedAssemblies @(
    'System', 'System.Core', 'System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml'
)

$root = Join-Path ([IO.Path]::GetTempPath()) ('iteration-settings-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$read = [CaptureWorkbookSession].GetMethod('ReadStoredIterationSettings', [Reflection.BindingFlags]'NonPublic,Static')
$namespace = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'

function Read-Fixture([string]$Body) {
    $path = Join-Path $root ([Guid]::NewGuid().ToString('N') + '.xlsx')
    $package = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        $entry = $package.CreateEntry('xl/workbook.xml')
        $writer = [IO.StreamWriter]::new($entry.Open(), [Text.UTF8Encoding]::new($false))
        try { $writer.Write($Body) } finally { $writer.Dispose() }
    } finally { $package.Dispose() }
    return $read.Invoke($null, [object[]]@([string]$path, [int]100, [double]0.001))
}

function Assert-Rejected([string]$Body, [Type]$Expected) {
    try { [void](Read-Fixture $Body) }
    catch {
        if ($_.Exception.GetBaseException().GetType() -ne $Expected) { throw }
        return
    }
    throw 'Invalid calculation metadata was accepted.'
}

try {
    $explicit = Read-Fixture "<workbook xmlns='$namespace'><calcPr iterate='1' iterateCount='7' iterateDelta='0.125'/></workbook>"
    if (-not $explicit.Enabled -or $explicit.MaximumIterations -ne 7 -or $explicit.MaximumChange -ne 0.125) {
        throw 'Stored iteration settings were not preserved.'
    }
    $defaults = Read-Fixture "<workbook xmlns='$namespace'><calcPr/></workbook>"
    if ($defaults.Enabled -or $defaults.MaximumIterations -ne 100 -or $defaults.MaximumChange -ne 0.001) {
        throw 'Absent settings did not use the fixed session defaults.'
    }
    $disabled = Read-Fixture "<workbook xmlns='$namespace'><calcPr iterate='false' iterateCount='3' iterateDelta='0'/></workbook>"
    if ($disabled.Enabled -or $disabled.MaximumIterations -ne 3 -or $disabled.MaximumChange -ne 0) {
        throw 'Explicit disabled iteration or exact-change threshold was lost.'
    }
    Assert-Rejected "<workbook xmlns='$namespace'><calcPr/><calcPr/></workbook>" ([IO.InvalidDataException])
    Assert-Rejected "<workbook xmlns='$namespace'><calcPr iterate='yes'/></workbook>" ([FormatException])
    Assert-Rejected "<workbook xmlns='$namespace'><calcPr iterateCount='0'/></workbook>" ([IO.InvalidDataException])
    Assert-Rejected "<workbook xmlns='$namespace'><calcPr iterateDelta='NaN'/></workbook>" ([IO.InvalidDataException])
    Assert-Rejected "<workbook xmlns='urn:unknown'><calcPr/></workbook>" ([IO.InvalidDataException])
    Assert-Rejected "<!DOCTYPE workbook [<!ENTITY x '1'>]><workbook xmlns='$namespace'><calcPr iterate='&x;'/></workbook>" ([Xml.XmlException])
} finally {
    $absolute = [IO.Path]::GetFullPath($root)
    if ([IO.Path]::GetDirectoryName($absolute) -ne [IO.Path]::GetTempPath().TrimEnd('\')) {
        throw 'Unexpected test cleanup directory.'
    }
    [IO.Directory]::Delete($absolute, $true)
}
Write-Output 'Stored iteration settings and invalid-metadata checks passed without Excel.'
