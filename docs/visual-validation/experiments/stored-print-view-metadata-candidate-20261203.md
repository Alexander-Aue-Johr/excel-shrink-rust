# Stored print-view metadata qualification candidate

Local candidate; focused unit/integration qualification passed. No production runtime or capture-policy admission.

PGL_6_Day_Report case18568 has an inactive customSheetView containing fitToPage, a linked page setup and a nonempty oddFooter. These fields exceeded the stored-view closed family. The local parser now admits a boolean fitToPage only on customSheetView, headerFooter containers and their six standard text leaves. Nonwhitespace text is permitted only while inside one of those leaves under the stored headerFooter. Active sheetView markup remains outside this parser. Unknown children, wrong parents, invalid boolean values and namespace rebinding continue to fail qualification.

Footer bytes remain in the stored metadata digest. They are not erased from XML evidence, treated as cell values, or turned into a visual equality assertion. The integration fixture checks that changing only stored footer text preserves active layout while changing the metadata digest; active showFormulas and unknown markup still change the layout/fallback outcome. Streaming tests split input into seven-byte chunks to exercise text-state boundaries.

The isolated source snapshot400 derives from the frozen runtime82 source and changes exactly stored_views.rs and its xml_changes.rs integration test. All other 608 files are preserved, including the native80 assets; the unadmitted81 notice handler is absent. Tests401 run under a bounded owned job. Their actual terminal results must be inspected before any passing-test claim.

This addresses only one of the independently observed PGL fallback gates. Printer-only worksheet relationships and the thick-border trailing-row boundary still require their own closed-family analysis and native visible counterexamples. No measured corpus speedup or omitted capture is claimed.

## Observed test result

All seven focused tests passed: five stored-view parser tests, one active-versus-stored layout integration test and one existing background-guard test. All three owned test jobs exited zero with zero active descendants, and every frozen source hash remained unchanged. The compilation job reached about 4.15 GiB peak committed memory. Its owned residual vctip process was recorded and terminated within the owned job before closure.

The terminal evidence is `stored-print-metadata-test-proof-401-20261203.json`, with individual log hashes, commands and job counters. These tests cover the parser and integration behavior, not native visual equivalence or the final 48-hour stability requirement. Native printer relationships and real PGL repetition remain pending; regular comparison lanes continue to run80.

## Isolated build and actual offline selector result

Candidate83 built successfully from the hash-frozen source400. Binary SHA-256: bb44ecb7cceeb16d4221682e22db90fa65235b8aa63fc50bf62060e69d1bbb1e. Build403 used the same bounded resource guard and unchanged native80 assets; it is not admitted for production. No printer relationship exception was added. Control-flow inspection404 established that the failed object-family message follows existing broad bounds and is not an independent trigger.

On the exact raw case18568 pair, native80 offline inspection used the full 1,048,576 by 16,384 grid. Candidate83 restores a finite combined envelope A1:IW66. The original state ends at row66 and the candidate state at row65; the relevant vertical distinction is retained. The change only enables the existing qualified background-band proof after recognizing the inactive stored print view. Evidence406 binds both raw input hashes, executable/build manifest and selection logs.

This is a deterministic offline planning result. No new native capture count, visual equivalence, measured speedup or coverage credit is claimed. Next, repeat real raw PGL pairs and independent positive/visible negative fixtures at a released comparison boundary. The regular workers continue to use80.

## Completed native qualification and local admission

All eight bounded native comparisons have now closed, with zero active descendants in both comparison and retention jobs. The exact raw pairs 18568 and 18571 require 18 and 19 paired cell regions instead of 399 and 400. On PGL_6_Day_Report itself, the count falls from 384 to 3; all other sheets retain the same region counts. Row 65 still measures 15.75 versus 15.0 points and remains reported. These are completed reruns, not extrapolated timings.

The named capture-selection/transport phase falls from 153.124 to 5.609 seconds and from 155.676 to 6.300 seconds in the two observations. Previous complete production attempts took 178.212 and 180.220 seconds including retention; the new guarded native-plus-retention commands take 28.049 and 28.045 seconds. Those outer timing envelopes differ slightly and are not used to claim a controlled or corpus-wide speedup.

The downstream-text, painted-border and visible-value controls still report differences. Assistant inspection of native-scale strips at common absolute coordinates confirms the vertical-position counterexample, disappearing red border and changed text. The zeroHeight and thickTop guards retain one capture each and their measured row-height differences; they do not have a claimed pixel difference. The inactive-footer-only control requires no capture. No blanket thick-row omission or researcher review is inferred.

Local admission 482 binds the unchanged 610-file isolated source, all 224 capture assets, focused parser tests 401, native proof 412 and aligned negative inspection 480 through combined proof 481. It covers only the recognized inactive stored-print metadata family. Production runs using runtime 80 remain in progress; rollout requires a normal lane boundary and matching evidence-verifier support. No runtime 81 handler, dialog acceptance or source-repair rule was added.

Evidence: stored-print-native-qualification-proof-412-20261203.json; stored-print-negative-aligned-preview-479-20261203.json; stored-print-negative-visual-inspection-480-20261203.json; stored-print-v83-combined-qualification-481-20261203.json; runtime-stored-print-metadata-v83-admission-482-20261203.json; stored-print-actual-pair-performance-483-20261203.json.
