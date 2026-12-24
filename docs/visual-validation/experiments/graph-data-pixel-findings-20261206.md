# Graph Data pixel findings

Enron workbook
`245a6be745c51982c15f69afb51d542c4e1006d9263148d4f5718ef1d5397489.xlsx`
completed runtime113 comparison case 005481 with 12 differing retained
regions: seven worksheet captures and five embedded charts. All reported
geometries match. The worksheet differences have maximum channel delta 1;
the charts have 1–44 changed pixels and maximum channel deltas 15–19.
Those measurements alone do not establish harmless rendering.

A separate strict cell audit of the exact raw, saved and rebuilt state
pairs reports equal cell contents and zero difference records for each
pair. Its bounded job 3208 exited successfully with zero active owned
processes. In each state pair, all 151 selected chart, drawing, media,
external-link and theme package parts are byte-identical. This does not
prove effective worksheet-format equivalence: source-linked formats can
depend on worksheet cells and styles outside those selected parts.

All ten retained chart images were visually inspected by the assistant.
The 3D column charts retain the same bars, numeric labels, category labels
and legends; the rolling-time chart retains the same points, gridlines
and visible numeric/date formats. No semantic change was apparent.
The seven full worksheet pairs have not received that visual inspection.

Pending Atlas assessments therefore use `rendering_suspected`, retain
`visual_review_required`, and explicitly distinguish the chart-only
inspection from worksheet inspection. They do not assert exclusive
causation, researcher review or visual equivalence. Scientific pixel
verdicts and the frozen Atlas048 snapshot remain unchanged.

Evidence under `J:/deltasieve-work/post-icde2027/paper-aligned/`:

- `graph-data-new-finding-triage-3206-20261206.json`
- `run-graph-data-state-audit-3208-20261206.py`
- `graph-data-payload-and-state-audit-3209-20261206.json`
- `graph-data-chart-visual-inspection-3210-20261206.json`
- `atlas-next-graph-data-assessments-3211-20261206.json`

The separate Enron `a83f2bdf…xlsx` case 021030 also reports small Graph Data
worksheet differences. Its inputs are distinct; the evidence above is not
reused as a strict state or package-equality proof for that workbook.


## Separate second workbook and first runtime114 chart finding

The distinct a83f2bdf workbook now has its own strict three-state audit
3266: all three pairs have equal cell contents. Its 161 selected chart,
drawing, media, link and theme parts are byte-identical in each pair.
RGBA checks reproduce all four reported difference counts and maximum
channel delta1. Native-scale crops with24px context contain every differing
pixel of those retained images. The assistant inspected those contexts;
no semantic change was apparent. Full worksheet pairs were not visually
inspected. Evidence3267/3269 and pending packet3270 preserve that scope,
all complete source images, rendering_suspected and visual_review_required.

Runtime114 Enron4554bfeb case009467 has one changed pixel in Chart1 on
All prod summary, with maximum channel delta34 and equal native geometry.
Independent audit3272 finds equal raw/saved/rebuilt cell contents, and all
16 selected chart/drawing/media/link/theme parts match in each state pair.
Both complete chart images were viewed: bars, numeric/date labels, legend
and title appear unchanged. Evidence3273 and pending packet3274 retain
rendering_suspected without effective-format equivalence, exclusive-cause
proof or researcher review. The earlier helper3271 addressed the old
runtime113 directory; it failed its file reads with closed owned processes
and creates no corpus failure or successful audit credit.
