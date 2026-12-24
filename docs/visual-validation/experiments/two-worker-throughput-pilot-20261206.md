# Two-worker throughput pilot

The single native114 comparison controller closed its current workbook normally
before the pilot. Its final state records 438 closed assignments; its process
had exited before any replacement controller started. The remaining 1,340
assignments were partitioned into queues of 672 and 668. A complete reread
verified that every assignment object was preserved exactly once, including its
input hashes and provenance. Closed failures were not silently retried.

Both replacement controllers use the same admitted native114 binary, four-slot
shared WebView profile pool, 8 GiB system memory/commit reserve and existing
owned-job limits. No capture, pixel verdict or cache rule changed. The historical
summary field `worker_count: 2` describes the inherited lane metadata; the new
`parallel_comparison_controllers: 2` explicitly describes this pilot.

The preceding 900-second window contained 49 closed workbooks (196/hour). This
is a practical mixed-workload baseline, not a randomized scaling experiment.
The pilot observer uses a 900-second window and requires at least a 25% gain to
retain the second controller. Otherwise it requests a stop after that
controller's current workbook, preserving unstarted assignments for resumption.
An exited controller, stale health snapshot, WSL activity or a health-watcher
stop request causes boundary-stop requests for both pilot queues. Unexpected
observer exceptions also request boundary stops. The ordinary health watcher
continues after the pilot observer reaches its throughput decision.

The health watcher was restarted to register both new controller names, with
its original pressure thresholds and publication-retry helper. Its recorded
sample gap is 7.852 seconds. This is an explicit observation gap, not evidence
of continuous 48-hour monitoring. The actual startup audit verified both live
PID/birth identities, the launcher derivations, all prior receipt hashes, both
queue contents, junction targets and the unchanged four profile directories.

Six isolated observer tests passed: insufficient gain, sufficient gain, stale
health, WSL activity, controller exit and malformed health data. These tests
used temporary directories and mocked clocks/processes; they did not exercise
a live native job stop or establish the final throughput result.

Evidence under `J:/deltasieve-work/post-icde2027/paper-aligned`:

- `two-worker-pilot-boundary-request-3371-20261206.json`: actual baseline.
- `two-worker-pilot-preparation-3370-20261206.json`: disjoint assignment proof.
- `two-worker-pilot-start-3373-20261206.json`: live starts and watcher gap.
- `two-worker-pilot-start-audit-3376-20261206.json`: independent startup reread.
- `two-worker-observer-controls-3377-20261206.json`: isolated test output.
- `two-worker-pilot-observation-3372-20261206.json`: evolving measured outcome.

No Origin or published Atlas was changed.

## Completed fifteen-minute window

The observer finished its window after 902.912 seconds with 87 completed
workbooks, corresponding to 346.878/hour versus the preceding 196/hour. The
observed rate increase is 76.98%. Both controllers remain active under the
ordinary resource watcher. The observer's bounded measurement job has finished;
its end is not a loss of the ordinary health monitoring.

`two-worker-pilot-outcome-3384-20261206.json` independently binds all 87 closed
receipts. Every native and retention job had return code zero and zero remaining
owned processes. The pilot's sampled mean DWM load was 76.45% of one CPU core,
the longest recorded pressure streak was 10.1 seconds, and available RAM stayed
at or above 63.72 GiB. WSL and health-stop state were checked again at the outcome
audit. These observations support retaining two workers, not adding a third.

The workload was not randomized, and other Windows background services were
active during a separate short sample. The percentage is an observed difference
between these windows, not a general causal scaling guarantee. DWM remains
elevated and must continue to be monitored. No foreground interaction benchmark
or 48-hour stability interval has been completed by this test.

## Observed profile reuse during the pilot

`two-worker-profile-reuse-observation-3379-20261206.json` records two stable
read-only lease snapshots at least 60 seconds apart. Each snapshot had four
distinct leases, two belonging to each live controller. Lease-owner PID birth
times and ancestor relationships were checked, and all lease records were
reread unchanged after the inspection. All four slots had different workbook
session paths in the second snapshot. Slots were reused across the shared pool;
they are not permanently assigned to a particular worker.

Five intermediate attempts observed missing `in-use` files while workbooks
were changing. Those attempts were retried within a bounded observation window
and retained as observation failures, not treated as proof of leaked profiles.
Only the two stable snapshots support the reuse observation. This is native
runtime evidence of reuse across concurrent controllers; it does not replace
the locking/crash tests or the outstanding 48-hour stability interval.
