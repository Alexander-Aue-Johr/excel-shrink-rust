# Recalculation timeouts and direct XLL-call scheduling

The ordinary full-cohort queue stopped at a supervised closed boundary after 13 successful comparisons and two failed attempts. Enron workbooks `70efdcdc8bc6330d24053c673e37979ed45c5fdfa656a48766a5672b081db2c5.xlsx` and `285ef355ed1cd3202cae29ba5e19266f0ca82b68d4627306a3d09531b2a74f02.xlsx` each timed out waiting 180 seconds for the recalculate command. Their native jobs closed empty. These failures remain open; they are not visual comparisons or unchanged-value results.

Both inputs and their SheetShrink outputs contain 310 formulas, including 224 `_XLL.AGC` calls and four `_XLL.ASN` calls. Source metadata contains no external-link parts. Heartbeats continued during the first timeout, but heartbeats establish session activity rather than completed calculation. Diagnostic 3836 retains the actual metrics and input identities. Boundary request 3837 and closure 3838 preserve all 15 receipt identities and 4,451 unstarted assignments.

Standalone Original-only control 3841 uses different paths with byte-identical frozen Original contents. The admitted identity dispatch opened no candidate lane and reproduced the same 180-second recalculation timeout. Its owned job closed empty. Interpretation 3843 therefore establishes reproduction without SheetShrink, but does not establish that the XLL calls caused the timeout or that an add-in is missing. No cached-only comparison substitutes for the required full rebuild.

## Scheduling inventory, not a validation shortcut

Inventory 3845 inspects direct cell formulas in candidate worksheet parts. It masks quoted strings and worksheet names before recognizing XLL function calls. Nine formula examples and four real Original/candidate inputs check this recognition. The candidate XML budget is 16 MiB per workbook. Larger inputs, unexpected namespaces and nonmatching files remain in the ordinary queue with full native checks; this inventory does not guarantee absence of external function dependencies.

All 4,451 unstarted assignments form a checked disjoint partition: 4,394 ordinary assignments and 57 direct-XLL follow-ups. The 57 remain required work, alongside the two failed attempts. Positive candidates receive a fresh full hash check; negative inventory observations use stable size/mtime only, with full input hashes still mandatory at native dispatch. No unsupported-input or successful-validation status follows from this scheduling classification.

Preparation 3847 preserves the launcher function ASTs, runtime117, producer1919 outputs, all reserve limits, the five-second closed-case gap and the four-slot profile pool. Eight negative controls in 3849 check diagnostic closure before startup 3848. Bootstrap 3850 starts the registered single paired worker only after the actual earlier controller and diagnostics have exited, receipts are closed, the full partition matches, usable profile slots are released, historical quarantines are unchanged and fresh health/watcher admission succeeds. No pressure stop resumes automatically. The 127 ambiguous-ID cases and 95 other follow-ups also remain explicit obligations.

No throughput improvement is claimed from the presence of 57 XLL cases: their individual native behavior has not been measured. Original-side failure, exact causal diagnosis, successful full rebuilding and visual equality remain separate claims.


## Pending calculation is not an unresponsive Office.js call

Readback 3909 (December 7) reconstructs the already closed Original-only
70efd control from its retained launcher events. It contains 36 distinct
calculation-progress snapshots, all reporting `Pending`. The last reports
4,215 observations over 175.582 seconds; its longest reported `context.sync`
is 26 ms. The FullRebuild dispatch therefore returned and the add-in continued
polling calculation state. The outer command timeout does not establish a
blocked API invocation, failed heartbeat, image capture or exhausted RAM.
The Original remains unverified; no timeout or completion rule was relaxed.

Read-only inventory 3908 rechecks input hashes and startup sheet declarations
for the 57 scheduled XLL follow-ups: 51 start on a worksheet and six on a chart
sheet. The separate Original-only timeout control starts on a chart sheet.
These observations do not prove that either XLL formulas or chart activation
caused the unfinished calculation. They motivate controlled tests separating
startup view from formula dependencies before changing production behavior.
All 57 follow-ups and the earlier failed attempts remain obligations.

Private fixture3910 changes only workbookView activeTab from its default zero to one. All other ZIP part payloads remain byte-identical; its two dispatch inputs are byte-identical to each other. It has not been run natively. Interpretation requires native saved-view confirmation and the unchanged rebuild-completion criterion. The frozen Original and production queue remain unchanged.


## Native startup-view intervention

Control3923 confirmed saved native activeTab=1 for private fixture3910. Its
rebuild nevertheless reached the existing180second timeout. An independent
ordinary Original-only control completed during the same controlled experiment.
The view intervention therefore did not resolve this run; the concurrent
execution context remains an explicit qualification, and XLL causality is not
isolated. Both native jobs closed with zero owned processes before the ordinary
paired queue resumed. No producer or capture-method change, timeout relaxation,
unsupported-input classification or validation credit followed from this test.
See dual-original-profile-isolation-20261207.md and readback3932.


## Single-factor formula controls prepared on December 7

Read-only inspection of the failing Original found 228 direct `_xll` formula
cells among 310 formulas and 698 stored cells. All 228 already carry cached
`#NAME?` errors and `f/@ca="1"`. These cached errors are observations of the
input, not proof that the XLL calls cause the native Pending state or that a
particular add-in is missing.

Private experiment 3951 prepares three controls: a payload-identical repack,
replacement of just those 228 formula expressions by the error literal
`#NAME?`, and removal of just their `ca` attributes while keeping the original
expressions. Independent whole-worksheet readback 3952 confirms unchanged cell
membership, 310 formulas in every control, identical cached values and cell
attributes, and byte-identical non-worksheet ZIP parts including the calculation
chain. Both interventions change only their intended 228 formula properties.
The original corpus input is unchanged.

Native execution is still required: the error-literal control's behavior in
Excel has not yet been established. These fixtures grant no coverage,
unsupported-input classification or production workaround. They are intended
for a later supervised native boundary, without competing for the two profile
slots currently used by the regular paired worker. The initial preparation
3950 failed on self-closing cell fragments before publishing a fixture; 3951
uses a corrected matcher and a separate output directory.


## Native execution of the formula controls

At the next clean boundary, queue4 stopped after 88 completed attempts and
released its usable profiles. The two interventions ran sequentially under the
unchanged native117 guard and 180-second operation timeout. The error-literal
control completed its native Original rebuild and retention. Independent reads
of its native open-save and rebuilt snapshots retain all 310 formulas, including
228 literal `#NAME?` formulas: this was not success caused by Excel discarding
those formulas. The without-ca control retains all 228 XLL expressions without
ca attributes in its native open-save snapshot, but again times out on the
recalculate command. Both owned jobs closed with zero active processes.

This implicates the XLL expression texts, rather than ca alone, in this specific
input's incomplete rebuild. It does not identify a missing library or establish
that every XLL workbook is unsupported. No production workbook or validator rule
was changed, and no completion credit was granted to this input. Queue5 resumed
the exact 3,995-row unattempted suffix with the same paired-worker method, four
profile slots, unchanged quarantines, resource floors and desktop-health watcher.
Local evidence 3958–3962 and 3969 binds closure, native receipts, native snapshots
and watcher-acknowledged resumption.
