# Profile worksheet: small pixel differences, not a blank capture

Status: three native diagnostic comparisons completed and their retained bundles qualified. Raw findings remain pending visual review. Local only.

The Data.gov workbook `2015-patient-discharge-data-pivot_c55d49146af7.xlsx`, worksheet `Profile`, produced a finding for `A1:M128` in runtime94 lane2 batch35, case031846. Both images are 1167 by 2079 pixels. An earlier assistant interpretation described the transformed image as entirely white. That interpretation was incorrect: reopening the exact retained image shows the complete hospital discharge report. The initial audit's own nonwhite-pixel counts also contradict a blank image. Neither the source images nor the raw comparison report were changed.

The original retained pair differs at six pixels, with a maximum absolute RGBA-channel difference of one. Their bounding rectangle is x695–742, y164–187, within the pie-chart area. Both images contain 182,012 nonwhite pixels. The independently exported embedded chart was reported equal. Saved populated-cell coordinates and resolved explicit format signatures match for all 324 populated cells; this is not a proof of every inherited or runtime layout property.

Three supplementary comparisons used the same two input hashes with isolated diagnostic runtime99. They ran on the vacated second lane after all 200 predecessor attempts and owned jobs closed, without exceeding two comparisons and four shared profiles:

| Diagnostic | Changed Profile pixels | Largest channel difference |
| --- | ---: | ---: |
| Actual original/SheetShrink pair repeated | 2 | 1 |
| Input sides reversed | 0 | 0 |
| Original against a ZIP-comment-only copy | 0 | 0 |

The original-only control's complete ZIP entry payloads match the original; only the ZIP comment differs. All three native and retention jobs closed with zero active descendants. Input hashes, assignments, runtime hashes and retained bundles were checked by `qualify-profile-capture-controls-1452-20261204.py`. Its proof is `profile-capture-controls-qualification-1452-20261204.json`, SHA-256 `5498002a534be9d74d5e483118ee5065cc64095c4c0bf610a4177f40e552320a` in the local validation log directory.

These observations suggest minor rendering variation. They do not prove an exclusive cause or justify a general pixel tolerance. The original finding remains **Visual review required**, with no researcher-review label. The controls supply no corpus credit and do not admit runtime99 to production. The misleading interpretation in audit1449 is superseded by proof1452; its raw evidence and numerical measurements remain available.
