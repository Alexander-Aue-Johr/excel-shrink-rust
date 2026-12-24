using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;

/// <summary>Stream all formula-bearing worksheet constructs in a closed package.
/// Shared followers are accepted only inside an existing, qualified master's range.
/// This supplies dependency evidence, not a pixel-comparison verdict.</summary>
public static class ClosedWorksheetFormulas
{
    private const string Main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    private const int FormulaLimit = 1000000;
    private static readonly Regex Address = new Regex(
        @"\A\$?(?<column>[A-Za-z]{1,3})\$?(?<row>[1-9][0-9]{0,6})\z",
        RegexOptions.CultureInvariant);
    private static readonly HashSet<string> OpaqueElements = new HashSet<string>(new[] {
        "extLst", "oleObjects", "controls", "legacyDrawing", "legacyDrawingHF", "drawing",
        "tableParts", "pivotTableParts", "externalReferences", "webPublishItems", "dataConsolidate"
    }, StringComparer.Ordinal);

    public sealed class Evidence
    {
        public int CellFormulas;
        public int AuxiliaryFormulas;
        public int SharedMasters;
        public int SharedFollowers;
        public int ArrayMasters;
    }

    private sealed class Area
    {
        public int Left, Top, Right, Bottom;
        public bool Contains(string cell)
        {
            int column, row;
            return ReadAddress(cell, out column, out row) &&
                column >= Left && column <= Right && row >= Top && row <= Bottom;
        }
    }

    private sealed class Follower
    {
        public int Id;
        public string Cell;
    }

    public static bool IsFiniteArea(string text)
    {
        return ReadArea(text) != null;
    }

    public static Evidence Inspect(Stream input, ISet<string> sheetNames)
    {
        var result = new Evidence();
        var masters = new Dictionary<int, Area>();
        var followers = new List<Follower>();
        var formulaCells = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var settings = new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit,
            XmlResolver = null, MaxCharactersInDocument = 2L * 1024 * 1024 * 1024 };
        string currentCell = null;
        int cellDepth = -1;
        bool rootSeen = false;
        using (var reader = XmlReader.Create(input, settings))
        {
            while (reader.Read())
            {
                if (reader.NodeType == XmlNodeType.EndElement && reader.LocalName == "c")
                    currentCell = null;
                if (reader.NodeType != XmlNodeType.Element) continue;
                Require(reader.NamespaceURI == Main, "foreign_worksheet_element");
                if (!rootSeen)
                {
                    Require(reader.LocalName == "worksheet", "invalid_worksheet_root");
                    rootSeen = true;
                }
                Require(!OpaqueElements.Contains(reader.LocalName), "opaque_worksheet_construct");
                if (reader.LocalName == "c")
                {
                    currentCell = reader.IsEmptyElement ? null : reader.GetAttribute("r");
                    cellDepth = reader.Depth;
                }
                if (reader.LocalName == "f")
                {
                    Require(result.CellFormulas++ < FormulaLimit, "formula_budget_exceeded");
                    Require(currentCell != null && reader.Depth == cellDepth + 1 && IsFiniteArea(currentCell) &&
                        currentCell.IndexOf(':') < 0 && formulaCells.Add(currentCell), "invalid_formula_cell");
                    var attributes = Attributes(reader);
                    string formula = ReadText(reader);
                    QualifyCellFormula(attributes, formula, currentCell, sheetNames, masters, followers, result);
                }
                else if (reader.LocalName == "formula" || reader.LocalName == "formula1" || reader.LocalName == "formula2")
                {
                    Require(reader.AttributeCount == 0, "unknown_auxiliary_formula_attribute");
                    Require(++result.AuxiliaryFormulas <= FormulaLimit, "formula_budget_exceeded");
                    Require(ClosedWorkbookFormula.HasOnlyClosedDependencies(ReadText(reader), sheetNames),
                        "unknown_auxiliary_formula_dependency");
                }
                else if (reader.LocalName == "cfvo" && reader.GetAttribute("type") == "formula")
                {
                    Require(++result.AuxiliaryFormulas <= FormulaLimit, "formula_budget_exceeded");
                    Require(ClosedWorkbookFormula.HasOnlyClosedDependencies(reader.GetAttribute("val"), sheetNames),
                        "unknown_cfvo_formula_dependency");
                }
            }
        }
        Require(rootSeen, "missing_worksheet_root");
        foreach (var follower in followers)
        {
            Area area;
            Require(masters.TryGetValue(follower.Id, out area) && area.Contains(follower.Cell),
                "unresolved_shared_formula_follower");
        }
        return result;
    }

    private static void QualifyCellFormula(Dictionary<string, string> attributes, string formula,
        string cell, ISet<string> sheets, Dictionary<int, Area> masters, List<Follower> followers, Evidence result)
    {
        string type;
        if (!attributes.TryGetValue("t", out type)) type = "normal";
        if (type == "shared")
        {
            int id;
            Require(attributes.ContainsKey("si") && int.TryParse(attributes["si"], out id) && id >= 0,
                "invalid_shared_formula_id");
            id = int.Parse(attributes["si"]);
            if (formula.Length == 0)
            {
                Require(attributes.Count == 2, "invalid_shared_formula_follower");
                followers.Add(new Follower { Id = id, Cell = cell });
                result.SharedFollowers++;
                return;
            }
            Require(attributes.Count == 3 && attributes.ContainsKey("ref") && !masters.ContainsKey(id),
                "invalid_shared_formula_master");
            var area = ReadArea(attributes["ref"]);
            Require(area != null && area.Contains(cell), "invalid_shared_formula_range");
            masters.Add(id, area);
            result.SharedMasters++;
        }
        else if (type == "array")
        {
            Require(attributes.Count == 2 && attributes.ContainsKey("ref"), "unknown_array_formula_attribute");
            var area = ReadArea(attributes["ref"]);
            Require(area != null && area.Contains(cell), "invalid_array_formula_range");
            result.ArrayMasters++;
        }
        else Require(type == "normal" && (attributes.Count == 0 ||
            attributes.Count == 1 && attributes.ContainsKey("t")), "unsupported_formula_kind");
        Require(ClosedWorkbookFormula.HasOnlyClosedDependencies(formula, sheets), "unknown_cell_formula_dependency");
    }

    private static Dictionary<string, string> Attributes(XmlReader reader)
    {
        var values = new Dictionary<string, string>(StringComparer.Ordinal);
        while (reader.MoveToNextAttribute())
        {
            Require(reader.NamespaceURI.Length == 0 &&
                (reader.LocalName == "t" || reader.LocalName == "si" || reader.LocalName == "ref"),
                "unknown_cell_formula_attribute");
            values.Add(reader.LocalName, reader.Value);
        }
        reader.MoveToElement();
        return values;
    }

    private static string ReadText(XmlReader reader)
    {
        // Leave the reader on the matching end tag, so adjacent formula1 and
        // formula2 elements are both inspected by the outer loop.
        if (reader.IsEmptyElement) return "";
        int depth = reader.Depth;
        var text = new StringBuilder();
        while (reader.Read())
        {
            if (reader.NodeType == XmlNodeType.EndElement && reader.Depth == depth) return text.ToString();
            Require(reader.NodeType == XmlNodeType.Text || reader.NodeType == XmlNodeType.CDATA ||
                reader.NodeType == XmlNodeType.Whitespace || reader.NodeType == XmlNodeType.SignificantWhitespace,
                "nontext_formula_content");
            Require(reader.Value.Length <= 65536 - text.Length, "formula_text_budget_exceeded");
            text.Append(reader.Value);
        }
        throw new InvalidDataException("truncated_formula");
    }

    private static Area ReadArea(string text)
    {
        if (string.IsNullOrEmpty(text)) return null;
        string[] ends = text.Split(':');
        if (ends.Length > 2) return null;
        int left, top, right, bottom;
        if (!ReadAddress(ends[0], out left, out top) ||
            !ReadAddress(ends[ends.Length - 1], out right, out bottom) || left > right || top > bottom) return null;
        return new Area { Left = left, Top = top, Right = right, Bottom = bottom };
    }

    private static bool ReadAddress(string text, out int column, out int row)
    {
        column = 0;
        row = 0;
        if (text == null) return false;
        var match = Address.Match(text);
        if (!match.Success) return false;
        foreach (char character in match.Groups["column"].Value)
            column = column * 26 + char.ToUpperInvariant(character) - 'A' + 1;
        return column <= 16384 && int.TryParse(match.Groups["row"].Value, out row) && row <= 1048576;
    }

    private static void Require(bool condition, string reason)
    {
        if (!condition) throw new InvalidDataException(reason);
    }
}
