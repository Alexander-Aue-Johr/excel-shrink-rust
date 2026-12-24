# Distinguishing chart application-acquisition failures

Status: local diagnostic change and focused tests complete; no runtime admission
or deployment to the active corpus workers.

The bounded retry of Data.gov workbook
`EGI_Joe_GNS-5-V-run2_Triaxial_2016-02-01_001_bd2d5d553300.xlsx`
in `production-v94-worker1-batch0040-next1-20261203`, case 033531, failed while
acquiring the owned Excel application for native chart export. Its message was
“Owned Excel has no accessible workbook window.” The attempt had a 600-second
operation budget, but this message does not establish a timeout or an Excel crash.

`CaptureErrorChecking.TryDisable` can return null after finding no workbook
window, an unsuccessful accessibility call, or a recognized COM busy/disconnected
exception. The chart caller previously mapped all these outcomes to the same
message. Both resident sessions still recorded 54 heartbeats and an Excel process
in their final pre-cancellation samples. Those samples establish activity before
cancellation, not continuous liveness at the exact failed acquisition. The outer
job ultimately confirmed whole-job exit. The failed comparison remains open.

The local helper now provides an optional per-call diagnostic distinguishing
window enumeration, changed window ownership, accessibility HRESULT and recognized
COM exceptions. Existing startup callers retain their two-argument API and retry
behavior. The chart caller includes the diagnostic in its error. This change adds
neither acquisition retries nor capture exclusions. Nontransient exceptions and
the exact workbook/application ownership checks remain failures.

`tests/targeted-chart-acquisition.tests.ps1` checks native C# compilation, rejection
of a non-Excel process and preservation of a COM HRESULT. Its isolated stand-in
checks that unavailable acquisition never executes a chart operation, successful
acquisition executes once and disposes its scope, and workbook identity rejection
also disposes the scope. The existing embedded/chart-sheet export tests passed.
These are focused controls, not reproduction of the real EGI failure. A frozen
runtime containing both helper and caller, native controls and a repeat of the
actual failing workbook are still required before deploying or claiming a fix.

The local evidence packet
`egi-chart-scope-acquisition-investigation-1331-20261203.json` binds the failure,
resident event logs, process samples, original runtime helper and whole-job exit
receipt. It does not assign a harmless-rendering or researcher-reviewed verdict.
