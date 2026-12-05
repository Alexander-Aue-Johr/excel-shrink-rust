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


## Omitting chart-object activation is insufficient

Native counterexample2448 times out Glassmeyer's capture_chart command at the existing180-second deadline (208.17seconds total attempt). The owned native job closes with zero active processes. Cook16 still completes without differences in28.06seconds; native and retention jobs close. Outcome2451 binds both receipts. This candidate is rejected for rollout: omitting activation does not establish a reliable export path. Both main corpus lanes resume on unchanged qualified runtime109; lane1 has4486 unstarted assignments.

Private candidate2450 additionally omits the explicit Refresh calls and leaves direct native Export, complete-PNG verification, geometry and nested error preservation. Its eight fault-combination fixtures inject primary failure in Export itself, and reject any unexpected Refresh call. All pass. This candidate has **not** been run natively or admitted. It remains a controlled next experiment, not a fix or coverage claim. Existing profile-observer attention flags for every private runtime remain intact and require retrospective audit; the elapsed clock was not reset and no48-hour qualification is claimed.


## Direct Export without Refresh also times out

Native qualification2452 exercises candidate2450 on the actual inputs. Glassmeyer again reaches the existing180-second capture_chart timeout (208.18seconds total), with the owned job fully closed. Cook16 completes without pixel differences in30.06seconds; native and retention jobs close. Outcome2464 binds both receipts. This candidate is rejected; no retry-window extension or capture omission is admitted. Explicit Refresh and chart-object activation are not sufficient explanations for the stall. The next investigation is the exact owned Excel/desktop state during the call, including possible modal UI. No externalData element was found in the original chart parts, which is not an exhaustive external-dependency or causality proof.

The private diagnostic is closed. Main lane1 resumes on unchanged admitted runtime109 with4483 assignments. The ordinary Glassmeyer failure, separate from diagnostic mutations, is now explicitly retained in R26 without successful-validation credit. All original and repeated evidence remains available.


## Grouped-chart structure gives a specific new hypothesis

The retained command stream identifies the stalled target as Figure4 / Chart1, chart_index1. The preceding Chart3 on the same worksheet exported successfully. Structural audit2471 resolves both chart relationships in the original, SheetShrink input, and both rebuilt states. Chart3 is top-level; Chart1 is a member of Group4 together with Picture2. Chart1's part is chart20.xml (89560bytes,19series,971cached points), while Chart3 is chart19.xml (8233bytes,3series,9points). Group membership is confirmed in all four states; this is a structural distinction, not yet proof that grouping causes the COM failure.

Private candidate2472 adds bounded, read-only Shape.GroupItems lookup for the named chart. It refuses ambiguous names, null native chart references, excessive nesting and excessive shape traversal; it does not ungroup or change the workbook. Top-level charts use the previous route. Eight executable managed controls pass, including nested groups, same-name non-chart shapes, ambiguity, null references and traversal limits. Exact controls are bound by2475. Microsoft documents GroupItems and Shape.HasChart; these APIs permit group-member access without ungrouping, but do not by themselves prove this specific export works.

Native qualification2473 uses the same two actual inputs. The main lane stopped only after27 closed/retained corpus attempts; the second lane continues. No candidate is production-admitted. A next regular lane is prepared on unchanged admitted109 with4456 unstarted assignments, gated on diagnostic closure. Group overlay rendering and native COM reference lifetime remain separate validation obligations.


## Original Excel has an owned modal during the stall

Qualification2473 still fails Glassmeyer after212.18seconds, while Cook16 completes without pixel differences in28.06seconds; native and successful retention jobs close. The grouped-reference candidate is therefore rejected for rollout. Group membership alone is not a proven causal fix.

During the actual stall, passive observation2477 enumerates only exact diagnostic-descendant Excel PIDs with matched creation times, on their explicit private desktop. It finds a visible NUIDialog titled Microsoft Excel for PID27676 and a visible, disabled one.xlsx XLMAIN window belonging to that same PID. The partial report's native inventory identifies27676 as **Original**, not the SheetShrink lane. No inputs are sent and no windows are activated. The dialog's NetUIHWND child exposes no title text; the actual message and trigger remain unknown. This is evidence of a blocking modal on Original, not proof of an unsupported file or a SheetShrink regression.

The first observer2476 stopped at an incorrect assumption that the active owned launcher was deltasieve.exe. It made no window observation. Corrected2477 validates that the active launcher is the exact PowerShell child of the diagnostic controller with the recorded creation time, then resolves its two Excel descendants and their private desktop. Normal computer-use window inventory could not unambiguously identify these private worker windows; the visible user Excel window was not touched.

Outcome2478 binds the closed native receipts, passive window snapshot, and exact Original inventory PID. Main lane1 resumes on unchanged admitted109 with4456 assignments. The next diagnostic should reuse the existing bounded private-desktop dialog-text reader to identify the message while the modal exists. Caption/class metadata is insufficient to select an automatic dismissal or claim safe recovery. No candidate, modal dismissal or capture omission is admitted; observer warnings for this additional private runtime remain raw for later audit.


## Exact modal text and existing handler gap

Passive diagnostic2484 uses the previously rejected direct-export candidate only to keep the warning observable; prepared baseline2480 is not executed. The bounded label probe2481 initially fails compilation because CaptureDesktop was compiled separately from its dynamically compiled CaptureProcesses dependency. Its failed outcome and stderr remain intact. Corrected helper2485 compiles both files in one assembly and successfully runs the existing private-desktop dialog reader. It sends no input and does not dismiss the dialog.

The exact message is: “Negative or zero values cannot be plotted correctly on log charts. Only positive values can be interpreted on a logarithmic scale.” The only action label is OK. Live telemetry binds the dialog PID40580 and start time to Original/O/OR. Chart20 has a left logarithmic base10 axis; its y-value caches contain230numeric points,31of them zero (minimum0). Its x caches contain741positive points (minimum1). Original and SheetShrink input chart20.xml are byte-identical. Diagnosis2483 binds the window/label artifacts, input/chart hashes and cache/axis facts. This explains the warning in the preexisting Original context without claiming the absent chart comparison succeeded.

The exact informational-warning recognizer already exists unchanged in runtime109's TargetedChartWarnings.psm1. The host calls it from Test-TargetedWorkbookBlocker while polling jobs. Synchronous COM fallback in Resolve-TargetedResponse blocks that same host loop, so the existing recognizer cannot run during the stuck export. Matcher controls2487 rerun the existing positive and five negative cases; exact message/single OK is accepted, other text/actions rejected. This tests matching only, not a new concurrent handler or safe native recovery.

Native diagnostic2484 is allowed to reach its existing180-second command deadline (208.18seconds total), with zero active owned processes after closure. Proof2486 retains the failed receipt and diagnosis. Main lane1 resumes on qualified109 with4448pending assignments. A bounded concurrent private-desktop handler for this exact informational warning is the next proposed correction. No generic acknowledgement, chart-data change, blanket DisplayAlerts claim, unsupported-file decision or completed visual validation is inferred. Production assets remain unchanged.


## Controlled concurrent recovery succeeds

External supervisor2488 uses the unchanged exact warning recognizer, a four-second private-desktop probe and PID/start-time checks. During native qualification2489 it acknowledges exactly one informational log warning per Excel lane. The actual input pair, binary and direct-export assets match the failed208.18second control2484. The new comparison completes in48.08seconds, capturing29charts and one worksheet region per side, with no differences. Both native and retention jobs close. Bundle verification reports no unavailable XML audits; independent full-image decoding2493 confirms all30RGBA pairs identical. Recovery proof2494 binds the inputs, assets, controls, watcher events and receipts.

This is the first successful controlled prototype. It is not production-admitted and does not receive automatic matrix credit. The incomplete timeout control is not a completed-baseline speed benchmark. Regular lane1 resumes on qualified109 with4438pending assignments; lane2 continues. The concise final case account and remaining integration obligations are in [log-chart-modal-recovery-20261205.md](log-chart-modal-recovery-20261205.md).
