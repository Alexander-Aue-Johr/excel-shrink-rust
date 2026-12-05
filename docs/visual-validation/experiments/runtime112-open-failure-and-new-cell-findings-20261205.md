# Open linked-rebuild failure and new worksheet findings

## Data.gov case32136

`2024-01-03 soil pouches on top Sandy CFU data JPW_a390d0aaa2b4.xlsx`
is the fourth incomplete comparison in runtime111 lane2 batch1. The native
failure is RebuildPendingExternalLinks after 15 seconds with two external-link
parts. The original and SheetShrink inputs retain identical204 formula maps
(text and attributes), including35 formulas containing external-reference
syntax. Both external-link XML payloads and their relationship parts agree.
No external targets were accessed by this audit. These checks do not prove
missing-target causality, completion of recalculation or unsupported status.
The workbook remains unverified; no timeout or verification gate was weakened.

## New runtime112 worksheet differences

Cases3058,7141 and23073 each have two changed worksheet captures, Margins and
Throughput. All six pairs have equal image extents. Their differences occupy
10-pixel-high bands near the bottom of the recorded content, with1587,1737
and1801 changed pixels respectively in each workbook's two captures.
Maximum channel difference is255. These are worksheet differences, not diagram
antialiasing candidates based on location alone. Source and visual inspection
remain pending. All retain **Visual review required**, with no researcher review.

## Evidence

Base: `J:/deltasieve-work/post-icde2027/paper-aligned`.

- `soil-pouches-external-links-audit-2802-20261205.json`: `8ecead0ee94751d4300fd9fb445f559c35a4630037b88fe56a4e2e04bb9f6194`
- `three-enron-findings-pixels-2803-20261205.json`: `d6eefb138e0f59a12b9719a9d6d9c48decc73d8c2fad74530c906b3dd247f5d0`
