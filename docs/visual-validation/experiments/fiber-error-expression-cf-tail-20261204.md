# Fiber workbook: error-expression CF extends the live capture tail

Local investigation, 4 December 2026. Runtime108 remains unchanged; no capture omission is admitted.

The active Data.gov comparison Figure 4 three month exp lung fiber data Gavett 2016 PFT_73f1cde76dfa.xlsx (queue33931, worker2 batch0004) expands fibers per tissue to row1,048,576 although the saved worksheet dimension ends at AY193. Its far-reaching conditional-formatting block contains a single expression rule with formula #DIV/0!, dxfId7, priority7. The saved Original and SheetShrink rule declarations agree. Other CF blocks on that sheet have finite ranges.

Read-only inspection preserved both saved rebuilt workbooks, both pre-save staged workbooks, selection inputs and a bounded live telemetry snapshot under fiber-cf-tail-diagnostic-2371-20261204. These copies bind exact hashes and remain available if ordinary scratch cleanup later runs. They are diagnostic states, not substitute Originals or new validation outcomes.

The unchanged XML/CF/layout selection rules were replayed on these saved states using the isolated source from2367; only chart-sheet package handling differs from the admitted baseline and this workbook has no charts. Offline results show612 cell candidates,17,091 total candidates and16,389 pre-native grid tiles. The far-reaching error-expression rule is captured because format-string-theme-or-workbook-context-changed; it reports zero changed inputs and zero formula-input observations. The blank-tail guard currently accepts only narrow cellIs equality forms and therefore includes the full CF extent. The live native partition separately reports3,075 candidates. These are distinct planning/partition counts, not interchangeable capture totals.

At419 seconds of the current attempt, telemetry still showed an active paired capture batch, capture_success_sequence1140 and candidate_count3075. This is an observed in-progress sample, not the final runtime or total captures. The active comparison has not been terminated.

A possible next rule is to recognize only structurally closed, always-inactive error-expression CF rules separately from input-independent rules that can still apply (for example row parity). Such a rule must retain unknown syntax, active or finite non-error CF, actual cell changes, base formatting, geometry and native guard requirements. The full-tail extent and the CF context fallback both need examination; changing only one may not reduce captures. Native positive/negative fixtures and a repeated real comparison are required before admission. No error-expression inactivity is yet used to waive this case.

## Evidence

- `J:\deltasieve-work\post-icde2027\paper-aligned\fiber-cf-tail-diagnostic-preservation-2371-20261204.json` — SHA-256 `3baf6b05bce3a87b3bf3d887ce29c97e3dfddf0ec07499b83f34c4490b06c78b`
- `J:\deltasieve-work\post-icde2027\paper-aligned\replay-fiber-cf-tail-selection-2372-20261204.py` — SHA-256 `defb1db6950b363ba0cc2ebd6867dcdefe9e2913d3b7f205cc4c8739c48e1465`
- `J:\deltasieve-work\post-icde2027\paper-aligned\fiber-cf-tail-selection-proof-2372-20261204.json` — SHA-256 `7a110d87f3319b5d95447b8805f2af2b9d5f65ccfa229895164663c22ea0db16`
