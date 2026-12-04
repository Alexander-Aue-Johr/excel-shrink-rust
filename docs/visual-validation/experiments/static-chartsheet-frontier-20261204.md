# Static chart-sheet package frontier: tested candidate not admitted

Local investigation, 4 December 2026. Production runtime108 and source remain unchanged.

Five retained current pairs initially report an unsupported xl/chartsheets relationship part for every chart. A read-only ZIP census found all chart-sheet payloads and relationship payloads identical between their saved Original and candidate. Other raw static parts differ only in workbook.xml; production has a separately qualified workbook-metadata identity rule, so raw workbook inequality alone was not treated as a definitive cause.

A private copy of the exact admitted column-candidate source (622 checksum-bound files) was made on I:. Only chart_dependencies.rs changed. The candidate includes chart-sheet parts in the shared byte identity, retains relationship validation, and still requires captures for chart sheets themselves. It does not infer a chart-sheet dependency graph or ignore changed chart-sheet bytes. The working repository source and live runtime were not edited.

The focused suite passed six tests, with the environment-dependent real-pair inspection test initially ignored. The new fixture verifies equal static chart-sheet parts permit the existing embedded-chart proof, while changed sheet bytes, changed relationship targets, external relationships, and a chart-sheet inventory entry retain captures. Existing value/style/hidden-row/theme/cache/unknown-reference tests remain green. All owned test jobs closed with zero active descendants.

The ignored production-gate inspection was then explicitly run for each of the five real saved pairs, using frozen snapshots and actual measured chart inventories. It skipped zero of21 charts: cases009755 and016720 next reject xl/comments1.xml; cases007898 and025378 next reject xl/ctrlProps/ctrlProp1.xml; case027866 rejects changed package/theme/format/string/workbook dependencies. Thus removing the first package frontier alone offers no observed capture reduction for these examples. No candidate binary was built or admitted, no production queue was restarted, and no unknown part family was broadly whitelisted. Existing pixel findings remain unchanged.

This result narrows the next investigation; it is not evidence that all conservative captures are necessary, nor permission to suppress them. A future useful extension needs a closed dependency argument and counterexamples for the actual remaining frontier, followed by real-pair and native qualification.

## Local evidence

- `J:\deltasieve-work\post-icde2027\paper-aligned\audit-chartsheet-dependency-frontier-2365-20261204.py` — SHA-256 `e0e6aabb6189bc12f593d9fb7c55e6d61c830a778b72124e75e1b0efda34b1f5`
- `J:\deltasieve-work\post-icde2027\paper-aligned\chartsheet-dependency-frontier-2365-20261204.json` — SHA-256 `fea3b6b46f7faca0e95718d949292989ef8b3ef4cebb57e88f4ed4612f80c8c6`
- `J:\deltasieve-work\post-icde2027\paper-aligned\chartsheet-static-candidate-preparation-2366-20261204.json` — SHA-256 `9f101a63ba5ab1f247cad1854b53316a1ac4f01d4c80a3af5c41a2aa1931f5b7`
- `J:\deltasieve-work\post-icde2027\paper-aligned\chartsheet-static-source-stage-2367-20261204.json` — SHA-256 `5e769730f62a2845572222f2f6ed773f494310b1d5237c79f44638ec05b2927f`
- `J:\deltasieve-work\post-icde2027\paper-aligned\test-chartsheet-static-candidate-2368-20261204.py` — SHA-256 `7a75eb120102b5f248ce1b4c46bb3c0c30c0599f75a9ebad2a9fea7f282c0e7a`
- `J:\deltasieve-work\post-icde2027\paper-aligned\chartsheet-static-test-proof-2368-20261204.json` — SHA-256 `5882a2a3045433f6874fb567ee70ced044f032563015244d33708bba000bba6d`
- `J:\deltasieve-work\post-icde2027\paper-aligned\replay-chartsheet-static-candidate-2369-20261204.py` — SHA-256 `b0a2a77ace942b94ac29c2b81ec147c6f0d48bd5469b7effe01c49e434b18ad2`
- `J:\deltasieve-work\post-icde2027\paper-aligned\chartsheet-static-real-replay-proof-2369-20261204.json` — SHA-256 `2bb1a50c11f941d7612571f4a4d27f1a39cf3a929c95ce695e6f95bcce549c81`
