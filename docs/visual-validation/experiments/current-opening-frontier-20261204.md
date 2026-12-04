# Current opening frontier and unchanged-input retries

Local investigation, 2026-12-04. No input normalization, accepted repair dialog,
unsupportedness decision or researcher review.

## Complete current exception census

The R27 matrix has 295 currently open native opening/processing cases. A
checksum-verified census of both inputs finds:

- 207 pairs with identical workbook.xml bytes;
- 119 originals and 119 outputs with duplicate sheet IDs;
- 136 originals and 119 outputs with grouped plain/reserved built-in names;
- 288 cases with an exact pair already present in the unified attempt ledger.

The counts overlap. They are descriptive source facts, not a proof that every
observed metadata feature caused the native failure. The seven cases outside
that ledger have eight authenticated older failure artifacts in their matrix
histories; none is missing. Native paired receipts and COM error files retain
their different scopes. Evidence is 1890 and 1892 in the local validation folder.

Microsoft's [SpreadsheetML structure documentation](https://learn.microsoft.com/en-us/office/open-xml/spreadsheet/structure-of-a-spreadsheetml-document)
and [Sheet element reference](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.spreadsheet.sheet)
require sheet IDs to be unique within a workbook. Duplicate IDs therefore
establish a source-conformance problem, but do not alone prove Excel's exact
repair behavior or justify declaring a workbook visually validated.

## Seven untouched current-input retries

The admitted106 binary repeated these seven exact current pairs in a private
queue, preserving their diagnostic receipt labels and explicit inventory
mapping. No metadata was repaired, no name changed and no dialog accepted.
The other corpus lane continued; the interrupted lane resumed its 5,988
unstarted assignments after all seven jobs closed.

| Workbook prefix | Current result |
| --- | --- |
| `0380f887` | Original opening requires repair |
| `1f092cf4` | Completed paired comparison without differences, 22.1 s including retention |
| `87987fed` | Original opening requires repair |
| `8ddd1c65` | Completed paired comparison without differences, 24.1 s including retention |
| `cbd501f8` | Original opening requires repair |
| `d2bdcac7` | Original opening requires repair |
| `de243e92` | Recalculate command did not reply within 180 s |

Both successful pairs previously had an open_batch 180-second timeout. The old
command limit is not a completed baseline runtime, and the new end-to-end times
are not an isolated speed benchmark or proof of the earlier timeout's cause.
The five currently failing pairs have byte-identical original/output inputs;
this rules out a SheetShrink-specific package change, but does not supply the
missing native verification.

For `de243e92`, the earlier COM control returned from full rebuild but remained
Pending for 30 s. The current Office.js command timed out after 180 s. Its original
contains eight worksheet formulas: one TODAY expression and seven DATE-based
derivatives using YEAR, MONTH and DAY. All eight carry `ca="1"`. The metadata
scan finds no external-link, connection, query-table, macro-sheet or pivot parts.
These facts do not establish the pending calculation's cause.

The [CellFormula reference](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.spreadsheet.cellformula?view=openxml-2.9.1)
describes `ca` as a request to recalculate the cell at the next calculation and
notes its use for volatile formulas. It is not by itself evidence that an
otherwise ordinary date formula is invalid or that Pending may be accepted as
successful recalculation. A controlled fixture is still needed before changing
any calculation-completion rule.

## Qualification and history preservation

Qualification 1897 authenticates all seven current input pairs, the five closed
failed jobs and the two complete native/retention bundles. Method recognition
accepts the two paired workflows; private labels remain unchanged.

The R27-to-R28 reconciliation 1901 audits all 40,600 rows, preserves the 472 prior
unified attempts, appends the five new attempts and retains each previous row
inside its update history. The two successes move to current native workflow
coverage. Failed input-identity controls retain their open status and new
failure evidence. No prior failure or raw finding was deleted.

The first reconciliation draft 1899 referenced its own not-yet-created output
ledger as its input after a template replacement error. It failed before
writing outputs; its log and closed job receipt remain in 1900. Corrected 1901
uses the immutable 1871 ledger and completed under owned file job 1902.
