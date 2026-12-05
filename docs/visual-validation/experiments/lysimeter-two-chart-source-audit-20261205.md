# Lysimeter: two one-pixel chart findings with source checks

The historical Data.gov Bushland sunflower lysimeter comparison recovered in R50 has two findings on `2009 E Sunfl. Lys 15MinCharts`. Chart 13 and Chart 18 each differ at one pixel near an axis label, with maximum channel deltas 32 and 28. Both image pairs are 486 by 345 and native chart geometry agrees. No small-pixel waiver is applied.

Workbook and drawing relationships resolve the charts to `xl/charts/chart37.xml` and `xl/charts/chart42.xml`. Their complete raw chart payloads, including cached series data and explicit sourceLinked=0 axis number formats, agree between original and the current SheetShrink output. The entire raw style part is also byte-identical.

A streaming audit checked 70,846 directly referenced source coordinates: 70,078 on `2009 E Sunfl. Lys 15-Min` and 768 on `2009 E Sunfl. Lys VLookup15Min`. Every selected coordinate is present on both sides. Serialized cell payloads after removing style indices and resolved stored cell XF definitions agree. Column definitions agree. The first source sheet's row attributes agree; 384 rows on the second sheet differ only in the spans hint, 1:59 versus 1:56. Their default font definitions agree. No changed row height, row font or dyDescent was observed in those selected rows.

This supports a rendering suspicion, not an exclusive cause. Raw input checks do not certify every saved-state or indirect dependency. The two retained pixel findings remain Visual review required; no researcher review was assigned. A pending source-backed annotation is prepared for a future Atlas snapshot. Atlas046 remains unchanged.

The bounded source audit closed successfully with no remaining owned processes. Native workers continued throughout. This investigation changes neither capture selection nor pixel verdicts.

## Evidence bindings

Under `J:/deltasieve-work/post-icde2027/paper-aligned/`:

- `two-lysimeter-chart-pixel-audit-2914-20261205.json` — SHA-256 `91f1d8ed4edf647a1818b3ff40177635403e12e196c32895c3977f57b3442b4c`.
- `lysimeter-chart-source-audit-2915-20261205.json` — SHA-256 `b835046dc37ebfbc8d36ce4abfd8d1313f52769d0f69804c76a90af9c30f8b2a`.
- `lysimeter-source-row-attribute-audit-2917-20261205.json` — SHA-256 `e62fecf5f452784c9f513591066612c5d0408ad3016bb3a83f031de80459d108`.
- `atlas-next-lysimeter-source-assessment-2918-20261205.json` — SHA-256 `3364947801fd343a803fe31b517497e5776ea5cc376637606a53a90fbe37a39d`.
