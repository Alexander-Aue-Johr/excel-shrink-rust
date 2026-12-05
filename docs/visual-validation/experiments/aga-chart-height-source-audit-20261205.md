# AGA chart image-height difference: source follow-up

Enron `8f4c50645071ef1d4267104348f4f34b50979792d51ce12e02e4d241d60a7811.xlsx`
has a retained chart image-height difference (901x613 versus901x614). Its actual
chart payload was already proven pairwise identical; this follow-up does not
transfer the non-reproduction result from another workbook.

The plot is a chartsheet, but its source cells are on worksheet Chart. Audit2843
resolves that worksheet independently through workbook relationships to
`xl/worksheets/sheet3.xml`. All477 directly referenced coordinates agree in
stored content and resolved XF definitions within both input pairs; nine are
absent on both sides. Across the worksheets,91040 raw common cells and90775
rebuilt common cells have unchanged stored XF definitions. Common row XF
identities, column definitions/styles and other parsed style sections also agree.
These checks do not certify every deleted-cell effect, effective inheritance,
conditional-format dependency or native layout cause.

The full native pair was viewed earlier; this follow-up adds source evidence.
The report/sheet assessment remains `rendering_suspected` and **Visual review
required**, with no researcher review, exclusive-cause proof or pixel suppression.
This exact workbook has not yet been repeated. Atlas045 and prior evidence are
unchanged. The bounded source audit returned zero with no active owned process.

Evidence base: `J:/deltasieve-work/post-icde2027/paper-aligned`.

- `aga-chart-source-inheritance-audit-2843-20261205.json`: `ff483047cbcb5ac97b7400e7686d40a6aa00a3eefc24188b897dc6043a2a33ea`
- `atlas-next-aga-source-assessment-2845-20261205.json`: `aa6aba9f5f37c952d3993bd21a770672e47ad1d38358fe27d3ee57f2dc7d1b7d`
