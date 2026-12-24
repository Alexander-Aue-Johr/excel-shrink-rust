# Snowshoe ecology: painted column backgrounds and unequal tail extents

Status: both current native repeats completed on 2026-12-07 under admitted
runtime118. Each retains three pixel/geometry findings. No new capture exemption
or producer fix is admitted; causal interpretation remains open.

Two Data.gov workbooks remain held for legacy capture-extent review. Their filenames end in `2c485f369b77.xlsx` and `7018a4c2b785.xlsx`; the exact long filenames, current input identities and producer lineage are frozen in local input manifest549.

On worksheet `2010`, original rows83–326 have explicit15pt heights and no cell children. The current SheetShrink output omits these244 rows; both sides retain defaultRowHeight13 in XML, which the older native comparison measures as12.75pt on the omitted tail. The last serialized value/formula/inline-string row is82. Column declarations are exactly equal between each original and current output, including the green full-column background styles.

The retained policy45 tile `A257:BK384` has unequal absolute origins and heights: original top3840.75pt and height1789.5pt, candidate top3449.25pt and height1632pt. Both retained images contain only white and RGB(146,208,80). In each image every scanline below the first repeats one horizontal color profile exactly; the two profiles are exactly equal. A common-coordinate native crop was inspected. This supports an explanation involving a continuous column background rather than text moving in that tile. It does not by itself establish whole-workbook equivalence or justify waiving arbitrary unequal extents. Other legacy exclusions on sheets1998 and2010 still require resolution.

Evidence: `snowshoe-tail-layout-audit-548-20261203.json`, bound to the current R26 cohort and retained old reports/images; `snowshoe-current-native-repeat-inputs-549-20261203.json`. The old reports and raw geometry flags remain unchanged. No researcher review is asserted.

The runtime118 repeats are cases037171 and037173 in
`production-v118-worker1-full-cohort-batch0004-resource-recovered-20261207`.
Both native/retention workflows completed. The three retained regions are
`1998!A193:AD384`, `2010!A1:BK128` and `2010!A257:BK384`; none uses an ignored
capture-extent, blank-margin or empty-geometry flag. Native heights are15versus
12.75points on1998rows242–277 and2010rows83–326. Fresh source XML inspection
confirms that these cell-free rows carried `ht="15" customHeight="1"` in the
original and are absent in the current candidate, while both defaults remain13.
Assessment `snowshoe-explicit-empty-row-heights-assessment-4232-20261207.json`
binds actual receipt/report/input hashes and the row evidence.

This establishes a geometry change, not by itself a visible content regression:
the earlier continuous-background observation must be checked against all three
current regions. Do not classify these as sparse antialiasing, infer researcher
review, or infer a causal repair. Next inspect native image content in common
coordinates and use a controlled restoration of only the omitted row headers.

## Current-image and restoration controls (2026-12-07)

Exact decoded scanline analysis of all three current regions in the first
workbook finds identical shared-origin pixels. Their ordered scanline profiles
are identical; only one repeated white/green profile has a different run length.
This is evidence about these captured regions, not a general permission to
ignore changed geometry. Assessment4233 preserves the image dimensions, changed
run lengths and report hash.

Private fixture4235 restores only the280 omitted row headers in the first
candidate (36 on1998 and244 on2010). Every other ZIP-part payload remains exact.
The actual runtime118 paired native control4236 completed with12 worksheet and25
chart captures per lane, zero differing regions and no native height differences.
Native and retention jobs exited0 with zero active owned processes. Assessment
4240 binds fixture, input, report and actual receipt hashes. This isolates the
removed heights as the cause for that input. It is not a producer correction,
canonical validation credit, a second-workbook native control or researcher review.

Next preserve relevant explicit tail heights in the producer, test the boundary
against unpainted/default tails, generate corrected actual outputs and repeat
them natively. Keep geometry findings distinct from chart antialiasing and from
changes to visible data or labels.

## Scoped producer correction and actual output controls

The local correction extends the existing inherited-border height guard to
nonuniform column fills. Initial range selection and final tail trimming both
retain the stored height headers. It uses the column map's existing effective
fill/border census; it does not restore discarded empty cells. Uniform full-width
fills retain their previously qualified redundant-tail cleanup. A first broader
candidate failed three existing uniform-background tests and was not built or
admitted. The narrower candidate preserves those tests unchanged.

The isolated source4243 derives from producer1919 and changes only `models.rs`,
`sheet/ranges.rs`, `sheet/ranges_regression_tests.rs` and `sheet/output.rs`.
Core testing passed341 tests with one pre-existing ignored test. Two new
range/output controls fail on the old implementation; two other tests matched by
the filter pass. Build4244 produced binary SHA-256
`862ec51ec103c8848fd847070e7fdfedcc9c1a0d0c4fc39284b70ae9acf04378`.

Actual outputs generated by this binary change only `sheet2.xml` and
`sheet10.xml` in each workbook. The first output has exactly the same ZIP-part
payloads as the private280-row restoration fixture. Member order differs for the
second output and is not mistaken for a payload change.

Both corrected outputs were independently compared against their originals by
admitted runtime118 (controls4246 and4250). They produced zero differing regions
and no native height differences. The first comparison recorded12 worksheet
regions plus25 charts per lane; the second recorded13 regions plus25 charts per
lane. All native and retention jobs exited0 with zero owned active processes.
Assessment4258 binds both results, output identities, build, source stage and
negative-control proof4257. This qualifies the concrete correction for these
inputs; full-cohort regeneration, changed-output repeats and canonical coverage
reconciliation remain outstanding. No researcher review or publication occurred.
