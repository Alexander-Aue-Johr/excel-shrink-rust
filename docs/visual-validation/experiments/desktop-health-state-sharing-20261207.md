# Desktop health watcher: status-file sharing failure

The watcher exited while reading a live controller's JSON status file. Its
stderr records a `PermissionError` at `state_path.read_bytes()`. The former
exception handler covered process errors, invalid JSON and missing fields,
but did not cover filesystem errors. This was an observer failure; it is not
evidence of a workbook regression or a failed comparison resource guard.

`tools/visual-tests/health_controller_snapshots.py` now retains the last readable
state through filesystem or JSON read failures. The watcher still checks the
live PID, process birth and exact launcher on every poll, including when it
uses a cached state. A cached state never establishes that a process is alive.
Reads are limited to 256 KiB and names come from the existing bounded roster.

Read errors and their duration are published in the health snapshot. A persistent
error requests a stop at the current workbook boundary after 30 seconds. The
existing DWM, system CPU, RAM, WSL and controller-roster thresholds are unchanged.
Missing files for old registrations with no previous snapshot remain expected.
Recovery clears the error; a terminal state is not represented as a live worker.

Six unit tests cover sharing failures, recovery, missing files, absent identities,
oversized/non-object input and propagation of unrelated programming errors.
An additional isolated test executes the candidate watcher's actual controller
loop and stop branch: the sharing failure retains observation, reused PIDs and
different launchers are rejected, and the 30-second stop threshold is preserved.
These are focused failure-path tests, not a multi-day stability demonstration.

The tested watcher was deployed locally without terminating the comparison
controller or Excel. A fresh health snapshot from the replacement process was
verified. The earlier observation gap remains recorded: uninterrupted 48-hour
monitoring has **not** been established. The exact deployed watcher, module and
control-flow evidence are bound in local records 3888–3890; the earlier gap is
recorded in 3887. No Origin changes were made.
