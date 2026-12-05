# Rebuild calculation-state diagnostics (isolated candidate)

The retained late response for Enron case 5813 proves that the original-side full rebuild reached the calculation-state wait and eventually returned `Targeted rebuild did not finish` after 180039.1 ms. The response did not record whether Excel was Pending or Calculating, nor how long individual state synchronizations took. The outer command timeout alone cannot determine that cause.

Candidate: `I:/deltasieve-work/post-icde2027/rebuild-state-telemetry-2645-20261205/`.

The isolated candidate starts from frozen runtime111 source. It adds a latest-state diagnostic containing calculation state, observation count, elapsed calculation-wait time, latest synchronization duration, and maximum synchronization duration. It reports state transitions and periodic observations at five-second intervals; it does not retain an unbounded event history. Frequent genuine transitions can still emit updates. Resident telemetry keeps only the latest diagnostic object and explicitly copies the five fields.

Calculation, saving, polling cadence, both deadlines, linked-Pending handling, process limits and resource reserves remain unchanged. No producer or capture-selection rules change. Live lanes still use the independently admitted runtime111; this candidate has not been deployed or given corpus coverage credit.

## Verification and limits

All 18 targeted-diagnosis Node tests pass, including the existing linked-Pending/synchronization-gap cases and a new simulated long wait covering Calculating-to-Pending transitions, a 10-second synchronization delay, bounded periodic reporting, timeout failure and absence of saving after failure. The resident script passes the Node syntax check. The directory contains the exact diff, test log, source hashes and `verification.json`.

These are isolated JavaScript tests, not native Excel qualification. A state synchronization that does not return cannot provide a fresh state observation. The final periodic sample need not coincide with the precise terminal state, and elapsed synchronization time does not identify its underlying cause. Do not infer a formula defect or a harmless timeout from these facts alone. Native qualification remains outstanding and must use one of the two allowed comparison slots at a closed boundary.


## First native qualification and host-field filtering

Private package `qualification-worker1-rebuild-state-2655-20261205` used the closed lane1 slot; lane2 continued. Candidate 2654 copied all 233 runtime111 files and changed only the two diagnostic JavaScript assets; the executable remained unchanged. Both synthetic controls completed: the blank-format control stayed pixel-identical and the value-change control retained its difference. Independent full-RGBA decoding confirmed both pairs (proof 2657). These are fixture controls, not corpus results.

The exact Enron 5813 repeat remained incomplete after 208.177 seconds. Its late raw client response reports `Targeted rebuild did not finish`, elapsed 180078.5 ms. The last periodic sample reports **Pending**, 4200 observations, calculation-wait elapsed 175651 ms, latest state synchronization 23 ms and maximum state synchronization 109 ms. Thus the response contains evidence of repeated state observations, rather than a single blocked polling synchronization, for this attempt. This does not identify why Pending persists; the maximum does not cover initial rebuild dispatch, nor does the periodic sample prove the exact terminal state.

The native test also exposed an integration gap: Rust `resident_telemetry::targeted_progress` intentionally retains only command ID, stage and timestamp, so live heartbeat metrics discard the new fields even though the raw response retains them. The JavaScript-only candidate is therefore **not admitted**. Isolated source candidate 2658 extends the host allowlist to bounded optional diagnostic fields for the calculation-wait stage. Rust invocations 2659 (library with the file-name filter) and 2663 (binary target) both selected zero tests; neither qualifies the change. The file is compiled as `capture_host::resident::telemetry` in the library. Corrected module-path tests 2665 completed; the log confirms 10 passing selected tests and the receipt confirms exit zero with no active owned children. Native qualification of the combined candidate remains outstanding. No production source integration or rollout is claimed.

Evidence: `J:/deltasieve-work/post-icde2027/paper-aligned/rebuild-pending-native-evidence-2660-20261205.json`; four byte-verified session/receipt copies under `I:/deltasieve-work/post-icde2027/rebuild-pending-evidence-2660-20261205/`. The workbook has four `ExpVol` formulas and no explicit manual calculation-mode attribute (`calcPr` only supplies calcId); formula causality remains unproved.

The three private attempts closed with no active owned child processes. Regular lane1 resumed on unchanged admitted runtime111 as `production-v111-worker1-batch0002-resume-20261205`, containing the 4046 previously unstarted assignments. Its launcher requires the private package to be terminal with all three receipts closed. Earlier attempts and raw evidence remain intact.


## Combined host/pane native candidate

Release build 2667 completed under the existing bounded build runner and unchanged reserves. The isolated executable SHA-256 is `c13f7e5134f046b30b7296778aaa74f263b5bf00265b2069b8281f526c8fd662`; the source is bound by all 628 file hashes in proof 2664, with exactly four intended source/test files different from frozen runtime111. Unit qualification 2666 binds the actual ten selected host tests; zero-test invocations 2659 and 2663 remain preserved and are not credited.

Private package 2671 uses the closed lane1 slot after 19 additional regular attempts; lane2 continues. The blank-format and value-change controls again completed with their expected equality/difference. In the unchanged problem workbook, **live host heartbeat metrics now retain the calculation facts**, including Pending and a growing observation count. Snapshot 2673 preserves an actual full metrics response. The package is still running at this documentation point; no deployment or whole-package qualification is claimed.

### Formula-group counterfactual

The four serialized `ExpVol` expressions are shared-formula anchors. A read of all actual member cells finds groups si=11/18/25/32 with 64/64/64/38 members, respectively: 230 actual formula cells, all with cached `#NAME?` errors. The last anchor declares a larger reference rectangle than its actual serialized membership; do not infer 256 stored formula cells from four nominal 64-row groups.

Preparation 2670 makes a diagnostic copy that removes precisely those 230 shared-formula nodes, retaining their cached error values and every other part payload. Original and transformed corpus files are untouched. This counterfactual is not a SheetShrink output, not an original-workbook validation, and cannot earn corpus credit. It tests whether that formula-group dependency is associated with persistent Pending; a causal result remains unestablished until the native attempt finishes.

Two earlier preparations aborted on explicit preconditions and were never executed: 2668 assumed plain formula nodes, while 2669 assumed 256 serialized group members. Their partial fixture artifacts remain outside all execution queues. Only the verified 2670 fixture is assigned to package 2671.

The stability observer correctly flags both unadmitted diagnostic runtimes as requiring an owner/runtime audit. Preserve those raw attention samples; do not reset its clock or claim the interrupted/mixed runtime window as a qualified 48-hour run. The profile helper, four-slot limit and two-comparison limit remain unchanged.


## Combined package closed; counterfactual requires correction

Package 2671 completed all four attempts and every owned native/retention job closed. Independent pixel audit 2676 again confirms the two fixture outcomes. The unchanged original again failed the rebuild budget: late client elapsed 180069.2 ms, last periodic sample Pending at 175573 ms, 4206 observations and maximum polling synchronization 53 ms. Proof 2677 binds the receipts, raw late response, native control pixels and two live heartbeat snapshots. The heartbeat snapshots also verify that increasing diagnostic observation counts do not advance `last_progress_at`.

The formula-group counterfactual failed during opening with `repair_required` after 10.02 seconds; no repair prompt was accepted. Inspection shows that it retained 230 calculation-chain references to the removed formula cells. This is a defect in the diagnostic fixture and establishes no explanation of the original timeout. Corrective preparation 2675 creates **two** separate controls: (A) the original with only calcChain plus its relationship/content-type registration removed; (B) the formula-group counterfactual with those same chain registrations removed. The pair separates a chain-related effect from the formula-group change. Both are prepared but not yet executed.

Regular lane1 resumed on unchanged admitted runtime111 as `production-v111-worker1-batch0003-resume-20261205`, containing 4027 previously unstarted assignments. Lane2 continued throughout. The combined diagnostic runtime remains unadmitted for regular production and the original case remains open. Both known remote desktops still timed out on a one-second TCP port-22 check; the laptop was not used.


## Chain-only versus formula-group isolation (closed)

Package 2678 ran the two corrected controls with all owned processes subsequently closed. The chain-only copy still failed the rebuild budget: total attempt 198.1668 s; raw rebuild response 180060.6 ms; last periodic sample Pending at 175638 ms, 4206 observations and maximum polling sync 68 ms. The chain-free copy with the 230 ExpVol-group formula nodes replaced by their cached errors completed in 28.0599 s; the recalculate/save command completed in 102.3 ms.

Proof 2688 verifies that the two controls differ only in the worksheet part, binds both input/receipt/response hashes, and explicitly grants **zero corpus credit**. The successful control uses an identical-input pair: only the original is rebuilt and the duplicate candidate is omitted. It is not a paired pixel comparison and does not validate the actual corpus file. The result isolates a contribution from these formula groups, including their calculation metadata; it does not yet distinguish the function expression from its metadata.

Preparation 2689 separates these factors into two further diagnostic copies of the chain-free original: one changes only the four anchor function names from ExpVol to STDEV, retaining all shared-group and ca attributes; the other removes ca=1 only from the 230 actual ExpVol-group formula nodes, preserving their formulas and shared references. Both copies are prepared but not executed. These intentionally altered inputs cannot be treated as producer outputs or successful corpus validation.

Regular lane1 resumed again on the unchanged admitted runtime111 as `production-v111-worker1-batch0004-resume-20261205`, containing 4021 unstarted assignments. The actual Enron case remains open; no timeout was shortened or waived.


## Function expression versus its calculation flags (closed)

Package 2690 completed both independently audited controls (source audit 2694, native proof 2695). Replacing only the four anchor function names ExpVol with STDEV, retaining all shared-group and ca metadata and original cached values, allowed the diagnostic opening/rebuild to complete in 30.0596 s. Removing ca=1 from only the 230 ExpVol-group formula nodes while retaining the function expressions did not: total attempt 197.8392 s, outer recalculate response timeout 180 s. This second attempt has **no late client response**; its final host metrics record Pending at 175526 ms, 4212 observations and maximum polling synchronization 45 ms. Do not invent a client error response for that attempt.

This separates the two changes: replacing the function expression succeeds while deleting its group flags alone does not. It associates the timeout with evaluation of that expression and its dependencies in this environment, without proving a specific missing add-in or an exclusive explanation of every dependent formula. None of these altered originals validates the actual corpus file or earns paired visual/corpus credit. The actual Enron case remains open and no SheetShrink regression is inferred from this original-side rebuild problem.

After both diagnostic jobs were closed, regular lane1 resumed on unchanged admitted runtime111 as `production-v111-worker1-batch0005-resume-20261205`, containing 4015 unstarted assignments; lane2 continued throughout.

### Maintained diagnostic source integration

Proof 2692 verifies that all four intended maintained files exactly matched frozen runtime111 before integration, saves their complete prior bytes, and then copies the exact tested candidate files. The locally integrated files are resident.js, targeted-diagnosis.js, targeted-diagnosis.test.js and capture_host/resident_telemetry.rs. They remain part of the mixed uncommitted functional worktree; unrelated edits are preserved. Maintained Node check 2693 passes all 18 tests; the four integrated files still match qualified candidate hashes, and the focused Git whitespace check passes. The host's ten selected tests and combined native heartbeat/control evidence remain independently bound. No full mixed-worktree build, regular-runtime rollout, producer/capture-selection change or Origin action is claimed.
