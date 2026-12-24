using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;

/// <summary>Enable saving of a qualified disposable comparison copy only.
/// No source workbook, password, signature or worksheet protection is removed.
/// Unknown packages remain unchanged; native rebuild and visual comparison are
/// still required after preparation.</summary>
public static class MarkedFinalCopies
{
    private const string Main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    private const string Relationships = "http://schemas.openxmlformats.org/package/2006/relationships";
    private const string OfficeRelationships = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
    private const string ContentTypes = "http://schemas.openxmlformats.org/package/2006/content-types";
    private const string Custom = "http://schemas.openxmlformats.org/officeDocument/2006/custom-properties";
    private const string Values = "http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes";
    private const long WorksheetBudget = 2L * 1024 * 1024 * 1024;
    private const long MetadataPartBudget = 8 * 1024 * 1024;
    private static readonly Regex WorksheetPart = new Regex(@"\Axl/worksheets/sheet[0-9]+\.xml\z");
    private static readonly Regex PrinterPart = new Regex(@"\Axl/printerSettings/printerSettings[0-9]+\.bin\z");
    private static readonly Regex LocalArea = new Regex(
        @"\A(?:'(?<quoted>(?:[^']|'')+)'|(?<plain>[A-Za-z_][A-Za-z0-9_.]*))!(?<area>\$?[A-Za-z]{1,3}\$?[1-9][0-9]{0,6}(?::\$?[A-Za-z]{1,3}\$?[1-9][0-9]{0,6})?)\z");

    public sealed class Preparation
    {
        public string Status = "not_applicable";
        public string Reason = "no_true_final_flag";
        public string SourceSha256;
        public string PreparedSha256;
        public int PackageParts;
        public int InspectedMetadataParts;
        public long InspectedMetadataBytes;
        public int InspectedWorksheetParts;
        public long InspectedWorksheetBytes;
        public int CellFormulas;
        public int AuxiliaryFormulas;
        public int SharedMasters;
        public int SharedFollowers;
        public int ArrayMasters;
    }

    public static Preparation Inspect(string workbook)
    {
        var result = new Preparation();
        using (var archive = ZipFile.OpenRead(workbook))
        {
            if (Qualify(archive, result) != null) result.SourceSha256 = FileSha256(workbook);
        }
        return result;
    }

    public static Preparation Prepare(string disposableWorkbook)
    {
        var result = new Preparation();
        string pending = disposableWorkbook + ".final-prepared-" + Guid.NewGuid().ToString("N");
        bool ownsPending = false;
        try
        {
            using (var source = ZipFile.OpenRead(disposableWorkbook))
            {
                var custom = Qualify(source, result);
                if (custom == null) return result;
                result.SourceSha256 = FileSha256(disposableWorkbook);
                ((XmlElement)custom.DocumentElement.FirstChild.FirstChild).InnerText = "false";
                using (var file = new FileStream(pending, FileMode.CreateNew))
                {
                    ownsPending = true;
                    using (var target = new ZipArchive(file, ZipArchiveMode.Create))
                        WriteCopy(source, target, custom);
                }
            }
            Require(FileSha256(disposableWorkbook) == result.SourceSha256, "private_copy_changed_during_preparation");
            File.Replace(pending, disposableWorkbook, null);
            result.PreparedSha256 = FileSha256(disposableWorkbook);
            result.Status = "cleared_private_final";
            return result;
        }
        finally
        {
            if (ownsPending && File.Exists(pending)) File.Delete(pending);
        }
    }

    private static XmlDocument Qualify(ZipArchive archive, Preparation result)
    {
        var customEntry = archive.GetEntry("docProps/custom.xml");
        if (customEntry == null) return null;
        try
        {
            var custom = ReadXml(customEntry, result);
            var root = custom.DocumentElement;
            Require(root != null && root.LocalName == "Properties" && root.NamespaceURI == Custom, "invalid_custom_properties");
            var properties = root.SelectNodes("*[local-name()='property' and @name='_MarkAsFinal']");
            if (properties.Count == 0) return null;
            Require(properties.Count == 1, "duplicate_final_property");
            var property = (XmlElement)properties[0];
            var value = property.FirstChild as XmlElement;
            Require(value != null && value.LocalName == "bool" && value.NamespaceURI == Values &&
                property.ChildNodes.Count == 1 && value.Attributes.Count == 0 && value.ChildNodes.Count == 1 &&
                value.FirstChild.NodeType == XmlNodeType.Text, "invalid_final_property_value");
            if (value.InnerText == "false" || value.InnerText == "0") return null;
            Require(value.InnerText == "true" || value.InnerText == "1", "invalid_final_boolean");
            Require(root.ChildNodes.Count == 1 && property.NamespaceURI == Custom && property.Attributes.Count == 3 &&
                property.GetAttribute("fmtid") == "{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" &&
                property.HasAttribute("pid"), "unknown_custom_property_binding");
            int propertyId;
            Require(int.TryParse(property.GetAttribute("pid"), out propertyId) && propertyId >= 2, "invalid_property_id");
            ValidatePartsAndRelationships(archive, result);
            var workbook = ReadXml(archive.GetEntry("xl/workbook.xml"), result);
            var sheets = ValidateWorkbook(archive, workbook, result);
            InspectWorksheets(archive, sheets, result);
            result.Status = "qualified_private_final";
            result.Reason = "closed_local_formula_package";
            return custom;
        }
        catch (InvalidDataException error)
        {
            result.Status = "rejected";
            result.Reason = error.Message;
            return null;
        }
    }

    private static void ValidatePartsAndRelationships(ZipArchive archive, Preparation result)
    {
        Require(archive.Entries.Count <= 4096, "package_part_budget_exceeded");
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var types = ReadXml(archive.GetEntry("[Content_Types].xml"), result);
        Require(types.DocumentElement.LocalName == "Types" && types.DocumentElement.NamespaceURI == ContentTypes,
            "invalid_content_types");
        var defaults = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        var overrides = new Dictionary<string, string>(StringComparer.Ordinal);
        foreach (XmlElement node in types.DocumentElement.SelectNodes("*"))
        {
            Require(node.NamespaceURI == ContentTypes, "unknown_content_type_element");
            var map = node.LocalName == "Default" ? defaults : overrides;
            Require(node.LocalName == "Default" || node.LocalName == "Override", "unknown_content_type_element");
            string key = node.GetAttribute(node.LocalName == "Default" ? "Extension" : "PartName");
            Require(!map.ContainsKey(key), "duplicate_content_type");
            map.Add(key, node.GetAttribute("ContentType"));
        }
        foreach (var entry in archive.Entries)
        {
            Require(names.Add(entry.FullName), "duplicate_package_part");
            string expected = ExpectedType(entry.FullName);
            Require(expected != null, "unsupported_package_part:" + entry.FullName);
            if (entry.FullName == "[Content_Types].xml") continue;
            string actual;
            if (!overrides.TryGetValue("/" + entry.FullName, out actual))
                defaults.TryGetValue(Path.GetExtension(entry.FullName).TrimStart('.'), out actual);
            Require(actual == expected, "unexpected_part_content_type:" + entry.FullName);
            if (entry.FullName.EndsWith(".rels", StringComparison.Ordinal)) ValidateRelationships(archive, entry, result);
            if (PrinterPart.IsMatch(entry.FullName)) ValidatePrinter(entry);
        }
        Require(names.Contains("xl/workbook.xml") && names.Contains("_rels/.rels") &&
            names.Contains("xl/_rels/workbook.xml.rels"), "missing_package_relationships");
        result.PackageParts = names.Count;
    }

    private static string ExpectedType(string name)
    {
        const string sheet = "application/vnd.openxmlformats-officedocument.spreadsheetml.";
        if (name == "[Content_Types].xml") return "manifest";
        if (name == "_rels/.rels" || name == "xl/_rels/workbook.xml.rels" ||
            Regex.IsMatch(name, @"\Axl/worksheets/_rels/sheet[0-9]+\.xml\.rels\z"))
            return "application/vnd.openxmlformats-package.relationships+xml";
        if (name == "xl/workbook.xml") return sheet + "sheet.main+xml";
        if (WorksheetPart.IsMatch(name)) return sheet + "worksheet+xml";
        if (name == "xl/styles.xml") return sheet + "styles+xml";
        if (name == "xl/sharedStrings.xml") return sheet + "sharedStrings+xml";
        if (name == "xl/calcChain.xml") return sheet + "calcChain+xml";
        if (Regex.IsMatch(name, @"\Axl/theme/theme[0-9]+\.xml\z")) return "application/vnd.openxmlformats-officedocument.theme+xml";
        if (PrinterPart.IsMatch(name)) return sheet + "printerSettings";
        if (name == "docProps/core.xml") return "application/vnd.openxmlformats-package.core-properties+xml";
        if (name == "docProps/app.xml") return "application/vnd.openxmlformats-officedocument.extended-properties+xml";
        if (name == "docProps/custom.xml") return "application/vnd.openxmlformats-officedocument.custom-properties+xml";
        return null;
    }

    private static void ValidateRelationships(ZipArchive archive, ZipArchiveEntry entry, Preparation result)
    {
        var document = ReadXml(entry, result);
        Require(document.DocumentElement.LocalName == "Relationships" && document.DocumentElement.NamespaceURI == Relationships,
            "invalid_relationship_root");
        var ids = new HashSet<string>(StringComparer.Ordinal);
        string folder = entry.FullName == "_rels/.rels" ? "" : entry.FullName.Substring(0, entry.FullName.IndexOf("_rels/", StringComparison.Ordinal));
        foreach (XmlElement relationship in document.DocumentElement.SelectNodes("*"))
        {
            Require(relationship.LocalName == "Relationship" && relationship.NamespaceURI == Relationships &&
                ids.Add(relationship.GetAttribute("Id")) && relationship.GetAttribute("Id").Length > 0,
                "invalid_relationship_identity");
            string type = relationship.GetAttribute("Type");
            string target = relationship.GetAttribute("Target");
            if (relationship.GetAttribute("TargetMode") == "External")
            {
                Uri link;
                Require(type == OfficeRelationships + "hyperlink" && Uri.TryCreate(target, UriKind.Absolute, out link) &&
                    (link.Scheme == "https" || link.Scheme == "http"), "external_calculation_or_unknown_relationship");
                continue;
            }
            Require(relationship.GetAttribute("TargetMode").Length == 0 || relationship.GetAttribute("TargetMode") == "Internal",
                "unknown_relationship_mode");
            Require(target.Length > 0 && target.IndexOfAny(new[] { '\\', '?', '#' }) < 0, "invalid_internal_relationship_target");
            var resolved = new Uri(new Uri("http://package/" + folder), target);
            Require(resolved.Host == "package" && resolved.Scheme == "http", "external_internal_target");
            string part = Uri.UnescapeDataString(resolved.AbsolutePath).TrimStart('/');
            Require(archive.GetEntry(part) != null && ExpectedType(part) != null, "missing_relationship_target");
            string expected = RelationshipType(part);
            Require(type == expected, "unknown_relationship_type");
        }
    }

    private static string RelationshipType(string part)
    {
        if (part == "docProps/core.xml") return "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
        if (part == "docProps/app.xml") return OfficeRelationships + "extended-properties";
        if (part == "docProps/custom.xml") return OfficeRelationships + "custom-properties";
        if (part == "xl/workbook.xml") return OfficeRelationships + "officeDocument";
        if (WorksheetPart.IsMatch(part)) return OfficeRelationships + "worksheet";
        if (PrinterPart.IsMatch(part)) return OfficeRelationships + "printerSettings";
        if (part.StartsWith("xl/theme/", StringComparison.Ordinal)) return OfficeRelationships + "theme";
        if (part == "xl/styles.xml") return OfficeRelationships + "styles";
        if (part == "xl/sharedStrings.xml") return OfficeRelationships + "sharedStrings";
        if (part == "xl/calcChain.xml") return OfficeRelationships + "calcChain";
        return null;
    }

    private static HashSet<string> ValidateWorkbook(ZipArchive archive, XmlDocument document, Preparation result)
    {
        var root = document.DocumentElement;
        Require(root.LocalName == "workbook" && root.NamespaceURI == Main, "invalid_workbook_root");
        var namespaces = new XmlNamespaceManager(document.NameTable);
        namespaces.AddNamespace("s", Main);
        var sheetNames = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var targets = new HashSet<string>(StringComparer.Ordinal);
        var relationshipDocument = ReadXml(archive.GetEntry("xl/_rels/workbook.xml.rels"), result);
        var relationshipMap = new Dictionary<string, XmlElement>(StringComparer.Ordinal);
        foreach (XmlElement relationship in relationshipDocument.DocumentElement.SelectNodes("*"))
            relationshipMap.Add(relationship.GetAttribute("Id"), relationship);
        foreach (XmlElement sheet in root.SelectNodes("s:sheets/s:sheet", namespaces))
        {
            Require(sheetNames.Add(sheet.GetAttribute("name")) && sheet.GetAttribute("name").Length > 0 &&
                !Regex.IsMatch(sheet.GetAttribute("name"), "_x[0-9A-Fa-f]{4}_"), "invalid_sheet_names");
            XmlElement relationship;
            Require(relationshipMap.TryGetValue(sheet.GetAttribute("id", OfficeRelationships.TrimEnd('/')), out relationship) &&
                relationship.GetAttribute("Type") == OfficeRelationships + "worksheet", "invalid_sheet_relationship");
            var target = new Uri(new Uri("http://package/xl/"), relationship.GetAttribute("Target"));
            string part = Uri.UnescapeDataString(target.AbsolutePath).TrimStart('/');
            Require(WorksheetPart.IsMatch(part) && targets.Add(part) && archive.GetEntry(part) != null,
                "duplicate_or_missing_sheet_target");
        }
        Require(sheetNames.Count > 0 && sheetNames.Count <= 1024, "invalid_sheet_count");
        foreach (XmlElement node in root.SelectNodes("*"))
        {
            if (node.NamespaceURI == "http://schemas.microsoft.com/office/spreadsheetml/2014/revision" &&
                node.LocalName == "revisionPtr" && node.SelectNodes("*").Count == 0) continue;
            Require(node.NamespaceURI == Main && Array.IndexOf(new[] { "fileVersion", "workbookPr", "bookViews",
                "sheets", "definedNames", "calcPr", "extLst" }, node.LocalName) >= 0, "opaque_workbook_construct");
            if (node.LocalName == "extLst") ValidateWorkbookExtensions(node);
        }
        foreach (XmlElement name in root.SelectNodes("s:definedNames/s:definedName", namespaces))
        {
            Require(name.ChildNodes.Count == 1 && name.FirstChild.NodeType == XmlNodeType.Text, "nontext_defined_name");
            foreach (XmlAttribute attribute in name.Attributes)
                Require(attribute.NamespaceURI.Length == 0 && Array.IndexOf(new[] { "name", "localSheetId", "hidden" },
                    attribute.LocalName) >= 0, "unknown_defined_name_attribute");
            int scope;
            Require((name.GetAttribute("name") == "_xlnm.Print_Area" || name.GetAttribute("name") == "_xlnm._FilterDatabase") &&
                int.TryParse(name.GetAttribute("localSheetId"), out scope) && scope >= 0 && scope < sheetNames.Count,
                "unknown_defined_name");
            var match = LocalArea.Match(name.InnerText);
            string sheet = match.Groups["quoted"].Success ? match.Groups["quoted"].Value.Replace("''", "'") : match.Groups["plain"].Value;
            Require(match.Success && sheetNames.Contains(sheet) && ClosedWorksheetFormulas.IsFiniteArea(match.Groups["area"].Value),
                "nonliteral_defined_name");
        }
        foreach (XmlElement container in root.SelectNodes("s:definedNames|s:sheets", namespaces))
            foreach (XmlElement child in container.SelectNodes("*"))
                Require(child.NamespaceURI == Main && child.LocalName ==
                    (container.LocalName == "definedNames" ? "definedName" : "sheet"), "foreign_workbook_binding");
        return sheetNames;
    }

    private static void ValidateWorkbookExtensions(XmlElement list)
    {
        foreach (XmlElement extension in list.SelectNodes("*"))
        {
            Require(extension.NamespaceURI == Main && extension.LocalName == "ext" && extension.SelectNodes("*").Count == 1,
                "unknown_workbook_extension");
            var value = (XmlElement)extension.SelectSingleNode("*");
            if (extension.GetAttribute("uri") == "{140A7094-0E35-4892-8432-C4D2E57EDEB5}" &&
                value.NamespaceURI == "http://schemas.microsoft.com/office/spreadsheetml/2010/11/main" && value.LocalName == "workbookPr")
            {
                Require(value.Attributes.Count == 1 && value.GetAttribute("chartTrackingRefBase") == "1" &&
                    value.ChildNodes.Count == 0, "unknown_chart_tracking_declaration");
                continue;
            }
            Require(extension.GetAttribute("uri") == "{B58B0392-4F1F-4190-BB64-5DF3571DCE5F}" &&
                value.NamespaceURI == "http://schemas.microsoft.com/office/spreadsheetml/2018/calcfeatures" &&
                value.LocalName == "calcFeatures" && value.Attributes.Count == 0, "unknown_workbook_extension");
            foreach (XmlElement feature in value.SelectNodes("*"))
                Require(feature.NamespaceURI == value.NamespaceURI && feature.LocalName == "feature" &&
                    feature.Attributes.Count == 1 && feature.ChildNodes.Count == 0 && Array.IndexOf(new[] {
                        "microsoft.com:RD", "microsoft.com:Single", "microsoft.com:FV", "microsoft.com:CNMTM",
                        "microsoft.com:LET_WF", "microsoft.com:LAMBDA_WF", "microsoft.com:ARRAYTEXT_WF"
                    }, feature.GetAttribute("name")) >= 0, "unknown_calculation_feature_declaration");
        }
    }

    private static void InspectWorksheets(ZipArchive archive, ISet<string> sheets, Preparation result)
    {
        foreach (var entry in archive.Entries)
        {
            if (!WorksheetPart.IsMatch(entry.FullName)) continue;
            Require(entry.Length <= WorksheetBudget - result.InspectedWorksheetBytes, "worksheet_inspection_budget_exceeded");
            ClosedWorksheetFormulas.Evidence evidence;
            using (var input = entry.Open()) evidence = ClosedWorksheetFormulas.Inspect(input, sheets);
            result.InspectedWorksheetParts++;
            result.InspectedWorksheetBytes += entry.Length;
            result.CellFormulas += evidence.CellFormulas;
            result.AuxiliaryFormulas += evidence.AuxiliaryFormulas;
            result.SharedMasters += evidence.SharedMasters;
            result.SharedFollowers += evidence.SharedFollowers;
            result.ArrayMasters += evidence.ArrayMasters;
        }
        Require(result.InspectedWorksheetParts == sheets.Count, "worksheet_parts_do_not_match_sheet_count");
    }

    private static void ValidatePrinter(ZipArchiveEntry entry)
    {
        Require(entry.Length >= 72 && entry.Length <= MetadataPartBudget, "unknown_printer_settings_size");
        var header = new byte[72];
        using (var stream = entry.Open())
        {
            int read = 0;
            while (read < header.Length)
            {
                int count = stream.Read(header, read, header.Length - read);
                Require(count > 0, "truncated_printer_settings");
                read += count;
            }
        }
        int size = header[68] | header[69] << 8;
        int extra = header[70] | header[71] << 8;
        Require(size >= 72 && (long)size + extra == entry.Length, "unknown_printer_settings_layout");
    }

    private static XmlDocument ReadXml(ZipArchiveEntry entry, Preparation result)
    {
        Require(entry != null && entry.Length <= MetadataPartBudget &&
            entry.Length <= 64 * 1024 * 1024 - result.InspectedMetadataBytes, "missing_or_oversized_metadata_part");
        var document = new XmlDocument { XmlResolver = null };
        using (var input = entry.Open())
        using (var reader = XmlReader.Create(input, new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit,
            XmlResolver = null, MaxCharactersInDocument = MetadataPartBudget })) document.Load(reader);
        Require(document.DocumentElement != null, "missing_metadata_root");
        result.InspectedMetadataParts++;
        result.InspectedMetadataBytes += entry.Length;
        return document;
    }

    private static void WriteCopy(ZipArchive source, ZipArchive target, XmlDocument custom)
    {
        foreach (var entry in source.Entries)
        {
            var copy = target.CreateEntry(entry.FullName, CompressionLevel.Optimal);
            copy.LastWriteTime = entry.LastWriteTime;
            using (var output = copy.Open())
            {
                if (entry.FullName == "docProps/custom.xml")
                {
                    using (var writer = XmlWriter.Create(output, new XmlWriterSettings { Encoding = new UTF8Encoding(false) }))
                        custom.Save(writer);
                }
                else using (var input = entry.Open()) input.CopyTo(output);
            }
        }
    }

    private static string FileSha256(string path)
    {
        using (var input = File.OpenRead(path))
        using (var sha = SHA256.Create()) return BitConverter.ToString(sha.ComputeHash(input)).Replace("-", "").ToLowerInvariant();
    }

    private static void Require(bool condition, string reason)
    {
        if (!condition) throw new InvalidDataException(reason);
    }
}
