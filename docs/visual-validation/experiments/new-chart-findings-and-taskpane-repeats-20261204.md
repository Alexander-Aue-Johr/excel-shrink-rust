# New chart findings and current taskpane repeats

Local evidence, 4 December 2026. No publication or researcher review.

Three current findings were visually inspected by the agent. Enron cases 009755 and 016720 share identical retained image pairs: the Chart13 pie-chart leader line moves slightly. Their saved chart XML matches; the only direct-cell XML difference among 42 examined cells is H14 style index 5 versus 4, whose cellXf declarations match. Inheritance and all dependency semantics are not thereby proven equal. Both findings remain Visual review required.

Enron e1366fa2359cd80cd4935830a807dd3c7127f54ea81a824ceb1df994460de11e.xlsx, case027866, Chart1, shows an interrupted black series curve in the first candidate image and different chart-sheet geometry. This is not dismissed because it is a chart: the saved chart XML and all 529 direct source-cell subtrees were identical. A fresh ordinary Original-versus-current-SheetShrink repeat produced no pixel or geometry difference. Its two images exactly match the first candidate pixels, while the first Original image has a different extent. Rendering/session variation is suspected, but the historical finding and Visual review required remain; exclusive causation and human review are not claimed.

Two historical runtime106 failures (19e8e27e4c821b730b9ac9df39eaa4ef5b6075338b8c15acd3488e2d498bd6c0.xlsx and 1d54a6b7a322e62b8b4ca396220d21d98ee7774253116e9cce7c365377ac1812.xlsx) reported taskpane package targets leaving the package. Their current ordinary runtime108 repeats both completed without visual differences after the previously admitted resolver correction. Closed job counters are zero for all three repeats. Matrix admission remains a separate evidence check.

Lane 1 stopped at a comparison boundary while lane 2 continued. Its closed prefix contains four no-difference results and one recalculation failure: 01d683c460e69859f098f5c4a1587bb51a588584e48c681d593a5b59c6de8b5d.xlsx did not answer recalculate within 180 seconds (204.19 seconds for the whole attempt). That failure remains open. After the three priority repeats, lane 1 resumed its 4,686 unstarted assignments as batch0012 under the same runtime, producer, reserves and four-profile pool. No concurrency increase or capture omission was introduced.

## Local evidence

- `J:\deltasieve-work\post-icde2027\paper-aligned\audit-current-chart-sources-2346-20261204.py` — SHA-256 `e6683b7f8544a399ec4f189d9f3b33a4ca749e67cf6366274bf8466a0b9c6d56`
- `J:\deltasieve-work\post-icde2027\paper-aligned\current-chart-source-audit-2346-20261204.json` — SHA-256 `d6a64d4a2ab1e10a8b7f8015e140880ff0d846c456dabbc382ac24f7b0473055`
- `J:\deltasieve-work\post-icde2027\paper-aligned\failure-chart-retry-preparation-2347-20261204.json` — SHA-256 `4b4a105ec86bfeb17e80672c36a0d675e00a1020f3f2c0274b7915c99f97a0f3`
- `J:\deltasieve-work\post-icde2027\paper-aligned\resume-after-failure-chart-retries-2348-20261204.json` — SHA-256 `00a1a7b9ff270c1e8fae70dcf779c8a5bca82bb298555f88fcb27c0ff5c6dcf8`
- `J:\deltasieve-work\post-icde2027\paper-aligned\chart-repeat-pixel-correspondence-2349-20261204.json` — SHA-256 `9157fa8b15882f793cb25f3fbc3f1a09c6047b5f8fa36a5accdf6e625f96cc9f`
- `J:\deltasieve-work\post-icde2027\paper-aligned\failure-chart-retry-results-2350-20261204.json` — SHA-256 `28066516028d151f1b18504a64b52aa1cf037396b190ac73d1791d8df7dc94f5`

## Two later title-pixel findings and Original recalculation timeout

Current batch0012 cases007898 (38c67b14cde16b7668c07aa85c9459c342be4929c74c83ea7669830504d69e64.xlsx, Sheet2/Chart 2) and025378 (cc73439d20ad20ec0a3cedd08701d8474b4aca74b9f53897f7ac3236a15a829c.xlsx, Sheet1/Chart 6) were inspected as full retained pairs. Saved chart XML and all4,552 directly referenced cell subtrees match for each pair. The former differs in33pixels (maximum channel delta30), the latter in one pixel (delta15). Difference bounds lie in title lettering, not the plotted curves. Separate annotations record rendering_suspected and Visual review required; no exclusive causal proof, researcher review or finding suppression is claimed. These observations are later than the R19 qualification snapshot and are not silently included in its counts.

The case001417 timeout is bound to the Original add-in response: rebuild_waiting_for_calculation, followed by Targeted rebuild did not finish. Original and current candidate contain the same5,859 formula nodes including3,606 _xll.EURO calls, and no external-link package parts. Missing or slow XLL behavior is a diagnostic lead only. The recorded native job closed with zero active descendants. The case remains open; no unsupported classification or timeout increase follows from this census.

- `J:\deltasieve-work\post-icde2027\paper-aligned\audit-current-chart-sources-2361-20261204.py` — SHA-256 `353bcd43c7621cd1b5315be6b6fabdcc2b0dbff4faf4763b3f87ff8ec3d7813e`
- `J:\deltasieve-work\post-icde2027\paper-aligned\current-chart-source-audit-2361-20261204.json` — SHA-256 `d4fedd8de8a2c46e13ca8f51a61d87a2c5c83bfdf80647a7eea85286747e1413`
- `J:\deltasieve-work\post-icde2027\paper-aligned\measure-current-chart-pixels-2362-20261204.py` — SHA-256 `7bbf90d66957d845f7bfb50bfc8545f179e1856dfeb08d0ef78a41b76b6a36df`
- `J:\deltasieve-work\post-icde2027\paper-aligned\current-chart-pixel-measurements-2362-20261204.json` — SHA-256 `7f144129bdf02f3e1373761ef62ffdc3081c74c6ce10af40d28c2d71c402c5bc`
- `J:\deltasieve-work\post-icde2027\paper-aligned\audit-original-recalculation-timeout-2363-20261204.py` — SHA-256 `4a6204cbf940f8dbc9f8cd9aeda73653c08d6ceadcaebf6ce338ddc8a265ebc1`
- `J:\deltasieve-work\post-icde2027\paper-aligned\original-recalculation-timeout-audit-2363-20261204.json` — SHA-256 `71a975f3755dc1b04946f3491678d4e9de06ef05f2a89840ff981c0bbf53655b`
- `J:\deltasieve-work\post-icde2027\paper-aligned\current-chart-findings-assessment-2364-20261204.json` — SHA-256 `ea8e5c7bac8d643e799241ad3e9848873a3e1469e14bb50e68169d4e34220e0d`
