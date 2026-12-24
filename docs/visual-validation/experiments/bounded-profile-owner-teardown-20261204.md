# Bounded profile-owner teardown after job drain

Local development branch only. No Origin or public artifact changes.

## Observed failure and correction

An Atlas storage-reserve excursion interrupted two owned native jobs. Their
resource-stop records certified zero active job members, but the immediate
Win32 owner check still observed a live comparison owner. Recovery correctly
refused to publish an exit certificate. Both queues stopped; later exact owner
checks allowed deferred certificates, and explicit repeats completed without
pixel differences. The original failed receipts remain failed.

A real contained Python-process control reproduces the ordering: the job counter
is zero while the exact process is not yet signaled. One additional 50-ms polling
step establishes its exit. This is separate from the older retained-handle issue,
where a terminated process object remains queryable after its handle is signaled.

`tools/distributed/native_resource_profile_recovery_v2.py` retains the existing
Win32 PID/creation-time/exit-state query and exact job/lease validation unchanged.
After validating a lease against its drained owned job, publication now waits
with a two-second monotonic deadline and 50-ms polling. A genuinely live exact
owner remains rejected. PID reuse does not authorize actions against the new
process. Lease bytes are checked again before publication, and conflicting exit
certificates are not overwritten. The publisher does not manually remove any
lease marker or resize the pool.

The new module coexists with the frozen old helper so that old receipts and
observation windows keep their source identities. Local feature commit 49f4e00b
contains only the new helper and its focused tests.

## Verification

- Twelve isolated tests cover immediate/delayed exit, a live-owner deadline,
  PID reuse, identity-query errors, drained-job membership, changed leases,
  conflicting certificates and idempotent publication.
- Two real owned Python processes test delayed exit, refusal of a live owner,
  wrong creation identity and exit recognition while another handle remains open.
  The live-owner refusal takes 2.000775 seconds in this control. After forced
  termination and a zero job count, its additional exit wait takes 0.050425 seconds.
- The first driver incorrectly asserts immediate exit after job drain and fails.
  Its source, log and closed-job receipt remain separate. Corrected driver2301
  uses the bounded wait and succeeds. No failed test is relabelled.
- AST comparison confirms the original `live_process_birth_ms` and
  `validate_closed_lease` functions are unchanged. The prior held-handle controls
  remain checksum-bound.

Qualification proof2301 SHA-256:
`e0619d29abea0a3f4b2ff252d848e3fe36bc0c31cc1f99d20db447e364ac8123`.
Helper SHA-256:
`7b9cd9cffa24c5af209c2673bdcaa5f28b7c358bd290e648d65d10d40b591f25`.
Supervisor admission2303 SHA-256:
`f41b38007a564021fb88fda760fc5343909d6f3007fc229df21567c781ead4fd`.

These are lifecycle controls, not additional native workbook comparisons or an
end-to-end Excel resource-exhaustion replay of this helper revision.

## Rollout and observation

Both previous controllers receive stop-after-current markers and finish complete
native/retention receipts. The closed 31/29 prefixes remain intact. Preparation2304
resumes 4,807/4,713 unstarted assignments as runtime108 worker1batch0008 and
worker2batch0004. Only the supervisor dependency changes: the capture binary,
policy, producer inputs, resource reserves and four-slot pool are unchanged.
Each new launcher pins its helper, admission and qualification-proof hashes.
Both new controllers run and complete normal no-difference comparisons.

Observer2305 starts a new 48-hour window after this qualification and ordinary
resumption. It records current supervisor PID/birth, frozen launcher/summary
identities, helper-admission matching, profile leases and resource samples.
Its first actual resource sample is Unix time 1796419017.2596772. The earlier
2175 window and its storage-stop attention samples remain intact; elapsed time
from that window is not added to this one. Actual 48-hour completion and the
resource/lease/workload post-audit remain required. Normal resumption and short
controls alone do not prove unattended multi-day stability.

## Local manuscript evidence

Paper commit b40047b7 documents this boundary in the shared lifecycle paragraph
and ships `papers/shared/evidence/profile-owner-teardown`, including 19
checksum-listed files plus the manifest. The shipped twelve-test suite also
passes from that packet on Windows with bytecode writes disabled.
Both PDFs and their main.pdf aliases are committed locally. QA2307 renders all
59 pages; five contact sheets and changed/continued full-size pages are inspected
(SheetShrink16--17, DeltaSieve25). No new visible layout defect or undefined
reference appears. The pre-existing 4.09782pt bibliography URL warning remains.
No researcher review of scientific visual findings or publication is implied.


## Frozen runtime-identity warning audit, 5 December

Audit2468 freezes exact compressed prefixes from both live observers, preserving the original bytes and source size/mtime. The original prefix has198samples and65 runtime-transition warning events; the companion has67samples and12 events carrying runtime-transition/unconfirmed-runtime warnings. All flagged events have recorded matching owner births, an explicitly inventoried checksum-bound executable, four profile slots and at most two sampled owner identities. No other warning kind occurs in these frozen prefixes.

The audit verifies ten exact runtime manifests and every listed asset. Private variants retain the qualified109binary, the complete asset inventory, and all assets except the two explicitly changed capture/COM helper files. The process-job ownership portion of CaptureProcesses.cs is unchanged. The bounded profile-recovery helper and its admission are independently pinned. These checks explain the warning detector's path/version mismatch; they do not admit the failed private capture methods or certify every cleanup path.

Proof: `profile-runtime-transition-prefix-audit-2468-20261205.json`; frozen raw bytes: `profile-observer-prefix-2468-1-20261205.jsonl.gz` and `profile-observer-prefix-2468-2-20261205.jsonl.gz`, all in the local paper-aligned directory. Both original observers continue unchanged. Raw warning counts are not edited, clocks are not reset, and future flags require fresh audit. Actual elapsed observation is only about3.3hours; stability_qualified remains false and the48-hour requirement remains open.
