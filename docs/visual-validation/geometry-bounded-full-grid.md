# Geometry-bounded full logical worksheet captures

A logical request for `A1:XFD1048576` does not necessarily mean a large image.
Hidden row and column tails can reduce its rendered rectangle to a small viewport.
Policy v45 measures the selected range in every compared native Excel state before
allowing a full-grid request. Every state must fit one bounded image. If any state
exceeds the image budget, the comparison fails before attempting to partition the
full worksheet. Other finite ranges retain the existing partitioning behavior.

This is a full logical-grid fallback, not a proof that unobserved content is
irrelevant. The selected full range is actually exported and compared. Actual
exported image dimensions remain independently checked. The report records
`full_grid_geometry_checks`, including native rectangles, limits, and admission or
rejection. Legacy version-1 inspection plans retain their early full-grid blocker;
version-2 plans explicitly delegate to the native single-image guard.

## Native fixture evidence, 2026-12-01

The fixture explicitly displays rows 1–24 and columns A–L and hides the remaining
grid. Each of three controls exports both `A1:L24` and `A1:XFD1048576` from each
compared workbook. All twelve images are 841 by 481 pixels. The bounded and full
logical-grid captures are pixel-identical within each state, in all six checks.
The paired workbook comparisons still detect both visible negative controls:
a positive-height textbox and a zero-height textbox with vertical overflow.
A zero-height textbox with explicit vertical clipping produces no pixel difference
when removed in this specific fixture. Zero height alone is not an exclusion rule.

Evidence receipts are kept outside the repository in the local validation store:
`full-grid-rendered-geometry-fixtures-20261201.json` and
`full-grid-versus-bounded-pixel-proof-20261201.json`.
The actual Destatis traffic workbook completed in 390.78 seconds including
retention, with 206 worksheet captures per state and no reported differences.
Two remaining full-grid fallbacks measured about 538–549 points wide and
873–899 points high. The previous 292.35-second attempt failed at the unbounded
plan guard; it is not a completed capture timing baseline. The native receipt is
`traffic-bounded-full-grid-native-proof-20261201.json`. This does not resolve
all unsupported drawing templates.

## Narrow clipped-textbox qualification

The drawing qualifier recognizes only the tested closed XML template: explicit
vertical clipping, zero height, no active outline/effects, and supported literal
text and rectangle metadata. It additionally requires a complete native object
census and one-to-one name, kind, and geometry matches. Imported rectangles are
reported by Office.js as GeometricShape. Fractional point serialization is matched
through integer EMU coordinates; this is not a pixel tolerance. The small padded
object envelope is still captured. Unknown markup retains conservative behavior.
