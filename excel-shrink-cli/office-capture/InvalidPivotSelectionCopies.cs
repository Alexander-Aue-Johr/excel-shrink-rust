using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;

/// <summary>Remove only proven out-of-range saved Pivot selections in a caller-owned copy.</summary>
public static class InvalidPivotSelectionCopies
{
    const string Main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const string OfficeRel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const string PackageRel = "http://schemas.openxmlformats.org/package/2006/relationships";
    const long PartLimit = 8 * 1024 * 1024;
    const long XmlLimit = 32 * 1024 * 1024;
    const long PackageLimit = 512 * 1024 * 1024;
    static readonly UTF8Encoding Utf8 = new UTF8Encoding(false, true);
    static readonly Regex WorksheetName = new Regex(@"\Axl/worksheets/sheet[0-9]+\.xml\z");
    static readonly Regex PivotName = new Regex(@"\Axl/pivotTables/pivotTable[0-9]+\.xml\z");
    static readonly Regex SelectionXml = new Regex(@"<pivotSelection(?=[\s>])[^>]*>[\s\S]*?</pivotSelection\s*>");

    public sealed class Decision
    {
        public string WorksheetPart;
        public string PivotPart;
        public uint FieldIndex;
        public int ItemCount;
        public readonly List<uint> InvalidIndices = new List<uint>();
        public string RemovedXmlSha256;
    }

    public sealed class Preparation
    {
        public string Status = "not_applicable";
        public string Reason = "no_invalid_saved_pivot_selection";
        public string SourceSha256;
        public string PreparedSha256;
        public long InspectedXmlBytes;
        public int PackageParts;
        public readonly List<Decision> Decisions = new List<Decision>();
        public readonly List<string> ChangedParts = new List<string>();
    }

    sealed class Rejected : Exception
    {
        public Rejected(string reason) : base(reason) { }
    }

    sealed class Inspection
    {
        public readonly Dictionary<string, ZipArchiveEntry> Entries =
            new Dictionary<string, ZipArchiveEntry>(StringComparer.Ordinal);
        public readonly Dictionary<string, byte[]> Replacements =
            new Dictionary<string, byte[]>(StringComparer.Ordinal);
        public readonly Dictionary<string, XmlDocument> Documents =
            new Dictionary<string, XmlDocument>(StringComparer.Ordinal);
    }

    public static Preparation Prepare(string privateWorkbook)
    {
        var result = new Preparation();
        string pending = privateWorkbook + ".pivot-selection-" + Guid.NewGuid().ToString("N");
        bool ownsPending = false;
        try
        {
            using (var source = ZipFile.OpenRead(privateWorkbook))
            {
                var inspection = InspectPackage(source, result);
                FindInvalidSelections(inspection, result);
                if (inspection.Replacements.Count == 0) return result;
                result.SourceSha256 = FileHash(privateWorkbook);
                using (var file = new FileStream(pending, FileMode.CreateNew, FileAccess.ReadWrite, FileShare.None))
                {
                    ownsPending = true;
                    using (var target = new ZipArchive(file, ZipArchiveMode.Create))
                        WritePreparedCopy(source, target, inspection.Replacements);
                }
            }
            result.PreparedSha256 = FileHash(pending);
            File.Replace(pending, privateWorkbook, null);
            ownsPending = false;
            result.Status = "removed_invalid_private_pivot_selection";
            result.Reason = "view_item_index_outside_owned_pivot_field";
            return result;
        }
        catch (Rejected error)
        {
            return RejectedPreparation(result, error.Message);
        }
        catch (InvalidDataException)
        {
            return RejectedPreparation(result, "invalid_package_data");
        }
        catch (XmlException)
        {
            return RejectedPreparation(result, "invalid_metadata_xml");
        }
        catch (DecoderFallbackException)
        {
            return RejectedPreparation(result, "unsupported_metadata_encoding");
        }
        finally
        {
            if (ownsPending) File.Delete(pending);
        }
    }

    static Preparation RejectedPreparation(Preparation result, string reason)
    {
        result.Status = "rejected";
        result.Reason = reason;
        result.Decisions.Clear();
        result.ChangedParts.Clear();
        result.SourceSha256 = null;
        result.PreparedSha256 = null;
        return result;
    }

    static Inspection InspectPackage(ZipArchive source, Preparation result)
    {
        var inspection = new Inspection();
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        long bytes = 0;
        if (source.Entries.Count > 4096) throw new Rejected("package_part_budget");
        foreach (var entry in source.Entries)
        {
            string name = entry.FullName;
            if (name.Length == 0 || name.Contains("\\") || name.StartsWith("/") ||
                name.Contains(":") || name.Contains("%") || name.Contains("//") ||
                Array.Exists(name.Split('/'), piece => piece == "." || piece == "..") || !names.Add(name))
                throw new Rejected("ambiguous_package_part_name");
            bytes = checked(bytes + entry.Length);
            if (bytes > PackageLimit) throw new Rejected("package_byte_budget");
            inspection.Entries.Add(name, entry);
        }
        result.PackageParts = source.Entries.Count;
        return inspection;
    }

    static void FindInvalidSelections(Inspection inspection, Preparation result)
    {
        foreach (var pair in inspection.Entries)
        {
            string part = pair.Key;
            if (!WorksheetName.IsMatch(part)) continue;
            var bytes = ReadBounded(pair.Value, result);
            string text = Utf8.GetString(bytes);
            if (text.IndexOf("pivotSelection", StringComparison.Ordinal) < 0) continue;
            var sheet = ReadXml(inspection, part, result);
            RequireRoot(sheet, "worksheet", Main);
            if (sheet.DocumentElement.Prefix.Length != 0) throw new Rejected("prefixed_worksheet_selection");
            RequireOwnedWorksheet(inspection, part, result);
            var ns = Namespaces(sheet);
            var selections = sheet.SelectNodes("/x:worksheet/x:sheetViews/x:sheetView/x:pivotSelection", ns);
            var allSelections = sheet.GetElementsByTagName("pivotSelection", Main);
            var matches = SelectionXml.Matches(text);
            if (selections.Count != allSelections.Count || selections.Count != matches.Count)
                throw new Rejected("ambiguous_selection_lexical_shape");
            var removals = new List<int>();
            for (int index = 0; index < selections.Count; index++)
            {
                var selection = (XmlElement)selections[index];
                ValidateSelectionVocabulary(selection);
                var decision = InvalidReference(inspection, part, selection, result);
                if (decision == null) continue;
                decision.RemovedXmlSha256 = Hash(Utf8.GetBytes(matches[index].Value));
                if (result.Decisions.Count >= 4096) throw new Rejected("selection_decision_budget");
                result.Decisions.Add(decision);
                removals.Add(index);
            }
            if (removals.Count == 0) continue;
            for (int index = removals.Count - 1; index >= 0; index--)
            {
                var match = matches[removals[index]];
                text = text.Remove(match.Index, match.Length);
            }
            inspection.Replacements.Add(part, Utf8.GetBytes(text));
            result.ChangedParts.Add(part);
        }
    }

    static Decision InvalidReference(Inspection inspection, string worksheet,
                                     XmlElement selection, Preparation result)
    {
        string id = selection.GetAttribute("id", OfficeRel);
        if (id.Length == 0) throw new Rejected("missing_pivot_owner_relationship");
        string relationshipPart = "xl/worksheets/_rels/" + Path.GetFileName(worksheet) + ".rels";
        var relationships = ReadXml(inspection, relationshipPart, result);
        RequireRoot(relationships, "Relationships", PackageRel);
        XmlElement owner = null;
        foreach (XmlNode node in relationships.DocumentElement.ChildNodes)
        {
            var relationship = node as XmlElement;
            if (relationship == null) continue;
            if (relationship.LocalName != "Relationship" || relationship.NamespaceURI != PackageRel)
                throw new Rejected("unknown_owner_relationship_node");
            if (relationship.GetAttribute("Id") != id) continue;
            if (owner != null) throw new Rejected("duplicate_pivot_owner_relationship");
            owner = relationship;
        }
        if (owner == null || owner.GetAttribute("Type") != OfficeRel + "/pivotTable" ||
            owner.HasAttribute("TargetMode")) throw new Rejected("unsupported_pivot_owner_relationship");
        string pivotPart = ResolvePart(worksheet, owner.GetAttribute("Target"));
        if (!PivotName.IsMatch(pivotPart)) throw new Rejected("unsupported_pivot_part");
        var pivot = ReadXml(inspection, pivotPart, result);
        RequireRoot(pivot, "pivotTableDefinition", Main);
        var ns = Namespaces(pivot);
        var fieldCollections = pivot.SelectNodes("/x:pivotTableDefinition/x:pivotFields", ns);
        if (fieldCollections.Count != 1) throw new Rejected("ambiguous_pivot_fields");
        var fields = ElementsOnly((XmlElement)fieldCollections[0], "pivotField");
        RequireCount((XmlElement)fieldCollections[0], fields.Count);
        if (fields.Count > 16384) throw new Rejected("pivot_field_budget");
        var area = SingleChild(selection, "pivotArea");
        if (!FalseOrMissing(area, "cacheIndex")) throw new Rejected("unsupported_cache_index_selection");
        var references = SingleChild(area, "references");
        var refs = ElementsOnly(references, "reference");
        RequireCount(references, refs.Count);
        if (refs.Count != 1) throw new Rejected("unsupported_multi_field_selection");
        var reference = refs[0];
        if (!FalseOrMissing(reference, "byPosition") || !FalseOrMissing(reference, "relative"))
            throw new Rejected("unsupported_positional_selection");
        uint field = Unsigned(reference, "field");
        if (field >= fields.Count) throw new Rejected("unsupported_field_index");
        var selectedField = fields[(int)field];
        RequirePlainAttributes(selectedField, "axis compact includeNewItemsInFilter outline showAll subtotalTop");
        foreach (XmlAttribute attribute in selectedField.Attributes)
        {
            if (attribute.LocalName == "axis")
            {
                if (Array.IndexOf(new[] {"axisRow", "axisCol", "axisPage", "axisValues"}, attribute.Value) < 0)
                    throw new Rejected("unsupported_selected_field_axis");
            }
            else if (attribute.Value != "0" && attribute.Value != "1" && attribute.Value != "false" && attribute.Value != "true")
                throw new Rejected("unsupported_selected_field_boolean");
        }
        foreach (XmlNode child in selectedField.ChildNodes)
        {
            var element = child as XmlElement;
            if (element != null && (element.NamespaceURI != Main || element.LocalName != "items"))
                throw new Rejected("extended_selected_pivot_items");
        }
        var itemNodes = selectedField.SelectNodes("x:items", ns);
        if (itemNodes.Count > 1) throw new Rejected("ambiguous_pivot_items");
        int count = 0;
        if (itemNodes.Count == 1)
        {
            var collection = (XmlElement)itemNodes[0];
            RequirePlainAttributes(collection, "count");
            var items = ElementsOnly(collection, "item");
            foreach (var item in items)
            {
                RequirePlainAttributes(item, "x t m");
                if (item.HasAttribute("x")) Unsigned(item, "x");
                if (item.HasAttribute("m") && item.GetAttribute("m") != "0" && item.GetAttribute("m") != "1" &&
                    item.GetAttribute("m") != "false" && item.GetAttribute("m") != "true")
                    throw new Rejected("unsupported_pivot_item_boolean");
                if (item.HasAttribute("t") && Array.IndexOf(new[] {"data", "default", "grand", "blank"}, item.GetAttribute("t")) < 0)
                    throw new Rejected("unsupported_pivot_item_kind");
                if (ElementsOnly(item, "x").Count != 0) throw new Rejected("extended_pivot_item");
            }
            count = items.Count;
            if (count > 1000000) throw new Rejected("pivot_item_budget");
            RequireCount(collection, count);
        }
        var indices = ElementsOnly(reference, "x");
        RequireCount(reference, indices.Count);
        if (indices.Count > 16384) throw new Rejected("selection_index_budget");
        var decision = new Decision { WorksheetPart = worksheet, PivotPart = pivotPart,
                                      FieldIndex = field, ItemCount = count };
        foreach (var index in indices)
        {
            uint value = Unsigned(index, "v");
            if (value >= count) decision.InvalidIndices.Add(value);
        }
        return decision.InvalidIndices.Count == 0 ? null : decision;
    }

    static void ValidateSelectionVocabulary(XmlElement element)
    {
        var allowed = new Dictionary<string, string>(StringComparer.Ordinal) {
            {"pivotSelection", "pane showHeader label data extendable count axis dimension start min max activeRow activeCol previousRow previousCol click"},
            {"pivotArea", "field type dataOnly labelOnly grandRow grandCol cacheIndex outline offset collapsedLevelsAreSubtotals axis fieldPosition"},
            {"references", "count"},
            {"reference", "field count selected byPosition relative defaultSubtotal sumSubtotal countASubtotal avgSubtotal maxSubtotal minSubtotal productSubtotal countSubtotal stdDevSubtotal stdDevPSubtotal varSubtotal varPSubtotal"},
            {"x", "v"}
        };
        string attributes;
        if (element.NamespaceURI != Main || element.Prefix.Length != 0 ||
            !allowed.TryGetValue(element.LocalName, out attributes)) throw new Rejected("unknown_selection_node");
        foreach (XmlAttribute attribute in element.Attributes)
        {
            if (attribute.NamespaceURI == OfficeRel && element.LocalName == "pivotSelection" && attribute.LocalName == "id") continue;
            if (attribute.NamespaceURI.Length != 0 ||
                Array.IndexOf(attributes.Split(' '), attribute.LocalName) < 0) throw new Rejected("unknown_selection_attribute");
        }
        ValidateSelectionScalars(element);
        foreach (XmlNode child in element.ChildNodes)
        {
            var nested = child as XmlElement;
            if (nested != null)
            {
                if (element.LocalName == "x") throw new Rejected("non_leaf_selection_index");
                ValidateSelectionVocabulary(nested);
            }
            else if (child.NodeType != XmlNodeType.Whitespace && child.NodeType != XmlNodeType.SignificantWhitespace)
                throw new Rejected("unsupported_selection_content");
        }
    }

    static void ValidateSelectionScalars(XmlElement element)
    {
        const string flags = "showHeader label data extendable click dataOnly labelOnly grandRow grandCol cacheIndex outline collapsedLevelsAreSubtotals selected byPosition relative defaultSubtotal sumSubtotal countASubtotal avgSubtotal maxSubtotal minSubtotal productSubtotal countSubtotal stdDevSubtotal stdDevPSubtotal varSubtotal varPSubtotal";
        const string indices = "count dimension start min max activeRow activeCol previousRow previousCol fieldPosition field v";
        foreach (XmlAttribute attribute in element.Attributes)
        {
            if (attribute.NamespaceURI.Length != 0) continue;
            string name = attribute.LocalName;
            string value = attribute.Value;
            if (Array.IndexOf(flags.Split(' '), name) >= 0 && value != "0" && value != "1" && value != "false" && value != "true")
                throw new Rejected("unsupported_selection_boolean");
            if (Array.IndexOf(indices.Split(' '), name) >= 0) Unsigned(element, name);
            if (name == "axis" && Array.IndexOf(new[] {"axisRow", "axisCol", "axisPage", "axisValues"}, value) < 0)
                throw new Rejected("unsupported_selection_axis");
            if (name == "pane" && Array.IndexOf(new[] {"topLeft", "topRight", "bottomLeft", "bottomRight"}, value) < 0)
                throw new Rejected("unsupported_selection_pane");
            if (name == "offset" || (name == "type" && value != "normal"))
                throw new Rejected("unsupported_selection_area_kind");
        }
    }

    static void RequirePlainAttributes(XmlElement element, string allowed)
    {
        foreach (XmlAttribute attribute in element.Attributes)
            if (attribute.NamespaceURI.Length != 0 || Array.IndexOf(allowed.Split(' '), attribute.LocalName) < 0)
                throw new Rejected("unknown_pivot_dependency_attribute");
    }

    static void RequireOwnedWorksheet(Inspection inspection, string part, Preparation result)
    {
        var book = ReadXml(inspection, "xl/workbook.xml", result);
        var relationships = ReadXml(inspection, "xl/_rels/workbook.xml.rels", result);
        RequireRoot(book, "workbook", Main);
        RequireRoot(relationships, "Relationships", PackageRel);
        var ns = Namespaces(book);
        var byId = new Dictionary<string, XmlElement>(StringComparer.Ordinal);
        foreach (XmlNode node in relationships.DocumentElement.ChildNodes)
        {
            var relationship = node as XmlElement;
            if (relationship == null)
            {
                if (node.NodeType != XmlNodeType.Whitespace && node.NodeType != XmlNodeType.SignificantWhitespace)
                    throw new Rejected("unknown_workbook_relationship_content");
                continue;
            }
            string id = relationship.GetAttribute("Id");
            if (relationship.LocalName != "Relationship" || relationship.NamespaceURI != PackageRel ||
                id.Length == 0 || byId.ContainsKey(id)) throw new Rejected("ambiguous_workbook_relationship");
            byId.Add(id, relationship);
        }
        foreach (XmlElement tab in book.SelectNodes("/x:workbook/x:sheets/x:sheet", ns))
        {
            XmlElement relationship;
            if (!byId.TryGetValue(tab.GetAttribute("id", OfficeRel), out relationship)) continue;
            if (relationship.GetAttribute("Type") == OfficeRel + "/worksheet" &&
                !relationship.HasAttribute("TargetMode") &&
                ResolvePart("xl/workbook.xml", relationship.GetAttribute("Target")) == part) return;
        }
        throw new Rejected("selection_in_unowned_worksheet");
    }

    static byte[] ReadBounded(ZipArchiveEntry entry, Preparation result)
    {
        if (entry.Length > PartLimit) throw new Rejected("xml_part_budget");
        result.InspectedXmlBytes = checked(result.InspectedXmlBytes + entry.Length);
        if (result.InspectedXmlBytes > XmlLimit) throw new Rejected("xml_total_budget");
        using (var stream = entry.Open())
        using (var memory = new MemoryStream())
        {
            CopyExactPayload(stream, memory, entry.Length);
            if (memory.Length != entry.Length) throw new Rejected("zip_length_mismatch");
            return memory.ToArray();
        }
    }

    static XmlDocument ReadXml(Inspection inspection, string part, Preparation result)
    {
        XmlDocument known;
        if (inspection.Documents.TryGetValue(part, out known)) return known;
        ZipArchiveEntry entry;
        if (!inspection.Entries.TryGetValue(part, out entry)) throw new Rejected("missing_dependency_part");
        byte[] bytes = ReadBounded(entry, result);
        var document = new XmlDocument { PreserveWhitespace = true, XmlResolver = null };
        using (var memory = new MemoryStream(bytes))
        using (var reader = XmlReader.Create(memory, new XmlReaderSettings {
            DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null, MaxCharactersInDocument = PartLimit }))
            document.Load(reader);
        var declaration = document.FirstChild as XmlDeclaration;
        if (declaration != null && declaration.Encoding.Length != 0 &&
            !String.Equals(declaration.Encoding, "utf-8", StringComparison.OrdinalIgnoreCase))
            throw new Rejected("unsupported_xml_encoding");
        inspection.Documents.Add(part, document);
        return document;
    }

    static XmlNamespaceManager Namespaces(XmlDocument document)
    {
        var ns = new XmlNamespaceManager(document.NameTable);
        ns.AddNamespace("x", Main);
        return ns;
    }

    static void RequireRoot(XmlDocument document, string name, string ns)
    {
        if (document.DocumentElement == null || document.DocumentElement.LocalName != name ||
            document.DocumentElement.NamespaceURI != ns) throw new Rejected("unexpected_dependency_root");
    }

    static List<XmlElement> ElementsOnly(XmlElement parent, string name)
    {
        var result = new List<XmlElement>();
        foreach (XmlNode child in parent.ChildNodes)
        {
            var element = child as XmlElement;
            if (element == null)
            {
                if (child.NodeType != XmlNodeType.Whitespace && child.NodeType != XmlNodeType.SignificantWhitespace)
                    throw new Rejected("unsupported_dependency_content");
                continue;
            }
            if (element.NamespaceURI != Main || element.LocalName != name) throw new Rejected("unexpected_dependency_child");
            result.Add(element);
        }
        return result;
    }

    static XmlElement SingleChild(XmlElement parent, string name)
    {
        var children = ElementsOnly(parent, name);
        if (children.Count != 1) throw new Rejected("ambiguous_selection_child");
        return children[0];
    }

    static uint Unsigned(XmlElement element, string name)
    {
        uint value;
        if (!uint.TryParse(element.GetAttribute(name), NumberStyles.None, CultureInfo.InvariantCulture, out value))
            throw new Rejected("invalid_unsigned_selection_index");
        return value;
    }

    static void RequireCount(XmlElement element, int actual)
    {
        if (Unsigned(element, "count") != actual) throw new Rejected("dependency_count_mismatch");
    }

    static bool FalseOrMissing(XmlElement element, string name)
    {
        return !element.HasAttribute(name) || element.GetAttribute(name) == "0" || element.GetAttribute(name) == "false";
    }

    static string ResolvePart(string owner, string target)
    {
        if (target.Length == 0 || target.StartsWith("/") || target.IndexOfAny(new[] {'\\', ':', '%', '?', '#'}) >= 0)
            throw new Rejected("unsupported_relationship_target");
        var resolved = new Uri(new Uri("http://package/" + owner), target);
        if (resolved.Host != "package") throw new Rejected("relationship_outside_package");
        return resolved.AbsolutePath.TrimStart('/');
    }

    static void WritePreparedCopy(ZipArchive source, ZipArchive target, Dictionary<string, byte[]> replacements)
    {
        foreach (var original in source.Entries)
        {
            var copy = target.CreateEntry(original.FullName, CompressionLevel.Optimal);
            copy.LastWriteTime = original.LastWriteTime;
            copy.ExternalAttributes = original.ExternalAttributes;
            using (var output = copy.Open())
            {
                byte[] replacement;
                if (replacements.TryGetValue(original.FullName, out replacement)) output.Write(replacement, 0, replacement.Length);
                else using (var input = original.Open()) CopyExactPayload(input, output, original.Length);
            }
        }
    }

    static void CopyExactPayload(Stream input, Stream output, long expectedBytes)
    {
        var buffer = new byte[65536];
        long copied = 0;
        int count;
        while ((count = input.Read(buffer, 0, buffer.Length)) != 0)
        {
            if (count > expectedBytes - copied) throw new Rejected("zip_length_mismatch");
            output.Write(buffer, 0, count);
            copied += count;
        }
        if (copied != expectedBytes) throw new Rejected("zip_length_mismatch");
    }

    static string FileHash(string path)
    {
        using (var stream = File.OpenRead(path))
        using (var sha = SHA256.Create()) return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "").ToLowerInvariant();
    }

    static string Hash(byte[] bytes)
    {
        using (var sha = SHA256.Create()) return BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-", "").ToLowerInvariant();
    }
}
