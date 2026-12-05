# Current-runtime E4 source-format negative control

The admitted runtime 111 still detects the previously confirmed chart-format regression through its ordinary deterministic comparison workflow. No forced reference plan, chart activation, timeout increase or pixel threshold was used.

The Enron workbook is `f12f0da65c6ebc94d62c92a5761c70b0f0f5788a86753e4a0eec230a420b35fc.xlsx`. A private negative was made from the current producer output by removing only `<c r="E4" s="20"/>` from `xl/worksheets/sheet1.xml` (Payoffs & MR Analysis). Every other ZIP payload was independently checked identical. The unmodified original was the reference in both controls.

- Negative 899401 completed in approximately 34.07 seconds and detected the embedded Chart 2 change: 1,585 differing pixels. Full images were viewed; axis labels changed from `1,2000` to `1,2`.
- Corrected current-producer 899402 completed in approximately 34.07 seconds with no reported differences. Chart 2 was actually captured on both sides and independently decoded equal, rather than merely excluded by dependency analysis.
- All 18 paired chart/worksheet images across the two controls were independently decoded as full RGBA arrays. The observed equality/differences agree with the recorded pixel flags. Native and retention receipts all have exit 0 and zero remaining owned processes.

This confirms the specific known negative remains detectable after the chart-export method change. It does not prove all chart-format dependency cases, automatic causal attribution, or that small chart differences are harmless. These private controls supply no corpus credit and no researcher-review label. The fixture intentionally reproduces an old failure; it is not a new regression in the current producer.

Regular lane 1 stopped at a verified boundary with 147 closed receipts, then resumed only its 3,846 unstarted assignments as batch 0007. Lane 2 continued. Batch 7's first preflight refused because a historical terminal controller PID existed; by the follow-up identity inspection that PID was gone. No birth identity was obtained, so PID reuse was not asserted as proven. No guard was changed and no process was killed. The unchanged launcher subsequently passed its original guards and started the expected next assignment 5559. A proposed guard-edit script refused before writing any backup or proof; those artifacts are absent.

## Evidence

Base: `J:/deltasieve-work/post-icde2027/paper-aligned/`.

- `e4-format-negative-fixture-2733-20261205.json` — SHA-256 `8a5f330df16c9fbd5ec6b874b1f2fd4273422dcb647a42bc3fd7bc2dc535032e`.
- `qualification-worker1-e4-format-negative-2734-20261205-summary.json` — SHA-256 `329f1e53f81ac1386dcdbb9c5e17715bc8483451baf01e00bae8186e867fa778`.
- `e4-current-runtime-native-proof-2737-20261205.json` — SHA-256 `3663fb352eaa600d0e7af4a1b08ed68256a4f83848e26519a620468984131ab2`.

The historical row 605 font-promotion negative still requires a separate current-runtime recheck; this chart control does not cover it.
