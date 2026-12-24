$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../UnusedPrintAliases.cs') -ReferencedAssemblies @(
    'System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml'
)

function Assert-Equal($Actual, $Expected, [string]$Message) {
    if ($Actual -cne $Expected) { throw "$Message`: expected '$Expected', got '$Actual'" }
}

function Get-Identity([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Update-Part([string]$Path, [string]$Part, [scriptblock]$Change) {
    $package = [IO.Compression.ZipFile]::Open($Path, [IO.Compression.ZipArchiveMode]::Update)
    try {
        $entry = $package.GetEntry($Part)
        $text = ''
        if ($entry) {
            $reader = [IO.StreamReader]::new($entry.Open())
            try { $text = $reader.ReadToEnd() } finally { $reader.Dispose() }
            $entry.Delete()
        }
        $updated = & $Change $text
        $entry = $package.CreateEntry($Part)
        $writer = [IO.StreamWriter]::new($entry.Open(), [Text.UTF8Encoding]::new($false))
        try { $writer.Write($updated) } finally { $writer.Dispose() }
    }
    finally { $package.Dispose() }
}

$fixture = Join-Path $PSScriptRoot 'fixtures/empty-query-mashup.xlsx'
Assert-Equal (Get-Identity $fixture) '35bf603ece9e76b82132f938579349dc670e2827bab6c97ad5ab5683a52f18c1' 'Fixture identity'
$root = Join-Path ([IO.Path]::GetTempPath()) ('empty-query-aliases-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
try {
    $positive = Join-Path $root 'eligible.xlsx'
    Copy-Item -LiteralPath $fixture -Destination $positive
    $result = [UnusedPrintAliases]::Prepare($positive)
    Assert-Equal $result.Status 'renamed_unused_aliases' 'Known empty-query bundle is eligible'
    Assert-Equal $result.Reason 'closed-empty-query-mashup-name-dependencies-v9' 'Explicit protocol domain'
    Assert-Equal $result.IndependentEmptyQueryParts 3 'All three custom XML roles are inspected'
    Assert-Equal $result.EmptyQueryPartSha256.Count 3 'Three source part digests are exposed'
    Assert-Equal $result.Renames.Count 1 'One unused plain alias is renamed'

    $mutations = @(
        @{
            Name = 'unknown-custom-part'
            Part = 'customXml/unknown.xml'
            Change = { param($Text) '<unknown />' }
        },
        @{
            Name = 'changed-observed-payload'
            Part = 'customXml/item1.xml'
            Change = { param($Text) $Text + ' ' }
        },
        @{
            Name = 'second-owner'
            Part = 'xl/_rels/workbook.xml.rels'
            Change = {
                param($Text)
                [xml]$document = $Text
                $owner = $document.DocumentElement.SelectSingleNode('*[contains(@Type,"/customXml")]')
                $duplicate = $owner.CloneNode($true)
                $duplicate.SetAttribute('Id', 'secondEmptyQueryOwner')
                [void]$document.DocumentElement.AppendChild($duplicate)
                $document.OuterXml
            }
        },
        @{
            Name = 'other-datastore-consumer'
            Part = 'docProps/core.xml'
            Change = {
                param($Text)
                [xml]$document = $Text
                $consumer = $document.CreateElement('probe', 'urn:empty-query-test')
                $consumer.InnerText = '{27948A01-4BE8-4DD2-B468-CB3D6A838EC7}'
                [void]$document.DocumentElement.AppendChild($consumer)
                $document.OuterXml
            }
        }
    )
    foreach ($mutation in $mutations) {
        $path = Join-Path $root ($mutation.Name + '.xlsx')
        Copy-Item -LiteralPath $fixture -Destination $path
        Update-Part $path $mutation.Part $mutation.Change
        $identity = Get-Identity $path
        Assert-Equal ([UnusedPrintAliases]::Prepare($path)).Status 'rejected' $mutation.Name
        Assert-Equal (Get-Identity $path) $identity 'Rejected input remains unchanged'
    }
    Assert-Equal (Get-Identity $fixture) '35bf603ece9e76b82132f938579349dc670e2827bab6c97ad5ab5683a52f18c1' 'Source fixture remains unchanged'
    Write-Output 'Empty-query alias controls passed: one positive, four rejected packages. No native Excel claim.'
}
finally {
    $resolvedRoot = [IO.Path]::GetFullPath($root)
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
    if (-not $resolvedRoot.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolvedRoot) -notlike 'empty-query-aliases-*') {
        throw 'Test cleanup path is outside the owned temporary directory.'
    }
    Remove-Item -LiteralPath $resolvedRoot -Recurse -Force
}
