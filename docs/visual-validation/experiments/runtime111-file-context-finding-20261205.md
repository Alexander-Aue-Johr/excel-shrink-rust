# Runtime111 file-context finding

Enron `46747210c94b596fe6a92c01c46b5420264d1f8478131ad714b315c24b5938b1.xlsx`, case 9606 in runtime111 lane2, produced two worksheet differences. All four full images were inspected. Both show a changed file-path string at their bottom edge.

Full RGBA comparison (proof 2661) locates every changed pixel in the following boxes, expressed as left/top/right-exclusive/bottom-exclusive:

- Notes and Assumptions: image 1285 by 1593; 696 changed pixels; box [865,1582,1145,1590].
- Summary with Project Scope: image 1015 by 1218; 481 changed pixels; box [829,1207,1015,1214].

Both original and SheetShrink input packages retain identical `CELL("filename")` formulas and cached values at sheet1 C52 and sheet2 D67 (proof 2662). Native full rebuild runs in separate temporary files, explaining a plausible file-context change. This is not a chart finding. A complete causal pixel attribution has not been established, so retain **Visual review required**, researcher_reviewed=false. No true SheetShrink regression or harmlessness waiver is claimed.

Evidence: `J:/deltasieve-work/post-icde2027/paper-aligned/runtime111-file-context-pixels-2661-20261205.json` and `runtime111-file-context-source-2662-20261205.json`. Original report and images remain at `I:/deltasieve-work/post-icde2027/production-v111-worker2-batch0001-resume-20261205/case-009606/retained/`.


## Four further worksheet findings (cases 9766 and 28580)

All eight full images were inspected. Independent complete RGBA comparison 2700 locates every changed pixel in the path-text footer; every pixel outside the reported box is identical:

| Case | Worksheet | Source formula cell | Changed pixels | Difference box |
| --- | --- | --- | ---: | --- |
| 9766 | Consol | B70 | 1545 | [623,1118,848,1128] |
| 28580 | 2001 | A38 | 2468 | [637,676,945,689] |
| 28580 | 2002 | A62 | 2468 | [637,1084,945,1097] |
| 28580 | 2003 | A70 | 2468 | [637,1220,945,1233] |

Source/saved-value audit 2701 verifies identical original/SheetShrink `CELL("filename")` expressions, formula attributes and source cached values at those four cells. After native rebuild, their strings differ only by the staging directory; both retain [one.xlsx] and the same sheet-name suffix. These CELL expressions omit a reference; the observed saved strings in all three year sheets show the suffix 2001 on both sides. Do not misreport that observed context string as a changed worksheet name.

In Consol the only additional cached-value difference among cells present on both sides is B71, whose saved formula is NOW() in both states: 46361.274673611108 versus 46361.274677083333. Its displayed minute is unchanged, and the changed-pixel box excludes that timestamp. The year sheets have no additional cached-value differences among cells present on both sides. Missing/deleted cells are not silently equated by this value census.

These facts support file-context explanations rather than a newly confirmed SheetShrink regression. They are individual-case evidence, not a new general waiver rule or exclusive causal pixel proof. Keep Visual review required and researcher_reviewed=false. Full raw findings and images remain retained; the current Atlas044 snapshot has not been silently updated.
