# Repeated bottom-profile diagnostic candidate

The actual runtime97 Enron finding `53909a46...fbbae3b.xlsx`, `Deal Sheet`,
case011125, has image dimensions 1170 by 667 and 1170 by 666. Every common RGBA
pixel is equal. The additional bottom scanline repeats the last shared scanline;
it contains opaque yellow and white pixels. Native row-height measurement still
records row34 as 13.5 versus12.75 points. The assistant inspected both full native
images; no researcher review was assigned. Bound image facts are retained in
`deal-sheet-extent-audit-1434-20261204.json`.

The existing uniform-profile diagnostic requires an opaque white top scanline
and identical subsequent scanlines. It deliberately does not describe this
nonuniform image. The new candidate adds a separate observed property: both
images share an identical nonrepeated prefix and an identical opaque final
scanline, repeated to different heights. Fingerprinting stores only the prefix
row count and two SHA-256 digests, not decoded images or a per-row digest vector.
Matching image widths and matching measured origins are required. The hint does
not prove semantic blankness or a harmless cause.

Seven focused tests passed across image comparison and staged diagnostics.
Changed prefix pixels, a new mark in the tail, partial alpha and a displaced
measured origin reject the new hint. Tests retain the original pixel and geometry
verdicts. The isolated candidate is frozen over runtime97 with only
`image_comparison.rs` and `staged_backgrounds.rs` changed; its release build and
owned jobs completed successfully. Its binary SHA-256 is
`aacb4ed7e39ed69c1c20398ed62e633e5801fac1433458565a78b7b9467e7896`.
The bound build record is `repeated-bottom-profile-build-proof-1435-20261204.json`.

This is not a production admission. The candidate writes diagnostic schema
version2, while the existing Atlas adapter accepts only version1 and only the
older uniform-profile kind. Explicit adapter support, binding/negative tests,
actual-image replay and paper documentation are still required before rollout.
Existing corpus workers, source producer outputs, public Atlas and all raw
findings remain unchanged.

## Atlas adapter and actual-image replay completed

The subsequent isolated runtime99 adds explicit version2 adapter support, while
continuing to accept version1 uniform-profile diagnostics. Separate counters
prevent a repeated edge from being described as a uniform whole image. Binding
tests reject unsupported versions, malformed dimensions, foreign finding
coordinates, claimed researcher review and displaced measured origins. Atlas
model tests keep all differences and preserve a matching researcher decision's
priority. The new neutral marking reads `Repeated lower edge · cause unclassified`
and retains `Visual review required`.

A test against the actual retained native Deal Sheet images produces the new
hint. The cloned report differs only in descriptive diagnostics; native pixel
flags and height checks remain unchanged. The replay is repackaged and displayed
in a private Atlas. Actual browser navigation confirmed both native context
images, enlarged details and the review label. The source corpus report and
receipt are unchanged, and the replay is not new native execution or corpus
coverage. Records1440 through1443 bind the build, replay, packaging and visible
inspection. The local papers and both PDFs now document these limits.

Production admission and deployment remain pending. The diagnostic replay URL
is `http://127.0.0.1:24836/preview-edge-1442/`; earlier previews are preserved and
no new listener or publication was created.
