# Explicit rows on a hidden-by-default worksheet

## Preservation rule

`sheetFormatPr zeroHeight="1"` (also `true`) makes unstored rows hidden by default. An explicit row without `hidden="1"`/`true` is a visible exception, even when it contains no cells. Removing its row header can therefore change rendered geometry and inherited background fills.

The producer preserves stored row headers through the last explicit visible exception. It continues cleaning cell payloads. An explicitly hidden tail does not extend this boundary. Ordinary worksheets with an absent or false `zeroHeight` retain their existing tail cleanup. Unknown visibility metadata or row references conservatively preserve stored layout through the sheet limit; no rows are synthesized.

Implementation: `excel-shrink-core/src/sheet/row_visibility.rs`, consumed by both tail-boundary decisions in `sheet/output.rs`. The complete header is inspected after streaming preprocessing, independently of read-chunk boundaries and parallel row cleanup.

Primary reference: [Microsoft Open XML SDK: SheetFormatProperties.ZeroHeight](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.spreadsheet.sheetformatproperties.zeroheight), corresponding to ISO/IEC 29500-1, section 18.3.1.81.

## Observed case and current evidence

Data.gov case 9014, worksheet `IN_Rice`, package part `xl/worksheets/sheet13.xml`, has `zeroHeight="1"`. The prior producer removed exactly this empty final row header:

```xml
<row r="176" spans="11:12" x14ac:dyDescent="0.25"/>
```

The retained native comparison measured capture `A129:T176` at 756 points high for the rebuilt original and 740.25 points for the rebuilt producer output. The unequal exterior includes an inherited grey fill; this is not eligible for the validator's white-margin exclusion. No cell-value difference was reported for that region.

The matched v65 baseline reproduced one finding in `A129:T176`. A control that restores only this original row header completed with zero findings; its selected `IN_Rice` region became `A129:P176`, with equal 756-point geometry. The actual corrected v66 producer output also completed with zero findings and equal target geometry. All retained artifacts and the 26 negative, 26 restoration and 21 corrected-output pixel observations were independently checked. The selected rectangles differ once the XML layout delta disappears; these are recorded-region results, not exhaustive whole-grid captures. No researcher review was assigned.

Evidence and launch receipts live under `J:/deltasieve-work/post-icde2027/paper-aligned`, with retained comparisons under the corresponding `G:/deltasieve-work/post-icde2027` case directories. No researcher review has been assigned.

## Tests completed

All 326 enabled core tests passed (one existing ignored test), including the new streamed visibility fixture across read sizes 1, 7 and 4096 bytes, splitting modes and sequential/parallel row processing. The 41 pipeline regression tests also passed. The first core-test wrapper failed while recording a compiler-helper cleanup; its test output is retained, and the corrected wrapper was rerun successfully with a closed owned job. Build-helper cleanup is separate from native Excel cleanup.

The corrected producer has passed the isolated actual-output and native controls. Its two established chart-format/row-font preservation controls retain all prior ZIP part payloads, and all three new outputs have identical cell contents to the preceding producer. A complete separate corpus reclean has started; output payload audits, evidence reuse and required native repetitions remain pending. Existing frozen producer files and active runtimes have not been replaced.
