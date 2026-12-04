# Peanut matrices: aggregate conditional formatting reaches the worksheet tail

Status: passive saved-state snapshot and frozen production-selector diagnostics complete.
The native comparison is still running. No capture-policy change or equivalence
verdict has been made.

## Observed case

Data.gov workbook
`data-from-genotypic-characterization-of-the-u-s-peanut-core-collection-2ce4a__bbfd0ccf-91dc-401b-843c-d8f86d9dd5f4_e4991f9db33d.xlsx`,
current runtime97 lane1 case037582, selects 2,377 measured regions per partner.
The matrices `matrix - A order` and `matrix - B order` have content envelopes
reaching row 1,048,576 because conditional-formatting scopes extend there.
This is not evidence that a million rows contain changed data.

Six staged/saved/rebuilt archives were retained through same-volume hard links
before ordinary scratch cleanup. Each retained archive was hashed against its
source. No workbook was edited and no Excel instance was opened for this audit.
The evidence directory is
`V:/deltasieve-work/post-icde2027/peanut-matrix-capture-1770-20261204`.

## Saved-state differences

The two matrix worksheet XML parts, styles and shared strings are byte-equal
between the original and SheetShrink saved states, and again between their
rebuilt states. Across an individual original's rebuild, each matrix has one
serialized cell change at AR14403: the shared-formula range contracts from
`AR14403:AR14466` to `AR14403:AR14432`. The formula text and stored value are
unchanged. This is a concrete serialization observation, not a general proof
that shared-formula range changes are harmless.

Other worksheets do differ between the rebuilt partners. Worksheet equality
alone does not close possible cross-sheet or runtime dependencies.

## Actual selection cause

The frozen runtime97 `regression inspect-candidates` diagnostic was run under
the existing bounded file-only job wrapper for original-saved versus original-
rebuilt, and for both rebuilt partners. Both closed jobs exited zero.
Both select **1,437,613 logical CF candidates**, before measured region merging.
Their decision histograms are identical:

- Three aggregate-rule captures: formula inputs remain uncertain.
- Two finite captures: worksheet default namespace is unsupported.
- Nine rules excluded because their whole-area XML inputs are unchanged.
- Fifteen partial reference-dependent selections.

In both matrices the color-scale rule `AS3:AS1048576 AS1` has 28,860 formula
input observations across both snapshots and no changed inputs in its own
application area. The existing aggregate-rule policy captures that whole
application area whenever formula inputs remain uncertain. A smaller aggregate
rule in the first matrix is also selected. Thus the shared-formula range edit
is **not required to trigger this large plan**: the same broad selection occurs
between the byte-equal rebuilt matrix parts.

The diagnostic receipts and full decision examples are in
`V:/deltasieve-work/post-icde2027/peanut-matrix-selection-1771-20261204`.
The 1,437,613 logical candidates are not the number of image exports; the live
measured plan merges them into 2,377 regions per side.

## Candidate optimization and required evidence

Investigate a bounded display extent for recognized color-scale rules over
empty tails. The aggregate value dependency must retain every potentially
relevant input, while the display footprint might exclude provably empty
cells. These are separate questions. Do not waive uncertainty merely because
cached formula values or the partner worksheet XML match.

Before production admission, native fixtures must cover absent cells, explicit
empty cells, empty-string formula results, numeric zero, text, errors, changed
aggregate extrema, changed formula inputs, and overlapping higher-priority
rules. Unknown rule settings, namespaces, dependencies and geometry must retain
their conservative behavior. Repeat the actual affected pair with the qualified
policy and retain the prior attempt and timings. No such rule is admitted by
this investigation.
