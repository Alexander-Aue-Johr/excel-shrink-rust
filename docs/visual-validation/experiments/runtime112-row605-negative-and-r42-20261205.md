# Current-method row 605 negative and R42 real-input reuse

The ordinary comparison on admitted runtime 112 detects the second historically confirmed regression. The retained unsafe Destatis output and its restored counterpart differ in exactly one worksheet payload (`xl/worksheets/sheet15.xml`), and within that payload only row 605 attributes `s="65" customFormat="1"`. The retained bad ZIP bytes are SHA-256 `f52c5d4d711db6929bfb765de005156114361c920b7b061f79fb7c710a2ca6b2`; the old restored counterpart is `87659d5016d784d7a6c7f06e1217d3871ca797ef73f547afd72142245aa29877`. No claim is made that this ZIP byte identity equals another historical container variant. Its exact row-header restoration was freshly verified.

The row's fixed height remains 29.1 points. The restored default font context is Calibri 11; the promoted XF uses Arial bold 10. The negative control uses those two old cleaned inputs, not a newly introduced producer defect. It does not force an external reference plan.

## Native observations

- Isolated row 605 negative 899601 completes in 142.22 s. The ordinary planner selects the broad logical row `A605:XFC605`, which becomes 256 grid captures per partner. Exactly one pair differs, `21321-10!A513:BL605`, with 10,365 changed pixels in bbox `[3,1900,4055,1914]`; native range geometry is equal. The two unresampled bottom 90-pixel crops were viewed and show the total-row text baseline change. These crops show the first 2,000 horizontal pixels; raw full images are retained.
- Actual corrected producer 899602, against the unmodified corpus original, completes in 50.14 s with 11 captured pairs and no differences. This is the complete ordinary targeted workflow for that pair, not a claim that every worksheet pixel was rendered.
- Independent image qualification covers all 267 pairs through full decoded RGBA identities. Identical encoded-image hashes reuse an independent decode; 58 distinct encoded images were decoded, rather than repeatedly decoding identical blank contexts. This introduces no threshold or pixel waiver.

The timings involve different input pairs and different capture plans. They are not a before/after speedup measurement for a new selection algorithm. The broad row negative remains a potential optimization target, but no narrower unpainted-tail proof was implemented or claimed. Fixed row heights and row-font context remain separate obligations; equal height cannot waive the baseline difference.

Regular lane 1 stopped with 46 closed receipts and resumed its 3,784 unstarted assignments as runtime 112 batch 0002 after both private jobs closed. Lane 2 continued. The runtime 112 binary, capture method, guards and profile helper remain unchanged.

## Explicit real-input cohort qualification

Two successful real-input controls were subsequently qualified for reuse, independently of their diagnostic receipt labels: the actual corrected Destatis file above, and Enron `4fb02836a437805b4375a579effeba98b804225be6f1090c5b13847d37b18a3a.xlsx` from the readiness-only candidate. The latter was executed before that unchanged runtime was admitted; this retrospective admission is explicit. Both pairs match the named cohort's exact original/output hashes and resolved source paths, complete ordinary workflows, retained bundles and pixel proofs. Twelve corrupt name/corpus/input/path mappings are rejected. Deliberate negative variants are excluded. Original receipts and their diagnostic names remain unchanged.

R41 to R42 attaches these two observations while preserving previous histories. Both target rows move from pending payload reuse to current native completed without differences. R42 has 10,908 current native no-difference rows; all 40,600 cohort rows remain present. The integration's generic frozen-queue wording refers to the frozen private control assignments here, not to an execution created by reconciliation. No new native runs were performed by mapping or integration. The negative-control proof itself supplies no automatic corpus credit or researcher review.

Neither real pair is present in the two currently running regular queues, so no queue was rewritten to remove it. Future supplemental assignment must use R42 or later to avoid repeating these qualified observations. Atlas045 remains the verified R39 snapshot; it was not repainted or published.

## Evidence bindings

Base: `J:/deltasieve-work/post-icde2027/paper-aligned/`.

- `row-font-offline-controls-2777-20261205.json` — SHA-256 `327d3db5335ce1368fab573788267f0f11d9690cabedf2279a7fd93e568cd7d5`.
- `qualification-worker1-row605-2778-20261205-summary.json` — SHA-256 `ce8514886ddfbb71e0ef8b06a45450a34cf234a4f27039d1abcea0b8d3457937`.
- `row-font-current-native-proof-2780-20261205.json` — SHA-256 `5d7868077436a9be5964c120f7e6b6ca70a5ffcb2563edabcd0f0fa3675e72e0`.
- `qualified-real-input-controls-2783-20261205-summary.json` — SHA-256 `79ed0bba62d96ace48f1a64ce21af88c8ee92da18eacf0311dc45eb6ca4b2f18`.
- `current-native-property-integration-2785-20261205.json` — SHA-256 `60d0f60905a11c6a7b55346048f0c20170f082c7d955aa96e90732d4f742a4ac`.

R42 matrix SHA-256: `7fab291797dd46a50559a6630a510bfe11f0dd15bf2f60c76fa868e27d767187`. All changes remain local.

## Wide capture influence audit

Fresh source inspection2811 found1137 stored cells in row605. Nonempty cells
end at AS605, but1095 other cells use styles73/74. Both styles have visible thin
bottom borders; style74 additionally has a thin right border. The existing
visual extent to XFC is therefore not merely an inflated dimension attribute.
There are no conditional-format ranges or drawing relationships in this sheet;
its recorded merges are near the header and do not intersect row605.

The row style change itself switches the default font/number format/alignment;
local cell formats and possible inherited row baseline effects must be treated
separately. Cropping to the last nonempty cell alone would ignore actual painted
borders and is not an admitted optimization. The current complete plan and
known-negative result remain unchanged. A future narrow plan needs an explicit
proof for unchanged painted geometry as well as native row-font sensitivity,
not a last-value-cell heuristic.

- `row605-capture-influence-source-audit-2811-20261205.json`: `0dd849e72b6d6a6a2f112559a5614be5c1356b6dbc0de4ff0ff9706101833fa8`
