# Runtime111 pie-chart label finding

Enron `52627ce275d5bdbe445057781b8bbdfc67762d6345b0c5842face9e2c58f32c7.xlsx`, lane2 case 10970, has a retained Chart1 chart-sheet difference. Both full images were inspected. Independent RGBA audit 2706 locates all 392 changed pixels in [498,188,536,209], inside the 6% label. Both images are 966 by 590, and both measured chart areas are 724.5 by 442.5 pt. Maximum channel delta is 255, so a small color-distance threshold alone would not explain this finding.

Source audit 2707 verifies that the raw packages differ only in two worksheet parts. The rebuilt packages differ only in workbook.xml, calcChain.xml and the same two worksheets; chart, drawing, chart-sheet, style and theme payloads are byte-identical. Both rebuilt packages are preserved separately.

The sheet-bound relationship audit 2708 resolves Chart1 -> xl/chartsheets/sheet1.xml -> xl/drawings/drawing1.xml -> xl/charts/chart1.xml. That actual chart part is identical in original and SheetShrink, SHA-256 `1a6eb196f4aec75f125c4881215c2a6b60b74af2409300370bba85606a46733a`. Its references are Sheet1 I3, H4:H5 and I4:I5. Its number format is explicitly 0%, sourceLinked=0. Other embedded chart parts are not substituted for this mapping.

The evidence supports a suspected label-rendering/position difference, without proving an exclusive cause or harmlessness. Keep **Visual review required**, researcher_reviewed=false. No new confirmed producer regression or automatic chart waiver is claimed. Raw full images remain retained.

Proofs 2706/2707/2708 are under `J:/deltasieve-work/post-icde2027/paper-aligned/`. Saved packages are under `I:/deltasieve-work/post-icde2027/pie-chart-10970-state-evidence-2707-20261205/`.
