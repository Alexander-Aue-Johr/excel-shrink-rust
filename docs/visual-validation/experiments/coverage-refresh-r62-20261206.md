# Coverage refresh R62 and calendar follow-up

This is a local post-submission observation. No publication or Origin update was performed.

The R62 coverage matrix contains 40,600 inventoried workbooks. Of these,
32,468 have admitted evidence and 8,132 remain uncredited, including 494
without a supported producer output. Admitted evidence includes exact-input
identity controls and qualified payload reuse as well as native paired
observations; it does not mean that every workbook has a fresh pixel capture
or that all findings received human review.

Evidence is in `J:\deltasieve-work\post-icde2027\paper-aligned`:

- `current-module1-integration-3044-20261206.json`: refreshed the obsolete
  Module1 declaration binding using existing exact-input native properties.
  The old scope remains in history. All 40,600 rows were checked for unrelated
  changes and six invalid binding controls were rejected.
- `current-native-property-integration-3048-20261206.json`: admitted 104
  additional closed paired observations and five declaration scopes. Existing
  raw findings, historical observations, and unrelated row fields remain.
- `current-identity-snapshot-integration-3054-20261206.json`: admitted two
  additional exact-input Original rebuild controls, with 30 qualification
  mutations and ten integration binding mutations rejected. These controls
  do not imply two independent pixel comparisons.

The qualification and integration jobs closed with return code zero and zero
owned active processes. The canonical snapshot is
`E:\deltasieve-work\post-icde2027\coverage-ledgers\coverage-matrix-border-padding-1919-20261206-r62.jsonl.gz`.

## Calendar findings

Enron workbook
`cedc766ab63d6dea33f46e13c7ad812bf6e280ce1dc9983b0475b0e1c7de3768.xlsx`
has 13 worksheet findings in batch 0009, case 025664. Each complete native
saved-value diagnosis traces two changed cells to `CELL("filename",A1)` and
`NOW()`. Exact RGB comparisons put every changed pixel into one narrow text
line near the bottom of its capture. Both full April captures were inspected:
their calendar area is pixel-identical and the temporary path differs below it.

This supports the category `environment_or_volatile_suspected`. It does not
prove exclusive pixel causation for every sheet. All 13 raw findings retain
**Visual review required** and `researcher_reviewed=false`.

The bound evidence is `calendar-context-assessment-3051-20261206.json`, with
report/image hashes, full native diagnoses, pixel bounds, and the explicit
scope of LLM inspection. No production capture or verdict rule changed.

## Incomplete attempts

`native-failure-census-3056-20261206.json` preserves three earlier incomplete
attempts. One was blocked by an Original repair prompt; two timed out waiting
180 seconds for recalculation. Those two failures occurred before the
demonstrated capture stage, so excessive capture planning is not an established
cause. Isolated retries and further investigation remain required. These
attempts receive no completion credit.

Follow-up `recalculation-timeout-detail-3057-20261206.json` and
`timeout-payload-and-progress-3058-20261206.json` bind the actual client metrics.
Both Originals reached `rebuild_waiting_for_calculation`; they had zero
uploaded captures and their profile jobs subsequently confirmed exit. Their
matching formula-token counts include OFFSET, TODAY, and swapprice1–9, but
ten ZIP parts differ between the Originals. They are distinct inputs and
neither result may be inferred from the other. The evidence does not establish
whether calculation itself or the following calculation-state query stalled.
No modal dialog or particular formula is established as the cause.

## Additional five worksheet findings

Batch 0009 case 008049, Enron workbook
`39e8ae2fe9363498e5b6edf938fcdb859cf99c6d33db13bd059b64e56cb36188.xlsx`,
has findings on Alpha, Contact, Location, Owner, and Raptor_Non-Raptor.
`alpha-context-findings-3059-20261206.json` binds all images and diagnoses.
Each exact RGB difference is confined to a 12-pixel-high line; native diagnoses
completely trace changed saved values to file context and volatile formulas.
The provisional category is `environment_or_volatile_suspected`, without an
exclusive pixel-cause claim. No human review or LLM visual image inspection
was performed for these five captures, and all require visual review.

## Desktop protection

The current native controller remains limited to one worker. The independently
running health watcher samples CPU, DWM, WSL, RAM, disk reserves, and verified
controller identities. It requests a workbook-boundary stop for sustained
pressure. Recent measurements showed WSL absent and about 69–70 GiB RAM free;
DWM remained elevated at roughly 49–73 percent of one logical core. These
measurements do not prove subjective responsiveness or the required 48-hour
stability window. The second lane remains stopped.

The local Atlas 047 is still the frozen R54 presentation, not an R62 export.
The newer evidence must be included in a subsequent bounded local export;
existing public and offline versions are unchanged.

## Full remaining-work accounting

`open-work-accounting-r62-3060-20261206.json` checks the whole matrix against
both frozen queue assignments and their actual receipts. Its bounded job
closed with return code zero and zero owned active processes. At this snapshot:

| Disposition | Workbooks |
| --- | ---: |
| Admitted evidence | 32,468 |
| Assigned, no closed receipt yet | 5,031 |
| Closed success awaiting qualification | 25 |
| Closed failure in those assignments | 2 |
| Supported and open outside both queues | 2,580 |
| No supported producer output | 494 |

These categories sum to 40,600. Assignment includes the paused second lane;
it must not be interpreted as concurrent execution. Receipt arrivals after
the snapshot can change disposition without changing the frozen R62 matrix.

The 2,580 outside both queues include 1,894 changed-output repeats, 456
unadmitted payload-reuse candidates, 96 awaiting evidence, 51 older scopes
requiring qualification or repetition, 50 opening problems, 31 other failed
attempts, and two capture-extent reviews. All remain part of the goal.
`unassigned-open-supported-r62-3060-20261206.jsonl.gz` is a candidate inventory,
not an executable queue: input hashes must be checked afresh, existing method
admissions and failures inspected, and assignments reconciled before launch.

The current admitted corpus counts are Destatis 871/1,182, Enron
24,126/30,301, and Data.gov 7,471/9,117. Data.gov includes the 494 inputs
without supported producer outputs in its denominator.

The authorized desktops were probed again in
`authorized-desktop-reachability-3062-20261206.json`. Both SSH ports timed out.
No Laptop was contacted, remote jobs launched, or individual pauses changed.

## Throughput and follow-up partition

`current-throughput-and-slow-cases-3064-20261206.json` measures 307 closed
successful receipts in the active one-worker batch. The last 15/30/60-minute
rates were 188/186/184 workbooks per hour. The longest observed closed case
was the 13-sheet calendar at 51.42 seconds, including retention. The next two
were 28.11 and 26.13 seconds. This is a measurement of the completed subset;
it does not predict unstarted large files or clear unresolved failures.

`followup-work-plan-3063-20261206.json` partitions the 2,580 outside both
queues into 2,499 native follow-up candidates and 81 opening/attempt failures
requiring controlled diagnosis. The two capture-extent cases are included
among the native-repeat candidates. Input identity, current admission,
resource reserves, and fresh assignment exclusion must be checked before
launch. This preparation launches no additional worker and excludes no
supported workbook from the final goal.

## Pending Atlas assessment import

`atlas-next-context-assessments-3065-20261206.json` translates the calendar's
13 findings and the Alpha workbook's five findings to the existing
`formula_suspected` presentation category. The Atlas source defines this as
“Suspected formula or environment variation”, with a violet dotted marker.
All 18 remain `visual_review_required`, with `researcher_reviewed=false` and
no exclusive pixel-cause claim. Only April 00 has `llm_full_pair_viewed=true`;
the other 17 have not received full-image visual inspection.

This is a pending import artifact, not a change to Atlas 047. The next exporter
must verify exact source-report/candidate membership before adding it. It must
also preserve the distinction between automated native diagnostics and actual
LLM inspection: the old review preparation template's shared
`bound_assistant_inspection_and_automated_diagnostics` method must not be used
for the 17 unviewed sheets. Their classification is automated and provisional.

## Two substantial linked-image findings

Batch 0009 cases 013494 and 017039 are Enron workbooks
`6763ea34f37651ca18b54c93a2bef89cc369e53f008660296055696225e3aee7.xlsx`
and `8666153996f30482ea95d210ac7cef841c7ac289210027a11f422277f8ea6238.xlsx`.
Both full image pairs were inspected. Their `source` sheet, range A1:L38,
shows visibly different broken-link messages and generic image placeholder
sizes. These are substantial pixel changes, not minor chart antialiasing.

`linked-image-state-inspection-3071-20261206.json` binds the reports, image
hashes, and actual raw/saved/rebuilt input hashes. Each native saved-value
diagnosis is complete with zero changed cells. The selected drawing, media,
and chart ZIP payloads match within both pairs in all three states (two parts
per input). This narrows the investigation but does not prove that effective
worksheet formatting or another indirect dependency is irrelevant.

External-resource/cache behavior is a hypothesis. A controlled repeat with
unchanged Original copies is still required to test rendering variability;
no such native control has been claimed. Both cases remain **unclassified**,
**Visual review required**, and `researcher_reviewed=false`. Existing images
and raw differences are preserved. No production rule or input was changed.

## Original-payload linked-image control and regular resume

The outstanding unchanged-Original control above was subsequently run for
`6763ea34…` using the frozen runtime112 independent reference mode. The
regular lane stopped at a verified workbook boundary with 361 closed cases
(350 without differences, 11 with findings), and its controller exited.
No active comparison was interrupted and no second worker was added.

`linked-image-original-control-proof-3075-20261206.json` binds the control.
Its two inputs have identical decompressed ZIP parts but different container
bytes; neither contains a SheetShrink transformation. Both were rebuilt,
saved, and captured under an explicit `source!A1:L38` plan. Their native
geometry and 1089×980 image dimensions match, but 33,629 pixels differ. Both
full images were inspected and visibly contain different broken-link/error
placeholder states. Native elapsed time was 14.80 seconds; the complete
bounded job took about 16.03 seconds and closed with return code zero and
zero owned active processes.

This establishes a non-SheetShrink counterexample for this workbook. It does
not prove exclusive causation for every earlier production difference or
clear any other linked-image case. No existing raw finding was waived and no
researcher review or corpus completion was added.

The regular lane resumed as
`production-v112-worker1-batch0010-resume-20261206`, with exactly 2,356
unstarted assignments retained. Its launcher requires the closed control
receipt and preserves the runtime admission, input-hash checks, resource
reserves, and profile policy. The desktop-health watch list now includes
this lane. The verified old watcher was replaced only after the control
closed; durable minute history remains. The first DWM delta after watcher
restart must not be interpreted as an idle sample.

The local shared formula/dependency section used by both papers now records
this counterexample and its limits. It does not claim that linked-image
findings are automatically harmless or that all corpora are complete.

## Explicit external-image dependency audit

`external-image-dependency-audit-3082-20261206.json` checks five actual finding
workbooks, including the first resumed-batch finding `9b4d0408…`.
It resolves DrawingML `a:blip` `r:link` identifiers against image-type package
relationships with `TargetMode="External"`, using fully qualified XML names.
Each workbook has 14 external image relationships and 28 linked references.
The drawing XML and image relationship parts match within every raw, saved,
and rebuilt pair. Targets were not fetched; their strings are stored only as
digests in this diagnostic.

This detects external-resource dependence, not the cause of an individual
pixel difference. All five findings remain unclassified and review-required.
Only the two earlier full image pairs were visually inspected in this group;
the other three received the package audit only. The audit is a separate
read-only diagnostic, not a deployed production classification/capture rule.
