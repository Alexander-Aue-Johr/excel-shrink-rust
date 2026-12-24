# Dynamic controller registration for the resource watcher

Previously, every new corpus queue name had to be added to the watcher's source
and required a watcher restart. Those restarts created explicit observation
gaps. The local watcher now reloads an owned controller registry while retaining
the existing process-identity gate and resource thresholds.

The registry is
`J:/deltasieve-work/post-icde2027/paper-aligned/validation-controller-roster.json`:

```json
{
  "version": 1,
  "controllers": [
    "production-v114-worker1-batch0002-throughput-20261206",
    "production-v114-worker2-batch0002-resume-20261206"
  ]
}
```

This example shows the active names; the actual registry also preserves prior
registrations. Names are safe production-launcher basenames, not paths. Unknown
schema fields/versions, duplicate names, unsafe names and oversized inputs are
rejected. Bounds are 256 KiB, 160 characters per name and 1,024 registered names,
including the watcher's conservative registration history.

## Runtime behavior

The helper `validation_controller_roster.py` lives beside
`I:/deltasieve-work/dwm-trace-analysis/Watch-ValidationHealth.py`. Accepted names
are additive for the watcher lifetime. Removing a name from the file therefore
does not silently stop monitoring a still-live controller. Each candidate still
has to match the existing state/PID/birth/launcher checks before it is considered
active; registration alone does not authorize or start a process.

Transient read failures retain the previous accepted names and acknowledgement
hash. The health snapshot also reports the error and its duration. If the file
remains unreadable or invalid for 30 seconds, the watcher requests boundary stops
for the verified active controllers. This condition is independent of the
ordinary resource-pressure duration. No automatic resume or process kill was
introduced. A stop-flag write failure is logged per worker, allowing the other
workers' stop requests to continue; an unwritable flag cannot be claimed to have
stopped that worker.

The health snapshot now includes the accepted registry SHA-256, registry error,
unavailability duration, registration count and watcher PID/birth identity. All
prior consumed health fields remain present. Resource thresholds and the
process-identity gate were checked against an immutable pre-change source AST.

## Registering subsequent prepared queues

The single local operator must serialize registry updates:

1. Prepare and verify the queue, launcher, summary and owned work directory.
2. Read the current registry and append the new basename, preserving existing
   registrations. Publish the entire validated JSON atomically with
   `health_state_publication.publish_health_json`.
3. Before launch, require a fresh health snapshot acknowledging the exact new
   file hash, with no registry error. Verify that the reported watcher PID/birth
   still belongs to the actual watcher process.
4. Launch with the ordinary runtime/queue/resource guards, then verify the new
   controller's actual PID/birth and its appearance in the watcher's active list.

Future name additions do not require editing or restarting the watcher. Registry
updates are not a concurrent multi-writer API. Preserve the registry for watcher
restarts; the source's historical fallback names do not describe every future
queue. If the registry is lost, restore the latest sealed registration evidence
and verify active coverage before continuing. This operational limitation is not
an automatic recovery claim.

## Verification actually performed

Eight helper tests passed for valid/empty registries, malformed and unsafe names,
byte/list bounds, additive updates, missing-file duration/recovery, transient
read locks, malformed updates and bounded registration history. Three staged
watcher tests checked unchanged pressure/identity gates, the independent
30-second registration failure boundary, and continued stop requests when one
worker's flag is unwritable. These are isolated tests, not a forced stop of a
running native comparison.

The rollout used one explicit watcher restart, with a recorded 9.992-second
sample gap. Both actual corpus controllers remained observed afterwards. A
subsequent live update added an existing closed controller name. The watcher
acknowledged the new hash and registration count without a PID/birth change;
both actual live controllers remained observed. No additional native controller
was launched for that test. The next newly launched queue still needs the actual
post-launch check described above.

Evidence under `J:/deltasieve-work/post-icde2027/paper-aligned`:

- `controller-roster-stage-3426-20261206.json`
- `controller-roster-controls-3427-20261206.json`
- `dynamic-controller-roster-deployment-3428-20261206.json`
- `dynamic-controller-roster-live-update-3429-20261206.json`

The watcher and helper source hashes are sealed in those records. Native capture,
pixel comparison, producer outputs and scientific verdicts were unchanged. This
change avoids future registration-related restarts; it does not retroactively
close prior observation gaps or establish the outstanding 48-hour stability
interval. No Origin or published Atlas changed.

## First actual new live registration

After the GLKN allocation failure, the drained worker1 queue was resumed under
`production-v114-worker1-batch0003-resume-20261206`. The new basename was added
atomically and its exact registry hash was acknowledged before launch. The
watcher then observed the actual new controller PID/birth while retaining the
other live controller. Its own PID/birth did not change. Evidence:
`glkn-worker1-unstarted-resume-start-3436-20261206.json`. This supplies the
post-launch check that the earlier closed-name hot-reload test could not prove.
