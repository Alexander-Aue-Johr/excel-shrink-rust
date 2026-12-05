# Runtime111 AGA chart geometry finding

Enron `ca563d5626a8d1d58e8af7c07a1128ab2ffc6c2c0dbfb561b0023d5f1704efa6.xlsx`, lane2 case 25133, has an AGA Gas Storage Data chart-sheet difference. Both full images were inspected. Pixel audit 2722 records sizes 901 by 614 versus 901 by 613, 18764 changed common-area RGBA pixels, maximum channel delta 255 and box [0,93,901,613]. Measured chart size changes from 675.721181/460.096142 pt to 675.75/459.75 pt. This is a genuine captured geometry difference; its source is not established.

Input audit 2723 finds changes in three worksheet parts only. The actual Chart1 relationship chain is resolved independently for original, SheetShrink and both rebuilt files; the mapped chart payload is byte-identical across all four packages. Native saved states additionally differ in styles.xml, workbook.xml and calcChain.xml. Both rebuilt packages are preserved.

Style audit 2724 explains the style-table difference precisely: original cellXfs has 55 entries, candidate has 54; removing original entry 28 makes the remaining XF definitions exactly identical in order. All other style sections are identical. That removed XF is referenced in the original by five cells Q64:U64 in sheet3.xml. Across 90766 cells serialized in both saved packages, their referenced XF definitions are identical. This check does not resolve inherited row/column formatting, deleted-cell effects or native chart layout causality; it is not a blanket style/rendering waiver.

Keep **Visual review required**, researcher_reviewed=false. The similar earlier case 5398 did not reproduce in two role-order repeats, but that result is not transferred as exclusive proof for this different workbook. No confirmed producer regression or automatic acceptance is claimed.

Proofs 2722/2723/2724 are under `J:/deltasieve-work/post-icde2027/paper-aligned/`. Saved packages are under `I:/deltasieve-work/post-icde2027/aga-chart-25133-state-evidence-2723-20261205/`. This case is newer than the frozen R39 snapshot and is not painted into Atlas045 without a matching report binding.
