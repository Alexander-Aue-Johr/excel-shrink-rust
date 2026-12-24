# Package-only ownership logic. Native coexistence must be qualified separately.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$script:encoding = [Text.UTF8Encoding]::new($false, $true)
$script:relationships = 'http://schemas.openxmlformats.org/package/2006/relationships'
$script:documentRelationships = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships'
$script:paneType = 'http://schemas.microsoft.com/office/2011/relationships/webextensiontaskpanes'
$script:extensionType = 'http://schemas.microsoft.com/office/2011/relationships/webextension'
$script:paneNamespace = 'http://schemas.microsoft.com/office/webextensions/taskpanes/2010/11'
$script:extensionNamespace = 'http://schemas.microsoft.com/office/webextensions/webextension/2010/11'
$script:contentNamespace = 'http://schemas.openxmlformats.org/package/2006/content-types'

function Read-PackageXml($Archive, [string]$Part) {
    $entry = $Archive.GetEntry($Part)
    if ($null -eq $entry -or $entry.Length -gt 16MB) { throw "Missing or oversized metadata: $Part" }
    $settings = [Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $settings.MaxCharactersInDocument = 16MB
    $stream = $entry.Open()
    $reader = [Xml.XmlReader]::Create($stream, $settings)
    try {
        $document = [Xml.XmlDocument]::new()
        $document.XmlResolver = $null
        $document.Load($reader)
        return ,$document
    } finally { $reader.Dispose(); $stream.Dispose() }
}

function Resolve-PackageTarget([string]$Source, $Relation, [switch]$AllowFragment) {
    if ($Relation.GetAttribute('TargetMode')) { throw 'External taskpane relationships are not supported.' }
    $target = $Relation.GetAttribute('Target')
    if (-not $target -or $target.Contains('\')) { throw 'Invalid taskpane relationship target.' }
    $base = [Uri]::new('http://package.invalid/' + $Source)
    $resolved = [Uri]::new($base, $target)
    if ($resolved.Host -ne 'package.invalid' -or $resolved.Scheme -ne 'http' -or $resolved.Query -or
        ($resolved.Fragment -and -not $AllowFragment)) {
        throw 'Taskpane target leaves the package.'
    }
    return [Uri]::UnescapeDataString($resolved.AbsolutePath).TrimStart('/')
}

function Read-PanePackage($Archive) {
    $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($entry in $Archive.Entries) {
        if (-not $names.Add($entry.FullName)) { throw 'Duplicate package entry.' }
    }
    $root = Read-PackageXml $Archive '_rels/.rels'
    $types = Read-PackageXml $Archive '[Content_Types].xml'
    if ($root.DocumentElement.LocalName -ne 'Relationships' -or $root.DocumentElement.NamespaceURI -ne $script:relationships -or
        $types.DocumentElement.LocalName -ne 'Types' -or $types.DocumentElement.NamespaceURI -ne $script:contentNamespace) {
        throw 'Invalid package metadata root.'
    }
    $typeParts = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($node in $types.DocumentElement.ChildNodes) {
        if ($node.NodeType -eq [Xml.XmlNodeType]::Element -and $node.LocalName -eq 'Override' -and
            -not $typeParts.Add($node.GetAttribute('PartName'))) { throw 'Duplicate content type.' }
    }
    $paneRelations = @($root.DocumentElement.ChildNodes | Where-Object {
        $_.NodeType -eq [Xml.XmlNodeType]::Element -and $_.GetAttribute('Type') -eq $script:paneType
    })
    if ($paneRelations.Count -gt 1) { throw 'Ambiguous taskpane container.' }
    $panePart = 'xl/webextensions/taskpanes.xml'
    $existing = $paneRelations.Count -eq 1
    if ($existing) { $panePart = Resolve-PackageTarget '' $paneRelations[0] }
    $directory = $panePart.Substring(0, $panePart.LastIndexOf('/') + 1)
    $leaf = $panePart.Substring($directory.Length)
    $relationPart = $directory + '_rels/' + $leaf + '.rels'
    if ($existing) {
        $panes = Read-PackageXml $Archive $panePart
        $relations = Read-PackageXml $Archive $relationPart
    } else {
        if ($Archive.GetEntry($panePart) -or $Archive.GetEntry($relationPart)) { throw 'Unreferenced taskpane container.' }
        $panes = [Xml.XmlDocument]::new()
        $panes.LoadXml('<taskpanes xmlns="' + $script:paneNamespace + '"/>')
        $relations = [Xml.XmlDocument]::new()
        $relations.LoadXml('<Relationships xmlns="' + $script:relationships + '"/>')
    }
    if ($panes.DocumentElement.LocalName -ne 'taskpanes' -or $panes.DocumentElement.NamespaceURI -ne $script:paneNamespace) {
        throw 'Invalid taskpane container root.'
    }
    foreach ($document in @($root, $relations)) {
        $ids = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($relation in $document.DocumentElement.ChildNodes) {
            if ($relation.NodeType -ne [Xml.XmlNodeType]::Element) { continue }
            if ($relation.LocalName -ne 'Relationship' -or $relation.NamespaceURI -ne $script:relationships -or
                -not $relation.GetAttribute('Id') -or -not $ids.Add($relation.GetAttribute('Id'))) {
                throw 'Malformed or duplicate package relationship.'
            }
        }
    }
    foreach ($pane in $panes.DocumentElement.ChildNodes) {
        if ($pane.NodeType -ne [Xml.XmlNodeType]::Element) { continue }
        $references = @($pane.SelectNodes('./*[local-name()="webextensionref"]'))
        if ($references.Count -ne 1) { throw 'Ambiguous pane reference.' }
        $id = $references[0].GetAttribute('id', $script:documentRelationships)
        $matches = @($relations.DocumentElement.ChildNodes | Where-Object {
            $_.NodeType -eq [Xml.XmlNodeType]::Element -and $_.GetAttribute('Id') -eq $id
        })
        if ($matches.Count -ne 1 -or $matches[0].GetAttribute('Type') -ne $script:extensionType) { throw 'Dangling pane reference.' }
        $extensionPart = Resolve-PackageTarget $panePart $matches[0]
        $null = Read-PackageXml $Archive $extensionPart
    }
    return @{ root=$root; types=$types; panes=$panes; relations=$relations;
        pane_part=$panePart; relation_part=$relationPart; existing=$existing }
}

function Add-PackageRelationship($Document, [string]$Type, [string]$Target) {
    $id = 'rId' + [Guid]::NewGuid().ToString('N')
    $node = $Document.CreateElement('Relationship', $script:relationships)
    $node.SetAttribute('Id', $id)
    $node.SetAttribute('Type', $Type)
    $node.SetAttribute('Target', $Target)
    $null = $Document.DocumentElement.AppendChild($node)
    return $id
}

function Set-PackageContentType($Document, [string]$Part, [string]$Type) {
    $matches = @($Document.DocumentElement.ChildNodes | Where-Object {
        $_.NodeType -eq [Xml.XmlNodeType]::Element -and $_.GetAttribute('PartName') -eq ('/' + $Part)
    })
    if ($matches.Count -gt 1) { throw 'Duplicate content type.' }
    if ($matches.Count -eq 1) {
        if ($matches[0].GetAttribute('ContentType') -ne $Type) { throw 'Conflicting content type.' }
        return
    }
    $node = $Document.CreateElement('Override', $script:contentNamespace)
    $node.SetAttribute('PartName', '/' + $Part)
    $node.SetAttribute('ContentType', $Type)
    $null = $Document.DocumentElement.AppendChild($node)
}

function Save-PackageChanges([string]$Workbook, $Writes, [string[]]$Deletes) {
    # Validate and plan before this step. Replace the private workbook only after
    # every changed ZIP entry has been written and the temporary archive closed.
    $pending = $Workbook + '.' + [Guid]::NewGuid().ToString('N') + '.pending'
    try {
        [IO.File]::Copy($Workbook, $pending, $false)
        $archive = [IO.Compression.ZipFile]::Open($pending, [IO.Compression.ZipArchiveMode]::Update)
        try {
            foreach ($part in @($Deletes) + @($Writes.Keys)) {
                $entry = $archive.GetEntry($part)
                if ($entry) { $entry.Delete() }
            }
            foreach ($part in $Writes.Keys) {
                $writer = [IO.StreamWriter]::new($archive.CreateEntry($part).Open(), $script:encoding)
                try { $writer.Write($Writes[$part].OuterXml) } finally { $writer.Dispose() }
            }
        } finally { $archive.Dispose() }
        [IO.File]::Replace($pending, $Workbook, [Management.Automation.Language.NullString]::Value)
    } finally {
        if ([IO.File]::Exists($pending)) { [IO.File]::Delete($pending) }
    }
}

function Get-PackageSha256([string]$Workbook) {
    $stream = [IO.File]::OpenRead($Workbook)
    $hash = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($hash.ComputeHash($stream)).Replace('-', '').ToLowerInvariant() }
    finally { $hash.Dispose(); $stream.Dispose() }
}

function Add-OwnedCaptureTaskpane([string]$Workbook, [string]$ManifestId, [string]$Version) {
    $workbookPath = [IO.Path]::GetFullPath($Workbook)
    $receiptPath = $workbookPath + '.taskpane-owner.json'
    if ([IO.File]::Exists($receiptPath)) { throw 'Capture ownership receipt already exists.' }
    $archive = [IO.Compression.ZipFile]::OpenRead($workbookPath)
    try {
        $package = Read-PanePackage $archive
        $instance = '{' + [Guid]::NewGuid().ToString().ToUpperInvariant() + '}'
        $extensionPart = 'xl/webextensions/capture-' + [Guid]::NewGuid().ToString('N') + '.xml'
        if ($archive.GetEntry($extensionPart)) { throw 'Capture extension collision.' }
        $extension = [Xml.XmlDocument]::new()
        $extension.LoadXml('<webextension xmlns="' + $script:extensionNamespace + '"/>')
        $extension.DocumentElement.SetAttribute('id', $instance)
        $reference = $extension.CreateElement('reference', $script:extensionNamespace)
        foreach ($item in @{id=$ManifestId; version=$Version; store='developer'; storeType='Registry'}.GetEnumerator()) {
            $reference.SetAttribute($item.Key, $item.Value)
        }
        $null = $extension.DocumentElement.AppendChild($reference)
        foreach ($name in @('alternateReferences', 'properties', 'bindings', 'snapshot')) {
            $null = $extension.DocumentElement.AppendChild($extension.CreateElement($name, $script:extensionNamespace))
        }
        $property = $extension.CreateElement('property', $script:extensionNamespace)
        $property.SetAttribute('name', 'Office.AutoShowTaskpaneWithDocument')
        $property.SetAttribute('value', 'true')
        $null = $extension.DocumentElement.SelectSingleNode('./*[local-name()="properties"]').AppendChild($property)
        $relationId = Add-PackageRelationship $package.relations $script:extensionType ('/' + $extensionPart)
        $pane = $package.panes.CreateElement('taskpane', $script:paneNamespace)
        foreach ($item in @{dockstate='right'; visibility='1'; width='350'; row='4'}.GetEnumerator()) {
            $pane.SetAttribute($item.Key, $item.Value)
        }
        $reference = $package.panes.CreateElement('webextensionref', $script:paneNamespace)
        $null = $reference.SetAttribute('id', $script:documentRelationships, $relationId)
        $null = $pane.AppendChild($reference)
        $null = $package.panes.DocumentElement.AppendChild($pane)
        if (-not $package.existing) { $null = Add-PackageRelationship $package.root $script:paneType ('/' + $package.pane_part) }
        Set-PackageContentType $package.types $package.pane_part 'application/vnd.ms-office.webextensiontaskpanes+xml'
        Set-PackageContentType $package.types $extensionPart 'application/vnd.ms-office.webextension+xml'
        $receipt = @{ schema=1; workbook=$workbookPath; manifest_id=$ManifestId; manifest_version=$Version; instance_id=$instance;
            source_sha256=(Get-PackageSha256 $workbookPath);
            created_container=(-not $package.existing); pane_part=$package.pane_part }
        $writes = @{ '_rels/.rels'=$package.root; '[Content_Types].xml'=$package.types }
        $writes[$package.pane_part] = $package.panes
        $writes[$package.relation_part] = $package.relations
        $writes[$extensionPart] = $extension
    } finally { $archive.Dispose() }
    # A durable receipt precedes mutation; failed or interrupted injection must
    # be investigated rather than silently retried with another identity.
    $stream = [IO.File]::Open($receiptPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    $writer = [IO.StreamWriter]::new($stream, $script:encoding)
    try { $writer.Write(($receipt | ConvertTo-Json)); $writer.Flush(); $stream.Flush($true) } finally { $writer.Dispose() }
    Save-PackageChanges $workbookPath $writes @()
}

function Remove-OwnedCaptureTaskpane([string]$Workbook, [string]$StagedWorkbook, [string]$ManifestId) {
    $stagedPath = [IO.Path]::GetFullPath($StagedWorkbook)
    $receipt = [IO.File]::ReadAllText($stagedPath + '.taskpane-owner.json') | ConvertFrom-Json
    if ($receipt.schema -ne 1 -or $receipt.workbook -ne $stagedPath -or $receipt.manifest_id -ne $ManifestId) { throw 'Capture ownership receipt mismatch.' }
    $archive = [IO.Compression.ZipFile]::OpenRead($Workbook)
    try {
        $package = Read-PanePackage $archive
        $owned = @()
        foreach ($relation in $package.relations.DocumentElement.ChildNodes) {
            if ($relation.NodeType -ne [Xml.XmlNodeType]::Element -or $relation.GetAttribute('Type') -ne $script:extensionType) { continue }
            $part = Resolve-PackageTarget $package.pane_part $relation
            $definition = Read-PackageXml $archive $part
            if ($definition.DocumentElement.GetAttribute('id') -ne $receipt.instance_id) { continue }
            $references = @($definition.SelectNodes('/*[local-name()="webextension"]/*[local-name()="reference"]'))
            if ($references.Count -ne 1 -or $references[0].GetAttribute('id') -ne $ManifestId -or
                $references[0].GetAttribute('version') -ne $receipt.manifest_version) { throw 'Capture manifest identity changed.' }
            $owned += @{ relation=$relation; part=$part }
        }
        if ($owned.Count -ne 1) { throw 'Expected exactly one owned extension.' }
        $ownedPart = $owned[0].part
        $ownedDirectory = $ownedPart.Substring(0, $ownedPart.LastIndexOf('/') + 1)
        $ownedRelations = $ownedDirectory + '_rels/' + $ownedPart.Substring($ownedDirectory.Length) + '.rels'
        if ($archive.GetEntry($ownedRelations)) { throw 'Owned extension has unqualified dependencies; selective cleanup is required.' }
        foreach ($entry in $archive.Entries) {
            if (-not $entry.FullName.EndsWith('.rels') -or $entry.FullName -eq $package.relation_part) { continue }
            $source = ''
            if ($entry.FullName -ne '_rels/.rels') {
                $source = $entry.FullName.Replace('/_rels/', '/')
                $source = $source.Substring(0, $source.Length - 5)
            }
            $relations = Read-PackageXml $archive $entry.FullName
            foreach ($node in $relations.DocumentElement.ChildNodes) {
                if ($node.NodeType -ne [Xml.XmlNodeType]::Element -or $node.GetAttribute('TargetMode')) { continue }
                # Hyperlinks may address a fragment in their source part. For
                # this ownership scan, compare the part independently of that
                # fragment; a reference into the owned part must still reject
                # deletion. Actual taskpane targets retain the strict resolver.
                if ((Resolve-PackageTarget $source $node -AllowFragment) -eq $ownedPart) { throw 'Another package part references the owned extension.' }
            }
        }
        $id = $owned[0].relation.GetAttribute('Id')
        $panes = @($package.panes.SelectNodes('/*/*[local-name()="taskpane"]') | Where-Object {
            $_.SelectSingleNode('./*[local-name()="webextensionref"]').GetAttribute('id', $script:documentRelationships) -eq $id
        })
        if ($panes.Count -ne 1) { throw 'Expected exactly one owned pane.' }
        $null = $package.panes.DocumentElement.RemoveChild($panes[0])
        $null = $package.relations.DocumentElement.RemoveChild($owned[0].relation)
        $deletes = @($owned[0].part)
        $writes = @{ '[Content_Types].xml'=$package.types }
        $emptyCreatedContainer = $receipt.created_container -and -not $package.panes.DocumentElement.HasChildNodes -and -not $package.relations.DocumentElement.HasChildNodes
        if ($emptyCreatedContainer) {
            $deletes += @($package.pane_part, $package.relation_part)
            foreach ($node in @($package.root.DocumentElement.ChildNodes)) {
                if ($node.NodeType -eq [Xml.XmlNodeType]::Element -and $node.GetAttribute('Type') -eq $script:paneType) { $null = $package.root.DocumentElement.RemoveChild($node) }
            }
            $writes['_rels/.rels'] = $package.root
        } else {
            $writes[$package.pane_part] = $package.panes
            $writes[$package.relation_part] = $package.relations
        }
        foreach ($node in @($package.types.DocumentElement.ChildNodes)) {
            if ($node.NodeType -eq [Xml.XmlNodeType]::Element -and $node.GetAttribute('PartName').TrimStart('/') -in $deletes) {
                $null = $package.types.DocumentElement.RemoveChild($node)
            }
        }
    } finally { $archive.Dispose() }
    Save-PackageChanges $Workbook $writes $deletes
}

Export-ModuleMember -Function Add-OwnedCaptureTaskpane, Remove-OwnedCaptureTaskpane
