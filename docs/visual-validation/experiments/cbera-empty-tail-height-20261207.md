# CBERA empty-tail height finding

Current producer output `cbera_pe_model_f99884ec1867.xlsx`, Data.gov, worksheet
`Model`, generated a native finding in queue6 case037219. Both full captures
were inspected. The measured `A1:I128` heights are 2014.5 and 2013 points; the
decoded images are 1468 by 2686 and 1468 by 2685 pixels. Every shared pixel is
exactly equal. The only extra scanline repeats the same bottom background
profile, including the gray vertical separator. It is not an all-white image.

The Original has custom heights on rows36,39,42,45 of 17.45,9.6,14.25,20.25
points. Those rows are absent from the SheetShrink output, whose default height
is15. Native checks observe 17.4375,9.5625,14.25,20.25 becoming15. The last
serialized value/formula is on row34 in both inputs (112 valued cells each).
The Model VML note is anchored above the changed rows; its entire VML and sheet
relationship payloads match between inputs.

This is a real empty-tail layout/extent change, not isolated RGB rendering
noise. The exact captured-pixel proof supports `empty_clip_suspected`, while
the raw geometry finding remains intact. It does not certify print layout,
arbitrary future edits, or unobserved areas. No capture exclusion, producer
change, automatic waiver, or researcher-reviewed decision was introduced.

Evidence under `J:\deltasieve-work\post-icde2027\paper-aligned`:

- `cbera-empty-row-extent-assessment-4026-20261207.json`: source hashes,
  serialized changed rows, native height observations, exact decoded image
  comparison, and report hash.
- `cbera-tail-dependency-readback-4027-20261207.json`: valued-cell extent,
  VML note anchors and payload hashes, bound to the preceding assessment.
- `queue6-closed-performance-snapshot-4025-20261207.json`: this case closed in
  22.05 seconds. At that snapshot21 closed cases had a median22.07 seconds and
  maximum28.08 seconds; no unusually long comparison was present. Operation
  timings may overlap and are not additive wall-time attribution.
