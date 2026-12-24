# Opening-duration source inspection

Several completed runtime114 comparisons recorded an `open_batch` duration near
ten seconds. This was investigated as a possible source of avoidable latency
before increasing concurrency on the foreground workstation.

The frozen runtime's `Open-TargetedWorkbooks` starts the independent workbook
launchers before waiting for readiness. `Wait-TargetedWorkbook` polls every
100 ms and returns after the corresponding `primary_clients_ready` observation.
It also checks the concurrently opening lanes for failures and blocking dialogs.
The resident Rust host has an explicit two-second startup quiet period.

No unconditional ten-second delay was found in these inspected paths. This is
not a complete attribution of the opening duration: native Excel startup,
PowerShell startup, taskpane loading, startup-slot contention and readiness work
have not been separated by a controlled timing experiment. Ten-second receive
timeouts found elsewhere are not evidence that every opening waits that long.

The source inspection is recorded, with hashes of both inspected files, in
`J:/deltasieve-work/post-icde2027/paper-aligned/startup-floor-source-audit-3359-20261206.json`.
No runtime, readiness rule, resource reserve or worker count was changed by this
inspection. The current native validation continues under the existing guards.
