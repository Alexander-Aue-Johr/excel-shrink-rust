$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSHOME 'Modules/Microsoft.PowerShell.Utility/Microsoft.PowerShell.Utility.psd1') -Force
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path (Join-Path $PSScriptRoot '../UnusedPrintAliases.cs') -ReferencedAssemblies @(
    'System.IO.Compression', 'System.IO.Compression.FileSystem', 'System.Xml'
)

$spreadsheet = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
$extended = 'http://schemas.microsoft.com/office/spreadsheetml/2009/9/main'
$formulaNamespace = 'http://schemas.microsoft.com/office/excel/2006/main'
$relationships = 'http://schemas.openxmlformats.org/package/2006/relationships'
$fixture = Join-Path $PSScriptRoot 'fixtures/owned-sheet-cache-aliases.xlsx'
$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
$root = [IO.Path]::GetFullPath((Join-Path $temporaryBase ('deltasieve-owned-cache-tests-' + [Guid]::NewGuid().ToString('N'))))
New-Item -ItemType Directory -Path $root | Out-Null

function Identity([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Write-MutatedFixture([string]$Path, [string]$Part, [scriptblock]$Mutation) {
    $sourceArchive = [IO.Compression.ZipFile]::OpenRead($fixture)
    try {
        $outputArchive = [IO.Compression.ZipFile]::Open($Path, [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($entry in $sourceArchive.Entries) {
                $next = $outputArchive.CreateEntry($entry.FullName)
                $next.LastWriteTime = $entry.LastWriteTime
                $sourceStream = $entry.Open()
                try {
                    $targetStream = $next.Open()
                    try {
                        if ($entry.FullName -eq $Part) {
                            $document = New-Object Xml.XmlDocument
                            $document.PreserveWhitespace = $true
                            $document.XmlResolver = $null
                            $document.Load($sourceStream)
                            & $Mutation $document
                            $document.Save($targetStream)
                        } else {
                            $sourceStream.CopyTo($targetStream)
                        }
                    } finally { $targetStream.Dispose() }
                } finally { $sourceStream.Dispose() }
            }
        } finally { $outputArchive.Dispose() }
    } finally { $sourceArchive.Dispose() }
}

function Assert-Rejected([string]$Name, [string]$Part, [scriptblock]$Mutation, [string]$Reason) {
    $path = Join-Path $root ($Name + '.xlsx')
    Write-MutatedFixture $path $Part $Mutation
    $identity = Identity $path
    $result = [UnusedPrintAliases]::Prepare($path)
    if ($result.Status -ne 'rejected' -or $result.Reason -ne $Reason -or (Identity $path) -ne $identity) {
        throw "Expected an unchanged rejected input: $Name, $($result.Status), $($result.Reason)"
    }
}

try {
    $positive = Join-Path $root 'positive.xlsx'
    Copy-Item -LiteralPath $fixture -Destination $positive
    $result = [UnusedPrintAliases]::Prepare($positive)
    if ($result.Status -ne 'renamed_unused_aliases' -or
        $result.Reason -ne 'closed-owned-sheet-cache-name-dependencies-v10' -or
        $result.Renames.Count -ne 1 -or $result.OwnedScalarExpressions -ne 2 -or
        $result.OwnedSharedNodes -ne 2 -or $result.OwnedExtendedErrorComparisons -ne 1 -or
        $result.OwnedOverlappingSharedRectangles -ne 0) {
        throw 'The closed fixture did not enter the complete explicit-member domain.'
    }
    $reason = 'unresolved_owned_sheet_cache_dependencies'
    $sheet = 'xl/worksheets/sheet1.xml'
    Assert-Rejected 'ordinary-name' $sheet {
        param($document)
        $document.GetElementsByTagName('c', $spreadsheet) | Where-Object { $_.r -eq 'B5' } | ForEach-Object {
            $_.GetElementsByTagName('f', $spreadsheet)[0].InnerText = 'Print_Area'
        }
    } $reason
    Assert-Rejected 'master-name' $sheet {
        param($document)
        $document.GetElementsByTagName('f', $spreadsheet)[0].InnerText = 'Print_Area'
    } $reason
    Assert-Rejected 'explicit-follower-name' $sheet {
        param($document)
        $formula = $document.GetElementsByTagName('f', $spreadsheet)[1]
        $formula.RemoveAll()
        $formula.InnerText = 'Print_Area'
    } $reason
    Assert-Rejected 'duplicate-master' $sheet {
        param($document)
        $master = $document.GetElementsByTagName('f', $spreadsheet)[0]
        [void]$master.ParentNode.AppendChild($master.CloneNode($true))
    } $reason
    Assert-Rejected 'extended-dynamic-name' $sheet {
        param($document)
        $document.GetElementsByTagName('f', $formulaNamespace)[0].InnerText = 'INDIRECT("Print_"&"Area")'
    } $reason
    Assert-Rejected 'extended-wrong-owner' $sheet {
        param($document)
        $document.GetElementsByTagName('cfRule', $extended)[0].SetAttribute('type', 'cellIs')
    } $reason
    Assert-Rejected 'redirected-cache' 'xl/externalLinks/_rels/externalLink1.xml.rels' {
        param($document)
        $relationship = $document.GetElementsByTagName('Relationship', $relationships)[0]
        $relationship.SetAttribute('Target', $relationship.GetAttribute('Target') + '.redirected.xlsx')
    } $reason
    Assert-Rejected 'ambiguous-navigation' 'xl/worksheets/_rels/sheet1.xml.rels' {
        param($document)
        $document.GetElementsByTagName('Relationship', $relationships)[0].SetAttribute('Target', 'http://[s2l00];/')
    } 'unsupported_external_relationship'
    Write-Output 'Owned sheet/cache controls passed: one positive, eight unchanged rejections. No native Excel claim.'
} finally {
    $resolved = [IO.Path]::GetFullPath($root)
    if (-not $resolved.StartsWith($temporaryBase, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notmatch '^deltasieve-owned-cache-tests-[0-9a-f]{32}$' -or
        ((Get-Item -LiteralPath $resolved).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Refusing cleanup outside the owned temporary fixture directory.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
