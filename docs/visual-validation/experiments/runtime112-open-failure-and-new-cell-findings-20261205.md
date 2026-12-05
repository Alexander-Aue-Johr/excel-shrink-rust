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

## File-context follow-up

All six changed bands were inspected as full-resolution crops; the full Margins
pair for case3058 was also viewed. Differences display native staging-directory
identifiers. The original and SheetShrink CELL filename formulas and caches
match exactly in all three workbooks. After rebuilding, the cached paths name
the distinct native staging directories, retaining the same workbook and sheet
suffixes. This supports a file-context explanation, with no producer formula
change identified. It is not a general exclusive-cause or pixel-mask proof.

Six report/sheet-bound `formula_suspected` assessments are prepared for a future
Atlas version. **Visual review required** remains, with no researcher review,
pixel suppression or modification to Atlas045.

- `three-enron-file-context-source-2805-20261205.json`: `cad393ae03fea7e9c603a3ffdb1a1f7fdb5aeb480be56b6225f5a232e4b8b94b`
- `atlas-next-file-context-assessments-2808-20261205.json`: `facdce216cbc63a3c687ceb861fa6b66f322bdc01ae89763e4ff6067f3e3fea8`

## Existing automatic diagnostics verified

All six actual native findings already carry `filename_environment_dependency`
with complete saved-value tracing and `exclusive_cause_proven=false`. Their
diagnostic sheet/range references match the still-different captured findings.
The current Atlas source admits matching complete diagnostics as descriptive
formula hints, preserves the difference verdict and requires visual review.
Two focused model tests passed using Node's test runner with name pattern
`formula|environment`. No source change was necessary. This does not claim that
these newer reports are already included in the older Atlas045 snapshot.

- `three-enron-native-formula-diagnostics-audit-2809-20261205.json`: `63acd308deb8e42bdf0a10bdb8da46ef431b1b374791ece1416559203cf6ac5e`

## Calculation-mode lead checked

The three Enron timeout inputs5594,9211 and11949 already store
`calcMode=manual`, identically in both inputs; the linked Data.gov input32136
does not explicitly store a mode. All retain a calculation chain. This is not
a differential cause: the comparison host intentionally stages disposable
copies with manual calculation and explicitly dispatches fullRebuild for every
case. Changing manual mode is therefore not justified by this observation.
The unresolved function/evaluation and external-link cases still require native
controls; no completion gate or deadline was changed.

- `rebuild-pending-calculation-properties-2810-20261205.json`: `c6de8eafee0d438c252583d4724d25b1a7b1d53ed539f2fe56f4590288459d44`

## Mixed filename and clock case19518

Enron `9b57a79e32c2286e5afda77ebe254b5971acf007c2b471e8f9ae97b5e7b0982e.xlsx`,
Hotlist - Completed, A1:N65 has279 changed pixels in the footer path band,
with equal native geometry. Both full images were viewed. Raw stored formulas
and caches for CELL filename and NOW agree. Native saved-state diagnostics
already trace the two changed values to one environment path and one time path.
The CELL call has no reference argument; its saved worksheet suffix reflects
active context and must not be assumed to name the formula's worksheet.
The visible timestamp is minute-formatted, so a changed NOW cache does not by
itself imply visible time pixels changed. The assessment remains
`formula_suspected`, **Visual review required**, with no exclusive-cause claim
or researcher review. New Atlas assessment2826 is pending integration.

- `hotlist-mixed-context-pixels-2823-20261205.json`: `02517baabe36f985b2df5d513e89c583055fa4284f6d0a2e7e8c0a7cf54d90e6`
- `hotlist-mixed-context-source-2825-20261205.json`: `2d5d6dfbe0fa858b65df14f197c4920991f2c219e443629bac8d70c266550399`
- `atlas-next-hotlist-assessment-2826-20261205.json`: `48511c68c966ac8defd5d12783fba24c898a55a5112579bbbaaa6de4016c4cc9`
