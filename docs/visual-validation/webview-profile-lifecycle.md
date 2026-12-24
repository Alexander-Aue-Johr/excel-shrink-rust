# WebView profile lifetime

## Ownership

A targeted original/transformed comparison normally opens two resident Excel
instances. Their reporting lanes change from `O` and `SD` to `OR` and `SDR`
without opening replacement Excel instances. Each non-pooled instance leases a
separate browser-profile directory for its entire native job lifetime.

Reusing a profile directory retains browser data between terminated native jobs.
The optional warm workbook pool also retains Excel and its browser processes
between workbooks. These are separate mechanisms. When a warm pool connection is
configured, the targeted host delegates profile ownership to that pool instead
of acquiring a second, unused profile lease.

## Failure mechanisms identified on 2026-11-15

- The profile pool quarantined interrupted leases permanently, even when the
  resident subsequently confirmed whole-job termination.
- Rust predicted a session directory independently of PowerShell. PowerShell
  could add a suffix when that directory already existed.
- The resident's initial top-level profile metric describes temporary bootstrap
  state. `resident/Opening.ps1` already assigns the actual Excel client profile
  beneath the leased directory. Native process arguments confirmed reuse of
  `slot-N/private/EBWebView`. The client metric is the relevant ownership evidence.
- The external corpus queue continued after profile exhaustion and recorded
  workbook failures for a shared infrastructure problem. Those attempts remain
  unvalidated and require rescheduling.

## Current changes

The targeted host allocates a unique resident directory before sending the open
command. PowerShell validates and uses that exact directory. Lane transitions
move the ownership key while preserving the actual session path.

Normal close requires a positive whole-job exit observation. Failure cleanup
requests finish on each known session and waits for its terminal receipt. A
profile is reusable only when final metrics confirm whole-job exit and identify
the same browser-profile directory. Unknown cleanup outcomes remain quarantined.

The filesystem lease lock remains held throughout acquisition, use, and release.
A later process can recover an interrupted lease only after obtaining this lock
and verifying the associated session's final job-exit evidence. A PID alone,
elapsed time, or an unlocked lease file does not establish browser termination.
Legacy dirty markers without recovery metadata remain quarantined.

The existing client launcher selects the leased browser-data directory outside
the disposable stage. Cleanup validation now checks this actual client metric.
An initially proposed change to the bootstrap directory was unnecessary and was
removed. Cache deletion on every workbook has not been established as necessary.

Profile exhaustion has a typed error and a failure receipt with
`kind=webview_profile_pool_exhausted` and `stop_queue=true`. The archive-study
adapter preserves this receipt, checkpoints the interrupted record, retains its
working directory, and stops admission after the current batch finishes.
External queue controllers must likewise honor `stop_queue` before admitting
another workbook.

## Verification and remaining work

The targeted-comparison suite currently passes 243 tests, with 39 ignored tests
requiring explicit native or retained-data fixtures. Focused tests cover positive
and negative cleanup evidence, lane identity, recovery, separate-process lock
exclusion, and 384 successive acquisitions reusing one slot.
The archive-study suite passes 228 tests, with three ignored fixture-dependent
tests. A native exhaustion test confirms the typed stop receipt before any Excel
instance starts. The resident-cleanup PowerShell tests pass under Windows
PowerShell 5.1, including junction rejection and bounded unconfirmed cleanup.

The first native probe package omitted the resident's sibling
`src/regression/archive_processes.ps1` dependency. Both resident launchers failed
before Excel startup. This packaging failure is retained as probe 580. The
corrected package is runtime 581. Its first actual comparison completed with
two profile slots, no dirty markers, and zero findings. Probe 582 exposed another
failure boundary in the outer launcher: its full-grid watchdog terminated the
CLI before Rust cleanup could run.

The outer launcher now requests resident finish and awaits bounded cleanup before
closing its owned job. Probe 588 confirms a successful comparison, the expected
unbounded-plan failure, and successful reuse of the same two profile slots. A
forced parent termination can leave markers whose final resident receipts permit
recovery on the next acquisition. Probe 594 runs two separate DeltaSieve
processes concurrently for two rounds with runtime 592. All four comparisons
complete without findings, using four shared profile slots and leaving no dirty
markers.

The large Enron workbook `b2d0dfef...e4d589c86.xlsx` previously required 1,033
regions per partner and 666.11 seconds. Its font-only blank row tails are now
bounded by the supported background proof. The replay uses ten regions per
partner, finishes in 52.03 seconds, and has no findings. Timing includes different
cache states and does not isolate one optimization. Proof 591 retains both input
identities, capture counts, timing, and the new report hash.

The initial registry inventory contains 327 capture registrations whose manifest
files still exist. Session audit 585 identifies 136 registrations without live
owning processes. Cleanup 586 durably backs up these registrations, rechecks
their identities and liveness, removes 135, and skips one whose PID is now live
or reused. It terminates no processes. At that point, the other 191 initial
entries remained unresolved or potentially active.

A read-only census on 2026-12-02 found 204 Developer registrations. Among the
previously unresolved entries, 110 had an exact matching manifest GUID and
the tool's provider/display identity, a missing session directory, a manifest
predating the current system boot, and no listener on the manifest's local
host port. A separate cleanup rechecked these conditions and the unchanged
registry value and manifest/host hashes, durably backed up the exact values,
and removed only those 110 registrations. Independent registry readback found
all 110 absent and verified the backup hash. The user's existing Excel process
was still alive. No process, profile directory, workbook or manifest was removed.
The remaining registry count is a live snapshot, not an orphan count; other
legacy entries remain unresolved. These stale-endpoint checks justify only
registration cleanup: they do not supply a whole-job exit certificate or permit
profile reuse. The local proof files are
`legacy-registration-stale-endpoint-cleanup-20261202.json` and
`legacy-registration-cleanup-independent-readback-20261202.json`.

A second pass applied the same checks to the exact observed legacy tool
workspaces on I:, D:, E: and J:, including the separate E: capture directory.
It removed another 74 registrations after a separate durable backup. Combined
independent readback verified all 184 selected values absent and both backup
hashes intact; the protected user Excel process remained alive. Other initial
entries were left unresolved. This extension changes only the workspace
allowlist, not the manifest, missing-session or inactive-endpoint requirements.
See `legacy-registration-stale-endpoint-cleanup-r2-20261202.json` and
`legacy-registration-combined-cleanup-readback-20261202.json`.

Warm-worker isolation, recovery without any durable whole-job exit receipt,
resource-trend measurements, and the required 48-hour run remain pending.
Unit tests and one native comparison do not establish multi-day stability.

## Hard termination and resumed corpus work

Probe 605 forcibly terminates the uniquely identified comparison CLI after both
owned Excel instances have started. The outer launcher records whole-job exit,
removes its own add-in registrations and returns a queue-stop failure receipt.
The next comparison recovers and reuses the same two profile slots, completes
without findings and leaves no dirty markers. This verifies recovery when the
outer launcher survives long enough to write the owned-job exit receipt. It
does not establish recovery after termination of every enclosing process or
loss of the machine before that receipt is durable.

After the machine restart, recovery on 2026-12-01 rechecked frozen input hashes
and retained bundle hashes. Five previously incomplete Enron cases completed
without pixel differences. Three initially exited during Excel opening and
completed on the controlled retry. Their first failed attempts remain recorded.
A Destatis original produced a Name Conflict dialog and remains open for
investigation. No prompt was accepted. Its owned processes exited and released
their profiles.

The following 100-case Enron queue uses one comparison worker, a 12 GiB owned
job limit, an 8 GiB available-RAM and commit reserve, and disk reserves. It stops
on a typed infrastructure failure or two consecutive resident opening exits.
A separate observer records the controller's process identity, descendants,
handles, working sets, private bytes, available memory and commit, disk space,
profile slots and dirty markers every 30 seconds. These observations measure
the actual run duration. The required 48-hour demonstration remains pending.

The local evidence directory is
`J:/deltasieve-work/post-icde2027/paper-aligned`. The hard-termination proof is
`webview-hard-crash-probe-605.json`. Resumption state is
`goal-resumption-20261201.json`, and live observations are in
`recovery-enron-resource-trend-20261201.jsonl.gz`.


## Separator-normalized outer-job recovery

On 2026-12-01 an oversized independent reference plan failed before capture.
Its outer launcher confirmed whole-job exit and recorded the exact owner PID,
creation time, session and lease tokens. The next comparison nevertheless left
both interrupted slots quarantined. The pool environment used forward slashes;
PowerShell's receipt used backslashes. Comparing these path strings rejected
the same Windows locations.

Recovery now compares Windows path components for the profile and session.
It still requires the exclusive lock, a dead exact owner identity, whole-job
exit, and the same lease token. No time-based recovery or cache deletion was
introduced. A new Windows separator regression test fails before the change;
the focused pool suite then passes seven tests, including the separate-process
lock checks and the existing 384-cycle reuse test (one child entry point is
invoked by its parent test rather than directly).

An isolated native v48 run recovered the actual two quarantined slots without
manual marker edits, used slots 000/001, added no slots and left no dirty
markers or owned processes. The diagnostic pool already contained four slots
because the previous failure had allocated two replacements; the test does not
claim this historical allocation disappeared. The runtime keeps capture policy
v47. Proof: `profile-path-recovery-v48-native-proof-20261201.json` in the local
evidence directory. These tests establish this recovery path, not 48-hour
stability or recovery without durable job-exit evidence.

## Disposable bytecode cache maintenance (local development, 2026-12-02)

The first 12.43 hours of the current observation contain 1,401 samples, with
no sampling gap over 90 seconds. This is an interim observation, not the
required 48-hour demonstration. Profile slot reuse bounds slot allocation;
it does not by itself bound files stored inside each profile. In one sampled
slot, `Default/Code Cache/js` contained 16,467 files and 40,581,076 bytes,
accounting for almost all of the slot's 16,643 files. These are non-atomic
read-only measurements of a live profile, not copied diagnostic archives.

Local development code now checks that exact JavaScript bytecode cache subtree
when releasing a profile after confirmed whole owned-job exit. The exclusive
profile lease remains held throughout maintenance. If the cache exceeds
8,192 files or 64 MiB, the disposable subtree is removed and a small receipt
records its measured file count and bytes. Browser state and sibling caches
remain intact. Every traversed component and entry must be a real directory
or regular file; symbolic links and Windows reparse points are rejected before
any deletion. A maintenance or receipt error retains the dirty marker rather
than reporting a clean release.

Four isolated tests cover the threshold boundaries, persistent and sibling
data retention, unexpected parent files, and a nested Windows junction whose
target remains intact. The focused pool suite then passes 16 tests, including
release-level receipt/reuse and failure-quarantine checks, the existing
384-cycle reuse test and the separate-process exclusion probe. One child probe
entry point is invoked by its parent test rather than directly. These are
filesystem and process-lock fixtures, not a native
Excel qualification or a measurement of capture throughput after pruning.
The running frozen production binaries have not been replaced by this change.
Native qualification and an extended observation of cache growth and startup
cost remain required before claiming bounded multi-day operation.

Evidence: `native-stability-interim-12h-20261202.json`,
`webview-profile-file-growth-slot000-census-20261202.json`, and
`G:/deltasieve-work/post-icde2027/profile-code-cache-unit-execution-20261202/receipt.json`.
The final source-bound pool receipt is
`G:/deltasieve-work/post-icde2027/profile-code-cache-pool-integration-r2-20261202/receipt.json`.
Both cargo wrappers had to terminate a remaining owned compiler helper after
tests exited successfully; their receipts distinguish this build cleanup from
normal native Excel/WebView shutdown. The isolated test-execution job ended
without forced cleanup.


## Native cache release controls (December 2)

Two preseeded slots crossed the 64 MiB disposable JS cache threshold. Native
comparison shutdown produced maintenance receipts removing 67,117,793 and
67,117,705 bytes while preserving persistent-state sentinels. The next comparison
reused those profiles and preserved the deliberately introduced white-to-red
finding. Both image files exactly matched the earlier qualified v65 control.
The third exact-identity control bypassed paired captures; it is not another
native reuse cycle. No 48-hour or performance-neutrality claim follows.

The v68 runtime is admitted separately under the unchanged v65 capture method.
A frozen 20-case production pilot is scheduled after normal completion of lane3;
its actual start and subsequent resource observations must be recorded before
claiming a post-maintenance stability interval. Experimental shape-export
runtimes v69/v70 are explicitly rejected by method admission. Existing queues
and their runtime identities are not replaced in place.
