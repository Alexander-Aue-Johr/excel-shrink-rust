# Windows reader locks interrupted health monitoring

The runtime114 health watcher exited when `Path.replace()` could not replace
`current.json` on Windows (`PermissionError`, WinError 5). The exception was
recorded in `I:/deltasieve-work/dwm-trace-analysis/Watch-ValidationHealth-runtime114-3254.log`.
The particular reader or scanner holding the file was not identified.

The last prior snapshot and the replacement watcher's start are separated by
145.754 seconds. This is an observation gap, not evidence that resource usage
was safe throughout that interval. The extra COM diagnostic refused to start
when it encountered the stale snapshot. The regular validation controller
continued running with its own memory and disk guards.

## Repair and limits

`health_state_publication.py`, alongside `Watch-ValidationHealth.py`, retries
permission failures within ten attempts with bounded incremental delays. Both the current
snapshot and recent-history snapshot use this helper. A persistent current-file
lock requests an owned-worker stop at the workbook boundary while the watcher
continues measuring. It does not publish a success placeholder or overwrite a
previous valid snapshot with partial JSON. Other I/O errors still propagate.

The DWM, system CPU, RAM, WSL and sustained-pressure thresholds are unchanged.
The restart does not change capture planning, producer outputs or scientific
validation admission. It also does not establish a continuous 48-hour run.
Other unexpected watcher failures remain possible; live process identity and
snapshot freshness must continue to be checked.

## Verification

Four focused tests passed: ordinary publication; a real Windows reader handle
that temporarily prevents replacement; a persistent reader lock that preserves
the previous snapshot and reports failure, followed by recovery; and propagation
of a non-permission I/O failure. The persistent-lock test exercises the helper's
failure result, not an end-to-end live worker shutdown.

The replacement process was verified by PID and creation time, followed by a
fresh post-initialization snapshot that recognized the actual validation
controller. Proofs under `J:/deltasieve-work/post-icde2027/paper-aligned/`:

- `health-watcher-publication-restart-3318-20261206.json`
- `health-watcher-publication-verification-3319-20261206.json`
- `test-health-state-publication-3319-20261206.py`

The source before this change is preserved as
`I:/deltasieve-work/dwm-trace-analysis/Watch-ValidationHealth.before-publication-retry-3318.py`.
