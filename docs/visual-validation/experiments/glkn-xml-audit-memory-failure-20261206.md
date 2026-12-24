# GLKN XML-audit allocation failure

Data.gov workbook
`glkn-vegetation-monitoring-certified-data-2007-2022-d368e__b7afa57e-8b9f-4e0b-b269-3c5bfcdd1b38_91e5cccb33e2.xlsx`
failed in the admitted114 corpus run before capture planning completed. The
Original ZIP is 71,374,874 bytes; its largest worksheet XML payloads are
366,889,148 and 269,611,369 bytes. The SheetShrink ZIP is 71,372,828 bytes and
has identical payload sizes for these two large parts.

The native Rust process logged `memory allocation of 5100273664 bytes failed`
(about 4.75 GiB for that single requested allocation). Telemetry's last completed
operation was saving SD, and the Original `inspect_save` XML-analysis step was
still running. No capture evidence was produced. This is a validator processing
failure, not an observed SheetShrink visual regression.

## Resource and closure evidence

The external guard observed a job memory-limit event for the Rust process.
System reserves were still available: about 60.7 GB RAM and 57.8 GB commit were
reported free at the trigger. Thus this event must not be described as proof
that the workstation exhausted its total RAM. The configured outer owned-job
limit is 12 GiB. Windows reported peak job/process counters of about 16.8/14.4 GB;
those counters exceed the configured limit and need independent interpretation.
They are not, by themselves, proof of a strict 12 GiB observed peak.

The owned job was terminated and drained to zero processes. Its exact owner
PID/birth and profile leases were bound to exit certificates. The failed receipt
was preserved unchanged and the input remains unvalidated. Only the 505
unstarted assignments were resumed; the 166 preceding successes were not
replayed, and the failed GLKN assignment was not silently retried or discarded.
For suffix selection only, the resource-stop closure was represented in an
in-memory failed-receipt view, following the earlier resource-resume procedure.

## Investigation target, not a proven allocation call site

The frozen snapshot comparison code accumulates changes into a
`Vec<XmlChange>`. This is a plausible large-allocation source despite the cell
fingerprint reader itself already spilling cell records to scratch files.
Its relationship to the actual failing allocation still requires a bounded
instrumented experiment. No call stack was available, so this note does not
attribute the failure conclusively or claim that a streaming fix is implemented.

A standalone field-layout probe was prepared from the frozen source declaration.
Compilation emitted only a dead-code warning, but the owned build job failed its
post-launcher exit check. The guard drained that job; the executable probe was
not run. No size/layout or allocation-site result was admitted from that attempt.

Evidence under `J:/deltasieve-work/post-icde2027/paper-aligned`:

- `glkn-xml-memory-failure-3432-20261206.json`
- `glkn-change-layout-source-3433-20261206.json`
- `glkn-layout-probe-incomplete-3437-20261206.json`
- `glkn-worker1-unstarted-resume-start-3436-20261206.json`

The original failure, telemetry, saved inputs and closure certificates remain in
`I:/deltasieve-work/post-icde2027/production-v114-worker1-batch0002-throughput-20261206/case-038179`.
No memory reserve or production job limit was raised. No scientific verdict,
Origin state or published artifact changed.


## Second input and local streaming candidate

The second Data.gov GLKN input, original SHA-256
`4daa990b6fecdad93ca5d542019042140963e743ffd0875231d00a955368fdf6`,
also failed an allocation of 5,100,273,664 bytes. Its owned resource job was
drained before 427 unstarted assignments resumed under the unchanged admitted
runtime114. The failed input remains open. See
`glkn-second-xml-memory-failure-3440-20261206.json` and
`glkn-worker2-unstarted-resume-start-3443-20261206.json`.
The watcher acknowledged the new controller through its dynamic registry;
it was not restarted.

The local candidate now visits individual XML changes and immediately writes
their existing seven-column schema1 gzip evidence, including original-save
attribution. It no longer retains the audit's complete `Vec<XmlChange>`.
Publication still requires completed compression, flush, synchronization and
rename. An interrupted or rejected record cannot produce a completed transition.
Contexts are predeclared and may include unused entries; decoded records retain
their meaning, but compressed bytes and context-index order need not match.

The vector API remains for capture selection. Original-save attribution still
retains one compact digest per distinct control change. This is not a
constant-memory claim for the whole validator or for the attribution set.
The actual allocation call site remains unproven without a stack trace.

The frozen3439 candidate passed 22 XML tests (8 fixture-dependent tests were
not run) and four process-metrics tests. The original reporting test filter
matched zero tests; this is explicitly corrected by the exact named test in
`audit-timing-test-selection-correction-3446-20261206.json`, which passed.
Tests cover independently expected locations, added/deleted contexts, metadata
and cell callback errors, decoded legacy/new archive compatibility, empty
archives, unknown contexts and publication before/after finalization.
The measured streaming stages overlap and are exposed as one combined duration,
not invented separate zero-duration stages.

A subsequent frozen3444 candidate adds a file-only diagnostic that calls the
actual `Workflow::audit` on the retained Original and transformed save controls,
including the real attribution set. That bounded experiment is pending at this
note's update. It cannot grant native pixel coverage or production admission.
Neither candidate has replaced the running production runtime or changed an
Origin ref, corpus output or published Atlas.
