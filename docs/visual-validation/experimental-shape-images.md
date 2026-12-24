# Experimental single-sheet object exports

This diagnostic does not change capture selection or qualify any capture exclusion.
It is disabled unless `EXCEL_SHRINK_DIAGNOSTIC_SHAPE_SHEET` exactly names a worksheet
encountered by the existing unbounded-drawing qualification pass. It runs only in
an isolated, explicitly selected runtime while native qualification is pending.

For that worksheet, the add-in enumerates native shapes and records their names,
types, rotation and rectangles. Each bounded shape is exported with
`Shape.getAsImage(Excel.PictureFormat.png)` in a separate Office.js request.
The shape's collection index, name, rotation and rectangle must still match the
initial inventory. An unsupported export remains an explicit failure, rather than
an empty image or an equality result. The host writes the diagnostic response to
`diagnostic-shape-images-<lane>.json`, bound to the exact saved workbook SHA-256.
These files are diagnostic evidence, not Atlas findings or native coverage proofs.

The limits are 32 objects, 32 megapixels and 30,000 pixels per nominal edge,
8 MiB of Base64 per retained image and 32 MiB total Base64 per response. Nominal
geometry limits do not prove the extent of rendered effects; oversized exports
are not retained. The usual owned-process job, memory, commit and timeout guards
still apply. No workbook content or shape properties are changed.

## Why this experiment exists

The closed comparison of `finanzen-private-hochschulen-5213702207005.xlsx`,
worksheet `Anhang 3`, stopped because a full-grid capture exceeded the image
budget. The sheet combines a PDF icon, a shadowed rectangle and clipped
textboxes. Existing whole-sheet line, PDF-icon and note recognizers cannot
compose these families. The drawing parts are identical across the retained
states, but that alone does not establish visual equality. The producer also
changes nominal column widths in the far empty tail, beginning at column I.

The experiment asks whether native object exports are available for this mixed
assembly and what their image dimensions include. It does **not** establish that
exports include every shadow, text overflow, occlusion or worksheet background.
Before these images could replace any worksheet capture, matched native fixtures
would have to prove those properties, including negative controls and legacy/OLE
behavior. The conservative rejection remains in place meanwhile.

## Verification so far

Five focused JavaScript fixtures exercise successful exports, unsupported-object
errors, geometry and object-count guards, encoded-image limits and identity
changes. Existing targeted-diagnosis tests verify that ordinary inventories still
perform no rendering. The combined 20 JavaScript tests pass. A native v69 experiment subsequently exported all four Anhang 3 objects in O, OR,
SD and SDR, including the Unsupported PDF icon. Their exported PNG bytes and
rectangles matched across states. The full-grid guard still rejected the workbook.
This qualifies availability of these exports, not their coverage of worksheet
composition or a capture exclusion. A separate v70 diagnostic adds an explicitly
requested, bounded worksheet context using the existing capture preflight; it
remains pending native execution.

The separate v69/v70 experimental runtimes have no production admission. The
v68 cache lifecycle has its own native controls and separate admission under the
unchanged v65 capture policy; this does not admit either diagnostic binary. A
20-case production pilot is reserved at a normal lane boundary. The optional
context capture uses the usual private-copy gridline normalization; original
input files and shape properties remain unchanged.
