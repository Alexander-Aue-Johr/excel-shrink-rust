# Uinta Data2: trailing-row geometry differences

Local investigation; not published or researcher reviewed.

Case 17796 compares `2016 Uinta Basin PC Study Summary_122016_804516423572.xlsx`, original SHA-256 `8045164235729c1acd7b9fb809e10cf075e5b134f03799903a71b471d7af9322`, candidate `3f8d8076f5ae979d17e0f8bf3b0d3a384f6e1663c961c8bf345f6f5cbf7fb921`, with native capture policy v69/runtime80. Both native and retention jobs closed with zero active descendants.

Seven Data2 worksheet pairs differ in image height. In all seven, the common top-aligned rectangle is exactly pixel-identical. Additional strips contain only white, RGB(242,242,242), and black; the reduced previews show vertical bands/lines, not text. The common-coordinate result does not establish whole-sheet or print-layout equivalence.

Both source worksheets end their serialized value/formula elements at row183. Original trailing rows carry explicit 80.1pt heights; candidate omits some trailing rows and retains the sheet default of51pt. Candidate rows230–260 still contain11 explicit records, versus31 in the original: this is not blanket removal of every trailing row. These actual geometry changes must not be called chart rendering noise.

The Data2 sheet has only a printer-settings relationship, no DrawingML/VML relationship. Its four merges end at row28; no conditional-formatting ranges, data validations, or workbook defined names explicitly referencing Data2 were found. Other sheets' chart dependencies and print/pagination effects are not proven absent. Printer settings remain relevant to any broader claim.

Keep the raw differences and label Visual review required. No researcher review or harmlessness waiver was recorded. Next determine whether the intended preservation contract includes the trailing lined blank area and pagination before changing either producer retention or validator exclusion rules.

Evidence: local logs `case17796-source-frontier-audit-241-20261202.json`, `case17796-object-frontier-audit-242-20261202.json`, `case17796-native-pixel-audit-242-20261202.json`, and reduced analytical preview `case17796-preview-241-20261202.jpg`. Original retained evidence was not modified.
