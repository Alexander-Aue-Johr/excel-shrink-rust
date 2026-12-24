using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using System.Xml;

// A passive OLE binding is not a claim that the embedded document is static or safe
// to activate. This inspector only binds its unchanged bytes to non-loading metadata.
public static class EmbeddedWordCaptureScope
{
    private const string Main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    private const string OfficeRel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    private const string PackageRel = "http://schemas.openxmlformats.org/package/2006/relationships";
    private const string Types = "http://schemas.openxmlformats.org/package/2006/content-types";
    private const long PartBudget = 8 * 1024 * 1024;
    private static readonly Regex WorksheetRelationships = new Regex(
        @"\Axl/worksheets/_rels/(sheet[1-9][0-9]*\.xml)\.rels\z", RegexOptions.CultureInvariant);

    public sealed class Binding
    {
        public string WorksheetPart;
        public string RelationshipId;
        public uint ShapeId;
    }

    public sealed class Inspection
    {
        public bool Bound;
        public string Reason = "unqualified_embedded_word";
        public string Part;
        public string PayloadSha256;
        public long PayloadBytes;
        public readonly List<Binding> Owners = new List<Binding>();
    }

    public static Inspection Inspect(ZipArchive source, ZipArchiveEntry payload)
    {
        var result = new Inspection { Part = payload.FullName, PayloadBytes = payload.Length };
        if (!Object.ReferenceEquals(source.GetEntry(payload.FullName), payload)) return result;
        if (source.Entries.Count > 4096 || payload.Length < 512 || payload.Length > PartBudget ||
            !payload.FullName.StartsWith("xl/embeddings/", StringComparison.Ordinal) ||
            !payload.FullName.EndsWith(".doc", StringComparison.Ordinal) ||
            payload.FullName.Substring("xl/embeddings/".Length).IndexOfAny(new[] { '/', '\\' }) >= 0)
            return result;
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var entry in source.Entries)
        {
            if (!names.Add(entry.FullName) || entry.FullName.StartsWith("xl/activeX/", StringComparison.OrdinalIgnoreCase))
                return result;
        }
        var types = ReadXml(source.GetEntry("[Content_Types].xml"));
        if (types.DocumentElement.LocalName != "Types" || types.DocumentElement.NamespaceURI != Types)
            return result;
        string contentType = null;
        foreach (XmlElement node in types.DocumentElement.ChildNodes)
        {
            if (node.NamespaceURI != Types) return result;
            if (node.LocalName == "Override" && node.GetAttribute("PartName") == "/" + payload.FullName)
            {
                if (contentType != null) return result;
                contentType = node.GetAttribute("ContentType");
            }
        }
        if (contentType == null)
        {
            foreach (XmlElement node in types.DocumentElement.ChildNodes)
                if (node.LocalName == "Default" && node.GetAttribute("Extension") == "doc")
                {
                    if (contentType != null) return result;
                    contentType = node.GetAttribute("ContentType");
                }
        }
        if (contentType != "application/msword") return result;
        using (var stream = payload.Open())
        {
            var magic = new byte[] { 0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1 };
            foreach (var value in magic) if (stream.ReadByte() != value) return result;
        }
        var expectedTarget = "../embeddings/" + payload.FullName.Substring("xl/embeddings/".Length);
        long inspected = 0;
        foreach (var entry in source.Entries)
        {
            var match = WorksheetRelationships.Match(entry.FullName);
            if (!match.Success) continue;
            inspected += entry.Length;
            if (inspected > 32L * 1024 * 1024) return result;
            var relationships = ReadXml(entry);
            if (relationships.DocumentElement.LocalName != "Relationships" ||
                relationships.DocumentElement.NamespaceURI != PackageRel) return result;
            var ids = new HashSet<string>(StringComparer.Ordinal);
            foreach (XmlElement relationship in relationships.DocumentElement.ChildNodes)
            {
                if (relationship.NamespaceURI != PackageRel || relationship.LocalName != "Relationship" ||
                    !ids.Add(relationship.GetAttribute("Id"))) return result;
                if (relationship.GetAttribute("Target") != expectedTarget) continue;
                if (relationship.GetAttribute("Type") != OfficeRel + "/oleObject" ||
                    (relationship.HasAttribute("TargetMode") && relationship.GetAttribute("TargetMode") != "Internal"))
                    return result;
                var worksheetPart = "xl/worksheets/" + match.Groups[1].Value;
                var worksheetEntry = source.GetEntry(worksheetPart);
                if (worksheetEntry == null) return result;
                inspected += worksheetEntry.Length;
                if (inspected > 32L * 1024 * 1024) return result;
                var worksheet = ReadXml(worksheetEntry);
                if (worksheet.DocumentElement.LocalName != "worksheet" || worksheet.DocumentElement.NamespaceURI != Main)
                    return result;
                var matched = false;
                uint shapeId = 0;
                foreach (XmlElement node in worksheet.GetElementsByTagName("oleObject", Main))
                {
                    if (node.GetAttribute("id", OfficeRel) != relationship.GetAttribute("Id")) continue;
                    uint currentShape;
                    if (!HasKnownPlacement(node, worksheet)) return result;
                    if (node.GetAttribute("progId") != "Word.Document.8" ||
                        !UInt32.TryParse(node.GetAttribute("shapeId"), NumberStyles.None, CultureInfo.InvariantCulture, out currentShape) ||
                        currentShape == 0 || (matched && shapeId != currentShape)) return result;
                    foreach (XmlAttribute attribute in node.Attributes)
                    {
                        if (attribute.NamespaceURI == OfficeRel && attribute.LocalName == "id") continue;
                        if (attribute.NamespaceURI.Length != 0 ||
                            Array.IndexOf(new[] { "progId", "shapeId", "autoLoad", "dvAspect" }, attribute.LocalName) < 0)
                            return result;
                    }
                    if (node.HasAttribute("autoLoad") && node.GetAttribute("autoLoad") != "0" && node.GetAttribute("autoLoad") != "false")
                        return result;
                    if (node.HasAttribute("dvAspect") && node.GetAttribute("dvAspect") != "DVASPECT_CONTENT" &&
                        node.GetAttribute("dvAspect") != "DVASPECT_ICON") return result;
                    matched = true;
                    shapeId = currentShape;
                }
                if (!matched) return result;
                result.Owners.Add(new Binding { WorksheetPart = worksheetPart,
                    RelationshipId = relationship.GetAttribute("Id"), ShapeId = shapeId });
                if (result.Owners.Count > 256) return result;
            }
        }
        if (result.Owners.Count == 0) return result;
        using (var stream = payload.Open())
        using (var hash = SHA256.Create())
            result.PayloadSha256 = BitConverter.ToString(hash.ComputeHash(stream)).Replace("-", "").ToLowerInvariant();
        result.Bound = true;
        result.Reason = "passive_word_metadata_bound_activation_unverified";
        return result;
    }

    private static bool HasKnownPlacement(XmlElement node, XmlDocument worksheet)
    {
        const string compatibility = "http://schemas.openxmlformats.org/markup-compatibility/2006";
        var parent = node.ParentNode as XmlElement;
        if (parent != null && parent.NamespaceURI == compatibility &&
            (parent.LocalName == "Choice" || parent.LocalName == "Fallback"))
        {
            var alternate = parent.ParentNode as XmlElement;
            if (alternate == null || alternate.NamespaceURI != compatibility || alternate.LocalName != "AlternateContent") return false;
            parent = alternate.ParentNode as XmlElement;
        }
        return parent != null && parent.NamespaceURI == Main && parent.LocalName == "oleObjects" &&
            parent.ParentNode == worksheet.DocumentElement;
    }

    private static XmlDocument ReadXml(ZipArchiveEntry entry)
    {
        if (entry == null || entry.Length > PartBudget) throw new InvalidDataException("Embedded Word metadata part missing or over budget.");
        var settings = new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit,
            XmlResolver = null, MaxCharactersInDocument = PartBudget };
        var document = new XmlDocument { XmlResolver = null };
        using (var stream = entry.Open())
        using (var reader = XmlReader.Create(stream, settings)) document.Load(reader);
        return document;
    }
}
