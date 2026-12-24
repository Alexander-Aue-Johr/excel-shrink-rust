# Repeated Competitor Table findings: two exact images in both directions

Status: review workload grouped; explanation unproven. Local draft, not published.

A frozen audit of completed findings in the two current native-80 batches found 113 paired image observations across 71 completed reports, represented by 57 distinct ordered image pairs and their geometry/rendering/waiver flags. The earlier audit 287 omitted comparison-local worksheet records; corrected audit 288 explicitly supersedes it and includes those records. These are bounded snapshots of two batches, not corpus totals.

The largest two groups contain 30 and 25 worksheet observations on `Competitor Table`. Their two exact image hashes are reversed between groups:

- `e2ba4a2e77671502eaf886bbd8881048996d32d2aea619c253b9ed325894abd2`
- `2c604160b18ba66b20f760a14d4c35cf6bc6cc36bec67915cba77f3abd4796bd`

Both images are 1168 by 638 pixels. They differ in four pixels at the red/blue boundary of a pie-chart sector, within `[520, 619, 524, 620)`; the maximum channel delta is 25. An analytical context image and magnified edge were inspected. Native geometry, presence, rendering-status and waiver flags match within this group. Original and candidate directions remain recorded individually.

This common appearance and reverse direction suggest rasterization variability. They do not prove stochastic rendering, source-dependency equivalence, or that a producer change is harmless. A controlled repeat with identical inputs would be required to test that explanation. Small differences inside a chart are not automatically waived.

The shared assessment is **rendering suspected / Visual review required**. The researcher has not reviewed these cases. `competitor-shared-review-evidence-290-20261202.json` preserves each of the 55 receipt hashes, original/candidate identities, report hashes, and image directions. Pending Atlas annotations reference that shared evidence while retaining each workbook's separate observation. No raw image, finding or coverage requirement was removed. Atlas026 and public artifacts are unchanged.

The grouping was an investigator-generated review index; it is not currently a claimed automatic classification capability of the production pipeline. Exact image-pair grouping can reduce redundant on-image inspection, but cannot substitute for workbook-specific causal analysis. It must not be used to propagate a human-review label unless the researcher explicitly reviews the corresponding scope.
