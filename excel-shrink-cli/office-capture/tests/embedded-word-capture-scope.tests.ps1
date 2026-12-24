param([string]$WorkRoot = (Join-Path ([IO.Path]::GetTempPath()) ('embedded-word-scope-' + [Guid]::NewGuid().ToString('N'))))
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../EmbeddedWordCaptureScope.cs') -ReferencedAssemblies @('System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml')
if (Test-Path -LiteralPath $WorkRoot) { throw 'Fixture root already exists; preserve the prior attempt.' }
[void][IO.Directory]::CreateDirectory($WorkRoot)
$main = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
$rel = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships'
$package = 'http://schemas.openxmlformats.org/package/2006/relationships'
$baseObject = '<oleObjects><oleObject progId="Word.Document.8" shapeId="7" r:id="rOle"/></oleObjects>'
$cases = @(
    @{ Name = 'absent-auto-load'; Edit = ''; Expected = $true }
    @{ Name = 'explicit-false'; Edit = 'autoLoad="false"'; Expected = $true }
    @{ Name = 'explicit-zero'; Edit = 'autoLoad="0"'; Expected = $true }
    @{ Name = 'auto-load-true'; Edit = 'autoLoad="true"'; Expected = $false }
    @{ Name = 'auto-load-one'; Edit = 'autoLoad="1"'; Expected = $false }
    @{ Name = 'unknown-auto-load'; Edit = 'autoLoad="FALSE"'; Expected = $false }
    @{ Name = 'linked-object'; Edit = 'link="external.doc"'; Expected = $false }
    @{ Name = 'automatic-update'; Edit = 'oleUpdate="OLEUPDATE_ALWAYS"'; Expected = $false }
    @{ Name = 'unknown-attribute'; Edit = 'mystery="1"'; Expected = $false }
    @{ Name = 'other-program'; Edit = ''; Expected = $false }
    @{ Name = 'zero-shape'; Edit = ''; Expected = $false }
    @{ Name = 'external-relationship'; Edit = ''; Expected = $false }
    @{ Name = 'wrong-relationship-type'; Edit = ''; Expected = $false }
    @{ Name = 'missing-owner'; Edit = ''; Expected = $false }
    @{ Name = 'unknown-placement'; Edit = ''; Expected = $false }
    @{ Name = 'duplicate-relationship'; Edit = ''; Expected = $false }
    @{ Name = 'active-x'; Edit = ''; Expected = $false }
    @{ Name = 'wrong-content-type'; Edit = ''; Expected = $false }
    @{ Name = 'bad-magic'; Edit = ''; Expected = $false }
)
$results = @()
foreach ($case in $cases) {
    $object = $baseObject.Replace('<oleObject ', ('<oleObject ' + $case.Edit + ' '))
    if ($case.Name -eq 'other-program') { $object = $object.Replace('Word.Document.8', 'Excel.Sheet.8') }
    if ($case.Name -eq 'zero-shape') { $object = $object.Replace('shapeId="7"', 'shapeId="0"') }
    if ($case.Name -eq 'missing-owner') { $object = '<oleObjects/>' }
    if ($case.Name -eq 'unknown-placement') { $object = '<unknown>' + $object + '</unknown>' }
    $relationship = '<Relationship Id="rOle" Type="' + $rel + '/oleObject" Target="../embeddings/document.doc"/>'
    if ($case.Name -eq 'external-relationship') { $relationship = $relationship.Replace(' Target=', ' TargetMode="External" Target=') }
    if ($case.Name -eq 'wrong-relationship-type') { $relationship = $relationship.Replace('/oleObject"', '/image"') }
    if ($case.Name -eq 'duplicate-relationship') { $relationship += $relationship }
    $contentType = if ($case.Name -eq 'wrong-content-type') { 'application/octet-stream' } else { 'application/msword' }
    $parts = @{
        '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="doc" ContentType="' + $contentType + '"/></Types>'
        'xl/worksheets/sheet1.xml' = '<worksheet xmlns="' + $main + '" xmlns:r="' + $rel + '"><sheetData/>' + $object + '</worksheet>'
        'xl/worksheets/_rels/sheet1.xml.rels' = '<Relationships xmlns="' + $package + '">' + $relationship + '</Relationships>'
    }
    if ($case.Name -eq 'active-x') { $parts['xl/activeX/activeX1.bin'] = 'unqualified' }
    $path = Join-Path $WorkRoot ($case.Name + '.xlsx')
    $zip = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in $parts.Keys) {
            $bytes = [Text.Encoding]::UTF8.GetBytes($parts[$name])
            $stream = $zip.CreateEntry($name).Open()
            try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
        }
        $payload = New-Object byte[] 512
        [byte[]]$magic = @(0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1)
        if ($case.Name -ne 'bad-magic') { [Array]::Copy($magic, $payload, $magic.Length) }
        $stream = $zip.CreateEntry('xl/embeddings/document.doc').Open()
        try { $stream.Write($payload, 0, $payload.Length) } finally { $stream.Dispose() }
    } finally { $zip.Dispose() }
    $before = [IO.File]::ReadAllBytes($path)
    $zip = [IO.Compression.ZipFile]::OpenRead($path)
    try { $result = [EmbeddedWordCaptureScope]::Inspect($zip, $zip.GetEntry('xl/embeddings/document.doc')) }
    finally { $zip.Dispose() }
    if ($result.Bound -ne $case.Expected) { throw ('Unexpected metadata qualification: ' + $case.Name) }
    if ($case.Expected) {
        if ($result.Owners.Count -ne 1 -or $result.Owners[0].ShapeId -ne 7 -or $result.PayloadSha256.Length -ne 64) { throw 'Owner or payload binding missing.' }
        if ($result.Reason -ne 'passive_word_metadata_bound_activation_unverified') { throw 'Opaque activation limitation was lost.' }
    }
    if ([Convert]::ToBase64String($before) -cne [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))) { throw 'Read-only inspection mutated its fixture.' }
    $results += [ordered]@{ name = $case.Name; bound = $result.Bound; reason = $result.Reason }
}
$results | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $WorkRoot 'results.json') -Encoding UTF8
Write-Output ('PASS: ' + $results.Count + ' passive Word metadata controls; opaque activation remains unverified. Fixtures: ' + $WorkRoot)
