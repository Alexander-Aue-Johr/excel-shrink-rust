# Runtime106 worksheet geometry and chart findings

Local investigation. The row-padding cause has a qualified producer correction,
with corpus reclean/repeats pending. Chart findings remain **Visual review
required**. No coverage exemption or researcher-review label was introduced.
The initial observations below precede the controlled follow-up.

## Colored bottom edge with a measured row-height change

Enron workbook `edc22ce6fb951a0a8d8122fe6f35bd62f01c231e525e908b58b65422dbd78f99.xlsx`,
runtime106 lane2 batch0004 case029321, has nineteen worksheet findings. Each
compared `A1:S35` image is 1170 pixels wide; original is 667 pixels tall and
candidate 666. Independent RGBA decoding found identical shared pixels and one
extra original scanline: 1,169 opaque pale-yellow pixels and one white pixel.
These are image facts, not permission to discard an edge.

The native height checks independently report row34 changing from 13.5 to 12.75
points on all nineteen compared sheets. On ` Oakridge`, the original row header
has `ht="13.5" thickTop="1"` without `customHeight`. Row33 has `thickBot="1"`.
The original retains a cell-free row34 after rebuild. The SheetShrink output
has already removed row34 before saving; the rebuilt candidate also lacks it.
The observed worksheet has no merge/drawing/object reference among the inspected
metadata. These observations identify a concrete padding/geometry question;
they do not establish that the absence of object references resolves every
visual dependency. A controlled restoration of row34 and native repetition are
still needed before a causal conclusion or producer admission.

Proofs: `new-findings-pixels-1905-20261204/proof.json`,
`extent-and-difference-audit-1906.json` in that directory, and
`colored-bottom-row-source-1912-20261204.json` in the validation log directory.
The latter binds all four state archives and source row/default/object metadata.
Raw geometry and pixel findings remain unchanged.

## Utah Forge chart differences

Data.gov workbook
`OU-5-2615_Skempton_B_Utah_Forge_5-Samples_5-2025 _1__04d2af780c75.xlsx`,
runtime106 lane1 batch0006 case035244, has fourteen chart image differences.
The independent pixel measurements retain the full images and exact counts.
A four-state audit inspected 42 chart parts. Thirty-four are byte-identical in
all four states; the other eight differ across the preparation/save boundary,
but every chart part is byte-identical between the two rebuilt partners.
No changed resolved explicit-cell dependencies were found. There are 3,099
missing-explicit-source observations and 84 unresolved-formula observations
across the inspected chart parts. These counts include repetitions and are not
counts of unique unknown cells or affected charts.

Proof: `new-chart-dependencies-1910-20261204/case-035244.json`; the bounded
audit1911 exited zero with no active owned descendants. Unresolved inheritance
and formulas prevent using the explicit-cell audit as a full dependency proof.
Small pixel counts and equal chart XML alone do not rule out a real regression.
No cause classification or capture-planning exemption was applied.


## Controlled padding diagnosis and actual producer correction

Three private native106 comparisons were run on lane1 after a fully closed
assignment boundary; the other corpus lane continued. All nineteen sheets were
included. Restoring the complete empty row34 header cleared every height and
image finding. Restoring only `ht="13.5"` retained nineteen findings, with
row34 still measured at 12.75 points. Restoring only `thickTop="1"` cleared
all nineteen findings and restored 13.5 points. Qualification1917 binds the
closed native and retention jobs, unchanged inputs and complete report bundles.
Independent decoder1921 checked 57 image pairs: 38 restored-padding pairs equal
in full RGBA, and 19 height-only pairs retaining exactly the original extra
pale-yellow/white scanline. The restored plans capture `A1:P35`; height-only and
historical findings capture `A1:S35`. The proof does not silently equate those
different capture denominators.

The local producer candidate1919 extends the existing row-layout boundary to
enabled `thickTop`/`thickBot` flags, retaining headers through the last such row
while keeping cell cleanup enabled. False flags do not extend the boundary;
unrecognized values preserve stored layout conservatively. Unit and complete
sheet-cleaning tests cover enabled/disabled/malformed flags and removal of the
following irrelevant tail. All 339 enabled core tests passed, with one preexisting
ignored test. Source staging differs from producer1232 in exactly the boundary
module and the integration-test additions to `output.rs`.

The actual newly generated Enron output changes only the nineteen worksheet
ZIP members. Its native comparison had nineteen unchanged height checks and
nineteen equal captured image pairs. Independent decoder1929 verified all 19
pairs byte-for-byte after RGBA decoding. The qualified local producer binary is
`cbf3e3d9e3eb9bd83d1ae26b23d0ce062e36ee612dd1235efffca1cf91e75133`.
Admission1930 permits a local corpus reclean, not completed corpus equivalence.
The current matrix still describes producer1232; affected-output discovery,
cell audits, regeneration and native repeats remain required.

Evidence includes `row34-native-controls-qualification-1917-20261204.json`,
`row34-control-independent-pixels-1921-20261204.json`,
`border-padding-actual-native-qualification-1928-20261204.json`,
`border-padding-actual-independent-pixels-1929-20261204.json`, and
`border-padding-producer-admission-1930-20261204.json`.
The first private preparer1913 failed because reusing a mutable ZipInfo object
invalidated the still-open reader's offsets/CRC metadata; source archives on
disk stayed unchanged. Corrected preparer1914 uses copied ZipInfo instances and
verifies every member payload. A first decoder1918 incorrectly assumed restored
captures retained widthS; it failed without writing a proof. Decoder1921 records
the actual rectangles. Qualification1928's unused preparation pointer names an
`optimized/` child; decoder1929 explicitly corrects and hash-binds the actual
parent-root preparation file. Earlier artifacts remain retained.

Both local manuscripts contain the qualified case and abbreviated XML controls
in `papers/shared/thick-border-row-padding.tex`, with sixteen selected evidence
files. Build1932 and QA1933 produced and rendered both PDFs; SheetShrink page 8
and DeltaSieve pages 6–7 were inspected, together with all-page contact sheets.
Local paper commit `2620c9d7` includes both PDFs and their identical main aliases.
Nothing was pushed or published.
