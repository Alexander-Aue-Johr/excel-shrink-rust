# Closed incremental build-cache cleanup

Read-only census 3279 found 6,954,007,414 logical bytes in this goal's
`I:/deltasieve-work/post-icde2027/column-override-build-cache`.
Its debug/incremental subtree accounted for 3,862,878,694 bytes. No Cargo
or rustc process was active. This cache is separate from deployed runtimes,
captured workbooks, image evidence and manuscript artifacts.

Cleanup 3280 resolves and checks the exact target and its parent paths,
rejects links, holds the first byte of the profile's existing build-cache
lock, and rechecks that no build process is active. It records the selected
file identities before deletion and rechecks each file's size, timestamp
and inode. Only incremental .o, .bin, .lock and .rmeta files are selected;
debug/deps executables, libraries and PDBs, debug/build, release outputs
and source files are preserved. The first preflight rejected the omitted
.rmeta type before any deletion; a separate extension census established
the four actual intermediate types before the successful run.

The completed cleanup removes 2,424 files, with no changed-file skips.
Logical deleted bytes total 3,862,878,694. Observed free-space growth is
3,709,329,408 bytes (about 3.45 GiB); this is not equated with the logical
sum, because hardlinks and concurrent validation activity can affect the
measurement. I: has approximately21.17 GiB free afterward. No disk reserve
is lowered. Future changed-source debug builds may need to regenerate
incremental intermediates.

Post-cleanup proof3281 successfully re-verifies runtime114 admission and
the frozen scientific evidence bindings. The actual regular worker and
health watcher remain live and the watcher recognizes the worker. At that
snapshot, 88 cases in the current package have no recorded differences and
one retains a finding; these raw counts are not added to the global matrix
without the separate reconciliation process.

The exact manifest and outcome are
`owned-incremental-cache-cleanup-3280-20261206-manifest.json` and
`owned-incremental-cache-cleanup-3280-20261206.json` under
`J:/deltasieve-work/post-icde2027/paper-aligned/`. Verification is bound in
`post-cache-cleanup-live-verification-3281-20261206.json`.

The separate Office-log census3275 found no matching Additional/Primary
logs under the eight specified closed private-job temp roots. It did not
scan every drive or delete any logs. Scientific launcher-event records
used to diagnose Pending are retained.
