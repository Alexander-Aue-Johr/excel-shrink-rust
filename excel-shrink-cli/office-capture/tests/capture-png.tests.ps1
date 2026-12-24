$ErrorActionPreference = 'Stop'
Add-Type -Path (Join-Path $PSScriptRoot '../CapturePng.cs')
$valid = [Convert]::FromBase64String('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC')
$path = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString('N') + '.png')
try {
    [IO.File]::WriteAllBytes($path, $valid)
    if (-not [CapturePng]::IsCompleteFile($path)) { throw 'Valid PNG rejected' }
    $invalidCrc = [byte[]]$valid.Clone()
    $invalidCrc[45] = $invalidCrc[45] -bxor 1
    # Reproduce the observed malformed ending: a declared 65,524-byte IDAT
    # followed immediately by the CRC of empty IDAT and a valid IEND suffix.
    $falseEnding = [byte[]]($valid[0..($valid.Length - 13)] +
        @(0,0,255,244,73,68,65,84,53,175,6,30) + $valid[($valid.Length - 12)..($valid.Length - 1)])
    $cases = @(
        @{name='nonempty junk'; bytes=[byte[]](1,2,3)},
        @{name='checksum mismatch'; bytes=$invalidCrc},
        @{name='truncated ending'; bytes=[byte[]]$valid[0..($valid.Length - 2)]},
        @{name='extra trailing data'; bytes=[byte[]]($valid + @(0))},
        @{name='truncated IDAT with IEND suffix'; bytes=$falseEnding}
    )
    foreach ($case in $cases) {
        [IO.File]::WriteAllBytes($path, $case.bytes)
        if ([CapturePng]::IsCompleteFile($path)) { throw "Invalid PNG accepted: $($case.name)" }
    }
    [IO.File]::WriteAllBytes($path, $valid)
    $writer = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        if ([CapturePng]::IsCompleteFile($path)) { throw 'Active writer was ignored' }
    } finally { $writer.Dispose() }
    if (-not [CapturePng]::IsCompleteFile($path)) { throw 'Closed writer prevented reuse' }
    if ([CapturePng]::IsCompleteFile($path + '.missing')) { throw 'Missing image accepted' }
    'Complete PNG, malformed chunks, checksums, ending, writer ownership and missing image tests passed.'
} finally {
    if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
}
