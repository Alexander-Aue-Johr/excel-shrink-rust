# Blank number-format cells: capture optimization candidate

Case17876, `2001 W Cotton Lys 5-Min`, has a live selection snapshot with1679943 requested candidates and a finite105121-row by35-column envelope. The measured capture plan contained734 total regions. This is a large finite content-area workload, not evidence of full-grid fallback.

Five source rows were sampled at1,2,100,1000,10000. At rows100,1000,10000, the original has31 stored cells and candidate15, with no changed retained-cell records. Removed cells in P:AE use style2. The original/candidate stylesheet payloads are byte-identical. Style2 differs from default0 only by numFmtId165 and applyNumberFormat1; both resolve to Arial10, no fill and no visible border. Row metadata differs only in the sampled spans hint. These are sample observations, not proof covering all1.68million candidates or rebuilt states.

A potential worksheet-only optimization could distinguish number-format-only blank deletion from painted or font-changing formatting. It must not remove XML audit evidence or weaken chart dependency checking: a number format on an empty source cell can still be consumed by a chart. No production rule is implemented or admitted.

Before implementation, native fixture coverage should include long text overflowing into the formatted blank, decimal/date/percent/text/custom formats, row/column inheritance, changed fonts/fills/borders, explicit zero versus absent, formula-empty-string versus absent, conditional formatting, CELL-format dependencies and a chart linked to the blank cell number format. Reject unknown markup and preserve all indirect changed-value and chart candidates. Any eligibility proof must use actual effective inherited formats and native geometry where necessary; matching sampled style IDs is insufficient.

Evidence: local logs `case17876-source-sample-audit-264-20261202.json` and `case17876-removed-style-audit-264-20261202.json`. Corpus inputs and the running selection were not changed.

## Complete source-cell census

The complete streamed coordinate merge of this worksheet found1,790,385 removed cells, all plain numeric/untyped blanks without child elements. Of those,1,790,379 use number-format-only style2 (custom0.000), while6 use style6, which also includes horizontal centering and must not be included by a number-format-only rule. All removed source cells belong to rows with no explicit custom row format. The1,583,733 retained direct parsed cell records match; this comparison does not recursively prove arbitrary nested child content. The scan covers source artifacts, not every rebuilt state or renderer effect.

Column headers are identical across the pair. Explicit inherited numeric styles occur in columns5,7,11,13; other columns use the default style except explicit width records. Eligibility must compare against effective inheritance at each cell, not assume all columns are style0.

Implementation boundary: retain ordinary cell digests, raw XML changes, formula-input decisions and chart/style identities. If native controls qualify an omission, give selection a separate explicit blank-visual eligibility fact/count rather than stripping number formats from general format identity. Unknown namespaces, row/column inheritance, nonempty/value/formula cells and non-number-format differences keep their conservative behavior. Scratch-record/cache/capture-policy compatibility must be addressed with any admitted change.

Additional evidence: `case17876-removed-blank-census-268-20261202.json`, `case17876-inherited-format-header-audit-268-20261202.json`. The owned census job closed normally; this is not a new native comparison or a waiver of recorded captures.
