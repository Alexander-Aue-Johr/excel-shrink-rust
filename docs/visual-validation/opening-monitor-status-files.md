# Opening-monitor status-file reads

The native conversion worker publishes `active.json` and `progress.json` through
replacement of completed temporary files. Its opening-dialog monitor must be able
to finish reading an earlier snapshot while a newer snapshot is published.

A full-corpus original-only control failed because `ReadAllText(active.json)`
reported access denied. This was an infrastructure failure, not evidence that the
workbook could not be opened. The failed attempt remains recorded separately
from its successful repeat.

The reader now opens status snapshots with read/write/delete sharing. A transient
access-denied exception receives at most five attempts, separated by 100 ms.
Persistent denial still fails the monitor. Missing files and sharing/lock
violations remain temporarily unavailable; a short delay prevents busy polling.
Invalid JSON and unrelated I/O errors remain errors. No workbook-opening prompt,
Excel process-identity check, macro restriction, or comparison rule is bypassed.

Run `watch-opening-json.tests.ps1` beside the monitor with Windows PowerShell.
It checks valid and missing status files, persistent access denial, and 2,000
concurrent atomic replacements. A native qualification also exercised six
ordinary byte-identical corpus inputs, one chartsheet-only input, and the actual
input from the failed control. All eight opened, completed a full calculation
rebuild, saved separately, preserved their sheet inventories, and exited their
owned process job. These are original-only controls, not paired pixel comparisons
or a multi-day stability result.
