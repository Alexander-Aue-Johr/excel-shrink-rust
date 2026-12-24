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
five completed comparisons of explicitly conditioned inputs and one comparison
whose scope is still unqualified. Completion does not mean regression freedom.
Unresolved findings retain **Visual review required**. Researcher-review labels
are assigned only after the actual researcher's review.

The new private Atlas snapshot has its source reports and images staged locally.
Its final derivation and independent link/asset audit are still pending. Native
datasets, runtime directories and the offline site are not part of this source
checkout. The paper repository retains the selected evidence packets and the
local manuscript builds.

## Verification boundaries

Rust library tests and static/UI tests can run without opening Excel. Native
workbook controls additionally require the supported Windows/Excel environment;
their dated receipts bind the tested runtime and exact input scenes. A library
or model test is not a new native workbook comparison or a researcher review.
