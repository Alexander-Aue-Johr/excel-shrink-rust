using System;
using System.Collections.Generic;
using System.Text;
using System.Text.RegularExpressions;

/// <summary>
/// Recognize a deliberately small family of formula dependencies. This is not
/// an Excel grammar parser or a visual-equivalence verdict. Callers must also
/// reject custom names, macros, external links and unresolved shared formulas.
/// </summary>
public static class ClosedWorkbookFormula
{
    private static readonly HashSet<string> PureFunctions = new HashSet<string>(
        new[] { "AVERAGE", "AVERAGEIF", "COUNT", "COUNTA", "COUNTIF", "COUNTIFS",
                "FREQUENCY", "IF", "MATCH", "STDEVA", "SUM" },
        StringComparer.OrdinalIgnoreCase);

    private static readonly Regex Number = new Regex(
        @"\G(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?",
        RegexOptions.CultureInvariant);

    private static readonly Regex Identifier = new Regex(
        @"\G[A-Za-z_$][A-Za-z0-9_.$]*", RegexOptions.CultureInvariant);

    private static readonly Regex Cell = new Regex(
        @"\A\$?(?<column>[A-Za-z]{1,3})\$?(?<row>[1-9][0-9]{0,6})\z",
        RegexOptions.CultureInvariant);

    public static bool HasOnlyClosedDependencies(string formula, ISet<string> sheetNames)
    {
        if (string.IsNullOrWhiteSpace(formula) || formula.Length > 65536 || sheetNames == null)
            return false;
        // Unknown encodings and identifiers fail closed. Strings are literal
        // arguments to the functions above, none of which evaluate formula text.
        foreach (char character in formula)
            if (character > 127) return false;

        var brackets = new Stack<char>();
        int position = 0;
        bool needsCellAfterSheet = false;
        while (position < formula.Length)
        {
            char current = formula[position];
            if (char.IsWhiteSpace(current)) { position++; continue; }
            if (needsCellAfterSheet)
            {
                var reference = Identifier.Match(formula, position);
                if (!reference.Success || !IsCell(reference.Value)) return false;
                position += reference.Length;
                needsCellAfterSheet = false;
                continue;
            }
            if (current == '"')
            {
                string ignored;
                if (!ReadQuoted(formula, ref position, '"', out ignored)) return false;
                continue;
            }
            if (current == '\'')
            {
                string sheet;
                if (!ReadQuoted(formula, ref position, '\'', out sheet) ||
                    position >= formula.Length || formula[position] != '!' ||
                    !sheetNames.Contains(sheet)) return false;
                position++;
                needsCellAfterSheet = true;
                continue;
            }
            if (current == '(' || current == '{')
            {
                brackets.Push(current);
                position++;
                continue;
            }
            if (current == ')' || current == '}')
            {
                if (brackets.Count == 0 || brackets.Pop() != (current == ')' ? '(' : '{'))
                    return false;
                position++;
                continue;
            }
            var number = Number.Match(formula, position);
            if (number.Success)
            {
                position += number.Length;
                continue;
            }
            var identifier = Identifier.Match(formula, position);
            if (identifier.Success)
            {
                string name = identifier.Value;
                position += identifier.Length;
                int next = position;
                while (next < formula.Length && char.IsWhiteSpace(formula[next])) next++;
                if (next < formula.Length && formula[next] == '!')
                {
                    if (!sheetNames.Contains(name)) return false;
                    position = next + 1;
                    needsCellAfterSheet = true;
                }
                else if (next < formula.Length && formula[next] == '(')
                {
                    if (!PureFunctions.Contains(name)) return false;
                }
                else if (!IsCell(name) &&
                         !name.Equals("TRUE", StringComparison.OrdinalIgnoreCase) &&
                         !name.Equals("FALSE", StringComparison.OrdinalIgnoreCase))
                    return false;
                continue;
            }
            if ("+-*/^&%=<>:,;".IndexOf(current) >= 0)
            {
                position++;
                continue;
            }
            return false;
        }
        return !needsCellAfterSheet && brackets.Count == 0;
    }

    private static bool IsCell(string reference)
    {
        var match = Cell.Match(reference);
        if (!match.Success) return false;
        int column = 0;
        foreach (char character in match.Groups["column"].Value)
            column = column * 26 + char.ToUpperInvariant(character) - 'A' + 1;
        int row;
        return column <= 16384 && int.TryParse(match.Groups["row"].Value, out row) && row <= 1048576;
    }

    private static bool ReadQuoted(string formula, ref int position, char quote, out string value)
    {
        var content = new StringBuilder();
        position++;
        while (position < formula.Length)
        {
            char current = formula[position++];
            if (current != quote) { content.Append(current); continue; }
            if (position < formula.Length && formula[position] == quote)
            {
                content.Append(quote);
                position++;
                continue;
            }
            value = content.ToString();
            return true;
        }
        value = null;
        return false;
    }
}
