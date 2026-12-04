# Contract DB: repeated extent findings after empty-row removal

Status: retained-image measurement and input inspection; no capture rule or
scientific verdict changed.

The current-producer comparison of Enron workbook
`16fa649ec27c765f019c688de093062bf0e7578b3f0690aa6e576706f7acedcb.xlsx`
completed with 256 findings on `Contract DB (Central)`. The report records real
native height differences in rows 299–352. For example, row 299 measures 17.25
points in the rebuilt original and 12.75 points in the rebuilt candidate.
The original input contains a cell-free row header with `ht="17.25"`,
`customHeight="1"` and `thickTop="1"`; the candidate omits that row header.
This is not a chart-rendering explanation.

The 256 findings use only two distinct retained image pairs. One pair contains
the bottom of the formatted table and occurs once; the other occurs 255 times
across the wide background. Both pairs have zero changed pixels in their shared
rectangle. The original images are 2,302 pixels high and the candidate images
2,230 pixels high. Every exterior scanline repeats the last common scanline;
its only colors are opaque RGB (234,234,234) and white. Thus the image evidence
locates the reported difference in the captured extent rather than a changed
pixel inside the shared table image. It does not erase the native row-height
difference or prove that every possible downstream dependency is irrelevant.

The source worksheet also contains DrawingML/VML button representations and
control-property relationships. The current native drawing qualification rejects
this family, and the content envelope remains the full logical worksheet.
That conservative decision explains the wide capture coverage. The sampled
buttons are near the top of the sheet, but this inspection is not an exhaustive
dependency certificate. A future optimization must qualify the complete object
inventory, downstream anchors, painted backgrounds, row visibility, and any
other dependency before narrowing the envelope or classifying the extent.
An opaque-white-only exterior rule cannot simply be reused for this gray
background.

All 256 raw findings remain available for visual review. No researcher review,
harmlessness verdict, producer fix, or capture exclusion is inferred.

## Bound evidence

`V:/deltasieve-work/post-icde2027/contract-db-extent-1698-20261204/proof.json`
has SHA-256
`a16a2e7ad46796c79d66a9ce66de6d7625a62ac2e634578165a39155829e3c2a`.
It binds both complete input archives, the closed native/retention receipt,
report, image pairs, raw height checks, and drawing-qualification observations.
The image measurement ran in an owned resource-bounded file job, exited zero,
and left zero active descendants. The full source archives remain available for
the required exhaustive dependency investigation.

## Saved-state dependency follow-up

A subsequent audit retained checksums and metadata for both inputs, both saved
opening controls, and both rebuilt files. Every state has its last explicit
cell in row 298. The original states retain 54 cell-free trailing row headers;
the candidate states retain none. The complete internal relationship graph
reachable from this worksheet contains seven related payloads. All seven are
byte-identical between the rebuilt partners, including DrawingML, VML, control
properties, and printer settings. The four DrawingML button anchors use
zero-based row markers 3 and 6; the four VML anchors have matching row markers.
The audit retains every other worksheet metadata subtree and all column
declarations rather than silently dropping unrecognized metadata.

This establishes a much narrower dependency frontier, but the report's native
worksheet inventory has no drawing-object census for this control family.
That missing native correspondence remains an explicit qualification step.
The audit therefore does not introduce a production exemption or remove the
256 raw findings.

The follow-up evidence is
`V:/deltasieve-work/post-icde2027/contract-db-dependency-audit-1701-20261204/proof.json`,
SHA-256
`af341d7b14fd0edc781429e97590708fd70931f77cd04653967ac398a2a72697`.
Its separate owned file job also exited zero with zero active descendants.
