# External picture variation in an Enron worksheet

Status: exact input metadata audit and two native repeats complete. The raw
finding remains **Visual review required**, not Researcher reviewed.

Workbook `dc84b442941756133db15fdd3913b1605ad6bf4eea40b9a6917a9eb8f55c6171.xlsx`,
worksheet `source`, range A1:G171, initially differed by 1,939 RGBA pixels.
This is a worksheet finding, not a chart finding. There were no changed saved
cell values in the report's optional formula diagnosis.

The changed bounding box is [532,69,654,87] in both 857-by-4,012-pixel images.
It exactly matches the nominal 96-dpi bounds of drawing `Picture 9`, a linked
image whose relationship points to
`http://www.nytimes.com/images/email/wine/nytnewsletters.gif`. The label visible
inside that image is incomplete in the initial original capture and complete
in the candidate capture. The URL was read from the package; this investigation
did not fetch or replace the resource.

All input ZIP members except the worksheet XML are byte-identical between the
original and current SheetShrink output, including drawing XML, drawing
relationships, styles and workbook metadata. The worksheet removes 88 empty
cells; remaining cell elements are unchanged. The native height checks are
complete and report no differences. These observations localize the risk but
do not establish the external-resource, cache or renderer state at export.

Two additional runtime97 comparisons used the exact same original and
SheetShrink input hashes. They ran at a verified closed lane1 boundary while
lane2 continued; both native and retention jobs exited zero with no active
descendants. Lane1 then resumed its 6,223 unstarted assignments. Neither repeat
is a source-only counterfactual or an automatic corpus-coverage update.

Both repeat pairs have zero differing RGBA pixels. All four repeat images are
pixel-exact matches to the initial candidate image across the complete image,
including the complete newsletter image. The initial incomplete-image capture
did not recur. This supports a provisional rendering/external-content suspicion,
not an exclusive causal conclusion or a universal exemption for linked images.
The initial finding, all six images and the repeat receipts remain retained.

Local evidence:

- `linked-picture-metadata-1791-20261204.json`: input hashes, removed empty
  cells, exact picture coordinates, unchanged related parts and height checks.
- `linked-picture-repeat-qualification-1795-20261204.json`: closed native jobs,
  exact input identities and complete retained-bundle verification.
- `V:/deltasieve-work/post-icde2027/linked-picture-repeat-pixels-1797-20261204/proof.json`:
  independent RGBA comparison and inspected image contact sheet.

A future deterministic diagnosis can report that a difference overlaps an
unchanged externally linked image. It must not infer that the external asset
was identical at export, suppress the pixels, or assert renderer causality from
input XML equality alone. A loading/settling experiment would need its own
native controls and must preserve externally driven content changes.
