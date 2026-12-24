# Native Excel control supervision

Use `native_control_guard.run_control` for new local experiments that start Excel.
The generic file-only experiment guard records final job counters, but omits the
membership sample needed to certify an interrupted profile owner's identity.
Do not use that smaller proof to free a native profile lease.

The caller supplies the existing qualified Windows job adapter, strict
`publish_closed_profile_exits` function and desktop-health check. Prepare a new
case directory and its `temp` directory before calling. The current qualification
retains the local harness working directory `D:/DSV2`; it is not a portability
qualification. No additional capture process or pool slot is introduced.

Normal results return a receipt, including nonzero workbook failures. The caller
checks the expected outcome. A health, memory or elapsed-time failure instead:

1. Samples actual owned-job process identities before termination.
2. Terminates and confirms a zero-member owned job.
3. Publishes a complete stop proof without replacing earlier evidence.
4. Invokes strict lease-bound profile recovery, then re-raises the original error.

Unknown membership, unconfirmed drain or failed recovery does not certify reuse.
Never reconstruct missing historical samples from a dead PID or remove a lease
marker solely because its owner is no longer running. Quarantine remains part of
the fixed pool capacity. Profile-reset maintenance is a separate operation.

Observe new lease identities while a comparison is active. Successful session
cleanup can already remove the markers; their absence after completion is not a
failure or proof that the profile was unused.

Run the focused portable logic checks with:

```powershell
python -m unittest discover -s tools/visual-tests -p test_native_control_guard.py -v
```

Local qualification on 2026-12-06 additionally used two real Windows file jobs,
an intentional interruption of two live Excel lanes, exact exit certification,
active same-slot reuse under fresh lease identities, and two retained native
comparisons with zero pixel differences. The admitted frozen helper and source
hashes are recorded in `native-control-guard-admission-3483-20261206.json` in the
local paper-aligned evidence directory. Historical helpers and interrupted
attempts remain unchanged. This is not a 48-hour stability or complete-corpus claim.
