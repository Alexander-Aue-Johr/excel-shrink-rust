# Cell-free trailing row with thick-border metadata

Local investigation; no new omission rule or publication.

Enron `e11610ba4cfa958ae0057df79fa4ba30cc39c78fcfdbac6ed4cb77a6c5f4c134.xlsx`, current native case 18568, completed in 178.21 seconds including evidence retention. Both owned jobs exited zero with no active descendants. The full pipeline compared 399 paired regions; 384 belong to `PGL_6_Day_Report`. Capture selection and transport took 153.124 seconds. This was an observed completed run, not an extrapolation from an aborted run.

In sheet9.xml the original rebuilt file retains cell-free row 65 with `ht="15.75" thickTop="1"`. The rebuilt SheetShrink file has no row 65 header. Native height measurement confirms 15.75 versus 15.0 points. All 16,384 columns inherit the same solid white background style; there are no conditional-format rules or worksheet drawings on this sheet. The conservative height candidate therefore traverses the full width in 384 image regions. All 384 comparisons reported equal pixels and equal capture geometry. The actual row-height difference remains reported independently.

This case is a possible acceleration target, not proof that `thickTop` or blank rows may generally be ignored. The current qualified solid-background-tail exclusion deliberately rejects unfamiliar row metadata. A broader rule must establish the finite content/dependency frontier, inherited-border and fill behavior, absence of downstream objects/content affected by displacement, visibility semantics including zeroHeight, and the meaning of the thick-border row hint. It needs native positive and visible negative fixtures before admission. Do not remove the capture merely because this completed case happened to have identical images.

One separate pixel finding occurs on `NSG_Midcon_Form`: the displayed Time field changes seconds 28 to 29. Complete saved-state formula diagnostics trace its two changed value cells D22 and G22 to unchanged `NOW()` formulas. LLM inspection of the full native image and exact difference crop supports a volatile-time explanation. The category remains `formula_suspected`, with `Visual review required`; no researcher review or exclusive-cause proof is claimed.

Evidence: `case18568-trailing-thick-row-capture-audit-335-20261203.json`, `case18568-pixel-preview-336-20261203.json`, and `case18568-review-evidence-337-20261203.json` in the local validation evidence directory. The first binds original/candidate hashes, the terminal receipt and retained report, all capture counts, measured row-height findings and timings. Raw findings remain intact.

## Independent native controls completed

Six independent pairs were compared after the current 200-attempt lane ended and every owned job was confirmed closed. The plain empty-tail control had no difference. Both thickTop and thickBot controls changed native geometry, contrary to the initial no-difference hypotheses: the thickTop reference image measured 841 by 189 pixels versus 841 by 188 pixels. These hypotheses remain in the raw results; they were not rewritten to match the observations.

The downstream-content and painted-border counterexamples both reported differences. Inspection of the actual unscaled images confirms vertical movement of the downstream text and disappearance of the red row border, respectively. The zeroHeight visible-row exception also reported a difference and remains a guard, not an accepted omission. Every native control exited zero with zero active descendants; source hashes were rechecked.

This refutes blanket omission of empty rows with thick-border hints. A future selection-only proof could potentially omit a uniform trailing background only after proving that no text, paint transition, visible exception or object depends on its displacement. The existing conservative rule is unchanged. The actual corpus findings, measured heights and complete control outcomes remain retained.

Evidence: `trailing-thick-row-reference-proof-344-20261203.json`, `trailing-row-fixture-package-audit-355-20261203.json`, and `trailing-row-negative-controls-inspection-359-20261203.json`. The native fixture result is not corpus coverage or researcher review.

## Additional conservative gates isolated

The row-height difference is the candidate trigger, but is not by itself the complete explanation of the full-width envelope. A read-only native80 `inspect-candidates` run on the frozen raw pair reports an unbounded visual extent and unsupported worksheet markup/extension blockers on PGL_6_Day_Report. The native object qualification for that sheet also fails its closed-family checks.

The worksheet relationship file contains only two printerSettings references, one active page setup and one stored alternate-view page setup. The alternate view includes fitToPage, nonempty headerFooter/oddFooter text, and a scoped 2023 icon extension. The current stored-view allowlist lacks fitToPage and accepts only empty headerFooter; its text check rejects nonwhitespace footer text. Thus changing only the thick-row classifier would leave additional independent blockers.

A possible next qualification must address printer-only relationships and inactive stored print metadata under a known normal active worksheet view, while retaining active-view, object, downstream-content, border and visibility counterexamples. Neither printer metadata nor footer text has been generally declared irrelevant. Raw metadata and measured height differences remain retained. Evidence: `pgl-selector-fallback-gates-398-20261203.json` and the bounded offline selector log397.

## Further completed case: patterned column background

Enron `5892e6b30447cd27777b05311912d41fa253024f0ddcf3821ab509ed54423869.xlsx`,
runtime94 lane2 batch0035 case011736, completed in 186.23 seconds. Its 384
captured regions per rebuilt partner retain per-comparison pixel and geometry
flags. The empty top-level findings list must not be interpreted as image
equality. A direct common-pixel audit is recorded separately. The independent
native height observation reports
`Sheet1!10`: 27.0 points in the original versus 26.25 in the transformed file.
The original has a cell-free row 10 with `ht="27" thickTop="1"`; the current
producer removes that header. The source worksheet contains data only through
row 9 and records dimension `A1:F10`.

This case must not be conflated with the solid-white-background case above.
Columns 8 through 16384 inherit style 1, whose fill is `patternType="gray125"`
with background color `indexed="18"`; its border is empty and the active view
hides gridlines. The recorded planning envelope spans the full logical grid,
and the two requested candidates expand to 384 selected regions. A pattern can
make phase and displacement relevant; neither dimensional differences nor an
empty top-level findings list suffice to classify the images. No producer fix, capture exclusion or
researcher-review label was introduced. The terminal receipt, retained report,
native height result and original/candidate packages remain authoritative.

The completed direct RGBA audit (`patterned-tail-pixel-audit-1438-20261204.json`)
finds zero changed pixels in the shared rectangle of every pair. There are only
three distinct immutable image pairs across the 384 regions. Measuring those
three pairs once and checking their image identities covers all 384 associations;
381 repeated decodes are avoided. Image hashes were checked again at completion.
The earlier audit was stopped after 144.08 seconds of redundant decoding, with
its owned job confirmed closed; the revised audit completed in about two seconds.
Neither run changes raw pixel or geometry flags. Shared-rectangle equality does
not classify the extra nonoverlapping image area, so it remains insufficient for
a capture omission or a researcher-review label.

## Object-diagnostic clarification

Subsequent control-flow inspection narrows the interpretation of evidence398: read_bounded_snapshot enters object qualification only after ordinary XML analysis already produced full-grid bounds. A failed line/icon/note family appends a diagnostic and continues without changing that snapshot. Printer-only relationships therefore have not been established as an independent cause of the broad extent. The unsupported stored print view remains the concrete parser gate being addressed. No printer relationship exception has been added. Candidate83 must first be tested offline on the actual pair to determine whether the stored-view change alone restores finite bounds. Evidence404 records this correction; the raw metadata observations in398 remain unchanged.
