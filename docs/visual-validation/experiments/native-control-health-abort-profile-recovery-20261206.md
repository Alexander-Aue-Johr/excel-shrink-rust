# Native-control health abort and profile quarantine

On 2026-12-06, runtime115 controls ran with one production comparison concurrently.
Two controls completed. DWM exceeded the existing 80-percent-of-one-core threshold
for 30 seconds. The health watcher requested the production queue to stop after
its current workbook. The native control guard aborted the third control and
recorded a drained owned job. This is an interrupted control, not a successful
or expected workbook timeout.

The repeated third control ran alone and reached its expected 180-second
recalculation deadline, returning 1 with the owned job closed. The two successful
controls then passed retained-bundle verification, preserving zero findings for
the invariant control and one finding for the visible negative control.
Ten transitions preserve all 1,116 decoded XML audit records against runtime114.

The generic file-only experiment guard is unsuitable for interrupted native
controls: it writes final job counters but omits the pre-termination membership
sample required by the already qualified strict profile-recovery helper.
Consequently two leases of the interrupted control remain quarantined. Marker
presence alone is not the diagnosis: the exact dead owner and leases lack a
matching normal or parent-job exit certificate. No missing historical process
sample has been invented and no certificate or marker has been bypassed.

One production controller continues using the other two slots, whose previous
native owner supplied an actual closed-job exit certificate. The pool capacity
remains four. The stopped worker's remaining assignments and all successful
results are preserved. Fixing the native-control guard and safely resolving
the two quarantined test profiles remain open; the regular production guard's
already tested resource-recovery path is separate.

After the stop, a 30-second census without Excel measured DWM at 56.75 percent of
one core. A file-only XML audit remained active, so this is not a completely
idle-machine benchmark or proof of the compositor's underlying cause. WSLService
was stopped and disabled. No user process or display setting was changed.

Evidence under the local paper-aligned work directory:

- runtime115-native-stream-audit-comparison-3466-20261206.json
- runtime115-native-controls-3465-20261206.json
- runtime115-native-controls-3459-20261206.json (composite closed controls)
- runtime115-retained-controls-3467-20261206.json
- idle-desktop-pressure-3464-20261206.json
- native-control-abort-profile-quarantine-3473-20261206.json

No production115 admission, completed-corpus or 48-hour stability claim follows
from these controls. No Origin state or published Atlas was changed.


## Qualified control-specific guard

The new maintained helper is `tools/visual-tests/native_control_guard.py`.
It preserves the actual membership sample before termination, confirms job drain,
and invokes the unchanged strict publisher. Eight unit controls and two real
Windows file jobs passed. A forced interruption then stopped two live Excel
lanes and produced an exact owner/lease exit certificate.

The first 3477 fixture made an observation error: it inspected lease markers
only after a successful comparison had already removed them. Its final
assertion failed; the native comparison itself had closed successfully. The
3478 follow-up observed the same two profile directories with new lease tokens
while active and independently retained two post-abort zero-difference bundles.
No interrupted attempt was credited or reclassified as a successful comparison.

The helper is qualified for new native-control supervision only by
`native-control-guard-admission-3483-20261206.json`. The old generic helper was
not edited, and the historical 8324 leases remain quarantined. The production
runtime remains 114. One controller resumed 322 unstarted assignments without
restarting the health watcher; failed or completed cases were not replayed.

Both local papers now include the shared unnumbered control-recovery note,
with its source and certificate evidence packet. The IEEE lettered paragraph
limit rejected the first numbered draft; the revised note builds without
changing the existing numbered hierarchy. Changed pages 17/18 of SheetShrink
and 13/14 of DeltaSieve were actually rendered and inspected. No Origin or
published artifact changed.
