# Mixed pictures and hidden notes: bounded capture candidate

Locally admitted comparison runtime; production deployment and paper update remain pending.

The completed runtime94 comparison of Enron workbook
`233e6134186bea826f2800c46e6389e246d41a55da818934b05bd5b66b335524.xlsx`
took 309.168 seconds. It recorded 775 captures per rebuilt side. `Summary` and
`Americas` each contributed 385 regions; the other five sheets contributed one
each. XML snapshotting took 182 ms, while capture selection and transport took
277,304 ms. This is a completed baseline, not an extrapolation from an aborted run.

Each of the two expensive sheets contains two DrawingML pictures backed by EMF
parts and one legacy VML note. The horizontal-line reader rejected the picture
elements; the PDF-icon family did not match; the note-only family rejected the
additional drawing relationship. The generic line error said “Unsupported line
namespace,” but that does not establish a malformed source namespace. None of
the three closed families covered the actual combination, so the content
envelope remained the full grid.

## Candidate proof obligations

The new picture reader recognizes two-cell anchors with a closed set of
effect-free picture elements. It rejects active effects, rotation, crop
attributes, external image links, unknown markup, foreign namespaces, duplicate
names, excessive objects and unrepresentable coordinates. Image relationships
must resolve to existing nonempty local package members, with no unused drawing
relationships. It supports the actual EMF-backed pictures rather than qualifying
only an easier PNG fixture.

A separate note-reader entry point permits exactly one ordinary DrawingML
drawing alongside the existing closed comment/VML family. The old note-only
entry point retains its rejection of mixed objects. Worksheet drawing references
and relationships must agree. Picture and note metadata must both qualify.

Native qualification then requires one Image object for each XML picture name,
no extra objects, zero rotation, and a complete independently owned COM note
census. The native shape count must equal pictures plus notes. Every note must
remain hidden, with matching shape identity and cell anchor. The supplied
capture area must contain all note indicators and a two-point padded union of
each picture's serialized and measured native rectangle. Both pictures remain
captured even if their cell XML is unchanged. Any failed obligation retains the
conservative fallback. XML qualification alone is not capture coverage or image
equality.

The source integration reports picture frames alongside native drawing bounds
and checks the family independently in each observed workbook state. Runtime94
production files and their ongoing observation are unchanged. The isolated
runtime97 build starts from the frozen runtime94 source and changes only the
mixed-family implementation and its fixture/tests; it does not include unrelated
checkout edits or the separate runtime95 cell-stream change.

## Verification completed and still required

The local targeted-comparison test selection passed 305 tests, with 42 explicitly
ignored. A separately enabled retained-package test read the actual source and
found two pictures and one note on both affected sheets; the note-only reader
continued to reject them. Synthetic native inventories test the padded picture
coverage and reject extra objects, different names/kinds, rotation, moved
pictures and visible notes. Earlier compile attempts, including a corrected
module-visibility error, are not treated as passing tests.

The isolated runtime97 build completed with eleven focused tests passing and
four retained/native tests explicitly ignored. Its owned build job closed with
zero active descendants and approximately 2.45 GiB peak committed memory. The
frozen executable SHA-256 is
`ef7b3f8c8ad6fe719b2c034e245e2be7cc338258857b5987cb98e95ac38fdd62`.
All non-executable runtime assets retain their runtime94 hashes.

The native qualification repeated the exact actual input pair in 34.080 seconds,
with nine captures per rebuilt partner and no differences. Every one of the
eight sheet/state observations qualified two pictures and one hidden note. The
completed earlier baseline took 309.168 seconds with 775 captures per partner.
These are individual completed attempt times, not a population speed estimate.
The diagnostic retains its raw packages, whereas the earlier ordinary successful
attempt removed scratch after verified retention; the timings include those
different housekeeping paths as well as native comparison and retention.

The independent black/white picture control retained the second EMF picture and
reported differences on both sheets in 28.077 seconds. The visible-note control
completed in 26.063 seconds, rejected the hidden-note exclusion for SD and SDR,
and retained the visibly appearing note body as a pixel finding. It used the
existing fallback capture rather than qualifying the note as hidden. All six
native/retention jobs closed with zero active descendants. Raw saved workbooks
remain available. Native image hashes and RGBA differences were verified, and
the assistant inspected the changed picture and visible-note crops. No
researcher review is inferred.

The local admission is comparison-runtime-only. The producer remains separate,
and no running production lane was changed by admission. A pinned deployment
and coverage-method registration are still required; neither this case nor the
counterexamples establish complete corpus coverage or 48-hour stability.

Local evidence: `mixed-picture-note-long-capture-investigation-1356-20261203.json`,
`mixed-picture-note-fixture-preparation-1357-20261203.json`,
`mixed-picture-note-runtime-source-stage-1377-20261203.json`, and
`mixed-picture-note-native-fixture-proof-1378-20261203.json` in the validation
directory. Closed qualification and admission are bound by
`mixed-picture-note-native-qualification-proof-1400-20261203.json`,
`mixed-picture-note-assistant-image-review-1402-20261203.json`, and
`runtime-mixed-picture-note-v97-admission-1403-20261203.json`.
Both paper updates remain due.
