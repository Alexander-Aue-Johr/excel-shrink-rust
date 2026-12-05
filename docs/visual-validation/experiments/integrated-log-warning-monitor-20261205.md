# Scoped chart-warning monitor: private qualification

Status: runtime110 admitted for local comparisons; both regular lanes use it. Multi-day qualification remains open.

The earlier external supervisor completed the Glassmeyer comparison with direct chart export. Integrating acknowledgement into the session requires a helper that can continue observing an owned Excel instance while synchronous COM work blocks the host's ordinary polling loop. The private candidate starts one lazy monitor per Excel session, activates observation only during owned chart operations, and accepts only the existing exact logarithmic-chart warning with one enabled OK button. Unknown dialogs remain errors. Warning observations are separate report metadata and do not alter geometry or pixel verdicts.

The helper is bound to the private desktop, Excel PID and process birth. Its probe and monitor jobs have bounded shutdown. A lifecycle test exposed a real race: zero active job processes did not yet imply that a held process handle was signalled. The corrected shutdown waits for that exact process after draining its job. The original failing test and receipt remain preserved. A subsequent test-only compile error from an undeclared temporary-directory dependency was corrected using the standard library, without adding a dependency.

Proof `integrated-log-warning-test-proof-2504-20261205.json` records the exact-warning positive and negative controls, ownership/evidence rejection and shutdown controls, and eight Rust chart tests. The Rust controls verify that warning metadata cannot create geometric differences or suppress genuine red/blue pixel differences. These are focused controls, not evidence of multi-day Excel stability.

Private runtime110 is frozen by `integrated-log-warning-build-proof-2507-20261205.json`. Its binary is `57e886dd75466eb9b92841e46b3c7d95bf6a5629e8efda3149489586884f3f0b`. No maintained production assets were replaced.

The actual native qualification, without the external supervisor, compared the original/current SheetShrink Glassmeyer pair and Cook16 control. Glassmeyer failed after 28.036 seconds with `RPC_E_CALL_REJECTED` in the activated embedded-chart exporter; the warning probe reported “Owned Excel changed,” a combined identity/liveness guard. That message alone does not establish an exited owner. Inspection then found inconsistent timestamp conversion: the monitor truncates to Unix milliseconds while the acknowledger rounds. Six deterministic timestamps reproduced four disagreements with rounding and none with the corrected conversion. Whether this explains the native failure still requires repetition. The exporter still activates and refreshes the chart, unlike the successful external direct-export experiment. Cook16 completed without image differences in 26.058 seconds. Native and retention jobs were closed with zero active descendants.

`integrated-warning-native-failure-2510-20261205.json` binds both receipts. This failure prevents production admission; neither diagnostic comparison receives automatic corpus coverage or researcher-review credit. The frozen candidate and failed evidence remain unchanged. After the qualification slot drained, the ordinary runtime109 queue resumed from its verified closed prefix: 85 completed attempts retained, 4,353 assignments remaining in that lane. The other comparison lane continued throughout.

## Timestamp correction and direct-export combination

Private candidate2512 changes only the acknowledger's timestamp conversion to the monitor's `DateTimeOffset.ToUnixTimeMilliseconds()` representation. The initial fixture invocation was refused by the local PowerShell execution policy; that attempt is preserved separately. The process-scoped policy invocation completed all six timestamp controls. Native repeat2513 nevertheless still failed at the activated exporter, with the same combined owner-check message from the later probe; Cook16 completed without differences in 28.073 seconds. The timestamp inconsistency is independently proven, but it does not explain the complete native failure by itself.

Candidate2514 retains the timestamp correction and session monitor and replaces only the embedded exporter with the earlier direct-export implementation. It omits chart-object activation and explicit Refresh, preserves the chart reference before export, and retains both a primary export error and any restoration error. PowerShell syntax was checked; the unchanged compiled binary is the runtime110 binary. The source and runtime snapshots are private and separate from maintained production files.

Native batch2515, with no external acknowledger, completed all three comparisons:

| Private comparison | Elapsed time | Result |
| --- | ---: | --- |
| Actual original/current SheetShrink Glassmeyer pair | 50.098 s | No differences; 29 charts and one worksheet capture per side |
| Actual Cook16 pair | 34.066 s | No differences; no warning observations |
| Synthetic Glassmeyer axis-title mutation | 48.101 s | One differing chart, Figure 4 / Chart 1 |

The synthetic mutation changes only the title text in `xl/charts/chart20.xml`, leaving all numeric caches byte-equivalent at their parsed nodes. It is not a SheetShrink output or corpus regression. The original and mutated chart images were inspected: the changed axis label is visible. Both Glassmeyer comparisons retained exactly one known-warning acknowledgement per Excel side, including PID, process birth, dialog handle, exact message and timestamp. The report attaches those records separately to Figure 4 / Chart 1; they do not participate in geometry equality or suppress its pixel difference.

`integrated-warning-native-pixel-proof-2517-20261205.json` independently decodes every retained pair as full RGBA images, without cropping or a tolerance. All 30 pairs in the unmodified Glassmeyer comparison are identical. The mutation has exactly one differing region, and its difference agrees with the native report. Native and retention receipts all have exit zero and zero active descendants.

This establishes the concrete combined path, not production admission, a general proof of all cached-chart behaviour, complete corpus coverage or multi-day stability. A data-source mutation with deliberately stale chart caches remains useful before admitting the direct exporter: removal of explicit Refresh must not allow stale values to hide a real source change. No result has been labelled researcher-reviewed. The ordinary runtime109 lane resumed after the closed test boundary with 4,348 assignments remaining, while the other lane continued.

## Source-value mutation with stale input caches

Fixture2519 changes only `TEP-AR L!C7` in the Cook16 candidate from `1.0734372394466702` to `9`. All four chart XML payloads, including cached values, remain byte-identical to the unmutated input. This is a synthetic negative control, not a SheetShrink output.

Native comparison2520 completed with findings in 28.062 seconds using the combined direct exporter and integrated warning monitor. The saved original still has the old source value and first series cache value; the saved candidate has `9` in both places. The comparison reports differences in the worksheet region and in TEP-AR L / Chart 3. Both complete chart images were inspected: the first bar is taller in the mutation.

Proof `chart-source-negative-native-proof-2521-20261205.json` independently decodes every retained image pair and verifies the saved cell and chart cache values. Native and retention jobs closed successfully with zero active descendants. The full rebuild updates this deliberately stale chart cache, and direct export then exposes its changed data. This concrete counterexample does not prove all external-link, formula or cache combinations. The ordinary runtime109 lane resumed after the test with 4,342 assignments remaining. Production admission and the corresponding paper update remain separate work.


## Maintained-source integration

Integration2532 transfers the monitor, scoped chart borrowing, direct exporter and separate warning report fields into the maintained local source. It saves exact prior bytes for every overwritten file. The existing three-argument application-borrow diagnostic and unrelated external-range handler remain intact; that existing handler is not admitted by this integration. The compiled chart module is identical, after line-ending normalization, to the private module with eight passing Rust tests. No complete build of the mixed maintained worktree is claimed.

The embedded-chart fixture now explicitly refuses chart-object activation and Refresh, retains incomplete-PNG retry and view-restoration checks, and verifies that simultaneous export/restoration failures preserve both diagnoses. The monitor fixture executes the acknowledger's actual parsed birth-conversion assignment against six fractional-millisecond controls. The acquisition fixture initially failed because its isolated COM stand-in also entered the new real monitor boundary; the original failure is preserved. Its corrected stand-in isolates that boundary and asserts entry/exit balance for unavailable COM, success and workbook identity rejection. The independent real-helper lifecycle test remains unchanged apart from the added timestamp cases.

Five owned control jobs in2534/2535 passed and closed with zero active descendants: embedded export, exact-warning matching, monitor lifecycle/identity/timestamps, COM acquisition, and native helper compilation/foreign-owner/HRESULT preservation. Proof `maintained-warning-source-test-proof-2536-20261205.json` binds all receipts, logs and nine source/test hashes. Current production still uses runtime109. Runtime admission, method registration, paper documentation and any switch of a lane require their own evidence; source integration does not assert those steps occurred.


## Local admission, rollout and paper evidence

Qualification2538 binds all 233 runtime files, four complete native controls, full-image verification, focused tests and forty malformed method controls. Its first harness2537 omitted the required rebuilt-comparison fact and failed closed before producing qualification; the corrected harness adds that fact without changing the validator or runtime. Admission2539 is local and comparison-only. Adapter2540 accepts the four new observations and three earlier runtime109 observations while rejecting twelve corrupt receipt/report/bundle bindings. Existing method adapters remain unchanged.

At a closed lane boundary, preparation2541 retained 39 runtime109 attempts and resumed 4,303 unstarted assignments plus the explicitly bound failed Glassmeyer retry on runtime110. That regular retry, case034300, completed without differences in 44.126 seconds. Its earlier failed receipt remains preserved. The next ordinary finding remains review-required; no warning handling clears it. Lane 2 continues runtime109.

Observer2542 starts a separate runtime110 48-hour clock. It does not erase the earlier observers, their attention flags or their elapsed time, and does not count earlier hours as a multi-day qualification of the new helper. The same four shared profiles, two-comparison limit and resource guards remain active.

Both local manuscripts now include `papers/shared/log-chart-warning-recovery.tex`. The portable evidence packet contains five complete bundles, exact inputs, saved source-control states and selected failed attempts. Its independent verifier checks all 106 full RGBA image pairs and the stale-cache mutation. All 170 manifest entries were also checked against the Git index before the local paper commit `db245264`.

Build2544 and render2545 jobs closed successfully. All 61 PDF pages were rendered; six contact sheets and the four affected full pages were inspected. The paragraph starts on SheetShrink page18 and DeltaSieve page15. Layout proof2546 records no new observed clipping or unresolved references; existing title/float warnings and the existing DeltaSieve bibliography overfull line remain. This is local documentation, not publication or a completion claim for the broader goal.


## Second lane and first ordinary findings

After the first lane completed ordinary comparisons without a new infrastructure failure, preparation2549 waited for lane2 to stop at a closed boundary. It preserved all 369 runtime109 attempts and resumed 4,138 remaining assignments on runtime110. Both lanes share the unchanged four-profile pool and guards. Observer2542 remains live; its early samples have no attention flags, which does not establish a completed stability window.

Audit2547 and assessment2548 inspect the two initial finding-bearing runtime110 workbooks. One worksheet has nineteen changed RAND() values; three chart pairs each have four changed title pixels and byte-identical saved visual parts. All remain Visual review required, with researcher_reviewed=false and exclusive_cause_proven=false. Qualifier2551 and matrix integrations2553/2555 retain the production results and two unrelated opening/rebuild failures; no private synthetic case receives corpus credit.
