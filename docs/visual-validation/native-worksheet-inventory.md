# Native worksheet inventory in comparison reports

Status: source tests and four native qualification controls passed on 2 December
2026. Runtime v74 is admitted for local production. Existing active runtimes
remain frozen; successors adopt it at normal worker boundaries.

`native_worksheet_inventories` records observations from the already-open
Office.js sessions, separately from the input XML `workbook_inventory` and pixel
comparisons. Each entry identifies its lane, confirmed Excel PID, observation
stage (`after_open_before_save`), workbook name and native worksheet roster.

The roster contains worksheet names, positions and visibility. For very-hidden
worksheets it also records:

- `getUsedRangeOrNullObject(false)`, including formatting rather than values only;
- whether that result is null and, otherwise, its address;
- native shape and chart counts.

The [Office.js worksheet API](https://learn.microsoft.com/en-us/javascript/api/excel/excel.worksheet)
defines the null result for a worksheet with no used cells. A null used range
alone does not exclude drawing objects. The two object counts remain separate
observations, including nonzero counts.

The reader does not activate worksheets, change their visibility, recalculate,
save or render images. Ordinary visible and hidden sheets have no emptiness or
object-count observation in this field. The roster is the native **Worksheets**
collection, not a census of Excel's broader **Sheets** collection, which can
contain chart sheets and other sheet types.

The Rust boundary requires a complete response, matching item count, unique
names and positions, recognized visibility, explicit formatting-inclusive
emptiness responses and valid object counts. Missing or contradictory responses
are errors, never implicit evidence of emptiness.

This field grants no capture exclusion and no visual verdict. Resolving a source
declaration without a relationship requires a separate qualification that binds
the raw input hashes, both native observations, the exact declaration names and
the relevant native properties. Older reports without these observations retain
their existing evidence or require an independent control; they cannot acquire
new native facts retroactively. A native property observation does not replace
a missing paired comparison or a required researcher review.

Qualification controls include a real previously inspected unbound-declaration
pair, an unchanged-payload fixture with empty, formatted, occupied and drawn
very-hidden worksheets, a painted-blank pixel negative, and a repetition of an
earlier infrastructure-limited text-overflow control. The native roster distinguished format-only occupancy and a drawing on an
otherwise empty sheet. Names, order and visibility agreed with independent COM
observations on the real pair. The painted-blank negative retained its pixel
finding; the repeated text-overflow control completed without a difference.
All four native and retention jobs closed with zero active processes, and all
retained bundle hashes were verified. These controls qualify the metadata
feature, not automatic declaration-coverage reconciliation.
