using System;
using System.Collections.Generic;
using System.Globalization;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;

/// <summary>Normalize a bounded, inspected private copy; never request Excel repair.</summary>
public static class DuplicateSheetIdCopies
{
    private const string Main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    private const string OfficeRel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    private const string PackageRel = "http://schemas.openxmlformats.org/package/2006/relationships";
    private const string Types = "http://schemas.openxmlformats.org/package/2006/content-types";
    private const string ChartDrawing = "http://schemas.openxmlformats.org/drawingml/2006/chartDrawing";
    private const string Chart = "http://schemas.openxmlformats.org/drawingml/2006/chart";
    private const string PivotDefaultLayout = "http://schemas.microsoft.com/office/spreadsheetml/2016/pivotdefaultlayout";
    private const string ChainPart = "xl/calcChain.xml";
    private const long PartBudget = 8 * 1024 * 1024;
    // Large ordinary worksheets are streamed; all DOM-loaded parts retain the 8 MiB cap.
    private const long PackageBudget = 128 * 1024 * 1024;
    private static readonly Regex KnownXmlPart = new Regex(
        @"\A(?:docProps/(?:app|core|custom)\.xml|_rels/\.rels|xl/(?:workbook\.xml|styles\.xml|sharedStrings\.xml|calcChain\.xml|_rels/workbook\.xml\.rels|worksheets/(?:sheet[0-9]+\.xml|_rels/sheet[0-9]+\.xml\.rels)|chartsheets/(?:sheet[0-9]+\.xml|_rels/sheet[0-9]+\.xml\.rels)|theme/theme[0-9]+\.xml|drawings/(?:drawing[0-9]+\.xml|vmlDrawing[0-9]+\.vml|_rels/(?:drawing[0-9]+\.xml|vmlDrawing[0-9]+\.vml)\.rels)|charts/(?:chart[0-9]+\.xml|style[0-9]+\.xml|colors[0-9]+\.xml|_rels/chart[0-9]+\.xml\.rels)|ctrlProps/ctrlProp[0-9]+\.xml|comments[0-9]+\.xml|externalLinks/(?:externalLink[0-9]+\.xml|_rels/externalLink[0-9]+\.xml\.rels)|pivotTables/(?:pivotTable[0-9]+\.xml|_rels/pivotTable[0-9]+\.xml\.rels)|pivotCache/(?:pivotCacheDefinition[0-9]+\.xml|pivotCacheRecords[0-9]+\.xml|_rels/pivotCacheDefinition[0-9]+\.xml\.rels)))\z",
        RegexOptions.CultureInvariant);

    // Unknown extension vocabularies remain blockers, even without an obvious ID token.
    private static readonly HashSet<string> KnownNamespaces = new HashSet<string>(StringComparer.Ordinal)
    {
        "", Main, OfficeRel, PackageRel, Types, ChartDrawing, PivotDefaultLayout,
        "http://www.w3.org/2000/xmlns/", "http://www.w3.org/XML/1998/namespace",
        "http://www.w3.org/2001/XMLSchema-instance", "http://purl.org/dc/elements/1.1/", "http://purl.org/dc/terms/",
        "http://schemas.openxmlformats.org/package/2006/metadata/core-properties",
        "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties",
        "http://schemas.openxmlformats.org/officeDocument/2006/custom-properties",
        "http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes",
        "http://schemas.openxmlformats.org/drawingml/2006/chart",
        "http://schemas.openxmlformats.org/drawingml/2006/main",
        "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing",
        "http://schemas.openxmlformats.org/markup-compatibility/2006",
        "urn:schemas-microsoft-com:office:excel", "urn:schemas-microsoft-com:office:office", "urn:schemas-microsoft-com:vml",
        "http://schemas.microsoft.com/office/drawing/2007/8/2/chart",
        "http://schemas.microsoft.com/office/drawing/2010/main",
        "http://schemas.microsoft.com/office/drawing/2014/chart",
        "http://schemas.microsoft.com/office/drawing/2014/main",
        "http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac",
        "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main",
        "http://schemas.microsoft.com/office/spreadsheetml/2010/11/ac",
        "http://schemas.microsoft.com/office/spreadsheetml/2010/11/main",
        "http://schemas.microsoft.com/office/spreadsheetml/2014/revision",
        "http://schemas.microsoft.com/office/spreadsheetml/2015/revision2",
        "http://schemas.microsoft.com/office/spreadsheetml/2016/revision10",
        "http://schemas.microsoft.com/office/spreadsheetml/2016/revision6",
        "http://schemas.microsoft.com/office/spreadsheetml/2018/calcfeatures",
        "http://schemas.microsoft.com/office/thememl/2012/main"
    };

    public sealed class SheetMapping
    {
        public string Name;
        public string RelationshipId;
        public uint OriginalId;
        public uint ReplacementId;
    }

    public sealed class Preparation
    {
        public string Status = "not_applicable";
        public string Reason = "unique_sheet_ids";
        public int InspectedXmlParts;
        public long InspectedXmlBytes;
        public int LocalScopeIndices;
        public int ExternalCacheIndices;
        public int SheetCount;
        public int DuplicateIds;
        public int PackageParts;
        public long ElapsedMilliseconds;
        public long PackageUncompressedBytes;
        public bool CalcChainRemoved;
        public string SourceSha256;
        public string PreparedSha256;
        public string WorkbookXmlSha256;
        public readonly List<SheetMapping> Sheets = new List<SheetMapping>();
        public readonly List<int> UnboundVeryHiddenIndices = new List<int>();
        public readonly List<string> ChangedParts = new List<string>();
        public readonly List<EmbeddedWordCaptureScope.Inspection> PreservedEmbeddedWords =
            new List<EmbeddedWordCaptureScope.Inspection>();
    }

    private sealed class Plan
    {
        public XmlDocument Workbook;
        public XmlDocument Relationships;
        public XmlDocument ContentTypes;
        public XmlElement ChainRelationship;
        public XmlElement ChainContentType;
        public readonly List<XmlElement> Tabs = new List<XmlElement>();
    }

    public static Preparation Prepare(string privateWorkbook)
    {
        return Prepare(privateWorkbook, false);
    }

    // Only canonical grid captures opt into preserving passive embedded Word bytes.
    // Embedded-document activation remains an unresolved, separate scope.
    public static Preparation PrepareGridCapture(string privateWorkbook)
    {
        return Prepare(privateWorkbook, true);
    }

    private static Preparation Prepare(string privateWorkbook, bool preservePassiveWord)
    {
        var result = new Preparation();
        var clock = Stopwatch.StartNew();
        var pending = privateWorkbook + ".sheet-ids-prepared";
        var ownsPending = false;
        try
        {
            using (var source = ZipFile.OpenRead(privateWorkbook))
            {
                var plan = Inspect(source, result, preservePassiveWord);
                if (plan == null) return result;
                if (result.PreservedEmbeddedWords.Count > 0)
                {
                    if (result.InspectedXmlBytes > 32L * 1024 * 1024)
                    {
                        Reject(result, "inspection_budget_exceeded");
                        return result;
                    }
                    foreach (var tab in plan.Tabs)
                        if (tab.GetAttribute("id", OfficeRel).Length == 0)
                        {
                            Reject(result, "opaque_object_with_unbound_declaration");
                            return result;
                        }
                }
                result.SourceSha256 = FileHash(privateWorkbook);
                for (var index = 0; index < plan.Tabs.Count; index++)
                {
                    var tab = plan.Tabs[index];
                    if (tab.GetAttribute("id", OfficeRel).Length == 0)
                        result.UnboundVeryHiddenIndices.Add(index);
                    result.Sheets.Add(new SheetMapping {
                        Name = tab.GetAttribute("name"), RelationshipId = tab.GetAttribute("id", OfficeRel),
                        OriginalId = UInt32.Parse(tab.GetAttribute("sheetId"), CultureInfo.InvariantCulture),
                        ReplacementId = (uint)index + 1
                    });
                    tab.SetAttribute("sheetId", ((uint)index + 1).ToString(CultureInfo.InvariantCulture));
                }
                result.ChangedParts.Add("xl/workbook.xml");
                if (plan.ChainRelationship != null)
                {
                    plan.ChainRelationship.ParentNode.RemoveChild(plan.ChainRelationship);
                    plan.ChainContentType.ParentNode.RemoveChild(plan.ChainContentType);
                    result.CalcChainRemoved = true;
                    result.ChangedParts.Add("xl/_rels/workbook.xml.rels");
                    result.ChangedParts.Add("[Content_Types].xml");
                }
                using (var file = new FileStream(pending, FileMode.CreateNew, FileAccess.Write))
                {
                    ownsPending = true;
                    WriteCopy(source, file, plan, result.CalcChainRemoved);
                }
            }
            File.Replace(pending, privateWorkbook, null);
            result.PreparedSha256 = FileHash(privateWorkbook);
            result.Status = "normalized_private_sheet_ids";
            result.Reason = result.PreservedEmbeddedWords.Count == 0 ? "closed_sheet_id_reference_package" :
                "passive_word_grid_sheet_id_reference_package";
            return result;
        }
        finally
        {
            clock.Stop();
            result.ElapsedMilliseconds = clock.ElapsedMilliseconds;
            if (ownsPending && File.Exists(pending)) File.Delete(pending);
        }
    }

    private static Plan Inspect(ZipArchive source, Preparation result, bool preservePassiveWord)
    {
        result.PackageParts = source.Entries.Count;
        var workbookParts = 0;
        foreach (var entry in source.Entries)
            if (String.Equals(entry.FullName, "xl/workbook.xml", StringComparison.OrdinalIgnoreCase)) workbookParts++;
        if (workbookParts != 1) return Reject(result, "ambiguous_workbook_part");
        var workbookEntry = source.GetEntry("xl/workbook.xml");
        if (workbookEntry == null) return Reject(result, "workbook_missing");
        var workbook = ReadXml(workbookEntry, result);
        if (workbook == null) return null;
        if (!RootIs(workbook, "workbook", Main)) return Reject(result, "unknown_workbook_namespace");
        result.WorkbookXmlSha256 = EntryHash(workbookEntry);
        var plan = new Plan { Workbook = workbook };
        var namespaces = new XmlNamespaceManager(workbook.NameTable);
        namespaces.AddNamespace("s", Main);
        var ids = new HashSet<uint>();
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var relationships = new HashSet<string>(StringComparer.Ordinal);
        var duplicate = false;
        foreach (XmlElement tab in workbook.SelectNodes("/s:workbook/s:sheets/s:sheet", namespaces))
        {
            uint id;
            if (!UInt32.TryParse(tab.GetAttribute("sheetId"), NumberStyles.None, CultureInfo.InvariantCulture, out id) || id == 0)
                return Reject(result, "invalid_sheet_id");
            duplicate |= !ids.Add(id);
            var relationshipId = tab.GetAttribute("id", OfficeRel);
            var unboundVeryHidden = IsClosedUnboundVeryHiddenDeclaration(tab);
            if (tab.GetAttribute("name").Length == 0 || !names.Add(tab.GetAttribute("name")) ||
                (relationshipId.Length == 0 && !unboundVeryHidden) ||
                (relationshipId.Length != 0 && !relationships.Add(relationshipId)))
                return Reject(result, "ambiguous_tab_binding");
            plan.Tabs.Add(tab);
        }
        result.SheetCount = plan.Tabs.Count;
        result.DuplicateIds = plan.Tabs.Count - ids.Count;
        if (plan.Tabs.Count == 0) return Reject(result, "empty_tab_inventory");
        if (!duplicate) return null;
        if (plan.Tabs.Count > 16384 || source.Entries.Count > 4096) return Reject(result, "inspection_budget_exceeded");
        foreach (var entry in source.Entries)
        {
            if (entry.Length > 512L * 1024 * 1024 - result.PackageUncompressedBytes)
                return Reject(result, "inspection_budget_exceeded");
            result.PackageUncompressedBytes += entry.Length;
        }
        plan.Relationships = ReadRequired(source, "xl/_rels/workbook.xml.rels", result);
        plan.ContentTypes = ReadRequired(source, "[Content_Types].xml", result);
        if (plan.Relationships == null || plan.ContentTypes == null) return null;
        if (!RootIs(plan.Relationships, "Relationships", PackageRel) || !RootIs(plan.ContentTypes, "Types", Types))
            return Reject(result, "invalid_package_catalogue");
        var types = ContentTypeMap(plan.ContentTypes);
        if (types == null || !BindTabsAndChain(source, plan, types)) return Reject(result, "ambiguous_sheet_or_chain_relationship");
        var paths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var entry in source.Entries)
        {
            var name = entry.FullName;
            if (!paths.Add(name) || name.StartsWith("/", StringComparison.Ordinal) || name.Contains("\\") ||
                Array.IndexOf(name.Split('/'), "..") >= 0) return Reject(result, "ambiguous_package_path");
            if (name.EndsWith("/", StringComparison.Ordinal)) continue;
            if (!name.EndsWith(".xml", StringComparison.Ordinal) && !name.EndsWith(".rels", StringComparison.Ordinal) &&
                !name.EndsWith(".vml", StringComparison.Ordinal))
            {
                if (UnusedPrintAliases.IsStaticBinary(entry, types)) continue;
                if (!preservePassiveWord) return Reject(result, "unsupported_binary_part");
                var embedded = EmbeddedWordCaptureScope.Inspect(source, entry);
                if (!embedded.Bound) return Reject(result, "unsupported_binary_part");
                if (result.PreservedEmbeddedWords.Count >= 16) return Reject(result, "inspection_budget_exceeded");
                result.PreservedEmbeddedWords.Add(embedded);
                continue;
            }
            if (name != "[Content_Types].xml" && !KnownXmlPart.IsMatch(name)) return Reject(result, "unknown_package_part");
            if (entry.Length > PartBudget && Regex.IsMatch(name, @"\Axl/worksheets/sheet[0-9]+\.xml\z"))
            {
                if (!InspectLargeWorksheet(entry, result)) return null;
                continue;
            }
            var document = name == "xl/workbook.xml" ? plan.Workbook :
                name == "xl/_rels/workbook.xml.rels" ? plan.Relationships :
                name == "[Content_Types].xml" ? plan.ContentTypes : ReadXml(entry, result);
            if (document == null) return null;
            if (Regex.IsMatch(name, @"\Axl/chartsheets/sheet[0-9]+\.xml\z") && !RootIs(document, "chartsheet", Main))
                return Reject(result, "unknown_chartsheet_root");
            if (Regex.IsMatch(name, @"\Axl/chartsheets/_rels/sheet[0-9]+\.xml\.rels\z") && !RootIs(document, "Relationships", PackageRel))
                return Reject(result, "unknown_chartsheet_relationship_root");
            if (name.StartsWith("xl/ctrlProps/", StringComparison.Ordinal) && !IsKnownIdIndependentFormControlProperties(document))
                return Reject(result, "unknown_form_control_properties");
            if (!InspectReferences(document, name, plan.Tabs.Count, result)) return null;
            if (name == ChainPart && !IsDerivedChain(document)) return Reject(result, "unknown_calculation_chain_content");
        }
        return plan;
    }

    // A worksheet cannot own workbook tab-ID fields or the chart/pivot-specific
    // extension contexts above. Inspect large worksheets without a DOM; retain
    // the same aggregate XML budget and fail closed on every unknown vocabulary.
    private static bool InspectLargeWorksheet(ZipArchiveEntry entry, Preparation result)
    {
        if (entry.Length > PackageBudget - result.InspectedXmlBytes)
            return RejectReference(result, "inspection_budget_exceeded");
        var settings = new XmlReaderSettings {
            DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null,
            MaxCharactersInDocument = PackageBudget
        };
        var sawRoot = false;
        try
        {
            using (var stream = entry.Open())
            using (var reader = XmlReader.Create(stream, settings))
                while (reader.Read())
                {
                    if (reader.NodeType != XmlNodeType.Element) continue;
                    if (!sawRoot)
                    {
                        if (reader.Depth != 0 || reader.LocalName != "worksheet" || reader.NamespaceURI != Main)
                            return RejectReference(result, "unknown_large_worksheet_root");
                        sawRoot = true;
                    }
                    if (!KnownNamespaces.Contains(reader.NamespaceURI) ||
                        reader.NamespaceURI == ChartDrawing || reader.NamespaceURI == PivotDefaultLayout ||
                        HasSheetIdToken(reader.LocalName))
                        return RejectReference(result, "unknown_large_worksheet_reference_context");
                    if (reader.MoveToFirstAttribute())
                    {
                        do
                        {
                            if (!KnownNamespaces.Contains(reader.NamespaceURI) ||
                                reader.NamespaceURI == ChartDrawing || reader.NamespaceURI == PivotDefaultLayout ||
                                HasSheetIdToken(reader.LocalName))
                                return RejectReference(result, "unknown_large_worksheet_attribute_context");
                        } while (reader.MoveToNextAttribute());
                        reader.MoveToElement();
                    }
                }
        }
        catch (XmlException)
        {
            return RejectReference(result, "unreadable_metadata_xml");
        }
        if (!sawRoot) return RejectReference(result, "unknown_large_worksheet_root");
        result.InspectedXmlParts++;
        result.InspectedXmlBytes += entry.Length;
        return true;
    }

    private static bool InspectReferences(XmlDocument document, string part, int tabs, Preparation result)
    {
        foreach (XmlElement node in document.SelectNodes("//*"))
        {
            // These extensions identify external resources or a boolean chart
            // option, never a local workbook tab ID. Validate their entire
            // vocabulary and placement; do not allow their namespaces broadly.
            if (node.NamespaceURI == "http://schemas.microsoft.com/office/spreadsheetml/2021/extlinks2021")
            {
                if (!IsKnownExternalUrlMetadata(node, document, part))
                    return RejectReference(result, "unknown_external_url_metadata_context");
                continue;
            }
            if (node.NamespaceURI == "http://schemas.microsoft.com/office/drawing/2012/chart")
            {
                if (!IsKnownLeaderLineSwitch(node, document, part))
                    return RejectReference(result, "unknown_leader_line_metadata_context");
                continue;
            }
            if (node.NamespaceURI == PivotDefaultLayout && !IsKnownPivotDefaultLayout(node, document, part))
                return RejectReference(result, "unknown_pivot_default_layout_context");
            if (node.NamespaceURI == ChartDrawing && !IsKnownChartShape(node, document, part))
                return RejectReference(result, "unknown_chart_shape_reference_context");
            if (!KnownNamespaces.Contains(node.NamespaceURI) || HasSheetIdToken(node.LocalName))
                return RejectReference(result, "unknown_namespace_or_sheet_id_element");
            foreach (XmlAttribute attribute in node.Attributes)
            {
                // This vocabulary defines elements, not namespaced attributes.
                // Reject it on other XML nodes as well as chart-shape nodes.
                if (attribute.NamespaceURI == PivotDefaultLayout)
                    return RejectReference(result, "unknown_pivot_default_layout_attribute_context");
                if (attribute.NamespaceURI == ChartDrawing)
                    return RejectReference(result, "unknown_chart_shape_attribute_context");
                if (!KnownNamespaces.Contains(attribute.NamespaceURI)) return RejectReference(result, "unknown_attribute_namespace");
                if (!HasSheetIdToken(attribute.LocalName)) continue;
                if (part == "xl/workbook.xml" && node.NamespaceURI == Main && node.LocalName == "sheet" &&
                    node.ParentNode.LocalName == "sheets" && node.ParentNode.NamespaceURI == Main &&
                    node.ParentNode.ParentNode == document.DocumentElement && attribute.Name == "sheetId") continue;
                uint index;
                if (part == "xl/workbook.xml" && node.NamespaceURI == Main && node.LocalName == "definedName" &&
                    node.ParentNode.LocalName == "definedNames" && attribute.Name == "localSheetId" &&
                    node.ParentNode.NamespaceURI == Main && node.ParentNode.ParentNode == document.DocumentElement &&
                    UInt32.TryParse(attribute.Value, NumberStyles.None, CultureInfo.InvariantCulture, out index) && index < tabs)
                { result.LocalScopeIndices++; continue; }
                // This is an external workbook's cache index, not our tab ID.
                if (part.StartsWith("xl/externalLinks/externalLink", StringComparison.Ordinal) &&
                    node.NamespaceURI == Main && node.LocalName == "sheetData" && node.ParentNode.LocalName == "sheetDataSet" &&
                    node.ParentNode.NamespaceURI == Main && RootIs(document, "externalLink", Main) &&
                    node.ParentNode.ParentNode != null && node.ParentNode.ParentNode.LocalName == "externalBook" &&
                    node.ParentNode.ParentNode.NamespaceURI == Main &&
                    node.ParentNode.ParentNode.ParentNode == document.DocumentElement &&
                    attribute.Name == "sheetId" && UInt32.TryParse(attribute.Value, NumberStyles.None, CultureInfo.InvariantCulture, out index) && index <= 65533)
                { result.ExternalCacheIndices++; continue; }
                return RejectReference(result, "unresolved_sheet_id_reference");
            }
        }
        return true;
    }

    private static bool IsKnownExternalUrlMetadata(XmlElement node, XmlDocument document, string part)
    {
        const string externalUrls = "http://schemas.microsoft.com/office/spreadsheetml/2021/extlinks2021";
        if (!Regex.IsMatch(part, @"\Axl/externalLinks/externalLink[0-9]+\.xml\z") ||
            !RootIs(document, "externalLink", Main)) return false;
        var container = node.LocalName == "alternateUrls" ? node : node.ParentNode as XmlElement;
        if (container == null || container.NamespaceURI != externalUrls || container.LocalName != "alternateUrls" ||
            !HasOnlyAttributes(container, "driveId", "itemId")) return false;
        var book = container.ParentNode as XmlElement;
        if (book == null || book.NamespaceURI != Main || book.LocalName != "externalBook" ||
            book.ParentNode != document.DocumentElement) return false;
        var previousOrder = -1;
        foreach (XmlNode child in container.ChildNodes)
        {
            var url = child as XmlElement;
            if (url == null)
            {
                if (!String.IsNullOrWhiteSpace(child.InnerText)) return false;
                continue;
            }
            if (url.NamespaceURI != externalUrls) return false;
            var order = url.LocalName == "absoluteUrl" ? 0 : url.LocalName == "relativeUrl" ? 1 : -1;
            if (order <= previousOrder || order < 0 || url.HasChildNodes ||
                String.IsNullOrWhiteSpace(url.GetAttribute("id", OfficeRel))) return false;
            foreach (XmlAttribute attribute in url.Attributes)
                if (attribute.NamespaceURI != "http://www.w3.org/2000/xmlns/" &&
                    !(attribute.NamespaceURI == OfficeRel && attribute.LocalName == "id")) return false;
            previousOrder = order;
        }
        return node == container || node.ParentNode == container;
    }

    private static bool IsKnownLeaderLineSwitch(XmlElement node, XmlDocument document, string part)
    {
        if (!Regex.IsMatch(part, @"\Axl/charts/chart[0-9]+\.xml\z") ||
            !RootIs(document, "chartSpace", Chart) || node.LocalName != "showLeaderLines" ||
            node.HasChildNodes || !HasOnlyAttributes(node, "val")) return false;
        var value = node.GetAttribute("val");
        if (value != "0" && value != "1" && value != "false" && value != "true") return false;
        var extension = node.ParentNode as XmlElement;
        if (extension == null || extension.NamespaceURI != Chart || extension.LocalName != "ext" ||
            !HasOnlyAttributes(extension, "uri") || extension.GetAttribute("uri") != "{CE6537A1-D6FC-4f65-9D91-7224C49458BB}") return false;
        var extensions = extension.ParentNode as XmlElement;
        var labels = extensions == null ? null : extensions.ParentNode as XmlElement;
        return extensions != null && extensions.NamespaceURI == Chart && extensions.LocalName == "extLst" &&
            labels != null && labels.NamespaceURI == Chart &&
            (labels.LocalName == "dLbls" || labels.LocalName == "dLbl");
    }

    private static bool IsKnownIdIndependentFormControlProperties(XmlDocument document)
    {
        return IsKnownButtonProperties(document) || IsKnownLocalDropProperties(document) ||
            IsKnownCheckableControlProperties(document);
    }

    // This deliberately narrow dropdown vocabulary contains only local A1 links
    // and control-local unsigned properties. Preserve its entire ZIP payload.
    // Qualified sheet names, formulas, extensions and other controls stay blocked.
    private static bool IsKnownLocalDropProperties(XmlDocument document)
    {
        if (!RootIs(document, "formControlPr", "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"))
            return false;
        var root = document.DocumentElement;
        if (!HasOnlyAttributes(root, "objectType", "dropLines", "dropStyle", "dx",
                "fmlaLink", "fmlaRange", "sel", "val") ||
            root.GetAttribute("objectType") != "Drop" || root.GetAttribute("dropStyle") != "combo")
            return false;
        foreach (XmlNode child in root.ChildNodes)
            if (child is XmlElement || !String.IsNullOrWhiteSpace(child.InnerText)) return false;

        uint dropLines, width, selected, hiddenRows;
        if (!TryUnsignedControlAttribute(root, "dropLines", out dropLines) || dropLines > 30000 ||
            !TryUnsignedControlAttribute(root, "dx", out width) ||
            !TryUnsignedControlAttribute(root, "sel", out selected) ||
            !TryUnsignedControlAttribute(root, "val", out hiddenRows))
            return false;
        int linkedColumn, linkedRow, firstColumn, firstRow, lastColumn, lastRow;
        var range = root.GetAttribute("fmlaRange").Split(':');
        if (range.Length != 2 ||
            !TryAbsoluteLocalCell(root.GetAttribute("fmlaLink"), out linkedColumn, out linkedRow) ||
            !TryAbsoluteLocalCell(range[0], out firstColumn, out firstRow) ||
            !TryAbsoluteLocalCell(range[1], out lastColumn, out lastRow) ||
            firstColumn != lastColumn || firstRow > lastRow)
            return false;
        var itemCount = (uint)(lastRow - firstRow + 1);
        return selected <= itemCount && hiddenRows <= itemCount;
    }

    private static bool TryUnsignedControlAttribute(XmlElement root, string name, out uint value)
    {
        return UInt32.TryParse(root.GetAttribute(name), NumberStyles.None,
            CultureInfo.InvariantCulture, out value);
    }

    private static bool TryAbsoluteLocalCell(string address, out int column, out int row)
    {
        column = 0;
        row = 0;
        var match = Regex.Match(address, @"\A\$([A-Z]{1,3})\$([1-9][0-9]{0,6})\z");
        if (!match.Success) return false;
        foreach (var letter in match.Groups[1].Value)
            column = column * 26 + letter - 'A' + 1;
        if (!Int32.TryParse(match.Groups[2].Value, NumberStyles.None,
                CultureInfo.InvariantCulture, out row))
            return false;
        return column <= 16384 && row <= 1048576;
    }

    // A closed Button-property leaf has no workbook tab-ID fields.
    // Preserve the whole part; reject other controls, bindings and extensions.
    // Selected-state and presentation flags do not name a workbook tab.
    // Cell bindings, macros, children and unexamined control attributes stay blocked.
    private static bool IsKnownCheckableControlProperties(XmlDocument document)
    {
        if (!RootIs(document, "formControlPr", "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main")) return false;
        var root = document.DocumentElement;
        var kind = root.GetAttribute("objectType");
        if (kind != "Radio" && kind != "CheckBox") return false;
        if (!HasOnlyAttributes(root, "objectType", "checked", "firstButton", "lockText", "noThreeD")) return false;
        if (kind != "Radio" && root.HasAttribute("firstButton")) return false;
        var selected = root.GetAttribute("checked");
        if (selected != "Checked" && selected != "Unchecked" && !(kind == "CheckBox" && selected == "Mixed")) return false;
        foreach (var name in new[] { "firstButton", "lockText", "noThreeD" })
        {
            if (!root.HasAttribute(name)) continue;
            var value = root.GetAttribute(name);
            if (value != "0" && value != "1" && value != "false" && value != "true") return false;
        }
        foreach (XmlNode child in root.ChildNodes)
            if (child is XmlElement || !String.IsNullOrWhiteSpace(child.InnerText)) return false;
        return true;
    }

    private static bool IsKnownButtonProperties(XmlDocument document)
    {
        if (!RootIs(document, "formControlPr", "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main")) return false;
        var root = document.DocumentElement;
        if (!HasOnlyAttributes(root, "objectType", "lockText") || root.GetAttribute("objectType") != "Button") return false;
        if (root.HasAttribute("lockText"))
        {
            var value = root.GetAttribute("lockText");
            if (value != "0" && value != "1" && value != "false" && value != "true") return false;
        }
        foreach (XmlNode child in root.ChildNodes)
            if (child is XmlElement || !String.IsNullOrWhiteSpace(child.InnerText)) return false;
        return true;
    }

    // This leaf contains only Boolean layout defaults, never workbook tab IDs.
    // Preserve its payload; admit only the documented owner and vocabulary.
    private static bool IsKnownPivotDefaultLayout(XmlElement node, XmlDocument document, string part)
    {
        if (!Regex.IsMatch(part, @"\Axl/pivotTables/pivotTable[0-9]+\.xml\z") ||
            !RootIs(document, "pivotTableDefinition", Main) ||
            node.LocalName != "pivotTableDefinition16") return false;
        var extension = node.ParentNode as XmlElement;
        var list = extension == null ? null : extension.ParentNode as XmlElement;
        if (extension == null || extension.LocalName != "ext" || extension.NamespaceURI != Main ||
            extension.GetAttribute("uri") != "{747A6164-185A-40DC-8AA5-F01512510D54}" ||
            !HasOnlyAttributes(extension, "uri") || list == null ||
            list.LocalName != "extLst" || list.NamespaceURI != Main ||
            list.ParentNode != document.DocumentElement || !HasOnlyAttributes(list)) return false;
        foreach (XmlNode child in list.ChildNodes)
        {
            var element = child as XmlElement;
            if (element != null && (element.LocalName != "ext" || element.NamespaceURI != Main)) return false;
        }
        foreach (XmlNode child in extension.ChildNodes)
            if (child is XmlElement && child != node) return false;
        var attributes = new[] { "EnabledSubtotalsDefault", "SubtotalsOnTopDefault", "InsertBlankRowDefault" };
        if (!HasOnlyAttributes(node, attributes)) return false;
        foreach (XmlAttribute attribute in node.Attributes)
        {
            if (attribute.NamespaceURI == "http://www.w3.org/2000/xmlns/") continue;
            if (attribute.Value != "0" && attribute.Value != "1" &&
                attribute.Value != "false" && attribute.Value != "true") return false;
        }
        foreach (XmlNode child in node.ChildNodes)
            if (child is XmlElement || !String.IsNullOrWhiteSpace(child.InnerText)) return false;
        return true;
    }

    // Chart-local object IDs are not workbook tab IDs. Only these inspected
    // shape contexts are admitted, and their complete XML payload stays intact.
    private static readonly Dictionary<string, string[]> ChartShapeParents = new Dictionary<string, string[]>(StringComparer.Ordinal)
    {
        { "relSizeAnchor", new[] { "userShapes" } },
        { "from", new[] { "relSizeAnchor" } },
        { "to", new[] { "relSizeAnchor" } },
        { "x", new[] { "from", "to" } },
        { "y", new[] { "from", "to" } },
        { "sp", new[] { "relSizeAnchor" } },
        { "cxnSp", new[] { "relSizeAnchor" } },
        { "graphicFrame", new[] { "relSizeAnchor" } },
        { "pic", new[] { "relSizeAnchor" } },
        { "nvSpPr", new[] { "sp" } },
        { "nvCxnSpPr", new[] { "cxnSp" } },
        { "nvGraphicFramePr", new[] { "graphicFrame" } },
        { "nvPicPr", new[] { "pic" } },
        { "cNvPr", new[] { "nvSpPr", "nvCxnSpPr", "nvGraphicFramePr", "nvPicPr" } },
        { "cNvSpPr", new[] { "nvSpPr" } },
        { "cNvCxnSpPr", new[] { "nvCxnSpPr" } },
        { "cNvGraphicFramePr", new[] { "nvGraphicFramePr" } },
        { "cNvPicPr", new[] { "nvPicPr" } },
        { "spPr", new[] { "sp", "cxnSp", "pic" } },
        { "txBody", new[] { "sp" } },
        { "xfrm", new[] { "graphicFrame" } },
        { "blipFill", new[] { "pic" } }
    };

    private static bool IsKnownChartShape(XmlElement node, XmlDocument document, string part)
    {
        if (!Regex.IsMatch(part, @"\Axl/drawings/drawing[0-9]+\.xml\z", RegexOptions.CultureInvariant) ||
            !RootIs(document, "userShapes", Chart)) return false;
        string[] parents;
        if (!ChartShapeParents.TryGetValue(node.LocalName, out parents)) return false;
        var parent = node.ParentNode as XmlElement;
        string expectedNamespace = node.LocalName == "relSizeAnchor" ? Chart : ChartDrawing;
        if (parent == null || parent.NamespaceURI != expectedNamespace ||
            Array.IndexOf(parents, parent.LocalName) < 0) return false;
        string[] attributes;
        switch (node.LocalName)
        {
            case "sp": attributes = new[] { "macro", "textlink" }; break;
            case "cxnSp":
            case "graphicFrame": attributes = new[] { "macro" }; break;
            case "cNvPr": attributes = new[] { "id", "name" }; break;
            case "cNvSpPr": attributes = new[] { "txBox" }; break;
            case "spPr": attributes = new[] { "bwMode" }; break;
            default: attributes = new string[0]; break;
        }
        if (!HasOnlyAttributes(node, attributes)) return false;
        uint objectId;
        return node.LocalName != "cNvPr" || UInt32.TryParse(node.GetAttribute("id"),
            NumberStyles.None, CultureInfo.InvariantCulture, out objectId);
    }

    // No worksheet payload is invented here. A successful native save must
    // separately prove that Excel materialized these declarations as empty sheets.
    private static bool IsClosedUnboundVeryHiddenDeclaration(XmlElement tab)
    {
        if (!tab.HasAttribute("id", OfficeRel) || tab.GetAttribute("id", OfficeRel).Length != 0 ||
            tab.GetAttribute("state") != "veryHidden" || tab.HasChildNodes) return false;
        foreach (XmlAttribute attribute in tab.Attributes)
        {
            if (attribute.NamespaceURI == "http://www.w3.org/2000/xmlns/") continue;
            if (attribute.NamespaceURI == OfficeRel && attribute.LocalName == "id") continue;
            if (attribute.NamespaceURI.Length == 0 &&
                Array.IndexOf(new[] { "name", "sheetId", "state" }, attribute.LocalName) >= 0) continue;
            return false;
        }
        return true;
    }

    private static bool BindTabsAndChain(ZipArchive source, Plan plan, Dictionary<string, string> types)
    {
        var rels = new Dictionary<string, XmlElement>(StringComparer.Ordinal);
        foreach (XmlNode child in plan.Relationships.DocumentElement.ChildNodes)
        {
            var rel = child as XmlElement;
            if (rel == null) continue;
            if (rel.LocalName != "Relationship" || rel.NamespaceURI != PackageRel || rel.GetAttribute("Id").Length == 0 ||
                rels.ContainsKey(rel.GetAttribute("Id"))) return false;
            rels.Add(rel.GetAttribute("Id"), rel);
            if (rel.GetAttribute("Type") != OfficeRel + "/calcChain") continue;
            if (plan.ChainRelationship != null || !HasOnlyAttributes(rel, "Id", "Type", "Target") || rel.HasAttribute("TargetMode") ||
                (rel.GetAttribute("Target") != "calcChain.xml" && rel.GetAttribute("Target") != "/xl/calcChain.xml")) return false;
            plan.ChainRelationship = rel;
        }
        var tabTargets = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var tab in plan.Tabs)
        {
            // Closed unbound declarations have no relationship to resolve in this source.
            if (tab.GetAttribute("id", OfficeRel).Length == 0) continue;
            XmlElement rel;
            if (!rels.TryGetValue(tab.GetAttribute("id", OfficeRel), out rel) || rel.HasAttribute("TargetMode")) return false;
            var kind = rel.GetAttribute("Type");
            var isChartSheet = kind == OfficeRel + "/chartsheet";
            if (!isChartSheet && kind != OfficeRel + "/worksheet") return false;
            var directory = isChartSheet ? "chartsheets" : "worksheets";
            var target = rel.GetAttribute("Target");
            if (!Regex.IsMatch(target, @"\A" + directory + @"/sheet[0-9]+\.xml\z") ||
                !tabTargets.Add(target) || source.GetEntry("xl/" + target) == null) return false;
            string contentType;
            if (isChartSheet && (!types.TryGetValue("xl/" + target, out contentType) ||
                contentType != "application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml")) return false;
        }
        foreach (XmlNode child in plan.ContentTypes.DocumentElement.ChildNodes)
        {
            var item = child as XmlElement;
            if (item == null || item.GetAttribute("PartName") != "/" + ChainPart) continue;
            if (plan.ChainContentType != null || !HasOnlyAttributes(item, "PartName", "ContentType") ||
                item.LocalName != "Override" || item.NamespaceURI != Types ||
                item.GetAttribute("ContentType") != "application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml") return false;
            plan.ChainContentType = item;
        }
        var present = source.GetEntry(ChainPart) != null;
        return present == (plan.ChainRelationship != null) && present == (plan.ChainContentType != null);
    }

    private static bool HasOnlyAttributes(XmlElement element, params string[] allowed)
    {
        foreach (XmlAttribute attribute in element.Attributes)
            if (attribute.NamespaceURI != "http://www.w3.org/2000/xmlns/" &&
                (attribute.NamespaceURI.Length != 0 || Array.IndexOf(allowed, attribute.Name) < 0)) return false;
        return true;
    }

    private static bool IsDerivedChain(XmlDocument document)
    {
        if (!RootIs(document, "calcChain", Main)) return false;
        foreach (XmlAttribute attribute in document.DocumentElement.Attributes)
            if (attribute.NamespaceURI != "http://www.w3.org/2000/xmlns/") return false;
        foreach (XmlNode child in document.DocumentElement.ChildNodes)
        {
            var cell = child as XmlElement;
            if (cell == null) continue;
            if (cell.LocalName != "c" || cell.NamespaceURI != Main || !String.IsNullOrWhiteSpace(cell.InnerText)) return false;
            foreach (XmlNode nested in cell.ChildNodes) if (nested is XmlElement) return false;
            foreach (XmlAttribute attribute in cell.Attributes)
                if (attribute.NamespaceURI.Length != 0 || Array.IndexOf(new[] { "r", "i", "a", "l", "s", "t" }, attribute.Name) < 0) return false;
            if (!cell.HasAttribute("r")) return false;
        }
        return true;
    }

    private static Dictionary<string, string> ContentTypeMap(XmlDocument document)
    {
        var result = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        foreach (XmlNode child in document.DocumentElement.ChildNodes)
        {
            var item = child as XmlElement;
            if (item == null) continue;
            if (item.NamespaceURI != Types || (item.LocalName != "Default" && item.LocalName != "Override")) return null;
            var key = item.LocalName == "Default" ? "*." + item.GetAttribute("Extension") : item.GetAttribute("PartName").TrimStart('/');
            if (result.ContainsKey(key) || item.GetAttribute("ContentType").Length == 0) return null;
            result.Add(key, item.GetAttribute("ContentType"));
        }
        return result;
    }

    private static XmlDocument ReadRequired(ZipArchive source, string name, Preparation result)
    {
        var entry = source.GetEntry(name);
        if (entry == null) { Reject(result, "required_part_missing"); return null; }
        return ReadXml(entry, result);
    }

    private static XmlDocument ReadXml(ZipArchiveEntry entry, Preparation result)
    {
        if (entry.Length > PartBudget || entry.Length > PackageBudget - result.InspectedXmlBytes)
        { Reject(result, "inspection_budget_exceeded"); return null; }
        var settings = new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null, MaxCharactersInDocument = PartBudget };
        var document = new XmlDocument { PreserveWhitespace = true, XmlResolver = null };
        try
        {
            using (var stream = entry.Open()) using (var reader = XmlReader.Create(stream, settings)) document.Load(reader);
        }
        catch (XmlException)
        {
            Reject(result, "unreadable_metadata_xml");
            return null;
        }
        result.InspectedXmlParts++;
        result.InspectedXmlBytes += entry.Length;
        return document;
    }

    private static void WriteCopy(ZipArchive source, Stream output, Plan plan, bool removeChain)
    {
        using (var target = new ZipArchive(output, ZipArchiveMode.Create, true))
            foreach (var entry in source.Entries)
            {
                if (removeChain && entry.FullName == ChainPart) continue;
                var created = target.CreateEntry(entry.FullName, CompressionLevel.Optimal);
                created.LastWriteTime = entry.LastWriteTime;
                var document = entry.FullName == "xl/workbook.xml" ? plan.Workbook :
                    removeChain && entry.FullName == "xl/_rels/workbook.xml.rels" ? plan.Relationships :
                    removeChain && entry.FullName == "[Content_Types].xml" ? plan.ContentTypes : null;
                using (var stream = created.Open())
                {
                    if (document == null) { using (var input = entry.Open()) input.CopyTo(stream); }
                    else using (var writer = XmlWriter.Create(stream, new XmlWriterSettings { Encoding = new UTF8Encoding(false), Indent = false })) document.Save(writer);
                }
            }
    }

    private static bool RootIs(XmlDocument document, string name, string ns)
    { return document.DocumentElement != null && document.DocumentElement.LocalName == name && document.DocumentElement.NamespaceURI == ns; }
    private static bool HasSheetIdToken(string name) { return name.IndexOf("sheetid", StringComparison.OrdinalIgnoreCase) >= 0; }
    private static Plan Reject(Preparation result, string reason) { result.Status = "rejected"; result.Reason = reason; return null; }
    private static bool RejectReference(Preparation result, string reason) { Reject(result, reason); return false; }
    private static string FileHash(string path) { using (var stream = File.OpenRead(path)) return Hash(stream); }
    private static string EntryHash(ZipArchiveEntry entry) { using (var stream = entry.Open()) return Hash(stream); }
    private static string Hash(Stream stream)
    { using (var hash = SHA256.Create()) return BitConverter.ToString(hash.ComputeHash(stream)).Replace("-", "").ToLowerInvariant(); }
}
