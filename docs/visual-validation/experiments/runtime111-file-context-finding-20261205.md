# Runtime111 file-context finding

Enron `46747210c94b596fe6a92c01c46b5420264d1f8478131ad714b315c24b5938b1.xlsx`, case 9606 in runtime111 lane2, produced two worksheet differences. All four full images were inspected. Both show a changed file-path string at their bottom edge.

Full RGBA comparison (proof 2661) locates every changed pixel in the following boxes, expressed as left/top/right-exclusive/bottom-exclusive:

- Notes and Assumptions: image 1285 by 1593; 696 changed pixels; box [865,1582,1145,1590].
- Summary with Project Scope: image 1015 by 1218; 481 changed pixels; box [829,1207,1015,1214].

Both original and SheetShrink input packages retain identical `CELL("filename")` formulas and cached values at sheet1 C52 and sheet2 D67 (proof 2662). Native full rebuild runs in separate temporary files, explaining a plausible file-context change. This is not a chart finding. A complete causal pixel attribution has not been established, so retain **Visual review required**, researcher_reviewed=false. No true SheetShrink regression or harmlessness waiver is claimed.

Evidence: `J:/deltasieve-work/post-icde2027/paper-aligned/runtime111-file-context-pixels-2661-20261205.json` and `runtime111-file-context-source-2662-20261205.json`. Original report and images remain at `I:/deltasieve-work/post-icde2027/production-v111-worker2-batch0001-resume-20261205/case-009606/retained/`.
