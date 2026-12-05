# Chart-warning readiness file sharing failure

The admitted runtime 111 failed Enron case 10651 (`4fb02836a437805b4375a579effeba98b804225be6f1090c5b13847d37b18a3a.xlsx`) while the SD session started its owned chart-warning monitor. `ReadAllText(ready.json)` raised a Windows sharing violation. The raw failure and closed receipt remain under the original batch 0007 case directory. This is an infrastructure failure, not evidence that the workbook is unsupported or that SheetShrink changed its appearance.

The helper already publishes readiness through a closed pending file and same-directory rename. The observed read failure does not establish which process briefly held the conflicting handle. The candidate retries only Windows sharing/lock errors 32/33 within the existing eight-second startup window. Other I/O errors, malformed JSON, exited helpers and foreign process/desktop identities still fail. The identity checks and owned cleanup are unchanged.

Five focused controls exercised a real exclusive file lock released after 300 ms, a persistent lock, an exited helper, malformed JSON and missing publication. Existing monitor tests also passed: unrelated owner rejection, four foreign acknowledgement bindings, owned helper drain, preservation of another helper and repeated stop. Both bounded test jobs have exit 0 and zero active owned processes.

The maintained source is WIP. An isolated 233-file runtime candidate differs from the frozen admitted 111 runtime in exactly one asset: `office-capture/TargetedChartWarningMonitor.psm1`. Its binary is unchanged. The production assets were not edited. Private package 2741 tested the historical E4 negative, its corrected current output, and failed case 10651 after regular lane 1 stopped with nine closed receipts. Its completed outcomes are below; production admission is still pending. Lane 2 continued.

Three separate lane 2 failures (5594,9211,11949) timed out while rebuilding. Their formula maps keyed by worksheet part and cell are identical between original and SheetShrink, including formula attributes. Each includes `_xll.AMERB`, `_xll.EURO` and `_xll.IMPVOLAB` calls and cached errors. These are leads, not proof of the timeout cause or unsupported status. The initial formula digest followed ZIP entry order and produced false identity flags; the order-independent follow-up corrected that interpretation and retained the first artifact. All three failures remain open.

## Evidence bindings

Base: `J:/deltasieve-work/post-icde2027/paper-aligned/`.

- `chart-readiness-unit-proof-2739-20261205.json` — SHA-256 `9577166c5b562ace5135dafa778891b34d29d7cb2791772fd9748de6749c14e5`.
- `chart-readiness-runtime-candidate-2740-20261205.json` — SHA-256 `fc88f1fd06d5515758a7a8730b2f15fd6848da56bc9f0a4d72269be0cac029d1`.
- `qualification-worker1-chart-ready-2741-20261205-summary.json` — SHA-256 `2c684fd1afdebfa8fbae1d126368c7ff8cb0cda5b90c1905f0d855fa4dc51cb2`.
- `new-rebuild-timeout-source-leads-2742-20261205.json` — SHA-256 `f73756594010f03e40932bf107a942dc4c24c16aa1dc31bdc5e2dec9ffbc504d`.
- `rebuild-timeout-formula-order-independent-audit-2743-20261205.json` — SHA-256 `48d3b4c83fa3223c83403e5e008fac5b4e951ba733bf7ad859aae20b32df2bd7`.

## Native controls completed

Private package 2741 completed all three controls with closed native and retention jobs: E4 negative 899501 detected differences (42.08 s), corrected actual producer 899502 had no differences (46.07 s), and the previously failed case 10651 retry 899503 had no differences (38.06 s). All 20 chart/worksheet pairs were independently decoded and their pixel equality flags checked. The known chart negative still differs and the corrected chart is equal. The native retry did not deliberately recreate the sharing lock; deterministic held-lock coverage comes from the focused unit controls.

This completes native qualification evidence, not production admission. The admitted 111 assets remain in use. Regular lane 1 resumed its 3,837 unstarted assignments as batch 0008, while lane 2 continued. Batch 8's first preflight rejected the inherited expectation of two private controls; it was corrected to require the three actual closed controls before any native work started. Initial launcher bytes were retained, all three receipts were checked, and the launcher/summary binding was updated. No validation or resource guard was removed.

- `chart-readiness-native-proof-2745-20261205.json` — SHA-256 `07ed6ce50cde805694761c8287fc47ba9bb46b05589e031b6c20b63eeec71c91`.
- `production-v111-worker1-batch0008-resume-20261205-summary.json` — SHA-256 `adce19e9b30aa5cfb13aec6a8e6dec1aab7c75a047cbf8a01cd898ca50ab3991`.
