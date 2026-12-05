# Runtime111 chart-sheet geometry finding

Enron `23af471687d08993663204622ce1481fd4764d10f8f83c36fa77dbf9e36164f9.xlsx`, runtime111 lane2 case 5398, has a retained Chart1 chart-sheet difference. Both full raw images were inspected. Because their backgrounds are transparent, an additional unchanged-pixel white-background composite was generated solely for legible inspection and viewed; it is not replacement evidence.

The original capture is 901 by 614 pixels and the candidate is 901 by 613. Their common area contains 61669 changed RGBA pixels, maximum channel delta 255, bounding box [23,66,899,594]. The measured chart geometry changes from width/height 675.862047/460.344803 pt to 675.75/459.75 pt. This is not a tiny-pixel-only finding and is not waived as chart antialiasing.

Input audit 2696 finds that SheetShrink changes only xl/worksheets/sheet1.xml. Twenty-one cells are removed; the remaining serialized cells are unchanged. Saved-state audit 2697 preserves four exact pre-save/rebuilt packages. Between the rebuilt states, only workbook.xml, calcChain.xml and sheet1.xml differ. All chart, chart-sheet, drawing, style and theme part payloads are byte-identical. Workbook.xml differences are the temporary absolute path and revision document ID; no differing chart geometry is serialized there. These facts constrain the investigation but do not establish exclusive pixel causality or prove harmlessness.

Keep **Visual review required**, researcher_reviewed=false. No confirmed producer regression or rendering waiver is claimed. A controlled repeat remains necessary to distinguish file-dependent behavior from transient native chart geometry.

Evidence under `J:/deltasieve-work/post-icde2027/paper-aligned/`: source audit 2696, saved-state audit 2697 and full-pixel audit 2698. Preserved packages and derived white-background comparison: `I:/deltasieve-work/post-icde2027/chart-sheet-5398-state-evidence-2697-20261205/`. Raw report/images remain in the original retained case directory.
