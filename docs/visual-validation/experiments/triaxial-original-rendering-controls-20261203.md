# Original-only controls reproduce the Triaxial chart difference

Data.gov workbook
`UofU_Joe_GNS-2-H_Triaxial_2016-01-25_001_81695f7cbb0b.xlsx`, chart sheet
`Chart1`, produced a pixel difference in runtime 94 worker 1 batch 34,
case 036648. Both chart captures have size 977 by 638. Their difference affects
10,377 RGBA pixels across the image, with maximum channel deltas up to 180;
this is not adequately characterized by a tiny-pixel threshold alone.

The assistant inspected both images. Curves, labels and titles appear similar,
with small positional/raster differences. A source audit found changes only in
`xl/worksheets/sheet1.xml`; the XML of all 881,956 value- or formula-bearing
cells matches. This observation alone is not a visual equivalence certificate:
empty format-source cells can affect charts, as the confirmed number-format
regression demonstrates elsewhere.

Two independent original-only controls were then run with conservative chart
capture. Each candidate is a copy of the original with a changed ZIP comment;
all ZIP entry payloads were freshly compared and match the original exactly.
Both native workflows reproduce the **exact ordered PNG pair** from the actual
SheetShrink comparison, with the same chart geometry. Native and retention jobs
closed with zero active processes.

This establishes that the observed image pair can arise without SheetShrink.
It does not establish randomness or identify the exclusive renderer/host cause.
The raw difference remains retained as **Visual review required**, with category
`rendering_suspected`. No researcher review or blanket waiver is inferred.

The source investigation is
`J:/deltasieve-work/post-icde2027/paper-aligned/triaxial-chart-difference-investigation-1300-20261203.json`.
The native counterfactual proof is
`triaxial-original-rendering-control-proof-1317-20261203.json`, binding both
control receipts and the ordered image hashes. The controls are cases 736648 and
836648 of `production-v94-worker1-batch0039-next2-20261203` and do not count as
additional corpus workbooks. A paper-method addition should preserve this
distinction between a raw pixel difference, source-cell agreement and an
original-only counterfactual, rather than claiming automatic harmlessness.
