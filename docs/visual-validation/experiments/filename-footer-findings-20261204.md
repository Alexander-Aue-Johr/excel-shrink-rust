# New filename-footer findings in native runtime97

Status: saved-value dependency diagnostics and retained pixels inspected. Findings remain **Visual review required**. Local only; no producer fix or human-review label.

Two newly completed Enron comparisons report worksheet differences outside charts:

| Workbook | Worksheet and cell | Observed dependency |
| --- | --- | --- |
| `5890b8c03357a44677fe050b28e4eafd17a3c7f953eebf49b0ae35546baffbb2.xlsx` | `Exec Summ!A42` | `CELL("filename",A41)` |
| `9b37c8ad612ea70f314043c62496a03f24ec301392be602ebff2ee6be03b4016.xlsx` | `June 19 deferral!B37`, `June 7 deferral!B37`, `May 8 deferral!B37` | `CELL("filename")` |

The saved-state formula diagnostic finds one changed value with a filename-environment dependency in each affected region. Original and transformed states use different temporary directory names. The second workbook's unqualified `CELL` expression returns a filename string ending in `Summary`, including when the expression appears on a deferral worksheet. This observed Excel result is retained rather than reinterpreted as a direct reference to the current worksheet.

The exact pixel audit reports 1,881 changed pixels in `Exec Summ`, within x556â€“854/y834â€“843. Each deferral region has 1,715 changed pixels within x575â€“851/y732â€“741. All pixels outside those rectangles match and image dimensions agree. These relatively large black/white differences are text differences, so a small-channel-distance chart heuristic would not explain them.

Both full `Exec Summ` images and both full `June 19 deferral` images were inspected by the assistant. The differing strips contain the temporary filename footer; the financial tables remain unchanged outside the measured rectangles. The `June 7` and `May 8` statements above are pixel/dependency measurements, not claims of separate full-image inspection.

Evidence: runtime97 lane1 batch0001 case011733 and lane2 batch0002 case019503, their retained reports and closed native/retention receipts. The checksum-bound measurement is `current-native-findings-audit-1475-20261204.json`, SHA-256 `47b0cfd9acc772b4d14f5944a718b1d1e826cc9bc14be77515fb0aca4c64d497`, in the local validation log directory.

Dependency detection, image measurement, visual interpretation and causal control are separate. No common-filename counterfactual has yet been run for these two specific workbooks. The formula diagnostics explicitly retain `exclusive_cause_proven=false`, and neither raw differences nor researcher-review status has been changed. Earlier common-context controls for other workbooks do not automatically qualify these cases.


## Additional runtime106 findings

Seven further Enron workbooks have fourteen worksheet pixel findings bound to
saved filename dependencies. Six are variants of `Citizens-Draft`, with one
`CELL("filename")` result at A44 per workbook. Their changed pixels occupy
rectangles x385–596 / y760–766, with 404–575 changed pixels. The seventh,
`4aaf035151534c2981ce45922323beb1a49f8a119684aff15ea5394ba27f5e8d.xlsx`,
has eight affected monthly sheets. Each has 1,367 changed pixels in its
filename footer. Its July sheet additionally has a changed `NOW()` cached
value; all measured image differences are nevertheless in the footer, not at
that formula's display location.

All fourteen image pairs have equal dimensions. Independent RGBA decoding
localizes every changed pixel to the recorded footer rectangle. The full
`Citizens-Draft` case013947 and April case010108 comparison images were
inspected by the assistant. The other twelve regions were measured and their
saved formula diagnostics checked; this does not assert twelve further
full-image inspections.

The bound audit is `new-filename-dependencies-1907-20261204.json`, SHA-256
`fc8ef466e69abdf046a3a6634bbec2442173e39665754058e5148b5e88781be7`.
It binds the native receipt, report, saved dependency explanation and independent
pixel/extent measurements for every region. Full workbook identities and paths
are retained there. Measurement sources are the native106 lane1 batch0006 and
lane2 batch0004 packages and `new-findings-pixels-1905-20261204`.

These are environment-dependency explanations with localized image differences,
not an exclusive causal certificate. No common-filename counterfactual was run
for these seven workbooks. All retain **Visual review required**, with
`researcher_reviewed=false`; raw findings and coverage obligations are unchanged.
