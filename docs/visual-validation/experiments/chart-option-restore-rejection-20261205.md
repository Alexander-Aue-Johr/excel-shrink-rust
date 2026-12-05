# Busy Excel rejects chart-option restoration

The runtime109 Data.gov comparison of `Glassmeyer et al Geo Health Figures _e04dac9ee465.xlsx` (queue34300) failed after about30 seconds. The failure stack identifies `CaptureErrorChecking.Dispose` called from `Invoke-OwnedChartOperation`; restoring BackgroundChecking returned RPC_E_CALL_REJECTED (0x80010001). The owned native job closed with exit1 and zero active processes. This is an incomplete processing attempt, not a visual regression or unsupported input. Its partial report and raw failure remain intact.

The current disposal code attempts the property restoration once. A private candidate2422 retries only RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER and Excel's busy HRESULT0x800ac472, with a two-second monotonic budget and50ms intervals. It uses the retained owned Process, releases the same COM reference in finally, and keeps unknown/disconnected errors fatal. It does not silently report successful restoration after a persistent busy error.

Six executable C# fixture controls pass: immediate success; rejected-then-ready; retry-later-then-ready; persistent rejection fails after2051ms; disconnection fails immediately; unknown failure fails immediately. All controls also check idempotent disposal. These are isolated managed-object tests of the retry path, not proof of native Excel recovery. Actual native replay, method admission and maintained-source integration remain pending. The live runtime and maintained source have not changed.

Proof: `J:/deltasieve-work/post-icde2027/paper-aligned/chart-option-restore-diagnostic-2423-20261205.json`. Candidate, source binding, tests and actual results: `I:/deltasieve-work/post-icde2027/chart-option-restore-control-2422-20261205/`. No input workbook or published artifact was changed.


## Native candidate outcome

Candidate2424 was derived directly from the qualified runtime109 assets, with exactly one changed asset: CaptureProcesses.cs. This avoids unintentionally including the maintained worktree's separate COM-acquisition diagnostics. The unchanged binary and all remaining229 assets were checksum-verified; six controls were rerun against this exact candidate and passed (persistent busy refusal2046ms).

Main lane1 stopped after77 complete attempts with native and retention jobs closed. The private two-input qualification2425 then ran within the existing two-comparison/four-profile bound. Glassmeyer again failed with RPC_E_CALL_REJECTED in Dispose after32.04seconds; its owned job closed. Cook16 completed with no differences after28.07seconds, with native and retention jobs closed. This repeat does not erase the earlier Cook16 pixel findings or establish their cause. Neither diagnostic result is automatically credited as corpus coverage.

The candidate is **not admitted**. The qualification controller exited; main lane1 resumed on unchanged admitted runtime109 with4503 remaining assignments. All original failures, candidate sources, controls and saved repeat evidence are retained. The next investigation is whether cleanup masks an earlier chart export or view-restoration exception. Proof: `chart-option-restore-native-outcome-2427-20261205.json` in the local paper-aligned directory. The profile observers also retain their raw flags for this unadmitted private runtime; no48-hour qualification is inferred or clock reset.


## Primary exception masking confirmed

Private diagnostic2428 preserves an operation exception together with a subsequent disposal exception. Four corrected executable combinations verify success, operation-only failure, cleanup-only failure and both failures, with exactly one disposal per operation. The first mock incorrectly implemented the newer maintained three-argument TryDisable overload; the actual runtime uses two arguments. Both failed fixture drivers remain preserved, and the corrected driver passes against the actual candidate function.

Actual native repeat2429 again failed, now explicitly reporting that both the chart operation and restoration failed (34.04seconds; owned job closed). This confirms that disposal previously masked an earlier operation error. It does not yet reveal that earlier error: the host transport serializes only the outer exception Message, losing AggregateException inner detail. A separate immutable diagnostic2431 places both original texts in the outer Message; its native repeat2432 is separate evidence. Neither private diagnostic is production-admitted, and no failed case is marked visually validated. Outcome2433 binds the closed2429 receipt.


The explicit-message native diagnostic2432 closed after28.04seconds with zero active owned processes. It exposes RPC_E_CALL_REJECTED in both the primary chart operation and cleanup. The exact primary COM property remains unresolved; merely extending disposal retries cannot establish successful chart export. Outcome2434 retains the full failure text and receipt checksum. Main lane1 resumed on unchanged admitted runtime109 after diagnostic shutdown, with4497 unstarted assignments. No private candidate is rolled out.


## Nested active-sheet restoration is the next masking boundary

The stack-preserving candidate2435 passes the four exception-combination controls and was exercised in actual repeat2436. It fails after34.04seconds at TargetedChartSheets.psm1 line224: `$active.Activate()`, inside the embedded-chart export's nested finally. Thus the error previously described as the primary chart operation is itself an active-sheet restoration error and may still mask an earlier export exception. Successful chart export is not proved by these failure messages. Evidence2438 binds the exact module, line, closed native receipt and remaining raw PNG inventory.

Main lane1 again resumed on unchanged admitted runtime109, with4494 remaining assignments. No diagnostic source was integrated into maintained production code. The next correction must preserve the export failure and both levels of cleanup failure independently, with focused counterexamples, before changing retry behavior. The failed retries are retained as negative native evidence rather than claimed as a fix.


## Original export failure exposed

The nested diagnostic2439 retains failures across all three boundaries: chart export, active-sheet restoration, and error-checking-option restoration. Eight executable managed fixtures cover every combination, assert every injected failure survives in the serialized outer Message, and check exactly one scope disposal. Proof2442 binds the exact function and results.

Actual native repeat2440 fails after32.06seconds. Its original error is **a null-valued expression at `$chart.Refresh()`**, line213, immediately after `$object.Activate()` and `$chart = $object.Chart`. Only afterward do active-sheet activation and option disposal produce RPC_E_CALL_REJECTED. Thus the original export failure was hidden behind two nested cleanup failures. The evidence narrows the next investigation to acquiring the chart reference around activation; it does not prove a specific COM acquisition fix. A null Chart is never treated as successful export or a non-rendering chart.

Outcome2443 binds the full failure text, exact source lines and closed native job. Main lane1 resumed on unchanged admitted runtime109 with4489 pending assignments. Both regular corpus workers remain independent of these private diagnostics. No candidate is production-admitted, no failed attempt receives coverage credit, and no researcher review or completed stability run is claimed.


## Reference acquisition order counterexample

Candidate2444 acquires ChartObject.Chart before worksheet/chart activation and explicitly refuses null. Eight failure-preservation fixtures pass. Actual qualification2445 again fails Glassmeyer after34.04seconds, now with RPC_E_CALL_REJECTED at Refresh rather than null Chart; the pre-activation reference check passed. Cook16 completes without pixel differences in28.07seconds. Both jobs close, with retention closed for the successful case. Outcome2449 retains these facts. Reference order alone is insufficient and is not admitted.

This supports testing whether selecting the chart object causes Excel to reject subsequent automation. Private counterexample2447 omits only object activation while retaining worksheet activation, early Chart acquisition, geometry, Refresh, PNG completeness checks and error preservation; it is not a production fix. Its eight fixtures pass; native experiment2448 is separate. Neither an unexported chart nor a failed comparison may be waived.
