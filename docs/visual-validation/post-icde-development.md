# Post-ICDE development

This branch contains development after the ICDE submission. It does not replace
the submitted branch or the published Atlas.

## Review order

1. **SheetShrink preservation rules.** Start with `excel-shrink-core/src/font_usage.rs`,
   `sheet/rows.rs`, `sheet/output.rs` and their regression tests. The CLI's
   `pipeline.rs` connects these rules to package preparation, resolves escaped
   worksheet names and preserves ambiguous calculation-chain references.
2. **Excel worker ownership.** `crates/excel-automation/src/recovery.rs` and
   `diagnostics.rs` handle recovery and diagnostics. The native host remains under
   `excel-shrink-cli/office-capture`; workbook preparation, resident-session exit
   and process ownership must be considered together.
3. **DeltaSieve scene qualification.**
   `excel-shrink-cli/src/regression/targeted_comparison` contains the source,
   metadata, geometry and object-dependency checks. Unknown dependencies retain
   conservative capture or an explicit incomplete result. A pixel finding and
   an explanation of its cause remain different kinds of evidence.
4. **Reports and UI.** `validation_report` and `office-capture/sheet-atlas` retain
   source identities, comparison states and review status. The worker interface
   is in `office-capture/control-room`. Independent comparisons of recovered
   captures do not manufacture missing native comparator flags.
5. **Operations and evidence.** `tools/visual-tests` and `tools/distributed` contain
   guards and queue helpers. The dated files in `docs/visual-validation/experiments`
   record the controls, failed attempts, limitations and input bindings.

## Current validation scope

New workbook work is limited to the union of inputs with at least 50% known
relative workbook reduction by SheetShrink or Check Performance. Priority uses
the maximum of the two known reductions, not their average. The selected cohort
contains 1,763 workbook identities.

The current Check Performance accounting distinguishes 1,757 closed raw workflows,
five completed comparisons of explicitly conditioned inputs and one independently
scoped current saved-scene comparison. No selected comparison scope remains open;
the six ordinary raw-workflow limitations remain recorded. Completion does not
mean regression freedom.
Unresolved findings retain **Visual review required**. Researcher-review labels
are assigned only after the actual researcher's review.

The independent Enron CE067 comparison contains 73 native paired views across
three worksheets. Eight pixel-difference contexts and four additional geometry-only
contexts require review. Its source, metadata, native button and outside-view
qualifications are specific to those saved scenes. Seventy-two hidden paint
changes remain unrendered source changes; the original conservative plan stop
does not receive raw-workflow completion credit.

The separate private Atlas085 snapshot contains the 1,763 selected workbook
identities and 3,664 retained report observations. Atlas084 remains unchanged.
Independent checks verified report projections, image hashes, local links,
module syntax and sampled HTTP
responses. Sampled browser checks also exercised finding markers, image pairs,
filters, paging and both renderers. A hidden-gallery resize regression found
during the earlier Atlas084 checks is fixed. The new CE067 marker opens its
actual original/transformed image pair. These checks do not assign researcher
reviews.

The snapshot is available for local inspection and has not been published. Its
roughly 3.08 GB logical export exceeds the existing single-site Pages budget.
Native datasets, runtime directories and the offline site are not part of this
source checkout. The paper repository retains the selected evidence packets and
the development manuscript builds.

## Verification boundaries

Rust library tests and static/UI tests can run without opening Excel. Native
workbook controls additionally require the supported Windows/Excel environment;
their dated receipts bind the tested runtime and exact input scenes. A library
or model test is not a new native workbook comparison or a researcher review.
