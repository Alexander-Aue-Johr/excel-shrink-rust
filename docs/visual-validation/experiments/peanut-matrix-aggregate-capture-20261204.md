# Peanut matrices: aggregate conditional formatting reaches the worksheet tail

Status: saved-state audit, frozen selector diagnostics, the actual native
comparison and four native fixture controls are complete. No capture-policy
change or general blank-tail exemption has been admitted.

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

## Completed actual comparison and native controls

The actual comparison finished after **1,865.1 seconds**, including retention.
It retained 2,377 worksheet captures per partner and reported no differences.
Native and retention jobs exited zero with no active descendants. The current
producer qualification snapshot1779 independently admits this exact receipt;
its input/report bindings remain separate from the following private fixtures.
This is the observed baseline time, not an extrapolation or an optimized run.

Four private runtime97 comparisons then ran at the verified closed lane1
boundary, while lane2 continued. Lane1 subsequently resumed its 6,259 unstarted
assignments. The four-profile limit was retained. None of these fixtures is a
SheetShrink output or contributes corpus coverage.

The fixture matrix includes absent cells, explicitly typed empty text, empty
formula results, numeric zero, text, an intentional NA() error, Boolean and
numeric formulas, and a changing aggregate maximum. Each full color-scale
scope is B5:B200. The first three partners narrow only that scale to B5:B16.

- An otherwise empty tail: **zero changed RGBA pixels**.
- An explicitly blue-filled, large-font empty B80: **zero changed pixels**.
  Its ordinary background remains visible after narrowing the scale.
- A higher-priority ISBLANK rule over B5:B200: **zero changed pixels**.
  The tail remains visibly pink; another rule's display scope cannot be dropped
  when narrowing only the color scale.
- A changed numeric maximum, 20 to 100, with the full scale retained:
  **4,525 changed pixels**, bounding box [224,108,345,285]. The changed value
  and colors remain visible; no changed pixels occur below the top 450 image
  scanlines.

All eight native images measure 369 by 3,601 pixels. Three pairs are exactly
equal after independent RGBA decoding, and the changed-maximum pair differs.
All four native and retention jobs closed successfully. Full source hashes,
bundle verification and raw findings are bound by
`color-scale-native-controls-qualification-1783-20261204.json`; independent
pixel evidence and the inspected contact sheet are under
`V:/deltasieve-work/post-icde2027/color-scale-control-pixels-1785-20261204`.

The initial authoring preview colored empty text differently from native Excel.
Only the native captures support the observations above. The initial fixture
draft also serialized its purported absent B10 as a styled empty cell; that
draft was set aside, and the corrected eight-file set was structurally checked
to contain no B10 cell before native execution. Its deliberate NA() formula is
a test input, not a fixture processing failure.

These results support investigating a separate display footprint for a closed
color-scale rule. They do not establish every color-scale setting, spill
behavior, namespace, threshold type or interaction. A production rule still
needs explicit rejection controls and a repeat of the actual workbook before
any end-to-end speedup can be claimed.

## Qualified candidate repeats (policy70, not general production admission)

The initial isolated runtime105 and the stricter runtime106 each repeated the
exact original/current-SheetShrink input pair. Their per-partner region count
fell from 2,377 to 73. Including retention, the observed times were 242.70 s
and 236.75 s respectively, versus the completed 1,865.106 s baseline. Another
corpus lane continued concurrently, so these are case observations rather than
an isolated throughput benchmark. Independent RGBA decoding verified all 73
retained pairs from each repeat as exact matches. Omitted tails were not
captured again; their exclusion rests on the constrained planning rule, not
on a claim of measured pixel equality outside the retained regions.

The policy keeps the full aggregate-input dependency scope while clipping only
the display contribution of an unchanged, supported color-scale-only block.
Its display rectangle includes serialized values and formulas from both states,
plus one cell of margin. Merges, array/data-table or unfamiliar formula metadata,
rich cell metadata, unknown namespaces/attributes and external-data package
parts retain conservative capture scopes. Other rules and ordinary layout
changes retain independent obligations. Stream interning must not erase a
merge or package-level guard when cell fingerprints match.

Runtime106 passed 41 conditional-formatting, 15 cell-stream and 20 XML tests;
16 existing ignored tests were not run. Its native equal-input control remained
equal and its changed-maximum control still reported a visible difference.
All three native and retention jobs closed with zero active descendants.
The binary SHA-256 is
`b7cf80b15cda9c2393fcc3b0610b9129cc582199e65733c115caa91e321a37bf`.
The source/runtime binding is `color-scale-extent-build-proof-1804-20261204.json`;
native qualification is `color-scale-candidate-native-qualification-1821-20261204.json`;
independent pixel evidence is under
`V:/deltasieve-work/post-icde2027/color-scale-candidate-pixels-1823-20261204`.

Both local manuscripts now describe these development observations in the
shared `color-scale-display-footprints` section and retain a selected,
checksum-verified evidence packet. Paper commit `417998d8` includes the built
PDFs; the new paragraphs were visually inspected on SheetShrink page 16 and
DeltaSieve page 13. These results are separate from the frozen Top49 study.

General production admission remains pending review of the complete source
change against admitted97, including inherited foreign-taskpane handling and
cell-stream interning, method-rejection controls and safe queue-boundary
migration. The regular corpus lanes still run97. Neither the three private
candidate cases nor the authoring fixtures automatically add corpus coverage.

## Local runtime106 admission and first corpus lane

The complete frozen source delta against admitted97 contains 18 files. Review
separates the color-scale planner and conservative guards, selective owned-pane
handling, descriptive image/formula diagnostics, Atlas presentation and tests.
The added cell-stream interning method is currently called only by tests in
this frozen source; no native scratch-space saving from interning is claimed.
All 229 non-executable runtime files match the frozen102 bundle.

Four additional native106 comparisons repeated all known corpus workbooks
with existing foreign taskpanes. They all completed without differences and
preserved the five inspected foreign-package metadata components in each of 16
saved states. Independent decoding found 46 exact image pairs and one separately
verified zero-height observation with no compared image. This is package and
image evidence on106, not a claim that the foreign add-in executed.

Selected frozen106 suites now contain 91 passing tests and 17 existing ignored
tests. Seven real native observations pass the pure method gate; 22 mutated
method/policy/binary/identity/job/inventory/preparation combinations are rejected.
Integration also preserves admitted97 and the exact historical102 scope.
The earlier gate-test draft failed during test setup because it assumed a
`native` key in a path-keyed binary map; the corrected test uses its actual
values. No native workflow or admission was changed by that setup error.

`runtime-color-scale-v106-admission-1864-20261204.json` grants local comparison-
runtime admission after these checks. `native_method_v106.py` binds the source,
native and method-control proofs and delegates prior binaries to their existing
scopes. This admission does not transfer executions between binaries, establish
current corpus membership, clear visual findings or prove 48-hour stability.

A verified closed lane-1 boundary retained 16 completed97 comparisons and froze
its 6,068 unstarted assignments into
`production-v106-worker1-batch0003-resume-20261204`. It started using the admitted
binary and the same four-slot pool. The other lane continues97 during initial
observation. Source queues, failed attempts, prior observations and the old
runtime remain intact. Evidence qualification checks current input identities
and full native bundles independently of method admission.

The local manuscripts already record the rule, the actual timing observations,
fixture evidence and their limits (paper commit 417998d8). The native106 package
qualification is 1856, independent image/zero-area qualification 1858, reviewed
source/native readiness 1860, pure method controls 1863, integration 1866 and the
owned queue-boundary switch 1868. All identifiers refer to 2026-12-04 local
artifacts. Nothing was published.
