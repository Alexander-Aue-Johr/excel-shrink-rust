using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;

public static class CaptureWorkbook
{
    public sealed class RowBreakSpanChange
    {
        public string WorksheetPart;
        public uint BreakId;
        public uint Minimum;
        public uint Maximum;
    }

    public sealed class RowBreakSpanPreparation
    {
        public string SourceSha256;
        public string PreparedSha256;
        public readonly List<RowBreakSpanChange> Changes = new List<RowBreakSpanChange>();
    }

    public sealed class XllHintPreparation
    {
        public int InspectedWorksheets;
        public int BudgetSkippedWorksheets;
        public int ClearedHints;
        public int ArithmeticHints;
        public int LegacyDateHints;
    }

    // This optional inspection has its own bounds; it must never impose a DOM
    // requirement on the ordinary streaming preparation of large worksheets.
    private const long XllWorksheetInspectionBytes = 1024 * 1024;
    private const long XllWorkbookInspectionBytes = 16 * XllWorksheetInspectionBytes;

    /// <summary>Experimental preparation for disposable copies only. Callers must
    /// still run and verify an explicit full rebuild; this is not a cache verdict.</summary>
    public static XllHintPreparation PrepareKnownXllErrorHints(string workbook)
    {
        var result = new XllHintPreparation();
        var pending = workbook + ".xll-prepared";
        var ownsPending = false;
        long inspectedBytes = 0;
        try
        {
            using (var source = ZipFile.OpenRead(workbook))
            {
                var worksheets = WorksheetParts(source);
                var sheetNames = ReadHintWorksheetNames(source);
                var changedParts = new Dictionary<string, XmlDocument>(StringComparer.Ordinal);
                foreach (var entry in source.Entries)
                {
                    if (!worksheets.Contains(entry.FullName)) continue;
                    if (entry.Length > XllWorksheetInspectionBytes ||
                        entry.Length > XllWorkbookInspectionBytes - inspectedBytes)
                    {
                        result.BudgetSkippedWorksheets++;
                        continue;
                    }
                    inspectedBytes += entry.Length;
                    result.InspectedWorksheets++;
                    var document = ReadDocument(source, entry.FullName);
                    var cleared = ClearKnownXllErrorHints(document, sheetNames, result);
                    result.ClearedHints += cleared;
                    if (cleared != 0) changedParts.Add(entry.FullName, document);
                }
                // Ordinary workbooks must not incur another whole-package write.
                if (changedParts.Count == 0) return result;
                using (var file = new FileStream(pending, FileMode.CreateNew))
                {
                    ownsPending = true;
                    using (var output = new ZipArchive(file, ZipArchiveMode.Create))
                    {
                        foreach (var entry in source.Entries)
                        {
                            var copy = output.CreateEntry(entry.FullName, CompressionLevel.Fastest);
                            copy.LastWriteTime = entry.LastWriteTime;
                            using (var target = copy.Open())
                            {
                                XmlDocument changed;
                                if (changedParts.TryGetValue(entry.FullName, out changed)) changed.Save(target);
                                else using (var input = entry.Open()) input.CopyTo(target);
                            }
                        }
                    }
                }
            }
            File.Replace(pending, workbook, null);
            return result;
        }
        finally { if (ownsPending && File.Exists(pending)) File.Delete(pending); }
    }

    private static HashSet<string> ReadHintWorksheetNames(ZipArchive source)
    {
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var entry = source.GetEntry("xl/workbook.xml");
        if (entry == null || entry.Length > XllWorksheetInspectionBytes) return names;
        var document = ReadDocument(source, entry.FullName);
        var namespaces = new XmlNamespaceManager(document.NameTable);
        namespaces.AddNamespace("s", "http://schemas.openxmlformats.org/spreadsheetml/2006/main");
        foreach (XmlElement sheet in document.SelectNodes("/s:workbook/s:sheets/s:sheet", namespaces))
            names.Add(sheet.GetAttribute("name"));
        return names;
    }

    private static int ClearKnownXllErrorHints(XmlDocument document, ISet<string> sheetNames,
        XllHintPreparation result)
    {
        const string ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        var root = document.DocumentElement;
        if (root == null || root.LocalName != "worksheet" || root.NamespaceURI != ns) return 0;
        var namespaces = new XmlNamespaceManager(document.NameTable);
        namespaces.AddNamespace("s", ns);
        var cleared = 0;
        foreach (XmlElement cell in root.SelectNodes("s:sheetData/s:row/s:c", namespaces))
        {
            if (cell.GetAttribute("t") != "e" || !HasOnlyAttributes(cell, "r", "s", "t")) continue;
            var formula = cell["f", ns];
            var value = cell["v", ns];
            if (formula == null || value == null || formula.Attributes.Count != 1 ||
                formula.GetAttribute("ca") != "1" || !HasOnlyAttributes(formula, "ca") ||
                value.Attributes.Count != 0 || value.InnerText != "#NAME?" ||
                !HasOnlyText(formula) || !HasOnlyText(value)) continue;
            var arithmetic = IsLocalScalarArithmetic(formula.InnerText, sheetNames);
            var legacyDate = IsKnownLegacyDateCall(formula.InnerText, sheetNames);
            if (!arithmetic && !legacyDate && !IsKnownXllCall(formula.InnerText)) continue;
            var ordinaryChildren = true;
            foreach (XmlNode child in cell.ChildNodes)
                if (child != formula && child != value && child.NodeType != XmlNodeType.Whitespace &&
                    child.NodeType != XmlNodeType.SignificantWhitespace) ordinaryChildren = false;
            if (!ordinaryChildren) continue;
            formula.RemoveAttribute("ca");
            cleared++;
            if (arithmetic) result.ArithmeticHints++;
            if (legacyDate) result.LegacyDateHints++;
        }
        return cleared;
    }

    // This recognizes only the expression's own scalar arithmetic, not the
    // volatility or semantics of its dependencies. Explicit FullRebuild and its
    // successful completion remain mandatory; cached errors are never a verdict.
    private static readonly Regex ArithmeticToken = new Regex(
        @"\G\s*(?:(?:(?<sheet>'(?:[^']|'')+'|[A-Za-z_][A-Za-z0-9_]*)!)?" +
        @"(?<cell>\$?(?<column>[A-Z]{1,3})\$?(?<row>[1-9][0-9]{0,6}))|" +
        @"(?<number>(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?)|(?<operator>[()+*/-]))",
        RegexOptions.CultureInvariant);

    private static readonly Regex LegacyDateExpression = new Regex(
        @"\A_xludf\.EOMONTH\((?<cell>\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6}),0\)(?:\+1|-\k<cell>\+1)\z",
        RegexOptions.CultureInvariant);

    private static bool IsKnownLegacyDateCall(string formula, ISet<string> sheetNames)
    {
        // Preserve the legacy function text and cached error. Recognizing these
        // two expressions does not resolve the UDF; FullRebuild is still required.
        var match = LegacyDateExpression.Match(formula);
        return match.Success && IsLocalScalarArithmetic(match.Groups["cell"].Value, sheetNames);
    }

    private static bool IsLocalScalarArithmetic(string formula, ISet<string> sheetNames)
    {
        if (string.IsNullOrWhiteSpace(formula) || formula.Length > 65536) return false;
        var needsOperand = true;
        var hasReference = false;
        var parentheses = 0;
        var tokens = 0;
        var position = 0;
        while (position < formula.Length)
        {
            if (char.IsWhiteSpace(formula[position])) { position++; continue; }
            if (++tokens > 4096) return false;
            var token = ArithmeticToken.Match(formula, position);
            if (!token.Success) return false;
            position += token.Length;
            if (token.Groups["cell"].Success || token.Groups["number"].Success)
            {
                if (!needsOperand) return false;
                if (token.Groups["cell"].Success)
                {
                    var column = 0;
                    foreach (var character in token.Groups["column"].Value)
                        column = column * 26 + character - 'A' + 1;
                    int row;
                    if (column > 16384 || !int.TryParse(token.Groups["row"].Value, out row) ||
                        row > 1048576) return false;
                    if (token.Groups["sheet"].Success)
                    {
                        var sheet = token.Groups["sheet"].Value;
                        if (sheet.StartsWith("'", StringComparison.Ordinal))
                            sheet = sheet.Substring(1, sheet.Length - 2).Replace("''", "'");
                        if (!sheetNames.Contains(sheet)) return false;
                    }
                    hasReference = true;
                }
                needsOperand = false;
                continue;
            }
            var symbol = token.Groups["operator"].Value[0];
            if (symbol == '(')
            {
                if (!needsOperand || ++parentheses > 64) return false;
            }
            else if (symbol == ')')
            {
                if (needsOperand || parentheses-- == 0) return false;
            }
            else
            {
                if (needsOperand && symbol != '+' && symbol != '-') return false;
                needsOperand = true;
            }
        }
        return hasReference && !needsOperand && parentheses == 0;
    }

    private static bool HasOnlyAttributes(XmlElement element, params string[] names)
    {
        foreach (XmlAttribute attribute in element.Attributes)
            if (attribute.NamespaceURI.Length != 0 || Array.IndexOf(names, attribute.Name) < 0) return false;
        return true;
    }

    private static bool HasOnlyText(XmlElement element)
    {
        foreach (XmlNode child in element.ChildNodes)
            if (child.NodeType != XmlNodeType.Text) return false;
        return true;
    }

    private static bool IsKnownXllCall(string formula)
    {
        string arguments;
        int expectedArguments;
        if (formula.StartsWith("_xll.COD(", StringComparison.Ordinal))
        {
            arguments = formula.Substring(9);
            expectedArguments = 9;
        }
        else if (formula.StartsWith("_xll.CODPREM(", StringComparison.Ordinal))
        {
            arguments = formula.Substring(13);
            expectedArguments = 7;
        }
        else return false;
        if (!arguments.EndsWith(")", StringComparison.Ordinal)) return false;
        var references = arguments.Substring(0, arguments.Length - 1).Split(',');
        if (references.Length != expectedArguments) return false;
        foreach (var reference in references)
        {
            var index = 0;
            if (index < reference.Length && reference[index] == '$') index++;
            var column = 0;
            var letters = 0;
            while (index < reference.Length && reference[index] >= 'A' && reference[index] <= 'Z')
            {
                if (++letters > 3) return false;
                column = column * 26 + reference[index++] - 'A' + 1;
            }
            if (column < 1 || column > 16384) return false;
            if (index < reference.Length && reference[index] == '$') index++;
            if (index == reference.Length || reference[index] < '1' || reference[index] > '9') return false;
            var row = 0;
            while (index < reference.Length && reference[index] >= '0' && reference[index] <= '9')
            {
                row = row * 10 + reference[index++] - '0';
                if (row > 1048576) return false;
            }
            if (index != reference.Length) return false;
        }
        return true;
    }

    private static readonly HashSet<string> FollowingElements = new HashSet<string>(StringComparer.Ordinal) {
        "smartTags", "drawing", "drawingHF", "legacyDrawing", "legacyDrawingHF", "picture",
        "oleObjects", "controls", "webPublishItems", "tableParts", "extLst"
    };

    public static void HideErrorIndicators(string workbook)
    {
        Prepare(workbook, null, true, false);
    }

    // Only the disposable capture copy may be passed here. Open-time measurement
    // and shrink inputs retain their original workbook/view state.
    public sealed class StartupWorksheetSelection
    {
        public int PreferredIndex;
        public int SelectedIndex;
        public string PreferredPart;
        public string SelectedPart;
        public string Reason = "preferred_without_pivot";
        public int InspectedMetadataParts;
        public long InspectedMetadataBytes;
    }

    /// <summary>Choose an existing visible startup worksheet without changing the package.
    /// A saved selection inside a PivotTable can open its field list instead of the add-in.
    /// This changes only the initial UI sheet; every requested sheet is still compared.</summary>
    public static StartupWorksheetSelection ChooseStartupWorksheet(string workbook, int preferredIndex)
    {
        if (preferredIndex < 1) throw new ArgumentOutOfRangeException("preferredIndex");
        var result = new StartupWorksheetSelection { PreferredIndex = preferredIndex, SelectedIndex = preferredIndex };
        using (var source = ZipFile.OpenRead(workbook))
        {
            if (source.Entries.Count > 8192) { result.Reason = "inspection_limit"; return result; }
            foreach (var part in new[] { "[Content_Types].xml", "xl/workbook.xml", "xl/_rels/workbook.xml.rels" })
                if (!AllowStartupMetadata(source, part, result, false)) return result;

            var worksheets = WorksheetParts(source);
            var selection = ReadInitialSelection(source, preferredIndex, worksheets);
            if (!worksheets.Contains(selection.SelectedPart))
                throw new InvalidDataException("Preferred startup sheet is not a worksheet.");
            result.PreferredPart = result.SelectedPart = selection.SelectedPart;
            bool? preferredHasPivot = HasStartupPivotRelationship(source, selection.SelectedPart, result);
            if (!preferredHasPivot.HasValue || !preferredHasPivot.Value) return result;

            var ns = new XmlNamespaceManager(selection.Workbook.NameTable);
            ns.AddNamespace("s", selection.Workbook.DocumentElement.NamespaceURI);
            var sheets = selection.Workbook.SelectNodes("/s:workbook/s:sheets/s:sheet", ns);
            var uncertainAlternative = false;
            for (var index = 0; index < sheets.Count; index++)
            {
                var sheet = (XmlElement)sheets[index];
                if (index + 1 == preferredIndex) continue;
                var state = sheet.GetAttribute("state");
                if (state.Length != 0 && state != "visible") continue;
                var part = selection.PartsByRelationship[RelationshipId(sheet)];
                if (!worksheets.Contains(part)) continue;
                bool? hasPivot = HasStartupPivotRelationship(source, part, result);
                if (hasPivot == false)
                {
                    result.SelectedIndex = index + 1;
                    result.SelectedPart = part;
                    result.Reason = "alternative_without_pivot";
                    return result;
                }
                if (!hasPivot.HasValue) uncertainAlternative = true;
                if (result.Reason == "inspection_limit") return result;
            }
            result.Reason = uncertainAlternative ? "unsupported_metadata" : "no_alternative_without_pivot";
            return result;
        }
    }

    // This optional UI choice must not turn a large worksheet into a DOM. Inspect
    // only small package/relationship metadata; a limit preserves the old startup.
    private static bool AllowStartupMetadata(ZipArchive source, string part,
        StartupWorksheetSelection result, bool optional)
    {
        ZipArchiveEntry entry = null;
        foreach (var candidate in source.Entries)
        {
            if (!String.Equals(candidate.FullName, part, StringComparison.OrdinalIgnoreCase)) continue;
            if (entry != null || candidate.FullName != part)
            {
                result.Reason = "ambiguous_metadata";
                return false;
            }
            entry = candidate;
        }
        if (entry == null)
        {
            if (!optional) result.Reason = "unsupported_metadata";
            return optional;
        }
        if (entry.Length > 1024 * 1024 || result.InspectedMetadataParts >= 128 ||
            result.InspectedMetadataBytes + entry.Length > 8 * 1024 * 1024)
        {
            result.Reason = "inspection_limit";
            return false;
        }
        result.InspectedMetadataParts++;
        result.InspectedMetadataBytes += entry.Length;
        return true;
    }

    private static bool? HasStartupPivotRelationship(ZipArchive source, string worksheetPart,
        StartupWorksheetSelection result)
    {
        var separator = worksheetPart.LastIndexOf('/');
        var part = worksheetPart.Substring(0, separator + 1) + "_rels/" +
            worksheetPart.Substring(separator + 1) + ".rels";
        if (!AllowStartupMetadata(source, part, result, true)) return null;
        if (source.GetEntry(part) == null) return false;
        XmlDocument document;
        try { document = ReadDocument(source, part); }
        catch (XmlException) { result.Reason = "unsupported_metadata"; return null; }
        const string packageRel = "http://schemas.openxmlformats.org/package/2006/relationships";
        if (document.DocumentElement.LocalName != "Relationships" || document.DocumentElement.NamespaceURI != packageRel)
        {
            result.Reason = "unsupported_metadata";
            return null;
        }
        var ids = new HashSet<string>(StringComparer.Ordinal);
        var found = false;
        foreach (XmlNode node in document.DocumentElement.ChildNodes)
        {
            var relation = node as XmlElement;
            if (relation == null) continue;
            var id = relation.GetAttribute("Id");
            var type = relation.GetAttribute("Type");
            if (relation.NamespaceURI != packageRel || relation.LocalName != "Relationship" ||
                id.Length == 0 || !ids.Add(id) || type.Length == 0 || relation.GetAttribute("Target").Length == 0)
            {
                result.Reason = "unsupported_metadata";
                return null;
            }
            if (type == "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable" ||
                type == "http://purl.oclc.org/ooxml/officeDocument/relationships/pivotTable") found = true;
            else if (type.EndsWith("/pivotTable", StringComparison.Ordinal))
            {
                result.Reason = "unsupported_metadata";
                return null;
            }
        }
        return found;
    }

    public static void PrepareCapture(string workbook, int initialWorksheet, bool hideErrorIndicators)
    {
        PrepareCapture(workbook, initialWorksheet, hideErrorIndicators, false);
    }

    /// <summary>Prepare a disposable comparison copy. Manual calculation suppresses the
    /// implicit open/save recalculation; an explicit full rebuild remains a separate job.</summary>
    public static void PrepareCapture(string workbook, int initialWorksheet, bool hideErrorIndicators, bool manualCalculation)
    {
        if (initialWorksheet < 1) throw new ArgumentOutOfRangeException("initialWorksheet");
        Prepare(workbook, initialWorksheet, hideErrorIndicators, manualCalculation);
    }

    /// <summary>Complete missing manual row-break span maxima only in a private capture copy.
    /// This enables grid inspection; it does not establish print-layout equivalence.</summary>
    public static RowBreakSpanPreparation PrepareCaptureWithRowBreakSpans(string workbook,
        int initialWorksheet, bool hideErrorIndicators, bool manualCalculation)
    {
        if (initialWorksheet < 1) throw new ArgumentOutOfRangeException("initialWorksheet");
        var result = new RowBreakSpanPreparation();
        Prepare(workbook, initialWorksheet, hideErrorIndicators, manualCalculation, result);
        return result;
    }

    // Chart-only workbooks still need a native window for the add-in. Select
    // an existing visible chart sheet without changing any sheet visibility.
    public static int FindVisibleChartSheetIndex(string workbook)
    {
        using (var source = ZipFile.OpenRead(workbook))
        {
            var document = ReadDocument(source, "xl/workbook.xml");
            var root = document.DocumentElement;
            var namespaces = new XmlNamespaceManager(document.NameTable);
            namespaces.AddNamespace("s", root.NamespaceURI);
            var sheets = root.SelectNodes("s:sheets/s:sheet", namespaces);
            var worksheets = WorksheetParts(source);
            for (var index = 0; index < sheets.Count; index++)
            {
                var sheet = (XmlElement)sheets[index];
                var state = sheet.GetAttribute("state");
                if (state.Length != 0 && state != "visible") continue;
                var selection = ReadInitialSelection(source, index + 1, worksheets);
                if (!worksheets.Contains(selection.SelectedPart)) return index + 1;
            }
        }
        throw new InvalidDataException("Workbook has no visible chart sheet for capture startup.");
    }

    /// <summary>Suppress implicit calculation without changing formulas, cached values or iteration settings.</summary>
    private static void SetManualCalculation(XmlDocument workbook)
    {
        var root = workbook.DocumentElement;
        var calculation = root["calcPr", root.NamespaceURI];
        if (calculation == null)
        {
            calculation = workbook.CreateElement(root.Prefix, "calcPr", root.NamespaceURI);
            var following = new HashSet<string>(StringComparer.Ordinal) {
                "oleSize", "customWorkbookViews", "pivotCaches", "smartTagPr", "smartTagTypes",
                "webPublishing", "fileRecoveryPr", "webPublishObjects", "extLst"
            };
            XmlNode next = null;
            foreach (XmlNode child in root.ChildNodes)
                if (child.NamespaceURI == root.NamespaceURI && following.Contains(child.LocalName)) { next = child; break; }
            root.InsertBefore(calculation, next);
        }
        calculation.SetAttribute("calcMode", "manual");
        calculation.SetAttribute("fullCalcOnLoad", "0");
        calculation.SetAttribute("forceFullCalc", "0");
        calculation.SetAttribute("calcOnSave", "0");
    }

    /// <summary>Disable the automatic earlier-version check in disposable XLSX copies.
    /// This changes no file format and does not accept repair or data-loss prompts.</summary>
    private static void DisableCompatibilityCheck(XmlDocument workbook)
    {
        var root = workbook.DocumentElement;
        var properties = root["workbookPr", root.NamespaceURI];
        if (properties == null) return;
        var check = properties.GetAttribute("checkCompatibility");
        if (check == "1" || check == "true") properties.SetAttribute("checkCompatibility", "0");
    }

    /// <summary>Remove only the optional read-only opening recommendation from a disposable
    /// copy. Reservation passwords and workbook/sheet protection remain intact.</summary>
    private static void DisableReadOnlyRecommendation(XmlDocument workbook)
    {
        var root = workbook.DocumentElement;
        var sharing = root["fileSharing", root.NamespaceURI];
        if (sharing == null) return;
        var recommended = sharing.GetAttribute("readOnlyRecommended");
        if (recommended == "1" || recommended == "true") sharing.SetAttribute("readOnlyRecommended", "0");
    }
    /// <summary>Inspect the private copy before preparation so the resident can
    /// retain whether its old shared-editing header was unlinked.</summary>
    public static bool HasLegacySharedHeaderLink(string workbook)
    {
        using (var source = ZipFile.OpenRead(workbook))
            return LegacySharedHeaderLinks(ReadDocument(source, "xl/_rels/workbook.xml.rels")).Count != 0;
    }

    private static List<XmlElement> LegacySharedHeaderLinks(XmlDocument relationships)
    {
        var links = new List<XmlElement>();
        const string ns = "http://schemas.openxmlformats.org/package/2006/relationships";
        const string type = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/revisionHeaders";
        foreach (XmlNode node in relationships.DocumentElement.ChildNodes)
        {
            var relation = node as XmlElement;
            if (relation != null && relation.NamespaceURI == ns && relation.LocalName == "Relationship" &&
                relation.GetAttribute("Type") == type) links.Add(relation);
        }
        return links;
    }

    // Shared editing prevents even Workbook.name from synchronizing in Office.js.
    // Unlink only its internal header in disposable capture copies. Keep every
    // revision part and cell payload; the ordinary save/rebuild controls still run.
    private static bool UnlinkLegacySharedHeader(ZipArchive source, XmlDocument relationships)
    {
        var links = LegacySharedHeaderLinks(relationships);
        if (links.Count == 0) return false;
        if (links.Count != 1) throw new InvalidDataException("Multiple legacy shared revision headers.");
        var link = links[0];
        foreach (XmlAttribute attribute in link.Attributes)
            if (attribute.NamespaceURI.Length != 0 ||
                (attribute.Name != "Id" && attribute.Name != "Type" && attribute.Name != "Target" && attribute.Name != "TargetMode"))
                throw new InvalidDataException("Unsupported legacy shared header relationship attributes.");
        var mode = link.GetAttribute("TargetMode");
        if ((mode.Length != 0 && mode != "Internal") || link.GetAttribute("Id").Length == 0 ||
            source.GetEntry(SheetPart(link.GetAttribute("Target"))) == null)
            throw new InvalidDataException("Invalid or external legacy shared header relationship.");
        link.ParentNode.RemoveChild(link);
        return true;
    }

    private sealed class InitialSelection
    {
        public XmlDocument Workbook;
        public XmlDocument CaptureRelationships;
        public HashSet<string> SheetParts;
        public string SelectedPart;
        public int ViewCount;
        public Dictionary<string, string> PartsByRelationship;
    }

    private static void Prepare(string workbook, int? initialWorksheet, bool hideErrorIndicators,
        bool manualCalculation, RowBreakSpanPreparation rowBreaks = null)
    {
        var pending = workbook + ".prepared";
        try
        {
            using (var source = ZipFile.OpenRead(workbook))
            using (var file = new FileStream(pending, FileMode.CreateNew))
            using (var output = new ZipArchive(file, ZipArchiveMode.Create))
            {
                var worksheets = WorksheetParts(source);
                var selection = initialWorksheet.HasValue ? ReadInitialSelection(source, initialWorksheet.Value, worksheets) : null;
                if (manualCalculation) SetManualCalculation(selection.Workbook);
                if (selection != null)
                {
                    DisableCompatibilityCheck(selection.Workbook);
                    DisableReadOnlyRecommendation(selection.Workbook);
                }
                foreach (var entry in source.Entries)
                {
                    var copy = output.CreateEntry(entry.FullName, CompressionLevel.Fastest);
                    copy.LastWriteTime = entry.LastWriteTime;
                    using (var input = entry.Open())
                    using (var target = copy.Open())
                    {
                        if (selection != null && entry.FullName == "xl/workbook.xml") selection.Workbook.Save(target);
                        else if (selection != null && selection.CaptureRelationships != null && entry.FullName == "xl/_rels/workbook.xml.rels")
                            selection.CaptureRelationships.Save(target);
                        else if (selection != null && selection.SheetParts.Contains(entry.FullName))
                            PrepareSheet(input, target, entry.FullName == selection.SelectedPart, selection.ViewCount,
                                hideErrorIndicators && worksheets.Contains(entry.FullName), rowBreaks, entry.FullName);
                        else if (hideErrorIndicators && worksheets.Contains(entry.FullName)) HideWorksheetErrorIndicators(input, target);
                        else input.CopyTo(target);
                    }
                }
            }
            if (rowBreaks != null && rowBreaks.Changes.Count > 0)
            {
                rowBreaks.SourceSha256 = PageBreakFileHash(workbook);
                rowBreaks.PreparedSha256 = PageBreakFileHash(pending);
            }
            File.Replace(pending, workbook, null);
        }
        finally { if (File.Exists(pending)) File.Delete(pending); }
    }

    private static XmlDocument ReadDocument(ZipArchive source, string name)
    {
        var entry = source.GetEntry(name);
        if (entry == null) throw new InvalidDataException("Workbook part is missing: " + name);
        var document = new XmlDocument { PreserveWhitespace = true, XmlResolver = null };
        using (var stream = entry.Open())
        using (var reader = XmlReader.Create(stream, new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null }))
            document.Load(reader);
        return document;
    }

    private static string RelationshipId(XmlElement sheet)
    {
        var id = sheet.GetAttribute("id", "http://schemas.openxmlformats.org/officeDocument/2006/relationships");
        if (id.Length == 0) id = sheet.GetAttribute("id", "http://purl.oclc.org/ooxml/officeDocument/relationships");
        // Excel can retain a veryHidden VBA module placeholder after XLS to
        // macro-free XLSX conversion. Its explicitly empty r:id has no part.
        if (id.Length == 0 && sheet.GetAttribute("state") == "veryHidden" &&
            (sheet.HasAttribute("id", "http://schemas.openxmlformats.org/officeDocument/2006/relationships") ||
             sheet.HasAttribute("id", "http://purl.oclc.org/ooxml/officeDocument/relationships"))) return null;
        if (id.Length == 0) throw new InvalidDataException("Worksheet relationship ID is missing.");
        return id;
    }

    private static string SheetPart(string target)
    {
        if (target.Length == 0 || target.IndexOf('\\') >= 0) throw new InvalidDataException("Invalid sheet relationship target.");
        var uri = new Uri(new Uri("http://capture.invalid/xl/workbook.xml"), target);
        if (uri.Scheme != "http" || uri.Host != "capture.invalid" || uri.Query.Length != 0 || uri.Fragment.Length != 0)
            throw new InvalidDataException("External or invalid sheet relationship target.");
        return Uri.UnescapeDataString(uri.AbsolutePath).TrimStart('/');
    }

    private static InitialSelection ReadInitialSelection(ZipArchive source, int index, HashSet<string> worksheets)
    {
        var workbook = ReadDocument(source, "xl/workbook.xml");
        var root = workbook.DocumentElement;
        var ns = root.NamespaceURI;
        if (root.LocalName != "workbook" || (ns != "http://schemas.openxmlformats.org/spreadsheetml/2006/main" &&
            ns != "http://purl.oclc.org/ooxml/spreadsheetml/main"))
            throw new InvalidDataException("Unsupported workbook XML root.");
        var namespaces = new XmlNamespaceManager(workbook.NameTable);
        namespaces.AddNamespace("s", ns);
        var sheets = root.SelectNodes("s:sheets/s:sheet", namespaces);
        if (index > sheets.Count) throw new InvalidDataException("Initial worksheet index is outside the workbook.");
        var selected = (XmlElement)sheets[index - 1];
        var state = selected.GetAttribute("state");
        if (state.Length != 0 && state != "visible") throw new InvalidDataException("Initial worksheet is hidden.");

        var relationships = ReadDocument(source, "xl/_rels/workbook.xml.rels");
        var partsById = new Dictionary<string, string>(StringComparer.Ordinal);
        foreach (XmlNode node in relationships.DocumentElement.ChildNodes)
        {
            var relation = node as XmlElement;
            if (relation == null || relation.LocalName != "Relationship") continue;
            if (relation.GetAttribute("TargetMode") == "External") continue;
            var id = relation.GetAttribute("Id");
            if (partsById.ContainsKey(id)) throw new InvalidDataException("Duplicate workbook relationship ID.");
            partsById.Add(id, relation.GetAttribute("Target"));
        }
        var sheetParts = new HashSet<string>(StringComparer.Ordinal);
        var resolvedParts = new Dictionary<string, string>(StringComparer.Ordinal);
        string selectedPart = null;
        foreach (XmlElement sheet in sheets)
        {
            string target;
            var relationshipId = RelationshipId(sheet);
            if (relationshipId == null) continue;
            if (!partsById.TryGetValue(relationshipId, out target)) throw new InvalidDataException("Worksheet relationship is missing.");
            var part = SheetPart(target);
            if (source.GetEntry(part) == null || !sheetParts.Add(part)) throw new InvalidDataException("Missing or duplicate worksheet part.");
            resolvedParts.Add(relationshipId, part);
            if (sheet == selected) selectedPart = part;
        }
        if (!worksheets.Contains(selectedPart))
        {
            var chart = ReadDocument(source, selectedPart).DocumentElement;
            if (chart.LocalName != "chartsheet" || chart.NamespaceURI != ns)
                throw new InvalidDataException("Initial sheet is not a worksheet or chart sheet.");
        }

        var views = (XmlElement)root.SelectSingleNode("s:bookViews", namespaces);
        if (views == null)
        {
            views = workbook.CreateElement(root.Prefix, "bookViews", ns);
            root.InsertBefore(views, root.SelectSingleNode("s:sheets", namespaces));
        }
        if (views.SelectNodes("s:workbookView", namespaces).Count == 0)
            views.AppendChild(workbook.CreateElement(root.Prefix, "workbookView", ns));
        var workbookViews = views.SelectNodes("s:workbookView", namespaces);
        var captureWindow = true;
        foreach (XmlElement view in workbookViews)
        {
            view.SetAttribute("activeTab", (index - 1).ToString(System.Globalization.CultureInfo.InvariantCulture));
            // Keep one visible private capture window. Retain the remaining
            // window records without starting competing taskpanes for this client.
            view.SetAttribute("visibility", captureWindow ? "visible" : "hidden");
            captureWindow = false;
        }
        var captureRelationships = UnlinkLegacySharedHeader(source, relationships) ? relationships : null;
        return new InitialSelection {
            Workbook = workbook, CaptureRelationships = captureRelationships,
            SheetParts = sheetParts, SelectedPart = selectedPart, ViewCount = workbookViews.Count,
            PartsByRelationship = resolvedParts
        };
    }

    private static HashSet<string> WorksheetParts(ZipArchive archive)
    {
        var parts = new HashSet<string>(StringComparer.Ordinal);
        using (var stream = archive.GetEntry("[Content_Types].xml").Open())
        using (var reader = XmlReader.Create(stream))
        {
            while (reader.Read())
                if (reader.NodeType == XmlNodeType.Element && reader.LocalName == "Override" &&
                    reader.GetAttribute("ContentType") == "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml")
                    parts.Add(reader.GetAttribute("PartName").TrimStart('/'));
        }
        return parts;
    }

    public static void HideWorksheetErrorIndicators(Stream source, Stream destination)
    {
        PrepareSheet(source, destination, false, 0, true);
    }

    private static void PrepareSheet(Stream source, Stream destination, bool selected, int viewCount,
        bool hideErrorIndicators, RowBreakSpanPreparation rowBreaks = null, string worksheetPart = null)
    {
        var settings = new XmlWriterSettings { Encoding = new UTF8Encoding(false), NewLineHandling = NewLineHandling.Entitize };
        using (var reader = XmlReader.Create(source))
        using (var writer = XmlWriter.Create(destination, settings))
        {
            reader.MoveToContent();
            if (reader.LocalName != "worksheet" && (viewCount == 0 ||
                (reader.LocalName != "chartsheet" && reader.LocalName != "dialogsheet" && reader.LocalName != "macrosheet")))
                throw new InvalidDataException("Expected a worksheet/chart sheet XML part.");
            var prefix = reader.Prefix;
            var ns = reader.NamespaceURI;
            var isWorksheet = reader.LocalName == "worksheet";
            writer.WriteStartElement(prefix, reader.LocalName, ns);
            writer.WriteAttributes(reader, true);
            var written = false;
            var viewsWritten = false;
            var empty = reader.IsEmptyElement;
            reader.Read();
            while (!empty && !(reader.NodeType == XmlNodeType.EndElement && reader.Depth == 0))
            {
                if (reader.EOF) throw new InvalidDataException("Incomplete worksheet XML.");
                if (reader.NodeType == XmlNodeType.Element && reader.Depth == 1 && reader.NamespaceURI == ns)
                {
                    if (viewCount > 0 && reader.LocalName == "sheetViews")
                    {
                        if (viewsWritten) throw new InvalidDataException("Duplicate or misplaced worksheet views.");
                        var document = new XmlDocument { PreserveWhitespace = true, XmlResolver = null };
                        var views = (XmlElement)document.ReadNode(reader);
                        NormalizeSheetViews(views, selected, viewCount, isWorksheet);
                        views.WriteTo(writer);
                        viewsWritten = true;
                        continue;
                    }
                    if (viewCount > 0 && !viewsWritten && reader.LocalName != "sheetPr" && reader.LocalName != "dimension")
                    {
                        WriteSheetViews(writer, prefix, ns, viewCount, selected, isWorksheet);
                        viewsWritten = true;
                    }
                    if (hideErrorIndicators && reader.LocalName == "ignoredErrors")
                    {
                        if (!written) WriteIgnoredErrors(writer, prefix, ns);
                        written = true;
                        reader.Skip();
                        continue;
                    }
                    if (hideErrorIndicators && !written && FollowingElements.Contains(reader.LocalName))
                    {
                        WriteIgnoredErrors(writer, prefix, ns);
                        written = true;
                    }
                    if (rowBreaks != null && isWorksheet &&
                        ns == "http://schemas.openxmlformats.org/spreadsheetml/2006/main" &&
                        reader.LocalName == "rowBreaks")
                    {
                        WriteRowBreaksWithCompleteSpans(reader, writer, worksheetPart, rowBreaks);
                        continue;
                    }
                }
                writer.WriteNode(reader, true);
            }
            if (viewCount > 0 && !viewsWritten) WriteSheetViews(writer, prefix, ns, viewCount, selected, isWorksheet);
            if (hideErrorIndicators && !written) WriteIgnoredErrors(writer, prefix, ns);
            writer.WriteEndElement();
        }
    }

    private static void WriteRowBreaksWithCompleteSpans(XmlReader reader, XmlWriter writer,
        string worksheetPart, RowBreakSpanPreparation result)
    {
        var depth = reader.Depth;
        var ns = reader.NamespaceURI;
        if (reader.IsEmptyElement)
        {
            writer.WriteNode(reader, true);
            return;
        }
        writer.WriteStartElement(reader.Prefix, reader.LocalName, ns);
        writer.WriteAttributes(reader, true);
        reader.Read();
        while (!(reader.NodeType == XmlNodeType.EndElement && reader.Depth == depth))
        {
            if (reader.EOF) throw new InvalidDataException("Incomplete row-break metadata.");
            uint id, minimum;
            if (reader.NodeType == XmlNodeType.Element && reader.Depth == depth + 1 &&
                reader.NamespaceURI == ns && reader.LocalName == "brk" && reader.IsEmptyElement &&
                TryMissingManualRowBreakMaximum(reader, out id, out minimum))
            {
                if (result.Changes.Count >= 4096)
                    throw new InvalidDataException("Row-break preparation decision budget exceeded.");
                writer.WriteStartElement(reader.Prefix, reader.LocalName, ns);
                writer.WriteAttributes(reader, true);
                writer.WriteAttributeString("max", "16383");
                writer.WriteEndElement();
                result.Changes.Add(new RowBreakSpanChange {
                    WorksheetPart = worksheetPart, BreakId = id, Minimum = minimum, Maximum = 16383
                });
                reader.Read();
            }
            else writer.WriteNode(reader, true);
        }
        writer.WriteEndElement();
        reader.Read();
    }

    private static bool TryMissingManualRowBreakMaximum(XmlReader reader, out uint id, out uint minimum)
    {
        id = minimum = 0;
        var manual = reader.GetAttribute("man");
        if (reader.GetAttribute("max") != null || (manual != "1" && manual != "true")) return false;
        var pivot = reader.GetAttribute("pt");
        if (pivot != null && pivot != "0" && pivot != "false") return false;
        var style = System.Globalization.NumberStyles.None;
        var culture = System.Globalization.CultureInfo.InvariantCulture;
        // A missing maximum defaults to zero in the schema. A positive minimum
        // can therefore be schema-valid yet rejected by Excel's opening checks.
        return uint.TryParse(reader.GetAttribute("id"), style, culture, out id) && id > 0 && id < 1048576 &&
            uint.TryParse(reader.GetAttribute("min"), style, culture, out minimum) && minimum > 0 && minimum <= 16383;
    }

    private static string PageBreakFileHash(string path)
    {
        using (var stream = File.OpenRead(path))
        using (var hash = System.Security.Cryptography.SHA256.Create())
            return BitConverter.ToString(hash.ComputeHash(stream)).Replace("-", "").ToLowerInvariant();
    }

    private static void NormalizeSheetViews(XmlElement views, bool selected, int viewCount, bool isWorksheet)
    {
        var ids = new HashSet<int>();
        foreach (XmlNode node in views.ChildNodes)
        {
            var view = node as XmlElement;
            if (view == null || view.LocalName != "sheetView" || view.NamespaceURI != views.NamespaceURI) continue;
            int id;
            if (!int.TryParse(view.GetAttribute("workbookViewId"), out id) || id < 0 || id >= viewCount || !ids.Add(id))
                throw new InvalidDataException("Invalid or duplicate worksheet workbookViewId.");
            view.SetAttribute("tabSelected", selected ? "1" : "0");
            // Normalize every private window before Excel opens it. Office.js
            // worksheet settings alone can leave another saved window visible.
            if (isWorksheet) view.SetAttribute("showGridLines", "0");
            // Page-break preview adds a printer-dependent Page N watermark to
            // captures. Normalize this UI mode only in the private worksheet copy.
            if (isWorksheet && view.HasAttribute("view"))
                view.SetAttribute("view", "normal");
        }
        for (var id = 0; id < viewCount; id++)
        {
            if (ids.Contains(id)) continue;
            var view = views.OwnerDocument.CreateElement(views.Prefix, "sheetView", views.NamespaceURI);
            view.SetAttribute("workbookViewId", id.ToString(System.Globalization.CultureInfo.InvariantCulture));
            view.SetAttribute("tabSelected", selected ? "1" : "0");
            if (isWorksheet) view.SetAttribute("showGridLines", "0");
            views.AppendChild(view);
        }
    }

    private static void WriteSheetViews(XmlWriter writer, string prefix, string ns, int count, bool selected, bool isWorksheet)
    {
        writer.WriteStartElement(prefix, "sheetViews", ns);
        for (var id = 0; id < count; id++)
        {
            writer.WriteStartElement(prefix, "sheetView", ns);
            writer.WriteAttributeString("workbookViewId", id.ToString(System.Globalization.CultureInfo.InvariantCulture));
            writer.WriteAttributeString("tabSelected", selected ? "1" : "0");
            if (isWorksheet) writer.WriteAttributeString("showGridLines", "0");
            writer.WriteEndElement();
        }
        writer.WriteEndElement();
    }

    private static void WriteIgnoredErrors(XmlWriter writer, string prefix, string ns)
    {
        // Warning triangles are Excel UI state, not cell content.
        writer.WriteStartElement(prefix, "ignoredErrors", ns);
        writer.WriteStartElement(prefix, "ignoredError", ns);
        writer.WriteAttributeString("sqref", "A1:XFD1048576");
        foreach (var flag in new[] { "numberStoredAsText", "twoDigitTextYear", "evalError", "formula",
            "formulaRange", "unlockedFormula", "emptyCellReference", "listDataValidation", "calculatedColumn" })
            writer.WriteAttributeString(flag, "1");
        writer.WriteEndElement();
        writer.WriteEndElement();
    }
}
