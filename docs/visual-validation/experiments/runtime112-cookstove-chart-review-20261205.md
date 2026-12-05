# Cookstove chart differences: review remains required

## Observed comparison

Runtime112 lane2, case35724 compares the original and current SheetShrink output of
`SI4. Cookstove Electricity Scenario Supplementary Information_da748fdfaa53.xlsx`.
The report SHA256 is `430889cbfc29085843fe96520c63ffcb2d0168e2bda95b16d23a2990ff45c829`.
All four full native image pairs were inspected by the assistant. This is not researcher review.

| Worksheet/chart | Changed pixels | Maximum channel difference | Geometry |
| --- | ---: | ---: | --- |
| CN/Chart3 | 7 | 34 | Equal |
| GH/Chart1 | 32 | 36 | Equal |
| IN/Chart1 | 36 | 36 | Equal |
| KE/Chart2 | 36 | 36 | Equal |

## Source checks and limits

The four relationship-resolved chart payloads agree byte-for-byte across the raw
and rebuilt states. All 441 enumerated directly referenced source cells retain
stored content and resolved stored cell-format definitions within both input pairs.
This does not establish a general proof for indirect dependencies or effective inheritance.

The rebuilt stylesheets are not identical. Twelve empty cells on IN row58 retain
their style index but acquire a different XF definition: number format, parent XF
and alignment differ. Font, fill and border references and their parsed component
definitions agree. Row58 also contains nonempty cells; it is not an empty row.
Every native worksheet capture covering those twelve cells was pixel-compared and
found equal. This observation does not make number-format or alignment changes
generally harmless, nor prove an exclusive cause for the chart differences.

## Disposition

The four report/sheet-bound assessments are `rendering_suspected`, with
**Visual review required**, `researcher_reviewed=false` and
`exclusive_cause_proven=false`. No pixels are suppressed. Atlas045 is unchanged.
The report is absent from the R42 coverage snapshot and must pass the normal
observation qualification before gaining coverage credit in a later snapshot.
No capture-planning change, producer fix or new paper-method claim follows from
this investigation alone.

## Preserved evidence

All paths below are under `J:/deltasieve-work/post-icde2027/paper-aligned`.

- `cookstove-four-chart-pixels-2787-20261205.json`: `9b3e47de1c2467abe272b151fe7e20d8799d5a15a2fb53abe78a17bc3ceecb17`
- `cookstove-four-chart-source-2788-20261205.json`: `98b48f1079fd488d2d2a76ac7288fe7ab880b742f7f0626e0b90dd8329dc2229`
- `cookstove-source-format-audit-2789-20261205.json`: `38ea60796e8d3b9e9f4af4b50198312d634c7b91058a94d1059158d06479da44`
- `cookstove-blank-style-deltas-2790-20261205.json`: `bb5d09bcdd526a6877aa7995ea8d767c8efcd921c6fe0aa93ae1e082f291feb8`
- `atlas-next-cookstove-assessments-2791-20261205.json`: `be389540831cb8cef03b3387ce4604c7d9ca87f26dcaa0214c2884647dc58b56`
