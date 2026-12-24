# Original-side reserved-name opening conflicts

Local diagnosis, not an accepted source normalization or visual result.

Eleven current Destatis originals stop at Excel's Name Conflict dialog. The validator declines the prompt and confirms the owned Excel/resident exits. A read-only census finds no exact or case-insensitive duplicate defined names within the same local/global scope and no out-of-range localSheetId. Those checks do not resolve Excel's special interpretation of built-in names.

Across all eleven pairs, the only removed defined-name records in the SheetShrink candidate are legacy aliases such as Print_Area or Print_Titles, and in one case _FilterDatabase. The existing producer rule in excel-shrink-core/src/workbook.rs removes an unprefixed alias only where the corresponding _xlnm name exists in the same scope. Text/reference equality is not a condition of that rule; do not describe these records as necessarily identical definitions. In produktionsdaten-monat-5421201231025.xlsx, the legacy print area for Erläuterung ends at G49 while the built-in area ends at G39; two legacy print-title definitions use rows1:6 while their built-in counterparts use1:7.

This correlation motivates a four-way native import diagnostic for that workbook: unmodified input, removal of only the one shadowed Print_Area, removal of only the two shadowed Print_Titles, and removal of all three shadowed aliases. Other legacy names without same-scope built-in counterparts remain intact. Byte-span deletion preserves the rest of workbook.xml; all other ZIP payloads are byte-identical to the source. The raw original remains unchanged. All four copies pass read-only OpenXML SDK3.5.1 Office2019 validation with zero schema/open errors.

The diagnostic is scheduled after the current production package closes and the previous owned worker exits. It uses the already safety-tested bounded single-worker import/rebuild helper. The completed native outcomes are recorded below. No alias repair has been inserted into the comparison pipeline, no dialog has been accepted, and no source is declared unsupported or visually verified from this static census. Even if removing aliases enables import, that alone would not prove semantic equivalence of the original and a normalized input.

Evidence: name-conflict-static-scope-census-461-20261203.json; reserved-alias-static-and-fixture-audit-462-20261203.json; reserved-alias-import-inputs-463-20261203.json; reserved-alias-native-safe-boundary-schedule-465-20261203.json; reserved-alias-schema-proof-466-20261203.json; reserved-alias-native-schema-gate-467-20261203.json. These are local validation evidence files. The native jobs have now closed as described below.

## Completed factorial native import

All four import attempts completed under the owned bounded helper, which exited with no remaining owned processes. The unmodified original failed with name_conflict. Removing only its one shadowed Print_Area also failed, as did removing only the two shadowed Print_Titles. Removing all three shadowed aliases allowed import and full rebuild. No prompt was accepted. This supports the combined alias family as the opening blocker in this concrete workbook, rather than a WebView startup failure. It does not prove that the legacy and built-in print ranges are interchangeable, nor does it validate a normalized original against its untouched source. No comparison-preparation normalization or unsupported-input classification was admitted. The ten other original-side name-conflict cases still require their own native qualification or diagnosis.

Closed evidence: reserved-alias-native-import-proof-464-20261203.json. Every source/fixture hash and the SDK gate remained bound through the diagnostic.

## Subsequent producer correction and single-alias causal control

The description above records the earlier producer rule. Local commit
`b20f17524b167c6d768b1c89388d0ad299359d8a` subsequently made redundancy depend
on matching scope, expression bytes and all other name attributes. Different
print ranges or metadata are now preserved. Attribute order and quote choice
do not determine equivalence; formula expressions are not normalized.

A separate actual source, `lange-reihen-betriebserhebung-bau-ausbaugewerbe-xlsx-5442001.xlsx`,
contains 42 defined names across 21 sheets. Its local-sheet-zero `Print_Area`
and `_xlnm.Print_Area` both contain `Titelseite!$A$1:$H$60` and have no other
differing attributes. Five bounded native controls closed with no remaining
owned processes. The unchanged payload copy and a copy deleting only the
unrelated `Text20` name failed with `name_conflict`. Removing only the identical
`Print_Area` alias permitted opening, full rebuild and saving. Removing all
names also permitted opening, as did the independent healthy source control.
Only the single-alias intervention isolates the narrow causal change; deleting
all names is not a proposed repair.

All fixture edits are confined to `xl/workbook.xml`; other ZIP member payloads
match the source. Corpus inputs were not modified. The first fixture builder
incorrectly reused mutable Python `ZipInfo` objects across archives and failed
while rereading its source handle. Fresh source checksums and CRC checks passed;
the corrected builder copies metadata and preloads source payloads. The failed
partial fixture remains retained rather than being reported as source damage.

A subsequent read-only, case-insensitive lexical census found `Print_Area`
only in workbook name definitions and `docProps/app.xml` descriptive metadata.
This is not a complete formula-reference proof: escaped spellings, constructed
references and external consumers require separate treatment. Neither successful
opening nor the lexical census admits a general source normalization, validates
the original-versus-SheetShrink pixels, or clears the historical opening failure.
No comparison-preparation alias removal has been deployed.

Evidence in the local validation directory: `destatis-name-conflict-factor-preparation-1364-20261203.json`,
`destatis-identical-print-area-alias-causal-proof-1367-20261203.json`, and
`destatis-print-area-reference-census-1368-20261203.json`.
