# Storage Chart: original-only and candidate-only counterfactuals

Status: provisional rendering/session-variation suspicion; visual review required.
No production capture rule, raw finding, or researcher-review status changed.

The current-producer Enron comparison of
`0c27d0ba595cb0524461f8ab2bd30d9ee90bd61243a1aea89c7c5839831a44ec.xlsx`
reported one differing chart, `Storage Chart`: 8,966 RGBA pixels in equally sized
901-by-613 images. The difference spans labels and plotted lines, so its location
inside a chart is not sufficient to dismiss it.

The complete chart XML is byte-identical across both opening/save controls and
both rebuilt partners. A saved-state diagnostic expanded all seven chart
reference expressions to 209 distinct explicit cells in `AGA Storage` and found
no differences in their inspected payloads or resolved format components. No
referenced cell was missing. The chart includes a source-linked axis number
format; the diagnostic therefore inspected source formatting as well as cached
chart values. These checks are a dependency diagnostic, not a complete proof of
rendering-context equivalence.

Two independent original-only controls then compared payload-identical copies
of the actual original. Both pairs were pixel-identical and matched the actual
original image exactly after decoding PNG/WebP. They did not reproduce the
actual candidate image. Two candidate-only controls repeated the experiment
using payload-identical copies of the actual SheetShrink output. Both pairs
were also pixel-identical and matched the actual original image exactly.
Thus all eight control captures match the original image, while the actual
candidate image remains unreproduced by these four controls. This supports a
provisional rendering/session-variation suspicion rather than a stable
producer-induced difference. It proves neither random rendering nor an
exclusive cause. The actual original-versus-candidate finding stays available
for review and is not replaced by the diagnostic comparisons.

The private control containers have distinct ZIP comments and preserve all
source member payloads. Complete member maps and input hashes were checked. All four native
and retention workflows closed successfully with zero active descendants.
The controls used one existing comparison lane at closed assignment boundaries;
the other production lane continued. Unstarted assignments were frozen into
disjoint remainder queues, preserving every closed success and failure.

## Bound evidence

The external local assessment is
`J:/deltasieve-work/post-icde2027/paper-aligned/storage-chart-provisional-assessment-1725-20261204.json`,
SHA-256
`93bbc6fe4fbfdd0f1d115cd1fe94fd5c8bde704eeab3f0df90249fc4b1942c62`.
It binds the actual input identities, receipt and report, the dependency audit,
and both decoded-pixel counterfactual audits. The assessment explicitly retains
`visual_review_required`, `researcher_reviewed: false`, and
`exclusive_cause_proven: false`. Diagnostic controls grant no corpus coverage.
