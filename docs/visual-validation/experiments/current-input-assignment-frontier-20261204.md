# Current-input assignments and the remaining native queues

Status: queues frozen and audited; comparisons continue. This is operational progress, not corpus completion. Local only.

The R9 coverage snapshot was audited against every frozen December 3–4 production queue using `(corpus, workbook name, original SHA-256, candidate SHA-256)`. A historical assignment with the same workbook name is insufficient when the candidate identity differs. The audit found 600 open `payload_identity_reuse_not_yet_admitted` cases assigned only under an older input identity: 185 Destatis, 337 Enron and 78 Data.gov. Their current evidence lists were not promoted to completed validation.

All 600 current-input obligations are now frozen in two disjoint 300-case queues. Inputs were rehashed, assignment guards applied, the admitted runtime97 pinned and preparation jobs closed with zero active descendants. The union was checked against the exact 600-case frontier. They are inserted after the two already prepared 200-case packages, before the larger queues below. Earlier raw attempts remain unchanged.

Separately, 13,094 previously unassigned eligible obligations were frozen into two disjoint 6,547-case queues: 10,855 Enron, 1,985 Data.gov and 254 Destatis workbooks. All have maximum worksheet reduction at most 50 percent. Workbook reductions include 12,623 cases in the 0–50 percent band and 471 growing outputs. Input-identical files already handled by their separate original-opening/rebuild workflow are not silently counted as new paired captures.

The inherited preparation script initially reported its remaining-selection count using `eligible - 200` after the batch size was increased. Actual queue lengths, selections and summary totals were correct. The independent assignment audit reconstructs the complete eligible set and records corrected remaining counts of 6,547 and zero. Earlier preparation records are preserved; their incorrect display field is explicitly superseded. The subsequent 300-case preparation corrects that calculation.

Evidence in the local validation log directory:

- `open-assignment-frontier-1476-20261204.json`: current versus older input identities, with all open rows retained.
- `long-queue-assignment-audit-1471-20261204.json`: complete 13,094-case set equality, disjointness and count correction.
- `current-input-repeat-assignment-audit-1483-20261204.json`: exact disjoint 600-case current-input assignment.
- `current-input-repeat-handoff-tests-1484-20261204.json`: ten synthetic fail-closed dispatch controls; these start no Excel or corpus runner.
- `current-input-repeat-handoff-replacement-lane1-1485-20261204.json` and the corresponding lane2 record: exact PID/birth and verified console identities for the retired waiting controllers, plus replacement identities. No current native comparison was terminated.

The active handoff waits for every predecessor assignment to have a receipt, verifies input identities and zero active owned-job descendants, runs the 300 repeats, and starts the original 6,547-case queue only after complete closure. A resource stop, altered launcher/queue, missing receipt or failed dispatch prevents continuation. Capacity remains two comparisons and four shared profiles with the existing resource guards.

Assignments supply no scientific coverage by themselves. Supported opening failures, incomplete attempts, unqualified retained evidence, unresolved declarations and pending visual review remain open. The 48-hour observation and subsequent Check Performance stage are still required. Future producer revisions must compare complete input identities rather than excluding files merely because their names appear in historical queues.

## First current-input repeat boundary and coverage refresh

The first lane completed its preceding 200 assignments with 185 no-difference and 15 finding outcomes, then started the prepared 300 current-input repeats. The second lane continues its separate 200-case package. The bounded state-publication recovery and exact predecessor closure remain prerequisites; neither assignment nor controller status constitutes visual evidence.

Qualification1521 binds 938 closed paired observations across six explicitly assigned packages. Reconciliation1523 updates 319 rows relative to R11, leaves 699 replayed rows unchanged, audits all 40,600 rows and retains all 311 historical failed attempts. It adds no new failed attempt at that snapshot. These are overlapping observations from successive snapshots, not 938 newly validated workbooks. R12 subsequently receives four existing native declaration-property qualifications in R13; seven very-hidden sheet declarations are covered without reopening Excel. The two workbooks with raw pixel findings retain those findings. Evidence1527/1529 preserves the complete former rows, native observations and producer lineage.

The initial 300-case repeat failures are recorded separately rather than promoted to completion. The opening-frontier audit1533 finds that the original and SheetShrink workbook XML for `wanderungen-2010120217005.xlsx` is byte-identical, including all 176 defined names, despite a candidate-side name-conflict prompt. This rules out direct modification of that metadata as the explanation; it does not establish a cause or successful import. For Enron `7542048c3de11401fe4e0764ac7f77a016ee010167555a6bb2769aef689316d4.xlsx`, the original already contains duplicate worksheet ID12 and triggers the repair prompt. Neither source is repaired or declared unsupported. Audit1534 retains the first twelve failed repeat receipts and links nine to earlier failure records; three original-side name-conflict cases lack such a record in that ledger and remain explicit new investigations.

The closed-duration frontier1531 observes no attempt exceeding 120 seconds in the completed first 200-case package or the first 33 closed attempts of the second package; their maximum durations are approximately 38.1 seconds. This is a bounded snapshot, not an assurance about subsequent large workbooks. Pixel audit1525 and diagnostic associations1531 retain all findings and `Visual review required`; formula dependencies and common-rectangle equality do not establish an exclusive harmless cause.

## Latest matrix and upcoming lane2 controls

R14 reconciliation1570 updates178 rows from R13, preserving311 historical failed attempts and adding51 explicitly failed current-input repeats. R15 attaches three additional qualified declaration-property records. A method-label replay correction then produces R17, SHA-256 `cceffae4655590e404471ee0844f00f1336de3733d0a54f9a0b508a3da9810a3`. It changes only declaration-method labels in41 workbooks, not their workbook outcomes or pixel findings. The failed R16 partial file is not a completed matrix. Reconciliation source1576 preserves the declared method on future replay; read-only reattachment of all1,061 observations in snapshot1568 is idempotent. See `declaration-evidence-replay-20261204.md` for evidence and the local paper update.

Lane1 continues its300 current-input repeats. Lane2's idle consumer1504 has been replaced by tested consumer1556 (replacement proof1562). After its current200 closes, lane2 first runs four private candidate102 taskpane controls, verifies their retained packages, and then resumes the unchanged300 and6547 assignments. The private controls are not corpus coverage or production admission. A failed control prevents downstream dispatch until investigated. The other native lane remains active; capacity stays at two comparisons/four profiles. The existing offline Atlas039 is a separately bound R9 snapshot and must not be presented as the newer R17 coverage matrix.
