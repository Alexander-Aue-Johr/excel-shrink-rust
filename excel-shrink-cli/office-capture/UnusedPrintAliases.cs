using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;

/// <summary>Qualify and rename unused reserved-name aliases in disposable copies.
/// Printing builtins and all expressions remain intact. This is not a visual verdict.</summary>
public static class UnusedPrintAliases
{
    private const string SpreadsheetNamespace = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    private const string ContentTypeNamespace = "http://schemas.openxmlformats.org/package/2006/content-types";
    private const string RelationshipNamespace = "http://schemas.openxmlformats.org/package/2006/relationships";
    private const string PrinterContentType = "application/vnd.openxmlformats-officedocument.spreadsheetml.printerSettings";
    private const string PropertiesNamespace = "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";
    private const string PropertyTypesNamespace = "http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes";
    private const string ChartNamespace = "http://schemas.openxmlformats.org/drawingml/2006/chart";
    private const long PartBudgetBytes = 8 * 1024 * 1024;
    private const long WorksheetPartBudgetBytes = 64 * 1024 * 1024;
    private const long PackageBudgetBytes = 512 * 1024 * 1024;

    private static readonly Regex ConstantFormula = new Regex(
        @"\A[0-9]+(?:\.[0-9]+)?(?:\*[0-9]+(?:\.[0-9]+)?)*\z", RegexOptions.CultureInvariant);
    private static readonly Regex EncodedCharacter = new Regex(
        @"_x[0-9a-f]{4}_", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    private static readonly Regex LocalReference = new Regex(
        @"\G(?:'(?<quoted>(?:[^']|'')+)'|(?<plain>[^'!\[\],\r\n]+))!(?<area>#REF!|\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6}(?::\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6})?|\$?[A-Z]{1,3}:\$?[A-Z]{1,3}|\$?[1-9][0-9]{0,6}:\$?[1-9][0-9]{0,6})(?<separator>,|$)",
        RegexOptions.CultureInvariant);

    public static long MetadataXmlPartBudgetBytes { get { return PartBudgetBytes; } }
    public static long WorksheetXmlPartBudgetBytes { get { return WorksheetPartBudgetBytes; } }
    public static long XmlPackageBudgetBytes { get { return PackageBudgetBytes; } }

    public sealed class Rename
    {
        public string OriginalName;
        public int? LocalSheetIndex;
        public string OriginalHidden;
        public string Replacement;
        public string ExpressionSha256;
    }

    public sealed class Preparation
    {
        public string Status = "not_applicable";
        public string Reason = "no_plain_reserved_alias";
        public int InspectedXmlParts;
        public long InspectedXmlBytes;
        public int ConstantFormulas;
        public int IndependentConditionalFormulas;
        public int IndependentLocalFormulas;
        public int IndependentChartReferences;
        public int IndependentSharedFormulas;
        public int IndependentExternalCacheParts;
        public int IndependentEmptyQueryParts;
        public bool UsedOwnedSheetCacheDomain;
        public int OwnedScalarExpressions;
        public int OwnedSharedNodes;
        public int OwnedExtendedErrorComparisons;
        public int OwnedOverlappingSharedRectangles;
        public string OwnedSheetCacheInspectionError;
        public Dictionary<string, string> EmptyQueryPartSha256 = new Dictionary<string, string>(StringComparer.Ordinal);
        public string ExternalCacheInspectionError;
        public string SourceSha256;
        public string PreparedSha256;
        public readonly List<Rename> Renames = new List<Rename>();
    }

    private sealed class Plan
    {
        public XmlDocument Workbook;
        public List<XmlElement> Aliases = new List<XmlElement>();
        public List<string> SheetNames = new List<string>();
        public HashSet<string> DefinedNames = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        public List<Rename> Renames = new List<Rename>();
        public InactiveExternalLinkCatalogue.Qualification ExternalCaches;
        public EmptyQueryMashupCatalogue.Qualification EmptyQueries;
        public OwnedSheetCacheNameDependencies OwnedExpressions;
    }

    public static Preparation Prepare(string workbook)
    {
        var result = new Preparation();
        var pending = workbook + ".unused-aliases-prepared";
        var ownsPending = false;
        try
        {
            using (var source = ZipFile.OpenRead(workbook))
            {
                var plan = Inspect(source, result);
                if (plan == null) return result;
                result.SourceSha256 = FileSha256(workbook);
                ApplyRenames(plan);
                using (var file = new FileStream(pending, FileMode.CreateNew))
                {
                    ownsPending = true;
                    WriteCopy(source, file, plan.Workbook);
                }
                result.Renames.AddRange(plan.Renames);
            }
            File.Replace(pending, workbook, null);
            result.PreparedSha256 = FileSha256(workbook);
            result.Status = "renamed_unused_aliases";
            if (result.UsedOwnedSheetCacheDomain)
                result.Reason = "closed-owned-sheet-cache-name-dependencies-v10";
            else if (result.IndependentEmptyQueryParts > 0)
                result.Reason = "closed-empty-query-mashup-name-dependencies-v9";
            else if (result.IndependentExternalCacheParts > 0 &&
                result.ConstantFormulas + result.IndependentConditionalFormulas +
                result.IndependentLocalFormulas + result.IndependentChartReferences +
                result.IndependentSharedFormulas > 0)
                result.Reason = "closed-cache-local-name-dependencies-v8";
            else if (result.Renames.Exists(rename => rename.OriginalName == "_FilterDatabase"))
                result.Reason = "closed-filter-database-aliases-v7";
            else if (result.Renames.Exists(rename => !rename.LocalSheetIndex.HasValue))
                result.Reason = "closed-global-error-aliases-v6";
            else if (result.IndependentExternalCacheParts > 0)
                result.Reason = "closed-inactive-external-cache-name-dependencies-v5";
            else if (result.IndependentSharedFormulas > 0)
                result.Reason = "closed_shared_local_name_independent_package";
            else if (result.IndependentLocalFormulas > 0 || result.IndependentChartReferences > 0)
                result.Reason = "closed_local_name_independent_package";
            else if (result.IndependentConditionalFormulas > 0)
                result.Reason = "closed_local_error_predicate_package";
            else result.Reason = "closed_constant_formula_package";
            return result;
        }
        finally
        {
            if (ownsPending && File.Exists(pending)) File.Delete(pending);
        }
    }

    private static Plan Inspect(ZipArchive source, Preparation result)
    {
        var entry = source.GetEntry("xl/workbook.xml");
        if (entry == null) return Reject(result, "workbook_missing");
        var workbook = ReadXml(entry, result);
        if (workbook == null) return null;
        var root = workbook.DocumentElement;
        if (root == null || root.LocalName != "workbook" || root.NamespaceURI != SpreadsheetNamespace)
            return Reject(result, "unsupported_workbook_namespace");
        var plan = new Plan { Workbook = workbook };
        var namespaces = new XmlNamespaceManager(workbook.NameTable);
        namespaces.AddNamespace("s", SpreadsheetNamespace);
        foreach (XmlElement sheet in root.SelectNodes("s:sheets/s:sheet", namespaces))
            plan.SheetNames.Add(sheet.GetAttribute("name"));
        foreach (XmlElement name in root.SelectNodes("s:definedNames/s:definedName", namespaces))
        {
            plan.DefinedNames.Add(name.GetAttribute("name"));
            if (IsAlias(name.GetAttribute("name"))) plan.Aliases.Add(name);
        }
        if (plan.Aliases.Count == 0) return null;
        var uniqueSheets = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var sheet in plan.SheetNames)
            if (sheet.Length == 0 || !uniqueSheets.Add(sheet)) return Reject(result, "ambiguous_sheet_names");
        if (!InspectPackage(source, plan, result)) return null;
        if (!PlanRenames(plan, result)) return null;
        return plan;
    }

    private static bool InspectPackage(ZipArchive source, Plan plan, Preparation result)
    {
        if (source.Entries.Count > 4096) return RejectPackage(result, "inspection_budget_exceeded");
        var paths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var contentTypes = ReadContentTypes(source, result);
        if (contentTypes == null) return false;
        try { plan.ExternalCaches = InactiveExternalLinkCatalogue.Inspect(source, plan.Workbook, entry => ReadXml(entry, result)); }
        catch (InvalidDataException error) {
            result.ExternalCacheInspectionError = error.Message;
            return RejectPackage(result, result.Status == "rejected" ? result.Reason : "unresolved_external_cache_catalogue");
        }
        try {
            plan.OwnedExpressions = new OwnedSheetCacheNameDependencies(
                source, plan.Workbook, plan.ExternalCaches, entry => ReadXml(entry, result));
        }
        catch (InvalidDataException error) {
            result.OwnedSheetCacheInspectionError = error.Message;
            return RejectPackage(result, "unresolved_owned_sheet_cache_dependencies");
        }
        try {
            plan.EmptyQueries = EmptyQueryMashupCatalogue.Inspect(
                source, contentTypes, entry => ReadXml(entry, result));
        }
        catch (InvalidDataException) {
            return RejectPackage(result, "unresolved_empty_query_mashup");
        }
        if (plan.OwnedExpressions.Active && plan.EmptyQueries.Parts.Count > 0)
            return RejectPackage(result, "unresolved_owned_sheet_cache_dependencies");
        result.IndependentEmptyQueryParts = plan.EmptyQueries.Parts.Count;
        foreach (var part in plan.EmptyQueries.PartSha256) result.EmptyQueryPartSha256.Add(part.Key, part.Value);
        foreach (var entry in source.Entries)
        {
            var name = entry.FullName;
            if (!paths.Add(name) || name.Contains("\\") || name.StartsWith("/", StringComparison.Ordinal) ||
                Array.IndexOf(name.Split('/'), "..") >= 0)
                return RejectPackage(result, "ambiguous_package_path");
            if (plan.ExternalCaches.Parts.Contains(name) || plan.EmptyQueries.Parts.Contains(name)) continue;
            if (IsOpaqueBinding(name)) return RejectPackage(result, "opaque_or_external_binding");
            if (name.EndsWith("/", StringComparison.Ordinal)) continue;
            if (name == "[Content_Types].xml") continue; // Already inspected as the part-type catalogue.
            if (!name.EndsWith(".xml", StringComparison.OrdinalIgnoreCase) &&
                !name.EndsWith(".rels", StringComparison.OrdinalIgnoreCase))
            {
                if (!IsStaticBinary(entry, contentTypes))
                    return RejectPackage(result, "unsupported_binary_part");
                continue;
            }
            var document = name == "xl/workbook.xml" ? plan.Workbook : ReadXml(entry, result);
            if (document == null || !InspectXml(document, name, plan, result)) return false;
        }
        result.IndependentExternalCacheParts = plan.ExternalCaches.ExternalSheets.Count;
        result.UsedOwnedSheetCacheDomain = plan.OwnedExpressions.Active;
        result.OwnedScalarExpressions = plan.OwnedExpressions.ScalarExpressions;
        result.OwnedSharedNodes = plan.OwnedExpressions.SharedNodes;
        result.OwnedExtendedErrorComparisons = plan.OwnedExpressions.ExtendedErrorComparisons;
        result.OwnedOverlappingSharedRectangles = plan.OwnedExpressions.OverlappingSharedRectangles;
        return true;
    }

    private static bool InspectXml(XmlDocument document, string part, Plan plan, Preparation result)
    {
        var partTitles = part == "docProps/app.xml" ? StaticPartTitles(document) : new HashSet<XmlElement>();
        HashSet<XmlElement> ownedExpressions;
        try { ownedExpressions = plan.OwnedExpressions.InspectDocument(document, part); }
        catch (InvalidDataException error) {
            result.OwnedSheetCacheInspectionError = error.Message;
            return RejectPackage(result, "unresolved_owned_sheet_cache_dependencies");
        }
        var sharedFormulas = plan.OwnedExpressions.Active
            ? new HashSet<XmlElement>() : IndependentSharedFormulaNodes(document, part);
        foreach (XmlElement node in document.SelectNodes("//*"))
        {
            if (plan.EmptyQueries.HasOtherDatastoreConsumer(node))
                return RejectPackage(result, "other_datastore_consumer");
            // Element formulas still pass the existing
            // local/shared/chart recognizers below; expression attributes remain blocked.
            if (plan.ExternalCaches != null && plan.ExternalCaches.ExternalSheets.Count > 0 &&
                HasCurrentFormulaAttribute(node))
                return RejectPackage(result, "nonconstant_formula");
            // These are a saved document inventory, not formula/name bindings.
            if (partTitles.Contains(node)) continue;
            if (node.LocalName == "definedName" && node.NamespaceURI == SpreadsheetNamespace)
            {
                if (!OnlyText(node) || !(IsIndependentDefinedName(node.InnerText, plan.SheetNames) ||
                    (plan.ExternalCaches != null && plan.ExternalCaches.ExternalSheets.Count > 0 && ForeignNameLiterals.IsIndependent(node.InnerText, plan.ExternalCaches.ExternalSheets))))
                    return RejectPackage(result, "unresolved_defined_name_expression");
                if (IsAlias(node.GetAttribute("name")) || IsBuiltin(node.GetAttribute("name"))) continue;
            }
            if (ContainsAliasOrEncoding(LeafText(node)) || ContainsAliasAttribute(node))
                return RejectPackage(result, "name_reference_or_encoded_token");
            if (node.LocalName == "f" || node.LocalName == "formula" ||
                node.LocalName == "formula1" || node.LocalName == "formula2")
            {
                if (ownedExpressions.Contains(node)) continue;
                if (sharedFormulas.Contains(node))
                {
                    result.IndependentSharedFormulas++;
                    continue;
                }
                if (IsDirectLocalChartRange(node, part, plan))
                {
                    result.IndependentChartReferences++;
                    continue;
                }
                if (IsIndependentErrorPredicate(node, part))
                {
                    result.IndependentConditionalFormulas++;
                    continue;
                }
                if (node.Attributes.Count == 0 && OnlyText(node) && ConstantFormula.IsMatch(node.InnerText))
                {
                    result.ConstantFormulas++;
                    continue;
                }
                if (IsIndependentLocalFormula(node, part, plan))
                {
                    result.IndependentLocalFormulas++;
                    continue;
                }
                return RejectPackage(result, "nonconstant_formula");
            }
            if (node.LocalName == "Relationship" && node.NamespaceURI == RelationshipNamespace &&
                node.GetAttribute("TargetMode") == "External")
            {
                if (node.GetAttribute("Type") != "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" ||
                    !(IsIndependentNavigationTarget(node.GetAttribute("Target")) ||
                      plan.OwnedExpressions.Active && Regex.IsMatch(node.GetAttribute("Target"),
                          @"\Ahttp://\[s[1-9][0-9]{0,5}l(?:0|[1-9][0-9]{0,6})\];/\z",
                          RegexOptions.CultureInvariant)))
                    return RejectPackage(result, "unsupported_external_relationship");
            }
        }
        return true;
    }

    // Formula expressions also occur in attributes (for example cfvo@val).
    // ignoredError@formula is a boolean suppression flag, not an expression.
    private static bool HasCurrentFormulaAttribute(XmlElement node)
    {
        foreach (XmlAttribute attribute in node.Attributes)
        {
            bool ignoredErrorFlag = node.LocalName == "ignoredError" &&
                node.NamespaceURI == SpreadsheetNamespace && attribute.NamespaceURI.Length == 0 &&
                attribute.LocalName == "formula" && Array.IndexOf(new[] { "0", "1", "true", "false" }, attribute.Value) >= 0;
            if (ignoredErrorFlag) continue;
            string name = attribute.LocalName;
            if (String.Equals(name, "formula", StringComparison.OrdinalIgnoreCase) ||
                String.Equals(name, "formula1", StringComparison.OrdinalIgnoreCase) ||
                String.Equals(name, "formula2", StringComparison.OrdinalIgnoreCase) ||
                String.Equals(name, "refersTo", StringComparison.OrdinalIgnoreCase) ||
                String.Equals(name, "type", StringComparison.OrdinalIgnoreCase) &&
                    String.Equals(attribute.Value, "formula", StringComparison.OrdinalIgnoreCase)) return true;
        }
        return false;
    }

    // Navigation URIs do not evaluate the current workbook's defined names.
    // File targets remain opaque strings: this inspector never opens them.
    private static bool IsIndependentNavigationTarget(string value)
    {
        // These are opaque navigation strings, never data bindings or paths to resolve.
        // Header-bearing mail links and relative paths with directories stay unsupported.
        if (Regex.IsMatch(value,
            @"\A(?=[\x00-\x7F]*\z)mailto:[A-Za-z0-9._+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+\z",
            RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)) return true;
        if (!value.Contains("..") && Regex.IsMatch(value,
            @"\A(?=[\x00-\x7F]*\z)[A-Za-z0-9](?:[A-Za-z0-9_. -]|%20)*\.xlsx\z",
            RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)) return true;
        Uri target;
        if (!Uri.TryCreate(value, UriKind.Absolute, out target)) return false;
        if (target.Scheme == "http" || target.Scheme == "https") return true;
        return value.StartsWith("file:", StringComparison.OrdinalIgnoreCase)
            && value.IndexOf('?') < 0 && value.IndexOf('#') < 0
            && target.IsFile && target.Fragment.Length == 0 && target.Query.Length == 0;
    }

    // This closes name lookup only. The referenced cell and conditional format
    // remain unchanged; their visual comparison is still required.
    private static bool IsIndependentErrorPredicate(XmlElement node, string part)
    {
        if (!part.StartsWith("xl/worksheets/", StringComparison.Ordinal) ||
            !part.EndsWith(".xml", StringComparison.Ordinal) ||
            node.LocalName != "formula" || node.NamespaceURI != SpreadsheetNamespace ||
            node.Attributes.Count != 0 || !OnlyText(node)) return false;
        var rule = node.ParentNode as XmlElement;
        var formatting = rule == null ? null : rule.ParentNode as XmlElement;
        if (rule == null || rule.LocalName != "cfRule" ||
            rule.NamespaceURI != SpreadsheetNamespace || rule.GetAttribute("type") != "containsErrors" ||
            formatting == null || formatting.LocalName != "conditionalFormatting" ||
            formatting.NamespaceURI != SpreadsheetNamespace) return false;
        var match = Regex.Match(node.InnerText,
            @"\AISERROR\((?<cell>\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6})\)\z",
            RegexOptions.CultureInvariant);
        return match.Success && ValidEndpoint(match.Groups["cell"].Value.Replace("$", ""));
    }

    private static bool IsDirectLocalChartRange(XmlElement node, string part, Plan plan)
    {
        if (!part.StartsWith("xl/charts/", StringComparison.Ordinal) ||
            !part.EndsWith(".xml", StringComparison.Ordinal) ||
            node.LocalName != "f" || node.NamespaceURI != ChartNamespace ||
            node.Attributes.Count != 0 || !OnlyText(node)) return false;
        var root = node.OwnerDocument.DocumentElement;
        var parent = node.ParentNode as XmlElement;
        if (root == null || root.LocalName != "chartSpace" || root.NamespaceURI != ChartNamespace ||
            parent == null || parent.NamespaceURI != ChartNamespace ||
            (parent.LocalName != "numRef" && parent.LocalName != "strRef")) return false;
        return IsReferenceExpression(node.InnerText, plan.SheetNames, -1);
    }


    private static bool IsIndependentLocalFormula(XmlElement node, string part, Plan plan)
    {
        if (!part.StartsWith("xl/worksheets/", StringComparison.Ordinal) ||
            !part.EndsWith(".xml", StringComparison.Ordinal) ||
            node.NamespaceURI != SpreadsheetNamespace ||
            node.Attributes.Count != 0 || !OnlyText(node)) return false;
        var root = node.OwnerDocument.DocumentElement;
        if (root == null || root.LocalName != "worksheet" ||
            root.NamespaceURI != SpreadsheetNamespace) return false;
        var parent = node.ParentNode as XmlElement;
        if (node.LocalName == "f")
        {
            var row = parent == null ? null : parent.ParentNode as XmlElement;
            var data = row == null ? null : row.ParentNode as XmlElement;
            if (parent == null || parent.LocalName != "c" ||
                parent.NamespaceURI != SpreadsheetNamespace ||
                row == null || row.LocalName != "row" ||
                row.NamespaceURI != SpreadsheetNamespace ||
                data == null || data.LocalName != "sheetData" ||
                data.NamespaceURI != SpreadsheetNamespace ||
                data.ParentNode != root) return false;
        }
        else if (node.LocalName == "formula")
        {
            var formatting = parent == null ? null : parent.ParentNode as XmlElement;
            if (parent == null || parent.LocalName != "cfRule" ||
                parent.NamespaceURI != SpreadsheetNamespace ||
                Array.IndexOf(new[] { "expression", "cellIs", "containsErrors" },
                    parent.GetAttribute("type")) < 0 ||
                formatting == null || formatting.LocalName != "conditionalFormatting" ||
                formatting.NamespaceURI != SpreadsheetNamespace ||
                formatting.ParentNode != root) return false;
        }
        else return false;
        return LocalExpressionReader.Accepts(node.InnerText) ||
            (node.LocalName == "f" &&
             IsIndependentWorksheetCellReference(node.InnerText, plan.SheetNames));
    }

    // A qualified ordinary formula may be exactly one known-sheet A1 cell.
    // Do not admit unions, ranges, names, 3-D references or external workbooks.
    private static bool IsIndependentWorksheetCellReference(string expression, List<string> sheets)
    {
        if (expression == null || expression.Length > 65536) return false;
        var match = LocalReference.Match(expression);
        return match.Success && match.Index == 0 && match.Length == expression.Length &&
            match.Groups["separator"].Value.Length == 0 &&
            Regex.IsMatch(match.Groups["area"].Value,
                @"\A\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6}\z", RegexOptions.CultureInvariant) &&
            IsReferenceExpression(expression, sheets, -1);
    }

    // Close name dependencies without evaluating a value or constructing an AST.
    // Operator precedence is irrelevant to this limited proof.
    private sealed class LocalExpressionReader
    {
        private static readonly Regex Number = new Regex(
            @"\G(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?",
            RegexOptions.CultureInvariant);
        private static readonly Regex Cell = new Regex(
            @"\G\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6}",
            RegexOptions.CultureInvariant);
        private readonly string expression;
        private int position;
        private int tokens;
        private int depth;

        private LocalExpressionReader(string expression)
        {
            this.expression = expression;
        }

        public static bool Accepts(string expression)
        {
            if (String.IsNullOrWhiteSpace(expression) || expression.Length > 65536)
                return false;
            var reader = new LocalExpressionReader(expression);
            if (!reader.ReadExpression()) return false;
            reader.SkipWhitespace();
            return reader.position == expression.Length && reader.depth == 0;
        }

        private bool ReadExpression()
        {
            if (!ReadOperand()) return false;
            while (true)
            {
                SkipWhitespace();
                if (position == expression.Length ||
                    expression[position] == ',' || expression[position] == ')')
                    return true;
                var symbol = expression[position];
                if ("+-*/^&=<>".IndexOf(symbol) < 0 || !Step()) return false;
                position++;
                if (position < expression.Length && (symbol == '<' || symbol == '>') &&
                    (expression[position] == '=' || symbol == '<' && expression[position] == '>'))
                    position++;
                if (!ReadOperand()) return false;
            }
        }

        private bool ReadOperand()
        {
            SkipWhitespace();
            while (position < expression.Length &&
                   (expression[position] == '+' || expression[position] == '-'))
            {
                if (!Step()) return false;
                position++;
                SkipWhitespace();
            }
            if (!Step() || !ReadPrimary()) return false;
            SkipWhitespace();
            while (position < expression.Length && expression[position] == '%')
            {
                if (!Step()) return false;
                position++;
                SkipWhitespace();
            }
            return true;
        }

        private bool ReadPrimary()
        {
            if (position == expression.Length) return false;
            var symbol = expression[position];
            if (symbol == '(')
            {
                position++;
                if (++depth > 64 || !ReadExpression() || !Take(')')) return false;
                depth--;
                return true;
            }
            if (symbol == '"') return ReadString();
            // An error token is a literal operand, never a defined-name lookup.
            if (position <= expression.Length - 5 &&
                String.CompareOrdinal(expression, position, "#REF!", 0, 5) == 0)
            {
                position += 5;
                return !AtIdentifierCharacter();
            }
            if (symbol >= '0' && symbol <= '9' || symbol == '.')
            {
                var number = Number.Match(expression, position);
                if (!number.Success) return false;
                position += number.Length;
                return !AtIdentifierCharacter();
            }
            var start = position;
            if (symbol >= 'A' && symbol <= 'Z')
            {
                while (AtIdentifierCharacter()) position++;
                var name = expression.Substring(start, position - start);
                SkipWhitespace();
                if (position < expression.Length && expression[position] == '(')
                    return ReadFunction(name);
                // Exact Boolean literals do not resolve a defined name.
                if (name == "TRUE" || name == "FALSE") return true;
                position = start;
            }
            if (!ReadCell()) return false;
            SkipWhitespace();
            if (position < expression.Length && expression[position] == ':')
            {
                position++;
                SkipWhitespace();
                return Step() && ReadCell();
            }
            return true;
        }

        private bool ReadFunction(string name)
        {
            int minimum, maximum;
            switch (name)
            {
                case "SUM": minimum = 1; maximum = 255; break;
                case "ROUND": minimum = maximum = 2; break;
                case "IF": minimum = 2; maximum = 3; break;
                case "LEFT": minimum = 1; maximum = 2; break;
                case "MID": minimum = maximum = 3; break;
                case "ISERROR": minimum = maximum = 1; break;
                default: return false;
            }
            position++;
            if (++depth > 64) return false;
            var arguments = 0;
            while (true)
            {
                if (++arguments > maximum || !ReadExpression()) return false;
                if (Take(')')) break;
                if (!Take(',')) return false;
            }
            depth--;
            return arguments >= minimum;
        }

        private bool ReadCell()
        {
            var cell = Cell.Match(expression, position);
            if (!cell.Success || !ValidEndpoint(cell.Value.Replace("$", ""))) return false;
            position += cell.Length;
            return !AtIdentifierCharacter() &&
                (position == expression.Length || expression[position] != '$');
        }

        private bool ReadString()
        {
            position++;
            while (position < expression.Length)
            {
                if (expression[position++] != '"') continue;
                if (position < expression.Length && expression[position] == '"')
                {
                    position++;
                    continue;
                }
                return true;
            }
            return false;
        }

        private bool AtIdentifierCharacter()
        {
            if (position == expression.Length) return false;
            var symbol = expression[position];
            return symbol >= 'A' && symbol <= 'Z' ||
                symbol >= 'a' && symbol <= 'z' ||
                symbol >= '0' && symbol <= '9' || symbol == '_' || symbol == '.';
        }

        private bool Step()
        {
            return ++tokens <= 4096;
        }

        private bool Take(char symbol)
        {
            SkipWhitespace();
            if (position == expression.Length || expression[position] != symbol) return false;
            position++;
            return Step();
        }

        private void SkipWhitespace()
        {
            while (position < expression.Length && Char.IsWhiteSpace(expression[position]))
                position++;
        }
    }


    // Shared followers contain no expression of their own. Admit a group only
    // when its bounded rectangular membership and master dependencies are closed.
    private static HashSet<XmlElement> IndependentSharedFormulaNodes(XmlDocument document, string part)
    {
        var empty = new HashSet<XmlElement>();
        var root = document.DocumentElement;
        if (!part.StartsWith("xl/worksheets/", StringComparison.Ordinal) ||
            !part.EndsWith(".xml", StringComparison.Ordinal) || root == null ||
            root.LocalName != "worksheet" || root.NamespaceURI != SpreadsheetNamespace)
            return empty;

        var groups = new Dictionary<uint, List<XmlElement>>();
        var count = 0;
        foreach (XmlElement formula in document.GetElementsByTagName("f", SpreadsheetNamespace))
        {
            if (formula.GetAttribute("t") != "shared") continue;
            uint identifier;
            string address;
            if (++count > 4096 || !OnlyText(formula) ||
                !TrySharedCellOwner(formula, root, out address) ||
                !UInt32.TryParse(formula.GetAttribute("si"), NumberStyles.None,
                    CultureInfo.InvariantCulture, out identifier)) return empty;
            foreach (XmlAttribute attribute in formula.Attributes)
                if (attribute.NamespaceURI.Length != 0 ||
                    (attribute.Name != "t" && attribute.Name != "si" && attribute.Name != "ref"))
                    return empty;
            List<XmlElement> members;
            if (!groups.TryGetValue(identifier, out members))
            {
                members = new List<XmlElement>();
                groups.Add(identifier, members);
            }
            members.Add(formula);
        }

        var qualified = new HashSet<XmlElement>();
        foreach (var group in groups.Values)
        {
            XmlElement master = null;
            foreach (var formula in group)
            {
                if (formula.InnerText.Length == 0)
                {
                    if (formula.Attributes.Count != 2 || formula.HasAttribute("ref")) return empty;
                    continue;
                }
                if (master != null || formula.Attributes.Count != 3 ||
                    !formula.HasAttribute("ref") || !LocalExpressionReader.Accepts(formula.InnerText))
                    return empty;
                master = formula;
            }
            if (master == null) return empty;
            var endpoints = master.GetAttribute("ref").Split(':');
            // A single-cell shared group has no followers. Treat its one
            // endpoint as both bounds; all ownership/count checks still apply.
            if (endpoints.Length == 1)
                endpoints = new[] { endpoints[0], endpoints[0] };
            int firstColumn, firstRow, lastColumn, lastRow;
            if (endpoints.Length != 2 ||
                !TryLocalCellPosition(endpoints[0], out firstColumn, out firstRow) ||
                !TryLocalCellPosition(endpoints[1], out lastColumn, out lastRow) ||
                firstColumn > lastColumn || firstRow > lastRow) return empty;
            var expected = (long)(lastColumn - firstColumn + 1) * (lastRow - firstRow + 1);
            if (expected < group.Count || expected > 4096) return empty;
            var positions = new HashSet<long>();
            foreach (var formula in group)
            {
                string address;
                int column, row;
                if (!TrySharedCellOwner(formula, root, out address) ||
                    !TryLocalCellPosition(address, out column, out row) ||
                    column < firstColumn || column > lastColumn ||
                    row < firstRow || row > lastRow ||
                    !positions.Add((long)(row - 1) * 16384 + column)) return empty;
                if (formula == master && address != endpoints[0]) return empty;
                qualified.Add(formula);
            }
            if (!HasOnlyEmptySharedGaps(document, root, positions,
                    firstColumn, firstRow, lastColumn, lastRow)) return empty;
        }
        return qualified;
    }

    // A shared range can cover intentionally blank cells. Qualify those gaps
    // only when they cannot contain another expression or a stored value.
    private static bool HasOnlyEmptySharedGaps(XmlDocument document, XmlElement root,
        HashSet<long> members, int firstColumn, int firstRow, int lastColumn, int lastRow)
    {
        var seen = new HashSet<long>();
        foreach (XmlElement cell in document.GetElementsByTagName("c", SpreadsheetNamespace))
        {
            int column, rowNumber;
            if (!TryLocalCellPosition(cell.GetAttribute("r"), out column, out rowNumber) ||
                column < firstColumn || column > lastColumn ||
                rowNumber < firstRow || rowNumber > lastRow) continue;
            var position = (long)(rowNumber - 1) * 16384 + column;
            if (!seen.Add(position)) return false;
            if (members.Contains(position)) continue;
            var row = cell.ParentNode as XmlElement;
            var data = row == null ? null : row.ParentNode as XmlElement;
            int ownerRow;
            if (row == null || row.LocalName != "row" || row.NamespaceURI != SpreadsheetNamespace ||
                data == null || data.LocalName != "sheetData" || data.NamespaceURI != SpreadsheetNamespace ||
                data.ParentNode != root || cell.ChildNodes.Count != 0 ||
                !Int32.TryParse(row.GetAttribute("r"), NumberStyles.None,
                    CultureInfo.InvariantCulture, out ownerRow) || ownerRow != rowNumber)
                return false;
            foreach (XmlAttribute attribute in cell.Attributes)
            {
                if (attribute.NamespaceURI.Length != 0) return false;
                if (attribute.Name == "r") continue;
                uint style;
                if (attribute.Name != "s" || !UInt32.TryParse(attribute.Value,
                        NumberStyles.None, CultureInfo.InvariantCulture, out style)) return false;
            }
        }
        return true;
    }

    private static bool TrySharedCellOwner(XmlElement formula, XmlElement root, out string address)
    {
        address = null;
        var cell = formula.ParentNode as XmlElement;
        var row = cell == null ? null : cell.ParentNode as XmlElement;
        var data = row == null ? null : row.ParentNode as XmlElement;
        if (cell == null || cell.LocalName != "c" || cell.NamespaceURI != SpreadsheetNamespace ||
            row == null || row.LocalName != "row" || row.NamespaceURI != SpreadsheetNamespace ||
            data == null || data.LocalName != "sheetData" || data.NamespaceURI != SpreadsheetNamespace ||
            data.ParentNode != root) return false;
        var count = 0;
        foreach (XmlNode child in cell.ChildNodes)
            if (child is XmlElement && child.LocalName == "f") count++;
        if (count != 1) return false;
        address = cell.GetAttribute("r");
        int column, addressRow, ownerRow;
        return TryLocalCellPosition(address, out column, out addressRow) &&
            Int32.TryParse(row.GetAttribute("r"), NumberStyles.None,
                CultureInfo.InvariantCulture, out ownerRow) && ownerRow == addressRow;
    }

    private static bool TryLocalCellPosition(string address, out int column, out int row)
    {
        column = row = 0;
        var match = Regex.Match(address, @"\A(?<column>[A-Z]{1,3})(?<row>[1-9][0-9]{0,6})\z",
            RegexOptions.CultureInvariant);
        if (!match.Success || !ValidEndpoint(address) ||
            !Int32.TryParse(match.Groups["row"].Value, NumberStyles.None,
                CultureInfo.InvariantCulture, out row)) return false;
        foreach (var character in match.Groups["column"].Value)
            column = column * 26 + character - 'A' + 1;
        return true;
    }


    private static bool PlanRenames(Plan plan, Preparation result)
    {
        var scopedAliases = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var alias in plan.Aliases)
        {
            int scope;
            var name = alias.GetAttribute("name");
            if (name == "_FilterDatabase" && result.IndependentExternalCacheParts <= 0)
                return RejectPackage(result, "unsupported_alias_scope_or_expression");
            // A workbook-scoped error alias has no worksheet owner or valid target.
            // Admit it only under the existing formula-free external-cache proof.
            if (!alias.HasAttribute("localSheetId"))
            {
                if (result.IndependentExternalCacheParts <= 0 || alias.Attributes.Count != 1 ||
                    alias.Attributes[0].NamespaceURI.Length != 0 || alias.Attributes[0].Name != "name" ||
                    alias.InnerText != "#REF!" || !scopedAliases.Add(name + "|workbook"))
                    return RejectPackage(result, "unsupported_alias_scope_or_expression");
                var globalReplacement = "_DSV_unused_" + name + "_G_" +
                    TextSha256(name + "|#REF!|workbook").Substring(0, 12);
                if (!plan.DefinedNames.Add(globalReplacement))
                    return RejectPackage(result, "replacement_name_collision");
                plan.Renames.Add(new Rename { OriginalName = name, LocalSheetIndex = null,
                    Replacement = globalReplacement, ExpressionSha256 = TextSha256(alias.InnerText) });
                continue;
            }
            // Preserve the saved hidden flag only for this known filter-name shape.
            var hiddenFilter = name == "_FilterDatabase" && alias.GetAttribute("hidden") == "1";
            var expectedAttributes = hiddenFilter ? 3 : 2;
            if (alias.Attributes.Count != expectedAttributes || !alias.HasAttribute("localSheetId") ||
                !int.TryParse(alias.GetAttribute("localSheetId"), NumberStyles.None, CultureInfo.InvariantCulture, out scope) ||
                scope < 0 || scope >= plan.SheetNames.Count ||
                !scopedAliases.Add(name + "|" + scope.ToString(CultureInfo.InvariantCulture)) ||
                !IsReferenceExpression(alias.InnerText, plan.SheetNames, scope))
                return RejectPackage(result, "unsupported_alias_scope_or_expression");
            foreach (XmlAttribute attribute in alias.Attributes)
                if (attribute.NamespaceURI.Length != 0 ||
                    (attribute.Name != "name" && attribute.Name != "localSheetId" &&
                     !(hiddenFilter && attribute.Name == "hidden")))
                    return RejectPackage(result, "unsupported_alias_attributes");
            var replacement = "_DSV_unused_" + name + "_S" + scope.ToString(CultureInfo.InvariantCulture) + "_" +
                TextSha256(name + "|" + alias.InnerText + "|" + scope.ToString(CultureInfo.InvariantCulture)).Substring(0, 12);
            if (!plan.DefinedNames.Add(replacement)) return RejectPackage(result, "replacement_name_collision");
            plan.Renames.Add(new Rename { OriginalName = name, LocalSheetIndex = scope,
                OriginalHidden = hiddenFilter ? "1" : null,
                Replacement = replacement, ExpressionSha256 = TextSha256(alias.InnerText) });
        }
        return true;
    }

    private static bool IsReferenceExpression(string expression, List<string> sheets, int requiredScope)
    {
        if (expression == "#REF!") return true;
        var offset = 0;
        while (offset < expression.Length)
        {
            var match = LocalReference.Match(expression, offset);
            if (!match.Success || match.Index != offset) return false;
            var sheet = match.Groups["quoted"].Success ? match.Groups["quoted"].Value.Replace("''", "'") : match.Groups["plain"].Value;
            var index = sheets.FindIndex(name => String.Equals(name, sheet, StringComparison.OrdinalIgnoreCase));
            if (index < 0 || (requiredScope >= 0 && index != requiredScope)) return false;
            if (match.Groups["area"].Value != "#REF!")
                foreach (var endpoint in match.Groups["area"].Value.Replace("$", "").Split(':'))
                    if (!ValidEndpoint(endpoint)) return false;
            offset += match.Length;
            if (offset == expression.Length && match.Groups["separator"].Value == ",") return false;
        }
        return offset != 0;
    }


    // Array constants contain primitive values, never reference/name expressions.
    // Require a rectangular, bounded literal matrix and retain its text unchanged.
    private static bool IsConstantArray(string expression)
    {
        if (expression == null || expression.Length > 65536 ||
            expression.Length < 3 || expression[0] != '{' ||
            expression[expression.Length - 1] != '}') return false;
        var literal = new Regex(
            @"\G(?:""(?:[^""]|"""")*""|#(?:N/A|REF!|VALUE!|DIV/0!|NAME\?|NUM!|NULL!)|TRUE|FALSE|[+-]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?)",
            RegexOptions.CultureInvariant);
        int position = 1, columns = 0, expectedColumns = 0, rows = 1, values = 0;
        while (position < expression.Length - 1)
        {
            while (position < expression.Length - 1 &&
                " \t\r\n".IndexOf(expression[position]) >= 0) position++;
            var token = literal.Match(expression, position);
            if (!token.Success || token.Index != position || ++values > 4096 || ++columns > 1024)
                return false;
            position += token.Length;
            while (position < expression.Length - 1 &&
                " \t\r\n".IndexOf(expression[position]) >= 0) position++;
            if (position == expression.Length - 1)
                return expectedColumns == 0 || columns == expectedColumns;
            if (position >= expression.Length - 1) return false;
            char separator = expression[position++];
            if (separator == ',') continue;
            if (separator != ';' || ++rows > 1024) return false;
            if (expectedColumns == 0) expectedColumns = columns;
            if (columns != expectedColumns) return false;
            columns = 0;
        }
        return false;
    }

    private static bool IsIndependentDefinedName(string expression, List<string> sheets)
    {
        if (ConstantFormula.IsMatch(expression) || expression == "#REF!" || expression == "#N/A" || IsConstantArray(expression)) return true;
        if (Regex.IsMatch(expression, "\\A\"(?:[^\"]|\"\")*\"\\z", RegexOptions.CultureInvariant)) return true;
        return IsReferenceExpression(expression, sheets, -1);
    }

    private static HashSet<XmlElement> StaticPartTitles(XmlDocument document)
    {
        var empty = new HashSet<XmlElement>();
        var root = document.DocumentElement;
        if (root == null || root.LocalName != "Properties" || root.NamespaceURI != PropertiesNamespace) return empty;
        var namespaces = new XmlNamespaceManager(document.NameTable);
        namespaces.AddNamespace("p", PropertiesNamespace);
        namespaces.AddNamespace("vt", PropertyTypesNamespace);
        var titles = root.SelectNodes("p:TitlesOfParts", namespaces);
        if (titles.Count != 1) return empty;
        var title = (XmlElement)titles[0];
        if (title.Attributes.Count != 0) return empty;
        XmlElement vector = null;
        foreach (XmlNode child in title.ChildNodes)
        {
            if (child.NodeType == XmlNodeType.Whitespace || child.NodeType == XmlNodeType.SignificantWhitespace) continue;
            if (!(child is XmlElement) || vector != null) return empty;
            vector = (XmlElement)child;
        }
        int size;
        if (vector == null || vector.LocalName != "vector" || vector.NamespaceURI != PropertyTypesNamespace ||
            vector.Attributes.Count != 2 || vector.GetAttribute("baseType") != "lpstr" ||
            !int.TryParse(vector.GetAttribute("size"), NumberStyles.None, CultureInfo.InvariantCulture, out size)) return empty;
        var result = new HashSet<XmlElement>();
        foreach (XmlNode child in vector.ChildNodes)
        {
            if (child.NodeType == XmlNodeType.Whitespace || child.NodeType == XmlNodeType.SignificantWhitespace) continue;
            var value = child as XmlElement;
            if (value == null || value.LocalName != "lpstr" || value.NamespaceURI != PropertyTypesNamespace ||
                value.Attributes.Count != 0 || !OnlyText(value)) return empty;
            result.Add(value);
        }
        return result.Count == size ? result : empty;
    }

    private static bool ValidEndpoint(string endpoint)
    {
        var index = 0;
        var column = 0;
        while (index < endpoint.Length && endpoint[index] >= 'A' && endpoint[index] <= 'Z')
            column = column * 26 + endpoint[index++] - 'A' + 1;
        if (index > 0 && (column < 1 || column > 16384)) return false;
        if (index == endpoint.Length) return true;
        int row;
        return int.TryParse(endpoint.Substring(index), NumberStyles.None, CultureInfo.InvariantCulture, out row) && row >= 1 && row <= 1048576;
    }

    private static bool IsAlias(string name) { return name == "Print_Area" || name == "Print_Titles" || name == "_FilterDatabase"; }
    private static bool IsBuiltin(string name) { return name == "_xlnm.Print_Area" || name == "_xlnm.Print_Titles" || name == "_xlnm._FilterDatabase"; }

    private static bool IsOpaqueBinding(string name)
    {
        var lower = name.ToLowerInvariant();
        foreach (var token in new[] { "externallinks/", "connections.xml", "vbaproject", "/querytables/", "/macrosheets/",
            "/dialogsheets/", "/embeddings/", "customxml/", "/activex/", "/ctrlprops/", "customui/", "/webextensions/" })
            if (lower.Contains(token)) return true;
        return false;
    }

    private static Dictionary<string, string> ReadContentTypes(ZipArchive source, Preparation result)
    {
        var entry = source.GetEntry("[Content_Types].xml");
        if (entry == null) { RejectPackage(result, "content_types_missing"); return null; }
        var document = ReadXml(entry, result);
        if (document == null) return null;
        if (document.DocumentElement == null || document.DocumentElement.LocalName != "Types" ||
            document.DocumentElement.NamespaceURI != ContentTypeNamespace)
        { RejectPackage(result, "unsupported_content_types"); return null; }
        var types = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        foreach (XmlNode child in document.DocumentElement.ChildNodes)
        {
            var node = child as XmlElement;
            if (node == null)
            {
                if (child.NodeType == XmlNodeType.Whitespace || child.NodeType == XmlNodeType.SignificantWhitespace) continue;
                RejectPackage(result, "unsupported_content_types");
                return null;
            }
            if (node.NamespaceURI != ContentTypeNamespace || (node.LocalName != "Default" && node.LocalName != "Override"))
            { RejectPackage(result, "unsupported_content_types"); return null; }
            var key = node.LocalName == "Default" ? "*." + node.GetAttribute("Extension") : node.GetAttribute("PartName").TrimStart('/');
            if (types.ContainsKey(key)) { RejectPackage(result, "duplicate_content_type"); return null; }
            types.Add(key, node.GetAttribute("ContentType"));
        }
        return types;
    }

    internal static bool IsStaticBinary(ZipArchiveEntry entry, Dictionary<string, string> contentTypes)
    {
        string type;
        if (!contentTypes.TryGetValue(entry.FullName, out type) &&
            !contentTypes.TryGetValue("*" + Path.GetExtension(entry.FullName), out type)) return false;
        if (entry.FullName.StartsWith("xl/media/", StringComparison.Ordinal) &&
            Array.IndexOf(new[] { "image/png", "image/jpeg", "image/gif", "image/bmp", "image/tiff", "image/x-wmf", "image/x-emf" }, type) >= 0)
            return true;
        if (!entry.FullName.StartsWith("xl/printerSettings/", StringComparison.Ordinal) || type != PrinterContentType ||
            entry.Length < 72 || entry.Length > PartBudgetBytes) return false;
        // PrinterSettings is a DEVMODE blob, not a formula or named-range source.
        // Keep driver-private bytes unchanged; unfamiliar lengths retain the blocker.
        using (var stream = entry.Open())
        {
            var header = new byte[72];
            var read = 0;
            while (read < header.Length)
            {
                var count = stream.Read(header, read, header.Length - read);
                if (count == 0) return false;
                read += count;
            }
            var size = header[68] | header[69] << 8;
            var extra = header[70] | header[71] << 8;
            return size >= 72 && (long)size + extra == entry.Length;
        }
    }

    // Only ordinary worksheet part names receive the larger XML allowance.
    // Workbook/catalogue, relationship and other metadata parts retain 8 MiB.
    private static long XmlPartBudget(string part)
    {
        return Regex.IsMatch(part, @"\Axl/worksheets/sheet[1-9][0-9]*\.xml\z", RegexOptions.CultureInvariant)
            ? WorksheetPartBudgetBytes : PartBudgetBytes;
    }

    private static XmlDocument ReadXml(ZipArchiveEntry entry, Preparation result)
    {
        var partBudget = XmlPartBudget(entry.FullName);
        if (entry.Length > partBudget || entry.Length > PackageBudgetBytes - result.InspectedXmlBytes)
        { RejectPackage(result, "inspection_budget_exceeded"); return null; }
        var settings = new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null,
            MaxCharactersInDocument = partBudget };
        var document = new XmlDocument { PreserveWhitespace = true, XmlResolver = null };
        using (var input = entry.Open())
        using (var reader = XmlReader.Create(input, settings)) document.Load(reader);
        result.InspectedXmlParts++;
        result.InspectedXmlBytes += entry.Length;
        return document;
    }

    private static bool ContainsAliasOrEncoding(string text)
    {
        // Decode once: _x005F_x0050_ denotes a literal escape, not recursive code.
        var decoded = EncodedCharacter.Replace(text, match =>
            ((char)Convert.ToUInt16(match.Value.Substring(2, 4), 16)).ToString());
        return text.IndexOf("print_area", StringComparison.OrdinalIgnoreCase) >= 0 ||
            text.IndexOf("print_titles", StringComparison.OrdinalIgnoreCase) >= 0 ||
            text.IndexOf("_filterdatabase", StringComparison.OrdinalIgnoreCase) >= 0 ||
            decoded.IndexOf("print_area", StringComparison.OrdinalIgnoreCase) >= 0 ||
            decoded.IndexOf("print_titles", StringComparison.OrdinalIgnoreCase) >= 0 ||
            decoded.IndexOf("_filterdatabase", StringComparison.OrdinalIgnoreCase) >= 0;
    }

    private static bool ContainsAliasAttribute(XmlElement node)
    {
        foreach (XmlAttribute attribute in node.Attributes)
            if (ContainsAliasOrEncoding(attribute.Value)) return true;
        return false;
    }

    private static bool OnlyText(XmlElement node)
    {
        foreach (XmlNode child in node.ChildNodes)
            if (child.NodeType != XmlNodeType.Text) return false;
        return true;
    }

    private static string LeafText(XmlElement node)
    {
        var text = new StringBuilder();
        foreach (XmlNode child in node.ChildNodes)
            if (child.NodeType == XmlNodeType.Text || child.NodeType == XmlNodeType.CDATA) text.Append(child.Value);
        return text.ToString();
    }

    private static void ApplyRenames(Plan plan)
    {
        for (var index = 0; index < plan.Aliases.Count; index++)
            plan.Aliases[index].SetAttribute("name", plan.Renames[index].Replacement);
    }

    private static void WriteCopy(ZipArchive source, Stream destination, XmlDocument workbook)
    {
        using (var output = new ZipArchive(destination, ZipArchiveMode.Create, true))
            foreach (var entry in source.Entries)
            {
                var copy = output.CreateEntry(entry.FullName, CompressionLevel.Fastest);
                copy.LastWriteTime = entry.LastWriteTime;
                using (var target = copy.Open())
                    if (entry.FullName == "xl/workbook.xml") workbook.Save(target);
                    else using (var input = entry.Open()) input.CopyTo(target);
            }
    }

    private static Plan Reject(Preparation result, string reason) { RejectPackage(result, reason); return null; }
    private static bool RejectPackage(Preparation result, string reason)
    {
        result.Status = "rejected";
        result.Reason = reason;
        return false;
    }

    private static string FileSha256(string path)
    {
        using (var input = File.OpenRead(path))
        using (var sha = SHA256.Create()) return Hex(sha.ComputeHash(input));
    }
    private static string TextSha256(string text)
    {
        using (var sha = SHA256.Create()) return Hex(sha.ComputeHash(Encoding.UTF8.GetBytes(text)));
    }
    private static string Hex(byte[] bytes) { return BitConverter.ToString(bytes).Replace("-", "").ToLowerInvariant(); }
}


// This predicate closes local-name lookup only. The caller must independently
// bind workbook indices and remote sheet catalogues to the actual ZIP inputs.
public static class ForeignNameLiterals
{
    private static readonly Regex Token = new Regex(
        @"\G(?:(?:'(?<quoted>(?:[^']|'')+)'|(?<plain>[^'!,\r\n]+))!(?<area>#REF!|\$?[A-Z]{1,3}\$?[1-9][0-9]*(?::\$?[A-Z]{1,3}\$?[1-9][0-9]*)?)|(?<error>#REF!))(?<separator>,|$)",
        RegexOptions.CultureInvariant);
    private static readonly Regex ForeignSheet = new Regex(
        @"\A\[(?<book>[1-9][0-9]*)\](?<sheet>.+)\z", RegexOptions.CultureInvariant);
    private static readonly Regex Endpoint = new Regex(
        @"\A\$?(?<column>[A-Z]{1,3})\$?(?<row>[1-9][0-9]*)\z", RegexOptions.CultureInvariant);

    public static bool IsIndependent(string expression, List<List<string>> externalSheets)
    {
        if (String.IsNullOrEmpty(expression) || expression.Length > 32768 || externalSheets == null)
            return false;
        if (expression == "+#REF!") return true;
        int offset = 0;
        int tokens = 0;
        while (offset < expression.Length)
        {
            var token = Token.Match(expression, offset);
            if (!token.Success || token.Index != offset || ++tokens > 4096) return false;
            if (!token.Groups["error"].Success && !HasOwnedLiteralArea(token, externalSheets))
                return false;
            offset = token.Index + token.Length;
            if (token.Groups["separator"].Value == "," && offset == expression.Length)
                return false;
        }
        return tokens > 0;
    }

    private static bool HasOwnedLiteralArea(Match token, List<List<string>> externalSheets)
    {
        bool quoted = token.Groups["quoted"].Success;
        string qualified = quoted ? token.Groups["quoted"].Value.Replace("''", "'")
                                  : token.Groups["plain"].Value;
        var reference = ForeignSheet.Match(qualified);
        uint book;
        if (!reference.Success || !UInt32.TryParse(reference.Groups["book"].Value,
                NumberStyles.None, CultureInfo.InvariantCulture, out book) ||
            book == 0 || book > externalSheets.Count)
            return false;
        string sheet = reference.Groups["sheet"].Value;
        if (!quoted && !IsPlainSheetToken(sheet)) return false;
        var catalogue = externalSheets[(int)book - 1];
        if (catalogue == null) return false;
        int matches = 0;
        foreach (string name in catalogue)
            if (String.Equals(name, sheet, StringComparison.OrdinalIgnoreCase)) matches++;
        if (matches != 1) return false;
        return IsBoundedArea(token.Groups["area"].Value);
    }

    private static bool IsPlainSheetToken(string sheet)
    {
        foreach (char character in sheet)
            if (!Char.IsLetterOrDigit(character) && character != '.' && character != '_')
                return false;
        return sheet.Length > 0;
    }

    private static bool IsBoundedArea(string area)
    {
        if (area == "#REF!") return true;
        string[] endpoints = area.Split(':');
        if (endpoints.Length < 1 || endpoints.Length > 2) return false;
        int firstColumn, firstRow, lastColumn, lastRow;
        if (!TryEndpoint(endpoints[0], out firstColumn, out firstRow)) return false;
        if (!TryEndpoint(endpoints[endpoints.Length - 1], out lastColumn, out lastRow)) return false;
        return firstColumn <= lastColumn && firstRow <= lastRow;
    }

    private static bool TryEndpoint(string value, out int column, out int row)
    {
        column = row = 0;
        var match = Endpoint.Match(value);
        if (!match.Success || !Int32.TryParse(match.Groups["row"].Value,
                NumberStyles.None, CultureInfo.InvariantCulture, out row) || row > 1048576)
            return false;
        foreach (char character in match.Groups["column"].Value)
            column = column * 26 + character - 'A' + 1;
        return column <= 16384;
    }
}


// A closed catalogue is not a permission to update links. Every cached payload
// stays intact, and the ordinary native rebuild/comparison remains mandatory.

// A closed catalogue is not a permission to update links. Every cached payload
// stays intact, and the ordinary native rebuild/comparison remains mandatory.
public static class InactiveExternalLinkCatalogue
{
    const string S = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const string R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const string P = "http://schemas.openxmlformats.org/package/2006/relationships";
    const string C = "http://schemas.openxmlformats.org/package/2006/content-types";
    const string M = "http://schemas.openxmlformats.org/markup-compatibility/2006";

    public sealed class Qualification
    {
        public readonly HashSet<string> Parts = new HashSet<string>(StringComparer.Ordinal);
        public readonly List<List<string>> ExternalSheets = new List<List<string>>();
    }

    public static Qualification Inspect(ZipArchive source, XmlDocument workbook,
        Func<ZipArchiveEntry, XmlDocument> readXml)
    {
        Element(workbook.DocumentElement, "workbook", S);
        var result = new Qualification();
        var cacheParts = new HashSet<string>(StringComparer.Ordinal);
        var paths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var entry in source.Entries)
        {
            Require(paths.Add(entry.FullName), "Duplicate package member");
            if (entry.FullName.StartsWith("xl/externalLinks/", StringComparison.Ordinal) &&
                entry.FullName.EndsWith(".xml", StringComparison.Ordinal)) cacheParts.Add(entry.FullName);
        }
        if (cacheParts.Count == 0) return result;
        var relationships = Read(source, "xl/_rels/workbook.xml.rels", readXml);
        var types = Read(source, "[Content_Types].xml", readXml);
        Require(relationships.DocumentElement.LocalName == "Relationships" && relationships.DocumentElement.NamespaceURI == P, "Workbook relationship root");
        Require(types.DocumentElement.LocalName == "Types" && types.DocumentElement.NamespaceURI == C, "Content-type root");
        var refs = Children(workbook.DocumentElement).FindAll(node => node.LocalName == "externalReferences" && node.NamespaceURI == S);
        Require(refs.Count == 1, "External reference catalogue missing or ambiguous");
        Attributes(refs[0]);
        foreach (var reference in Children(refs[0]))
        {
            Element(reference, "externalReference", S); Attributes(reference, R + "|id");
            Require(Children(reference).Count == 0, "External reference child");
            string id = reference.GetAttribute("id", R);
            Require(!String.IsNullOrEmpty(id), "Missing external reference ID");
            var owner = FindRelationship(relationships, id);
            Attributes(owner, "Id", "Type", "Target");
            Require(owner.GetAttribute("Type") == R + "/externalLink", "External cache relationship type");
            string target = owner.GetAttribute("Target");
            string part = target.StartsWith("/", StringComparison.Ordinal) ? target.Substring(1) : "xl/" + target;
            Require(Regex.IsMatch(part, @"\Axl/externalLinks/externalLink[1-9][0-9]*\.xml\z") && cacheParts.Contains(part), "Unowned cache part");
            Require(result.Parts.Add(part), "Repeated external reference");
            Require(ContentType(types, part) == "application/vnd.openxmlformats-officedocument.spreadsheetml.externalLink+xml", "Cache content type");
            string relPart = "xl/externalLinks/_rels/" + part.Substring(part.LastIndexOf('/') + 1) + ".rels";
            var cache = Read(source, part, readXml);
            var link = Read(source, relPart, readXml);
            result.ExternalSheets.Add(InspectCache(cache, link));
            Require(result.Parts.Add(relPart), "Repeated external relationship part");
        }
        foreach (string part in cacheParts) Require(result.Parts.Contains(part), "Orphan cache part");
        foreach (var entry in source.Entries)
        {
            string name = entry.FullName;
            if (name.StartsWith("xl/externalLinks/", StringComparison.Ordinal))
                Require(result.Parts.Contains(name), "Unknown external cache member");
        }
        return result;
    }

    static List<string> InspectCache(XmlDocument document, XmlDocument relationships)
    {
        var root = document.DocumentElement;
        Element(root, "externalLink", S); Attributes(root, M + "|Ignorable");
        if (root.HasAttribute("Ignorable", M))
            Require(root.GetAttribute("Ignorable", M) == "x14" && root.GetNamespaceOfPrefix("x14") == "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main", "Unknown ignored namespace");
        var rootChildren = Children(root); Require(rootChildren.Count == 1, "External cache root children");
        var book = rootChildren[0]; Element(book, "externalBook", S); Attributes(book, R + "|id");
        var children = Children(book); Require(children.Count == 2 && children[0].LocalName == "sheetNames" && children[1].LocalName == "sheetDataSet", "External cache book children");
        Require(!String.IsNullOrEmpty(book.GetAttribute("id", R)), "Missing external book relationship ID");
        var names = children.FindAll(node => node.LocalName == "sheetNames" && node.NamespaceURI == S);
        var sets = children.FindAll(node => node.LocalName == "sheetDataSet" && node.NamespaceURI == S);
        Require(names.Count == 1 && sets.Count == 1, "External cache catalogues");
        Attributes(names[0]); Attributes(sets[0]);
        var sheets = new List<string>(); var distinct = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var sheet in Children(names[0]))
        {
            Element(sheet, "sheetName", S); Attributes(sheet, "val");
            string name = sheet.GetAttribute("val");
            Require(name.Length > 0 && distinct.Add(name) && Children(sheet).Count == 0, "Invalid remote sheet name");
            sheets.Add(name);
        }
        var ids = new HashSet<int>();
        foreach (var data in Children(sets[0]))
        {
            Element(data, "sheetData", S); Attributes(data, "sheetId", "refreshError");
            int id = Integer(data.GetAttribute("sheetId"), 0, sheets.Count - 1);
            Require(ids.Add(id), "Duplicate cache sheet index");
            if (data.HasAttribute("refreshError")) Require(Array.IndexOf(new[] { "0", "1", "true", "false" }, data.GetAttribute("refreshError")) >= 0, "Unknown refresh flag");
            int previous = 0;
            foreach (var row in Children(data))
            {
                Element(row, "row", S); Attributes(row, "r");
                int number = Integer(row.GetAttribute("r"), 1, 1048576);
                Require(number > previous, "Unordered cached rows"); previous = number;
                var cells = new HashSet<int>();
                foreach (var cell in Children(row))
                {
                    Element(cell, "cell", S); Attributes(cell, "r", "t");
                    var match = Regex.Match(cell.GetAttribute("r"), @"\A(?<col>[A-Z]{1,3})(?<row>[1-9][0-9]*)\z");
                    Require(match.Success && Integer(match.Groups["row"].Value, 1, 1048576) == number, "Cached cell coordinate");
                    int column = 0; foreach (char character in match.Groups["col"].Value) column = column * 26 + character - 'A' + 1;
                    Require(column <= 16384 && cells.Add(column), "Duplicate or oversized cached cell");
                    Require(!cell.HasAttribute("t") || Array.IndexOf(new[] { "n", "b", "s", "str", "e" }, cell.GetAttribute("t")) >= 0, "Unknown cached cell type");
                    var values = Children(cell); Require(values.Count == 1, "Cached cell children");
                    // Preserve literal cache text and its explicit XML whitespace policy.
                    // This metadata cannot evaluate a current-workbook name.
                    const string xmlNamespace = "http://www.w3.org/XML/1998/namespace";
                    Element(values[0], "v", S); Attributes(values[0], xmlNamespace + "|space");
                    if (values[0].HasAttribute("space", xmlNamespace))
                        Require(Array.IndexOf(new[] { "preserve", "default" },
                            values[0].GetAttribute("space", xmlNamespace)) >= 0,
                            "Unknown cached-value whitespace policy");
                    foreach (XmlNode value in values[0].ChildNodes)
                        Require(value.NodeType == XmlNodeType.Text || value.NodeType == XmlNodeType.CDATA || value.NodeType == XmlNodeType.Whitespace || value.NodeType == XmlNodeType.SignificantWhitespace, "Nonliteral cached value");
                }
            }
        }
        Require(ids.Count == sheets.Count, "Incomplete cache sheet catalogue");
        var rr = relationships.DocumentElement;
        Element(rr, "Relationships", P); Attributes(rr);
        var links = Children(rr); Require(links.Count == 1, "External cache relationship count");
        var link = links[0]; Element(link, "Relationship", P); Attributes(link, "Id", "Type", "Target", "TargetMode");
        Require(link.GetAttribute("Id") == book.GetAttribute("id", R) && link.GetAttribute("Type") == R + "/externalLinkPath" && link.GetAttribute("TargetMode") == "External", "External cache target ownership");
        string targetPath = link.GetAttribute("Target");
        // This is an unchanged cache source locator, not a local name expression.
        // Rooted relative paths remain distinct from navigation hyperlinks.
        Uri relativePath;
        bool rootedRelativePath = targetPath.StartsWith("/", StringComparison.Ordinal) &&
            !targetPath.StartsWith("//", StringComparison.Ordinal) &&
            targetPath.IndexOfAny(new[] { '?', '#', '\\', ':' }) < 0 &&
            !Regex.IsMatch(targetPath, @"%(?![0-9A-Fa-f]{2})") &&
            Uri.TryCreate(targetPath, UriKind.Relative, out relativePath);
        if (rootedRelativePath)
        {
            string decoded = Uri.UnescapeDataString(targetPath);
            rootedRelativePath = !decoded.StartsWith("//", StringComparison.Ordinal);
            foreach (char character in decoded)
                rootedRelativePath &= !Char.IsControl(character);
        }
        Require(targetPath.Length > 5 && targetPath.Length <= 32768 &&
            (targetPath.StartsWith("file:", StringComparison.OrdinalIgnoreCase) || rootedRelativePath ||
             IsHttpCacheTarget(targetPath)),
            "Unknown external target scheme");
        foreach (char character in targetPath) Require(!Char.IsControl(character), "Control character in external file target");
        return sheets;
    }

    // The owned cache remains unchanged. This parses a locator; it never resolves a target.
    static bool IsHttpCacheTarget(string value)
    {
        Uri target;
        if (!(value.StartsWith("http://", StringComparison.OrdinalIgnoreCase) ||
              value.StartsWith("https://", StringComparison.OrdinalIgnoreCase)) ||
            value.IndexOfAny(new[] { '?', '#', '\\' }) >= 0 ||
            Regex.IsMatch(value, @"%(?![0-9A-Fa-f]{2})", RegexOptions.CultureInvariant) ||
            !Uri.TryCreate(value, UriKind.Absolute, out target) || target.Host.Length == 0 ||
            target.UserInfo.Length != 0 || target.Query.Length != 0 || target.Fragment.Length != 0)
            return false;
        int authorityStart = value.IndexOf("://", StringComparison.Ordinal) + 3;
        int authorityEnd = value.IndexOf('/', authorityStart);
        if (authorityEnd < 0) authorityEnd = value.Length;
        string authority = value.Substring(authorityStart, authorityEnd - authorityStart);
        if (authority.IndexOf('@') >= 0 || authority.IndexOf('%') >= 0) return false;
        foreach (char character in value)
            if (Char.IsControl(character) || Char.IsWhiteSpace(character)) return false;
        try
        {
            var utf8 = new UTF8Encoding(false, true);
            foreach (Match run in Regex.Matches(value, @"(?:%[0-9A-Fa-f]{2})+", RegexOptions.CultureInvariant))
            {
                var bytes = new byte[run.Length / 3];
                for (int index = 0; index < bytes.Length; index++)
                    bytes[index] = Byte.Parse(run.Value.Substring(index * 3 + 1, 2),
                        NumberStyles.HexNumber, CultureInfo.InvariantCulture);
                foreach (char character in utf8.GetString(bytes))
                    if (Char.IsControl(character)) return false;
            }
        }
        catch (DecoderFallbackException) { return false; }
        return true;
    }

    static XmlElement FindRelationship(XmlDocument document, string id)
    {
        XmlElement found = null;
        foreach (var node in Children(document.DocumentElement))
        {
            Element(node, "Relationship", P);
            if (node.GetAttribute("Id") != id) continue;
            Require(found == null, "Ambiguous relationship ID"); found = node;
        }
        Require(found != null, "Missing relationship ID"); return found;
    }

    static string ContentType(XmlDocument document, string part)
    {
        string found = null;
        foreach (var node in Children(document.DocumentElement))
            if (node.LocalName == "Override" && node.NamespaceURI == C && node.GetAttribute("PartName") == "/" + part)
            { Require(found == null, "Ambiguous cache content type"); found = node.GetAttribute("ContentType"); }
        Require(found != null, "Missing cache content type"); return found;
    }

    static XmlDocument Read(ZipArchive source, string name, Func<ZipArchiveEntry, XmlDocument> reader)
    {
        var entry = source.GetEntry(name); Require(entry != null, "Missing owned part");
        var document = reader(entry); Require(document != null, "Bounded XML reader rejected part"); return document;
    }

    static List<XmlElement> Children(XmlElement parent)
    {
        var result = new List<XmlElement>();
        foreach (XmlNode child in parent.ChildNodes)
        {
            var element = child as XmlElement;
            if (element != null) result.Add(element);
            else Require(child.NodeType == XmlNodeType.Whitespace || child.NodeType == XmlNodeType.SignificantWhitespace ||
                         child.NodeType == XmlNodeType.Text && String.IsNullOrWhiteSpace(child.Value), "Unexpected cache text/comment");
        }
        return result;
    }

    static void Attributes(XmlElement node, params string[] permitted)
    {
        foreach (XmlAttribute attribute in node.Attributes)
        {
            if (attribute.Name == "xmlns" || attribute.Prefix == "xmlns") continue;
            string key = attribute.NamespaceURI.Length == 0 ? attribute.LocalName : attribute.NamespaceURI + "|" + attribute.LocalName;
            Require(Array.IndexOf(permitted, key) >= 0, "Unknown cache attribute");
        }
    }

    static int Integer(string text, int minimum, int maximum)
    {
        int value;
        Require(Int32.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out value) && value >= minimum && value <= maximum && value.ToString(CultureInfo.InvariantCulture) == text, "Noncanonical cache index");
        return value;
    }

    static void Element(XmlElement node, string local, string space) { Require(node != null && node.LocalName == local && node.NamespaceURI == space, "Unknown cache element"); }
    static void Require(bool condition, string message) { if (!condition) throw new InvalidDataException(message); }
}


// Only the byte-exact bundle independently parsed as an empty query section fits.
// This does not evaluate M, decrypt permission bindings or admit other custom XML.
internal static class EmptyQueryMashupCatalogue
{
    private const string RelationshipNamespace = "http://schemas.openxmlformats.org/package/2006/relationships";
    private const string CustomXmlType = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml";
    private const string DatastoreId = "{27948A01-4BE8-4DD2-B468-CB3D6A838EC7}";
    private static readonly Dictionary<string, string> KnownParts = new Dictionary<string, string>(StringComparer.Ordinal)
    {
        { "customXml/_rels/item1.xml.rels", "80482f86e196171d66001e0e74d1900408a3aaf2463e54005d251b5f2db9a0b0" },
        { "customXml/item1.xml", "40cfaa41c6bd941d4b518d27690e65f9ec074d0a87cbc39c7f99f9687b1a4afb" },
        { "customXml/itemProps1.xml", "bd10dc32afce1fdd3893476a67f9b030a2121c2ff40daf67ff22b1ea7c2234f9" },
    };

    internal sealed class Qualification
    {
        internal readonly HashSet<string> Parts = new HashSet<string>(StringComparer.Ordinal);
        internal readonly Dictionary<string, string> PartSha256 = new Dictionary<string, string>(StringComparer.Ordinal);

        internal bool HasOtherDatastoreConsumer(XmlElement node)
        {
            if (Parts.Count == 0) return false;
            foreach (XmlAttribute attribute in node.Attributes)
                if (attribute.Value.IndexOf(DatastoreId, StringComparison.OrdinalIgnoreCase) >= 0) return true;
            foreach (XmlNode child in node.ChildNodes)
                if ((child.NodeType == XmlNodeType.Text || child.NodeType == XmlNodeType.CDATA) &&
                    child.Value.IndexOf(DatastoreId, StringComparison.OrdinalIgnoreCase) >= 0) return true;
            return false;
        }
    }

    internal static Qualification Inspect(ZipArchive source, Dictionary<string, string> contentTypes,
                                           Func<ZipArchiveEntry, XmlDocument> readXml)
    {
        var result = new Qualification();
        foreach (var entry in source.Entries)
        {
            if (!entry.FullName.StartsWith("customXml/", StringComparison.OrdinalIgnoreCase)) continue;
            string expected;
            Require(KnownParts.TryGetValue(entry.FullName, out expected) && entry.Length <= 65536);
            using (var stream = entry.Open())
            using (var sha = SHA256.Create())
                Require(BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "").ToLowerInvariant() == expected);
            Require(result.Parts.Add(entry.FullName));
            result.PartSha256.Add(entry.FullName, expected);
        }
        if (result.Parts.Count == 0) return result;
        Require(result.Parts.Count == 3);
        string type;
        Require(contentTypes.TryGetValue("*.xml", out type) && type == "application/xml");
        Require(contentTypes.TryGetValue("*.rels", out type) &&
                type == "application/vnd.openxmlformats-package.relationships+xml");
        Require(contentTypes.TryGetValue("customXml/itemProps1.xml", out type) &&
                type == "application/vnd.openxmlformats-officedocument.customXmlProperties+xml");
        foreach (var item in contentTypes)
            if (item.Key.StartsWith("customXml/", StringComparison.OrdinalIgnoreCase))
                Require(item.Key == "customXml/itemProps1.xml");
        var ownerCount = 0;
        foreach (var entry in source.Entries)
        {
            if (!entry.FullName.EndsWith(".rels", StringComparison.OrdinalIgnoreCase) ||
                result.Parts.Contains(entry.FullName)) continue;
            var document = readXml(entry);
            Require(document != null && document.DocumentElement != null);
            var root = document.DocumentElement;
            Require(root.LocalName == "Relationships" && root.NamespaceURI == RelationshipNamespace && HasOnlyNamespaceDeclarations(root));
            var ids = new HashSet<string>(StringComparer.Ordinal);
            foreach (XmlNode child in root.ChildNodes)
            {
                if (child.NodeType == XmlNodeType.Whitespace || child.NodeType == XmlNodeType.SignificantWhitespace) continue;
                var node = child as XmlElement;
                Require(node != null && node.LocalName == "Relationship" && node.NamespaceURI == RelationshipNamespace);
                Require(ids.Add(node.GetAttribute("Id")) && node.ChildNodes.Count == 0);
                var target = node.GetAttribute("Target");
                var relationshipType = node.GetAttribute("Type");
                if (relationshipType == CustomXmlType)
                {
                    Require(entry.FullName == "xl/_rels/workbook.xml.rels" && node.Attributes.Count == 3 &&
                            node.HasAttribute("Id") && node.HasAttribute("Type") && node.HasAttribute("Target") &&
                            target == "../customXml/item1.xml");
                    ownerCount++;
                }
                else
                {
                    Require(relationshipType.IndexOf("customXml", StringComparison.OrdinalIgnoreCase) < 0);
                    if (node.GetAttribute("TargetMode") != "External")
                        Require(target.IndexOf("customXml", StringComparison.OrdinalIgnoreCase) < 0 && target.IndexOf('%') < 0);
                }
            }
        }
        Require(ownerCount == 1);
        return result;
    }

    private static bool HasOnlyNamespaceDeclarations(XmlElement node)
    {
        foreach (XmlAttribute attribute in node.Attributes)
            if (attribute.NamespaceURI != "http://www.w3.org/2000/xmlns/") return false;
        return true;
    }

    private static void Require(bool condition)
    {
        if (!condition) throw new InvalidDataException("Unqualified empty-query custom XML chain");
    }
}


// Private candidate: close name dependencies without evaluating or rewriting
// formulas. Every cache and XML part remains subject to the enclosing inspector.
public sealed class OwnedSheetCacheNameDependencies
{
    private const string S = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    private const string X14 = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
    private const string XM = "http://schemas.microsoft.com/office/excel/2006/main";
    private const string P = "http://schemas.openxmlformats.org/package/2006/relationships";
    private const string R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    private const string ErrorExtension = "{78C0D931-6437-407d-A8EE-F0AAD7539E65}";
    private static readonly Regex WorksheetPart = new Regex(@"\Axl/worksheets/sheet[1-9][0-9]*\.xml\z");
    private static readonly Regex Comparison = new Regex(
        @"\A(?<cell>\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6})<>'(?<qualifier>(?:[^']|'')+)'!#REF!\z");
    private readonly HashSet<string> localSheets = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
    private readonly List<List<string>> externalSheets;
    private readonly List<string> cachePaths = new List<string>();
    private readonly Dictionary<string, int> errorQualifiers = new Dictionary<string, int>(StringComparer.Ordinal);
    public bool Active { get; private set; }
    public int ScalarExpressions { get; private set; }
    public int SharedNodes { get; private set; }
    public int ExtendedErrorComparisons { get; private set; }
    public int OverlappingSharedRectangles { get; private set; }

    public OwnedSheetCacheNameDependencies(ZipArchive source, XmlDocument workbook,
        InactiveExternalLinkCatalogue.Qualification caches, Func<ZipArchiveEntry, XmlDocument> readXml)
    {
        externalSheets = caches.ExternalSheets;
        foreach (XmlElement sheet in workbook.GetElementsByTagName("sheet", S))
            Require(localSheets.Add(sheet.GetAttribute("name")), "Ambiguous local sheets");
        if (externalSheets.Count == 0) return;
        var workbookRelationships = Read(source, "xl/_rels/workbook.xml.rels", readXml);
        foreach (XmlElement reference in workbook.GetElementsByTagName("externalReference", S))
        {
            var owner = FindRelationship(workbookRelationships, reference.GetAttribute("id", R));
            string target = owner.GetAttribute("Target");
            string part = target.StartsWith("/", StringComparison.Ordinal) ? target.Substring(1) : "xl/" + target;
            Require(caches.Parts.Contains(part), "Unowned external cache");
            string relPart = "xl/externalLinks/_rels/" + part.Substring(part.LastIndexOf('/') + 1) + ".rels";
            var relationships = Read(source, relPart, readXml);
            var links = relationships.GetElementsByTagName("Relationship", P);
            Require(links.Count == 1, "Ambiguous cache locator");
            string locator = ((XmlElement)links[0]).GetAttribute("Target");
            cachePaths.Add(locator.StartsWith("file:///\\\\", StringComparison.Ordinal)
                ? DecodeCachePath(locator) : null);
        }
        Require(cachePaths.Count == externalSheets.Count, "Cache order differs");
        foreach (var entry in source.Entries)
        {
            if (!WorksheetPart.IsMatch(entry.FullName)) continue;
            var document = readXml(entry);
            Require(document != null, "Unreadable worksheet");
            foreach (XmlElement formula in document.GetElementsByTagName("f", XM))
            {
                BindExtendedError(formula, document.DocumentElement);
                Active = true;
            }
        }
    }

    public HashSet<XmlElement> InspectDocument(XmlDocument document, string part)
    {
        var accepted = new HashSet<XmlElement>();
        if (!Active) return accepted;
        bool worksheet = WorksheetPart.IsMatch(part);
        var root = document.DocumentElement;
        if (worksheet)
        {
            Require(Is(root, "worksheet", S), "Worksheet namespace differs");
            InspectSharedGroups(document, root, accepted);
        }
        foreach (XmlElement node in document.SelectNodes("//*"))
        {
            if (node.LocalName != "f" && node.LocalName != "formula" &&
                node.LocalName != "formula1" && node.LocalName != "formula2") continue;
            Require(worksheet && Is(root, "worksheet", S), "Formula has another part owner");
            if (accepted.Contains(node)) continue;
            if (Is(node, "f", XM))
            {
                BindExtendedError(node, root);
                Require(Accepts(node.InnerText), "Unclosed extended expression");
                ExtendedErrorComparisons++;
            }
            else
            {
                Require(Is(node, "f", S) && AttributesAre(node) && OnlyText(node),
                    "Unknown ordinary formula domain");
                CellOwner(node, root);
                Require(Accepts(node.InnerText), "Unclosed ordinary expression");
                ScalarExpressions++;
            }
            accepted.Add(node);
        }
        return accepted;
    }

    private void BindExtendedError(XmlElement formula, XmlElement root)
    {
        Require(AttributesAre(formula) && OnlyText(formula), "Unknown extended formula payload");
        var rule = formula.ParentNode as XmlElement;
        var formatting = rule == null ? null : rule.ParentNode as XmlElement;
        var catalogue = formatting == null ? null : formatting.ParentNode as XmlElement;
        var extension = catalogue == null ? null : catalogue.ParentNode as XmlElement;
        var extensions = extension == null ? null : extension.ParentNode as XmlElement;
        Require(Is(rule, "cfRule", X14) && Is(formatting, "conditionalFormatting", X14) &&
            Is(catalogue, "conditionalFormattings", X14) && Is(extension, "ext", S) &&
            Is(extensions, "extLst", S) && extensions.ParentNode == root && Is(root, "worksheet", S),
            "Unknown extended formula owner");
        Require(AttributesAre(rule, "type", "priority", "id") && rule.GetAttribute("type") == "expression",
            "Unknown extended rule domain");
        uint priority;
        Guid identifier;
        string priorityText = rule.GetAttribute("priority");
        Require(Regex.IsMatch(priorityText, @"\A[1-9][0-9]{0,9}\z") &&
            UInt32.TryParse(priorityText, NumberStyles.None, CultureInfo.InvariantCulture, out priority) &&
            priority <= Int32.MaxValue && Guid.TryParseExact(rule.GetAttribute("id"), "B", out identifier),
            "Unknown extended rule identity");
        Require(AttributesAre(formatting) && AttributesAre(catalogue) && AttributesAre(extensions) &&
            AttributesAre(extension, "uri") && extension.GetAttribute("uri") == ErrorExtension,
            "Unknown extended owner attributes");
        int formulaCount = 0;
        foreach (XmlNode child in rule.ChildNodes) if (Is(child as XmlElement, "f", XM)) formulaCount++;
        Require(formulaCount == 1, "Ambiguous extended expression");
        var match = Comparison.Match(formula.InnerText);
        Require(match.Success && Position(match.Groups["cell"].Value.Replace("$", "")) != null,
            "Unknown extended comparison expression");
        string qualifier = match.Groups["qualifier"].Value.Replace("''", "'");
        int start = qualifier.IndexOf('['), end = qualifier.IndexOf(']');
        Require(start > 0 && end > start && start == qualifier.LastIndexOf('[') &&
            end == qualifier.LastIndexOf(']') && qualifier[start - 1] == '\\', "Unknown external qualifier");
        string book = qualifier.Substring(start + 1, end - start - 1);
        string sheet = qualifier.Substring(end + 1);
        Require(book.EndsWith(".xlsx", StringComparison.OrdinalIgnoreCase) &&
            book.IndexOfAny(new[] { '\\', '/', '|', '<', '>', ':', '*', '?' }) < 0 &&
            sheet.Length > 0 && sheet.IndexOfAny(new[] { '[', ']', ':', '*', '?', '/', '\\' }) < 0,
            "Unknown external sheet or workbook label");
        string path = qualifier.Substring(0, start) + book;
        Require(UnambiguousUnc(path), "Ambiguous qualified UNC path");
        int binding = -1;
        for (int index = 0; index < cachePaths.Count; index++)
        {
            if (cachePaths[index] != path || !externalSheets[index].Exists(
                name => String.Equals(name, sheet, StringComparison.OrdinalIgnoreCase))) continue;
            Require(binding < 0, "Ambiguous qualified cache binding");
            binding = index;
        }
        Require(binding >= 0, "No owned qualified cache binding");
        int previous;
        Require(!errorQualifiers.TryGetValue(qualifier, out previous) || previous == binding,
            "Qualified cache binding changed");
        errorQualifiers[qualifier] = binding;
    }

    private void InspectSharedGroups(XmlDocument document, XmlElement root, HashSet<XmlElement> accepted)
    {
        var cells = new Dictionary<string, int>(StringComparer.Ordinal);
        foreach (XmlElement cell in document.GetElementsByTagName("c", S))
        {
            string address = cell.GetAttribute("r");
            int count;
            cells.TryGetValue(address, out count);
            cells[address] = count + 1;
        }
        var groups = new Dictionary<uint, List<XmlElement>>();
        int total = 0;
        foreach (XmlElement formula in document.GetElementsByTagName("f", S))
        {
            if (formula.GetAttribute("t") != "shared") continue;
            uint id;
            string text = formula.GetAttribute("si");
            Require(++total <= 16384 && Regex.IsMatch(text, @"\A[0-9]{1,10}\z") &&
                UInt32.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out id),
                "Shared node or identifier budget exceeded");
            List<XmlElement> members;
            // TryParse above guarantees assignment, including older C# compilers.
            id = UInt32.Parse(text, CultureInfo.InvariantCulture);
            if (!groups.TryGetValue(id, out members)) groups.Add(id, members = new List<XmlElement>());
            members.Add(formula);
        }
        var rectangles = new List<int[]>();
        foreach (var group in groups.Values)
        {
            XmlElement master = null;
            foreach (var member in group)
            {
                Require(OnlyText(member), "Nested shared formula payload");
                if (member.InnerText.Length == 0)
                {
                    Require(AttributesAre(member, "t", "si"), "Unknown shared follower attributes");
                    continue;
                }
                Require(master == null && AttributesAre(member, "t", "si", "ref"),
                    "Shared group requires a unique master");
                master = member;
            }
            Require(master != null && Accepts(master.InnerText), "Unclosed or absent shared master");
            string[] endpoints = master.GetAttribute("ref").Split(':');
            Require(endpoints.Length == 1 || endpoints.Length == 2, "Malformed shared rectangle");
            int[] first = Position(endpoints[0]);
            int[] last = Position(endpoints[endpoints.Length - 1]);
            Require(first != null && last != null && first[0] <= last[0] && first[1] <= last[1],
                "Invalid shared rectangle");
            long area = (long)(last[0] - first[0] + 1) * (last[1] - first[1] + 1);
            Require(area >= group.Count && area <= 4096, "Shared rectangle budget exceeded");
            // This proof owns explicit members by their si, never by rectangle
            // intersection. Every master and nonshared formula is independently
            // closed. Overlaps are recorded, not repaired or interpreted as values.
            foreach (var rectangle in rectangles)
                if (first[0] <= rectangle[2] && last[0] >= rectangle[0] &&
                    first[1] <= rectangle[3] && last[1] >= rectangle[1])
                    OverlappingSharedRectangles++;
            rectangles.Add(new[] { first[0], first[1], last[0], last[1] });
            var positions = new HashSet<string>(StringComparer.Ordinal);
            foreach (var formula in group)
            {
                string address = CellOwner(formula, root);
                int[] point = Position(address);
                Require(cells[address] == 1 && positions.Add(address) &&
                    point[0] >= first[0] && point[0] <= last[0] &&
                    point[1] >= first[1] && point[1] <= last[1], "Ambiguous shared cell owner");
                accepted.Add(formula);
                SharedNodes++;
            }
            // Gaps have no inferred value or formula. Every other explicit
            // formula is inspected independently by InspectDocument.
        }
    }

    private bool Accepts(string expression)
    {
        return ExpressionReader.Accepts(expression, localSheets, externalSheets, errorQualifiers);
    }

    private static string CellOwner(XmlElement formula, XmlElement root)
    {
        var cell = formula.ParentNode as XmlElement;
        var row = cell == null ? null : cell.ParentNode as XmlElement;
        var data = row == null ? null : row.ParentNode as XmlElement;
        Require(Is(cell, "c", S) && Is(row, "row", S) && Is(data, "sheetData", S) && data.ParentNode == root,
            "Unknown cell formula owner");
        int[] point = Position(cell.GetAttribute("r"));
        Require(point != null && row.GetAttribute("r") == point[1].ToString(CultureInfo.InvariantCulture),
            "Cell and row coordinates differ");
        int count = 0;
        foreach (XmlNode child in cell.ChildNodes) if (Is(child as XmlElement, "f", S)) count++;
        Require(count == 1, "Ambiguous cell formula");
        return cell.GetAttribute("r");
    }

    private static int[] Position(string address)
    {
        var match = Regex.Match(address, @"\A(?<col>[A-Z]{1,3})(?<row>[1-9][0-9]{0,6})\z");
        if (!match.Success) return null;
        int column = 0;
        foreach (char character in match.Groups["col"].Value) column = column * 26 + character - 'A' + 1;
        int row = Int32.Parse(match.Groups["row"].Value, CultureInfo.InvariantCulture);
        return column <= 16384 && row <= 1048576 ? new[] { column, row } : null;
    }

    private static string DecodeCachePath(string locator)
    {
        Require(locator.StartsWith("file:///", StringComparison.Ordinal) &&
            locator.IndexOfAny(new[] { '#', '?' }) < 0, "Unknown cache path syntax");
        string path = Uri.UnescapeDataString(locator.Substring(8));
        Require(path.IndexOfAny(new[] { '/', '%', '|', '<', '>', ':', '*', '?' }) < 0 &&
            UnambiguousUnc(path), "Ambiguous cache path");
        return path;
    }

    private static bool UnambiguousUnc(string path)
    {
        if (!path.StartsWith("\\\\", StringComparison.Ordinal)) return false;
        foreach (char character in path) if (Char.IsControl(character)) return false;
        foreach (string component in path.Substring(2).Split('\\'))
            if (component.Length == 0 || component == "." || component == "..") return false;
        return true;
    }

    private static XmlDocument Read(ZipArchive source, string part, Func<ZipArchiveEntry, XmlDocument> readXml)
    {
        var entry = source.GetEntry(part);
        Require(entry != null, "Missing owned part");
        var document = readXml(entry);
        Require(document != null, "Unreadable owned part");
        return document;
    }

    private static XmlElement FindRelationship(XmlDocument document, string id)
    {
        XmlElement found = null;
        foreach (XmlElement node in document.GetElementsByTagName("Relationship", P))
        {
            if (node.GetAttribute("Id") != id) continue;
            Require(found == null, "Repeated relationship");
            found = node;
        }
        Require(found != null, "Missing relationship");
        return found;
    }

    private static bool AttributesAre(XmlElement element, params string[] names)
    {
        if (element == null) return false;
        var expected = new HashSet<string>(names, StringComparer.Ordinal);
        foreach (XmlAttribute attribute in element.Attributes)
        {
            if (attribute.NamespaceURI == "http://www.w3.org/2000/xmlns/") continue;
            if (attribute.NamespaceURI.Length != 0 || !expected.Remove(attribute.Name)) return false;
        }
        return expected.Count == 0;
    }

    private static bool OnlyText(XmlElement element)
    {
        foreach (XmlNode child in element.ChildNodes)
            if (child.NodeType != XmlNodeType.Text && child.NodeType != XmlNodeType.CDATA &&
                child.NodeType != XmlNodeType.Whitespace && child.NodeType != XmlNodeType.SignificantWhitespace) return false;
        return true;
    }

    private static bool Is(XmlElement element, string name, string ns)
    {
        return element != null && element.LocalName == name && element.NamespaceURI == ns;
    }

    private static void Require(bool condition, string message)
    {
        if (!condition) throw new InvalidDataException(message);
    }

    private sealed class ExpressionReader
    {
        private static readonly Regex Number = new Regex(@"\G(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?");
        private static readonly Regex Cell = new Regex(@"\G\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6}");
        private static readonly Regex Sheet = new Regex(@"\G(?:'(?<quoted>(?:[^']|'')+)'|(?<plain>[A-Za-z_][A-Za-z0-9_.]*))!");
        private static readonly string[] Errors = { "#DIV/0!", "#VALUE!", "#NAME?", "#NULL!", "#NUM!", "#REF!", "#N/A" };
        private readonly string expression;
        private readonly HashSet<string> sheets;
        private readonly List<List<string>> external;
        private readonly Dictionary<string, int> errorPrefixes;
        private int offset;
        private int tokens;
        private int depth;

        private ExpressionReader(string expression, HashSet<string> sheets,
            List<List<string>> external, Dictionary<string, int> errorPrefixes)
        {
            this.expression = expression;
            this.sheets = sheets;
            this.external = external;
            this.errorPrefixes = errorPrefixes;
        }

        internal static bool Accepts(string expression, HashSet<string> sheets,
            List<List<string>> external, Dictionary<string, int> errorPrefixes)
        {
            if (String.IsNullOrWhiteSpace(expression) || expression.Length > 65536) return false;
            var reader = new ExpressionReader(expression, sheets, external, errorPrefixes);
            if (!reader.ReadExpression()) return false;
            reader.SkipSpaces();
            return reader.offset == expression.Length && reader.depth == 0;
        }

        private bool ReadExpression()
        {
            if (!ReadOperand()) return false;
            while (true)
            {
                SkipSpaces();
                if (offset == expression.Length || expression[offset] == ',' || expression[offset] == ')') return true;
                char symbol = expression[offset];
                if ("+-*/^&=<>".IndexOf(symbol) < 0 || !Step()) return false;
                offset++;
                if (offset < expression.Length && (symbol == '<' || symbol == '>') &&
                    (expression[offset] == '=' || symbol == '<' && expression[offset] == '>')) offset++;
                if (!ReadOperand()) return false;
            }
        }

        private bool ReadOperand()
        {
            SkipSpaces();
            while (offset < expression.Length && (expression[offset] == '+' || expression[offset] == '-'))
            {
                if (!Step()) return false;
                offset++;
                SkipSpaces();
            }
            if (!Step() || !ReadPrimary()) return false;
            while (Take('%')) { }
            return true;
        }

        private bool ReadPrimary()
        {
            if (offset == expression.Length) return false;
            if (Take('('))
            {
                if (++depth > 64 || !ReadExpression() || !Take(')')) return false;
                depth--;
                return true;
            }
            if (expression[offset] == '"') return ReadString();
            foreach (string error in Errors)
            {
                if (!Starts(error)) continue;
                offset += error.Length;
                return !IdentifierFollows();
            }
            var qualified = Sheet.Match(expression, offset);
            if (qualified.Success) return ReadQualified(qualified);
            var number = Number.Match(expression, offset);
            if (number.Success)
            {
                offset += number.Length;
                return !IdentifierFollows();
            }
            int start = offset;
            while (offset < expression.Length && (expression[offset] >= 'A' && expression[offset] <= 'Z' ||
                offset > start && expression[offset] >= '0' && expression[offset] <= '9' || expression[offset] == '_')) offset++;
            if (offset > start)
            {
                string name = expression.Substring(start, offset - start);
                SkipSpaces();
                if (offset < expression.Length && expression[offset] == '(') return ReadFunction(name);
                if (name == "TRUE" || name == "FALSE") return !IdentifierFollows();
            }
            offset = start;
            return ReadCellOrRange();
        }

        private bool ReadQualified(Match match)
        {
            string name = match.Groups["quoted"].Success ? match.Groups["quoted"].Value.Replace("''", "'") : match.Groups["plain"].Value;
            offset += match.Length;
            bool error = Starts("#REF!");
            if (error && errorPrefixes.ContainsKey(name))
            {
                offset += 5;
                return !IdentifierFollows();
            }
            var indexed = Regex.Match(name, @"\A\[(?<index>[1-9][0-9]{0,8})\](?<sheet>[^\[\]:*?/\\]+)\z");
            bool known;
            if (indexed.Success)
            {
                int index = Int32.Parse(indexed.Groups["index"].Value, CultureInfo.InvariantCulture) - 1;
                known = index < external.Count && external[index].Exists(
                    sheet => String.Equals(sheet, indexed.Groups["sheet"].Value, StringComparison.OrdinalIgnoreCase));
            }
            else known = name.IndexOfAny(new[] { '[', ']', ':', '*', '?', '/', '\\' }) < 0 && sheets.Contains(name);
            if (!known) return false;
            if (!error) return ReadCellOrRange();
            offset += 5;
            return !IdentifierFollows();
        }

        private bool ReadFunction(string name)
        {
            int minimum = name == "IFERROR" ? 2 : 1;
            int maximum = name == "IFERROR" ? 2 : 255;
            if ((name != "SUM" && name != "IFERROR") || !Take('(') || ++depth > 64) return false;
            int arguments = 0;
            while (true)
            {
                if (++arguments > maximum || !ReadExpression()) return false;
                if (Take(')')) break;
                if (!Take(',')) return false;
            }
            depth--;
            return arguments >= minimum;
        }

        private bool ReadCellOrRange()
        {
            int[] first = ReadCell();
            if (first == null) return false;
            if (!Take(':')) return true;
            SkipSpaces();
            int[] last = ReadCell();
            return last != null && first[0] <= last[0] && first[1] <= last[1];
        }

        private int[] ReadCell()
        {
            var match = Cell.Match(expression, offset);
            if (!match.Success) return null;
            int[] point = Position(match.Value.Replace("$", ""));
            if (point == null) return null;
            offset += match.Length;
            return IdentifierFollows() || Starts("$") ? null : point;
        }

        private bool ReadString()
        {
            offset++;
            while (offset < expression.Length)
            {
                if (expression[offset++] != '"') continue;
                if (Starts("\"")) offset++;
                else return true;
            }
            return false;
        }

        private bool IdentifierFollows()
        {
            return offset < expression.Length && (Char.IsLetterOrDigit(expression[offset]) ||
                expression[offset] == '_' || expression[offset] == '.');
        }

        private bool Starts(string text)
        {
            return offset <= expression.Length - text.Length &&
                String.CompareOrdinal(expression, offset, text, 0, text.Length) == 0;
        }

        private bool Step() { return ++tokens <= 4096; }

        private bool Take(char symbol)
        {
            SkipSpaces();
            if (offset == expression.Length || expression[offset] != symbol) return false;
            offset++;
            return Step();
        }

        private void SkipSpaces()
        {
            while (offset < expression.Length && Char.IsWhiteSpace(expression[offset])) offset++;
        }
    }
}