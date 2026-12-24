# Execution, results and evidence contract

These rules complement [the shrinker](shrinker.md) and
[the targeted comparison](targeted-validation.md). They distinguish scientific
outcomes, scheduling, diagnostic telemetry and disposable working files.

## Ordinary configuration startup

The VS Code task `DeltaSieve: Configure validation` invokes
`tools/start-deltasieve.ps1`. The starter opens the `observatory` command.
`-Config` supplies the standalone comparison form and `-StudyConfig` supplies
the archive-study form through their respective CLI options. Configuration
prefill waits for the web Start action. Direct `run` and `study` commands retain
their explicit execution behavior.

Archive-study prefill uses `-Application sheetshrink` and the SheetShrink
executable. The starter rejects that option in the DeltaSieve application shell.
SheetShrink dispatches `observatory --study-config` to the corpus configuration
UI. The supplied nonempty study output root selects the prefilled corpus form.
Unconfigured cleanup keeps the workbook/sheet/chunk Observatory, and ordinary
DeltaSieve startup keeps supplied-source comparison as its initial workflow.

The starter accepts an existing executable through `-BinaryPath`, an explicit
working root through `-DataRoot`, an optional port and browser suppression.
Argument boundaries must preserve configuration paths containing spaces.
This handoff does not migrate saved study identities or establish runtime
compatibility with a different executable. Receipt-based resume retains its
separate identity and locking checks.

## Runtime Office assets

Resident job descriptions retain the transport kind and ID. For a targeted
diagnosis envelope they additionally expose `operation_kind`, the requested
range count, distinct named-sheet count and up to eight sheet/range locations.
Geometry batches accept their actual string-range form. Capture batches accept
their range objects and inherit the enclosing sheet. Only capture operations
contribute to `tile_count`. Missing locations stay unavailable. The Worker
Monitor displays the operation kind when supplied and the transport kind for
older records. This description does not execute an Office operation or create
missing historical observations. Existing immutable hosts require a later
build/restart to emit these fields.

The resident opening sequence is orchestrated by `Open-ResidentClient` in
`office-capture/resident.ps1`. Its cohesive implementation steps live in
`office-capture/resident/Opening.ps1`: initialize the request and capacity,
prepare the copied workbook and add-in, start the owned Excel process, then wait
for add-in readiness. The orchestration retains its opening-time accounting in
`finally`, including start and readiness failures. The readiness metric still
covers process launch through add-in readiness. The structural refactor does not
establish a workbook-load-only duration or a performance improvement.

The standalone renderer, preparation helpers and configurator web assets share
the capture-directory resolver. An explicit `EXCEL_SHRINK_CAPTURE_DIR` takes
precedence and must contain `run-targeted-comparison.ps1`. An invalid explicit
directory fails rather than selecting different scripts silently.

Without that override, `office-capture` beside the running executable is searched
before the existing working-directory and build-checkout fallbacks. Release
packaging must retain the complete Office asset tree. Runtime recipe hashes
continue to bind the selected scientific assets into comparison reuse identity.
Targeted, resident, paired and classic renderer launchers use this resolver.
The study Observatory receives its resolved web root explicitly. Targeted
comparison subprocesses inherit the selected absolute capture directory so
copying the executable into a run-owned host directory does not change assets.
The packaged native host can be `deltasieve.exe` or `excel-shrink-cli.exe` beside
the asset directory. Explicit host parameters and `EXCEL_SHRINK_CAPTURE_HOST`
retain precedence and reject missing files. The PowerShell renderer and Rust
owned-process cleanup both require `src/regression/archive_processes.ps1` and
its `ArchiveProcesses.cs` helper beside the Office asset directory's parent.
Package these helpers together so cleanup uses the same release tree.
This resolver change is one release prerequisite. Relocation of the complete
study runner, regression repository-root assumptions and packaged dependency
verification still need end-to-end acceptance.

Release verification also compares the configuration server's embedded
`sheet-scope.js` and `sheet-scope.css` with the corresponding packaged assets.
The explicit `tools/check-runtime-web.py` check starts a bounded configuration
host, uses GET requests and requires an idle state. It preserves diagnostics
outside the package and verifies the manifest again after server shutdown.
Byte-integrity verification alone cannot detect an old binary paired with
newer assets when both were deliberately entered in the manifest.

## E1. Corpus and workbook identities

Selected-OOXML observation fingerprints and their comparison rules are owned by
`deltasieve-engine::reuse`. The compatibility CLI uses that shared implementation
for both applications. Version-one persisted fingerprints retain the same fields,
member-content digests and coverage checks after extraction. Callers still own
method/environment compatibility checks and the decision to reuse an observation.

Keep the original corpus/archive identity and catalog when processing a subset.
A workbook identity combines corpus ID, archive member index and member name.
Record filenames use a shortened hash of that full identity. A filename alone
is insufficient to identify a result, especially across corpora.

The catalog records uncompressed input size and ZIP identity information.
Partitions are deterministic size-ranked ranges of approximately equal **file
count**, not equal total bytes. Tie ordering uses names/indices. Processing
ascending or descending inside a partition does not change its membership.

`--workbook-list` is a JSON array of full identities: validate duplicates,
unknown identities and partition membership, then restrict/order only the pending
selection. Completed records must not be resurrected merely because they appear
in this list. The explicit `--refresh-preparation` mode requires that list,
includes its completed entries and bypasses preparation reuse. It archives the
prior records and requires fresh comparisons after preparation. Back up affected
preparation ZIPs before invoking this mode. Ordinary resume omits the refresh
flag. Save the selection in the manifest. `--limit` is applied to new pending work,
not a license to truncate a workbook's capture coverage.

The source fingerprint, profile configuration, shrink producer identity and
selection provenance are recorded independently. A copy with the same display
name is not automatically the same input. Do not manufacture a different small
corpus ZIP merely to prioritize original workbooks if their results must resume
under the original identities.

## E2. Preparation versus comparison versus completion

Preparation extracts/converts the source if needed, runs required shrink profiles
and stores reusable ZIP bundles. Targeted mode requires Default only; Check
Performance is an Excel-side comparison state, not another shrink profile.
Preparation success does not mean visual validation has occurred.

A reusable preparation requires the ZIP to exist, matching source fingerprint,
accepted/current producer and valid evidence for every requested shrink profile.
An approved prior producer is an explicit compatibility decision, not automatic
permission to reuse every old executable's outputs after arbitrary shrinker changes.

The targeted completion predicate requires `complete=true`, a compatible recognized
capture policy, the current execution strategy and producer status
`completed_with_limitations`. Completed evidence including Check Performance also
satisfies a Default-only request; a request for Check Performance requires that
additional evidence. It is metadata-based; it does not read and recompare
all retained images on every resume. Fresh report publication now validates its
pair/region/verdict contract before classifying success. Auditing old artifacts
is a distinct operation, not something a completion flag proves retrospectively.

The scheduling repair in this review series uses the effective requested profile
for both initial filtering and the later missing-preparation check. A Default-only
targeted success must not be requeued because unused Maximum/Aggressive profiles
are absent.

Default CLI behavior retries skipped records once per invocation. Use
`--no-retry-skipped` when intentional exclusions and past failures should stay
terminal for that invocation. This flag prevents retries; it does **not** certify
those files. `--compare-only` prohibits a new shrink preparation. See the
[operator commands](../visual-validation/targeted-corpus.md).

Preparation dispositions such as namespace exclusion, no-change/package identity
and “needs visual” remain separate from successful comparison outcomes. A byte-
identical Default preparation does not bypass requested Check Performance work.

## E3. Admission, pause, cancellation and timeouts

The `deltasieve`, `sheetshrink` and `excel-shrink-cli` applications share the internal
`regression`, `capture-host` and `metadata-store` command implementations.
Resident services can therefore reuse the exact executable that started their
comparison. User-facing DeltaSieve configuration remains a separate command
grammar. Missing internal service dispatch must fail explicitly rather than
being interpreted as a workbook or silently selecting another executable.

`sheetshrink.exe` opens its own configurator at `sheetshrink.localhost` with an
OS-assigned available port. A fresh session selects the built-in SheetShrink
producer and retains cleaned outputs beside the report directory. Explicit
existing comparison inputs or producer configurations are preserved.
`deltasieve.exe` opens `deltasieve.localhost` with two-input comparison defaults.
Its initial navigation hides SheetShrink corpus-study actions and its built-in
producer shortcut. Both applications use the same comparison implementation,
report format, preparation utilities and evidence rules. Direct SheetShrink
cleanup arguments retain the existing command-line behavior. The web cleanup
workflow currently also validates its output.

The standalone process panel labels its partner `SheetShrink` when the observed
processing stage has that name, and `Comparison` for an existing or other
processed partner. Configurator edits do not relabel an observed run. These
labels cover resident cards, workflow rows and opening/RAM comparisons. Stored
lane IDs (`SD`/`SDR`), raw findings and historical report labels remain intact.

From a checkout, use `tools/start-deltasieve.ps1 -Application sheetshrink` to
build and launch SheetShrink, or omit `-Application` for DeltaSieve. The launcher's
`-DataRoot` and `-Config` options remain available for either application.

New archive studies use a versioned web/CLI configuration and a new output root.
The launcher freezes the source checksum, configuration, request, controls and
verified executable before starting its runner. Resuming uses the saved launch
receipt and the existing run lock. A duplicate new-run request cannot overwrite
that root. A web disconnect does not relinquish ownership of a launch already
running in the background. Browser handoff requires a successful local health
response whose study root matches the launched output.

The ordinary shrink CLI bounds workbook orchestration by
`--max-active-workbooks`. At most that many dispatcher loops claim inputs, and
each loop claims its next input after completing its current orchestration.
The workbook permit remains held through asynchronous output writing. Pending
inputs therefore do not occupy additional Rayon workers waiting for admission,
leaving those workers available for sheet and chunk work. Input ordering among
concurrent dispatchers is unspecified. The limit includes writer-owned work,
and completion waits for all output writers.

`target_groups` controls concurrent workbook groups, not the number of Excel
processes. The current differing-input Default comparison uses two Excel instances
and rebuilds Default in place. Explicit Check Performance adds one instance.
Identical-input omissions can reduce that count. Historical six-state runs retain
their own provenance. Reducing the target affects admission; already admitted
groups are allowed to finish.
Target zero drains work and then pauses. It must not kill an in-flight capture
merely to meet the new target.

The control room has additional legacy capture-pause/tile settings. Their presence
in JSON does not prove that each targeted phase is dynamically interrupted by
them. Distinguish group admission/pause from pausing command dispatch inside a
workbook. In particular, changing an admission limit is not force-cancellation.

Operation deadlines, workbook deadlines and bounded close/cleanup waits are
different. The native host requires responses from commands; close is bounded by
the smaller of its operation timeout and 15 seconds. Cleanup helpers have their
own bounds. A timeout records a failed attempt and retains context, rather than
silently advancing as if the missing work finished.

Opening processes and Add-in readiness are separate observations. Delayed startup
under concurrent Excel load does not by itself establish a deadlock. Conversely,
PID liveness or an Add-in heartbeat alone does not prove command progress.

## E4. Windows ownership and concurrent registration

Start native `excel.exe /x` clients with the staged Office.js add-in. Use an owned
private desktop for the targeted workflow and separate session/WebView staging.
An optional absolute `EXCEL_SHRINK_WEBVIEW_PROFILE_POOL` enables persistent
isolated profiles for the targeted runner. Rust assigns an exclusively locked
slot to each live resident lane. The same slot has separate `private` and
`interactive` browser directories. Lane transitions retain that lease.
Without this setting, the existing temporary per-session profile remains in use.
The study configurator exposes `reuse_webview_profiles`, defaulting to false.
When selected, the launch receipt binds the pool to
`<output_root>/runtime/webview-profiles`, preserving it on resume. Fresh-profile
receipts explicitly clear an inherited pool environment setting. The checkbox
prefills from a supplied study configuration and never starts the run by itself.

The allocator defaults to two slots for one paired comparison. Set
`EXCEL_SHRINK_WEBVIEW_PROFILE_CAPACITY` to twice the number of concurrent paired
workers sharing a pool (2 through 128). All processes sharing that root must use
the same capacity. The study launcher records twice its configured comparison
group count. Changing that count requires a matching capacity when restarting.
The limit is enforced before creating another slot: locked and quarantined slots
consume capacity, so an unconfirmed abort cannot silently allocate replacement
caches up to the former 128-slot limit. Existing excess slots are preserved, not
deleted or automatically admitted. An `in-use` marker survives an
interrupted lease. Such a slot is quarantined even after its file lock is
released by process death. Normal close clears the marker only after native
cleanup terminates the owned Windows Job and confirms zero active members while
still holding its Job handle. Excel PID exit alone cannot authorize reuse.
Failure to obtain that confirmation fails the pooled close and retains the
marker. Recovery requires a matching terminal resident receipt or a durable
owned-job-exit receipt bound to the exact process birth, lease token, session
and profile. An unlocked slot or dead PID alone is insufficient. Unproven slots
remain quarantined; no cache is deleted automatically. Pool exhaustion is an
explicit queue-stopping infrastructure error.

Measurements retain `webview_profile_policy` as `fresh-isolated` or
`pooled-isolated`. Pooled runs can have warm browser caches. They still start a
new Excel process and must not be presented as cold-cache startup benchmarks.
Do not resolve ownership from a process name such as “all EXCEL.EXE processes.”
Bind process observations and termination to PID **and creation time**, retaining
owned process/job handles where available. A recycled PID must not be killed.

`windows-owners.jsonl` is the launcher's **ownership journal**, not a workbook's
comparison result. Multiple independent launchers can register for one workbook.
The path-specific Windows-session mutex serializes only complete journal appends
and cleanup snapshots. Opening, capture and other groups remain parallel.

Registration checks the attempt generation and stopping marker while holding
that mutex, then checks again after append. Cleanup marks stopping before taking
its locked snapshot. A racing/expired launcher cannot proceed to spawn Excel as
if it belonged to the current live attempt. Lock acquisition is bounded, and an
abandoned mutex can be acquired; exceptions release ownership.

Cleanup must distinguish owned, already gone, reused and unverifiable identities.
Birth-time inspection requests only limited query access, not synchronization or
termination rights. Protected replacement processes may deny those stronger
rights while still allowing creation-time verification. Query exit status through
the identity handle; request wait/termination access only for a matching owner,
and recheck creation time through that second handle before terminating it.
An unverifiable potentially live owner prevents a false “all stopped” claim.
Confirmed-exit receipts cannot authorize terminating a different process birth.
Malformed ownership entries are not ignored as harmless empty results.

Only verified known temporary staging roots may be recursively removed; reject
reparse points before traversal. Once all owning processes are confirmed stopped,
locked leftover stage files are a storage-cleanup warning and need not block all
future workbook comparisons. Preserve deferred-cleanup evidence.

The former shared cleanup gate is not a requirement to keep every peer group
alive until the slowest finishes. Owned processes should close when that group's
evidence needs are satisfied. Within a targeted group, keeping unrebuilt states
for late candidate backfill is intentional and has a separate reason.

## E5. Check Performance and Windows/COM dependencies

Check Performance requires a **positive native outcome**, either confirmed
optimization or no optimization needed. Merely opening its pane is not success.
The native adapter operates on the group's existing Excel copy/private desktop.
It is distinct from the normal Office.js workbook command API. Excel build,
localization, UI availability and native adapter support can affect this phase.

Pane discovery first enumerates native child windows of the exact owned Excel
root, checking their process identity and root ancestor. Only `MsoWorkPane`
handles are converted to accessibility elements before matching the localized
performance-pane title. This avoids traversing the whole worksheet accessibility
tree merely to locate a native pane. Providers without native pane handles retain
the accessibility lookup fallback. The selected pane's bounded control traversal,
unique-action requirement and positive completion requirement remain unchanged.

Office.js handles ordinary save, calculation, cell captures and row-height work.
The current workbook calculation endpoint uses `CalculationType.fullRebuild`,
waits for calculation completion with an internal bound, then saves.
Legacy XLS -> XLSX conversion and standalone chart-sheet fallback still need
Windows Excel automation. The Rust servers do not eliminate those platform
dependencies. Extra COM-only timing workbook opens are not part of the specified
targeted startup measurement.

Startup time is launch -> verified Add-in readiness: it includes workbook opening,
task-pane initialization and first successful workbook/host communication. It is
not a pure `Workbooks.Open` benchmark. Read process memory externally against its
exact identity at that observation. Do not wait for a partner merely to timestamp
an already ready client, or present one readiness sample as a complete memory peak.

Optional `startup_diagnostics` records the browser document's epoch time origin,
monotonic milestone offsets, and up to 24 resource timing entries. Milestones
cover Office script loading, Office readiness, resident script loading,
configuration retrieval and workbook identity verification. Resource entries
retain paths and durations without query strings. The native host accepts at
most 16 KiB of this diagnostic object per client and resets it on configuration.
Older clients may omit it. Missing diagnostics do not establish a fast startup.
The readiness verdict and scientific comparison remain separate from these
observations. Correlating document navigation with the owned process birth time
can localize a delay before browser navigation, but cannot identify its cause.

## E6. Authoritative result and failure semantics

| Artifact / field | Meaning |
| --- | --- |
| `records/<identity hash>.json` | Durable corpus record, provenance and selected result references |
| Prepared ZIP | Reusable raw/conversion/shrink inputs and preparation measurements |
| `report.json` | Completed targeted pair verdicts and scientific diagnostics |
| `partial-report.json` | Provisional/incomplete observations; cannot certify whole-attempt success |
| `failure.json` | Explicit failure reason for the attempt |
| `portable-report.json` | Report with transferable relative artifact references |
| `xml-changes/NN.jsonl.gz` | Detailed retained XML change evidence for a transition |
| Telemetry / queue | UI observations and scheduling; not a replacement for report evidence |

Classify only after the command succeeds, the completed report is readable and
its required pair/region structure is valid. A difference is the union of explicit
pixel, geometry, chart-presence and rendering flags across requested pairs.
Missing Boolean flags must not become `false`; missing arrays must not become
empty successful comparisons. The report contract also rejects duplicate pairs,
duplicate regions, mismatched region sets and missing image references.

An “unchanged” targeted result concerns its recorded scope. Namespace exclusions,
technical failures, interrupted attempts, zero-area chart observations and zero-
candidate reports are different categories; their counts must stay interpretable.

## E7. Evidence compression and deletion ordering

Write every retained XML change to gzip JSON Lines, with a schema header and
shared context dictionary. Rows retain sheet, location, before/after identities
and opening/saving overlap. The main report stores counts and a reference instead
of duplicating millions of change objects. These are fingerprints of XML content,
not necessarily literal full cell XML; the CF inventory is a separate source of
raw rule-node evidence. Exterior omissions are counted, not invented as gzip rows.

For schema 1, the gzip's first JSON line names `schema`, a `contexts` array and
the ordered `columns` array:

```text
sheet, location, before, after, context_before, context_after, also_in_original_open_save
```

Subsequent lines are arrays in that order. Context values in each row are integer
indexes into the header dictionary; before/after values can be null for absence.
`location` distinguishes `cell:A1`, row metadata and column/default changes.
The `.pending` gzip is finished, flushed and synchronized before being renamed
and referenced by the report. A pending file is not a completed audit.

Compare original-resolution pixels **before** creating equal-image previews.
Keep different regions and their eight captured grid neighbors at full resolution.
The neighborhood is among captured regions: it does not retroactively acquire
otherwise absent neighbor screenshots. Equal regions can use the configured
preview width; zero preserves full resolution. Encoded duplicate images can share
one retained file without collapsing distinct verdicts.

Before retaining or discarding an image, resolve its existing filesystem path
and the attempt root to validate ownership. Windows verbatim and ordinary path
prefixes may identify the same owned file. Symlinks and resolved paths outside
the attempt remain rejected. The report-opening helper supports both the
source checkout's `excel-shrink-cli/src/regression` layout and the runtime
package's `src/regression` layout.

Persist original image hashes, original/retained dimensions, mappings and verdicts.
First publish the completed and portable reports referencing durable retained
files; only then delete superseded images. Charts keep their separate evidence.
Remove disposable XLSX states only after scientific evidence is published.

`workbook_bytes` records raw-input and working-state sizes before deletion,
including original/default before save, saved states, Check Performance before/
after optimization and rebuilt states. Missing this field in older reports means
**not recorded**, not zero bytes or zero cleanup. The old states generally cannot
be recreated bit-for-bit by opening/saving again, especially with volatile input.

For comparisons of reduction, distinguish:

1. raw input -> Shrink output;
2. raw input -> ordinary Excel-saved Original;
3. Check Performance's own saved baseline -> its optimized/saved result;
4. opening/saving/rebuilding of subsequent copies.

Do not attribute all bytes removed by an ordinary Excel save to Check Performance.

## E8. Transfer, merge and backups

Portable bundles carry records, referenced images/audits and machine/run manifests.
Import checks corpus/catalog compatibility, package paths and artifact hashes.
Repeated identical imports are idempotent; conflicting records are retained for
review rather than silently overwriting another machine's result. Artifact hash
integrity is not a new independent visual comparison or a proof of report semantics.

Do not transfer absolute source-machine paths as the only usable evidence links.
Use the portable relative references on the receiving machine. Preserve original
producer/machine attribution instead of crediting imported work to the receiver.

Historical image/result groups may be moved to another disk only after verified
copying; keep original report paths reachable, e.g. with checked directory
junctions. Both metadata and external evidence disks then form the backup.
Moving old immutable evidence does not authorize deleting current inputs,
prepared ZIPs or an active attempt. A fresh comparison reset must not reset
reviewed terminal exclusions merely because they have no prepared ZIP.

## E9. Telemetry and the Observatorium

A comparison can leave a final `running` telemetry snapshot if its publisher
ends before publishing a terminal state. The read-only registry adapter may move
that snapshot out of active work only when a matching, identity-verified final
workbook record exists and every recorded Excel PID/creation-time pair is
positively confirmed absent. Unknown process observations retain the active
snapshot. The derived `attempt_ended` status records incomplete terminal telemetry,
keeps the saved workbook verdict authoritative and does not invent an exact exit
time. The original telemetry and scientific record remain unchanged. Explicit
retirement IDs remove reconciled snapshots that fall outside recent history.

- Cyan stationary chip/gear: Windows process liveness for exact PID/birth.
- Green Excel symbol: opening / known workbook lifecycle / confirmed closure.
- Violet XML symbol: timestamped host XML analysis activity.
- Heart curve: only actual Office.js heartbeat messages, never PID probe ticks.
- Capture progress: selected-region work; discovery counts can temporarily be
  raw candidate counts and must not be presented as measured differences.

The current read-only Observatory adapter joins active records to their exact
targeted run and resident metrics. It validates PID and creation time before
exposing received Add-in heartbeat timestamps/counts. Repeated API reads do not
generate new beats. Historical cards without such data must not substitute PID
heartbeats. The display is optional; closing it must not stop comparison work.

Heartbeat absence means no recent Add-in signal, not automatically an Excel
deadlock. A blocked Excel command, starting/reloading pane or CPU pressure may
explain delay. Keep heartbeat age, process liveness and actual work progress
separate. Glow/afterglow conveys recent activity, not a new measurement.

## Source map

| Rules | Main source under `excel-shrink-cli/` |
| --- | --- |
| E1-E3 | `src/regression/archive/study/{mod,selection,preparation,progress,scheduler}.rs` |
| E4 | `src/regression/archive/worker.rs`, `src/regression/archive_processes.ps1`, `ArchiveProcesses.cs`, `office-capture/TargetedResident.psm1` |
| E5 | `office-capture/CheckPerformance.psm1`, `TargetedChartSheets.psm1`, `resident.ps1`, `web/targeted-diagnosis.js` |
| E6-E7 | `src/regression/archive/study/prepared/targeted.rs`, `targeted/{contract,retention}.rs`, `src/regression/targeted_comparison/{reporting,change_evidence}.rs` |
| E8 | `src/regression/archive/study/{transfer,provenance}.rs`; local backup scripts are deployment artifacts, not core requirements |
| E9 | `src/capture_host/control_room/targeted.rs`, `office-capture/control-room/{targeted-model,process-icon-shader,targeted-panel}.js` |

### Adaptive capture evidence compatibility

`capture_partition: visible-geometry-v1` changes image partitioning, not the
selected coverage union or the `targeted-content-grid-v2` coverage policy. Earlier
completed grid results remain reusable with their original producer identity.
New reports require explicit side geometry, rendering states and `pixels_compared`;
a null image is legitimate only for verified zero-area geometry. Missing or
positive-area image evidence still fails the completed-report contract. Adaptive
retention preserves differing rectangles and their actual neighboring cell
rectangles at full resolution, including neighbors at a large rectangle's far
edge. Confirmed-equal other images can still become deduplicated previews.

### Version-three state selection and resume

`targeted-content-grid-v3` adds explicit byte-identity and conservative no-rebuild
exclusions. The actual pair set is derived from the six `state_decisions`, not
assumed to contain five/nine comparisons. Every pair whose endpoints are observed
remains required. Missing actual observations cannot be replaced by empty arrays.
Independent native Check Performance confirmation remains mandatory when requested.

Complete version-two results are still accepted when their Check Performance
inclusion matches the request: they used the earlier full state sequence. They
retain their original policy and producer identity. They are not rewritten or
reopened just because the current runner can skip work. Unknown policy versions,
failed/partial records and mismatched requested CP coverage remain ineligible.
New records retain input-identity, state decisions and rebuild checks alongside
the portable report. Reports contain no invented images for omitted states.

The Observatory keeps omitted lane cards with an explicit reason and no process
heartbeat/progress simulation. An empty completed candidate selection says
`No capture candidates found`; discovery/planning remains indeterminate. Rebuild
counters say not performed when omitted. File byte sizes describe their named
artifacts: an unopened `default.xlsx` working copy is not an observed SD state;
use `state_decisions` to interpret it and `input_default` for raw shrink size.

### Observatory display reads

`/api/state` preserves its complete corpus response. The targeted UI requests
`group_scope=live` after the paged workbook index becomes available. This view
includes every active group, the selected workbook and eight recent summaries.
`groups_total` records the complete count. Historical navigation uses
`/api/workbooks` independently of this display projection.

Parsed display snapshots and browser diagnostics have bounded caches. Metadata
changes invalidate snapshot entries, with a forced reread after 30 seconds.
Read errors discard cached entries. Scientific evidence and reuse eligibility
remain owned by the comparison pipeline. Hidden historical cards retain their
records while releasing their canvas and observer resources.

### Optional SQLite diagnostics

`EXCEL_SHRINK_SQLITE_METADATA=1` enables per-owner SQLite diagnostic storage.
Comparison snapshots and resident event batches are committed independently of
scientific result records. Acknowledged event UUIDs are deduplicated, conflicting
reuse fails, and terminal comparison state is committed immediately. Readiness
metrics and watchdog counters retain their existing file contracts. Historical
JSON remains readable and migration never removes source documents or binary
evidence. See `../visual-validation/sqlite-metadata.md` for activation, export
and backup constraints. Diagnostic consolidation does not alter capture scope,
image comparison, exclusion decisions or result reuse eligibility.

### Resident exit confirmation

Closing an owned Windows Job Object requests termination asynchronously. The
resident launcher allows up to ten seconds, shared across all its clients, for
the retained process handles to signal exit. Checks finish immediately when all
clients exit. After the launcher finishes, the targeted host allows up to five
additional seconds for its retained Excel handle. An unconfirmed exit remains a
failure with explicit uncertainty; elapsed deadlines never imply successful
cleanup. These bounds accommodate delayed teardown under load without adding a
fixed sleep to ordinary closes.

### Independent Check Performance preparation

`regression performance-prepare` accepts prepared XLSX inputs and a new output
directory. It runs a separate continuously refilled queue in long-lived owned
Excel instances. Its worker target is independent of shrinker threads and may
exceed logical processors. The shared pool enforces a 512 MiB memory-reserve
floor, closes each workbook before reuse and replaces failed instances.
Unchanged pool polls coalesce heartbeat and status writes into the existing
one-second publication interval. Worker creation, retirement and removal retain
immediate publication. Native job deadlines remain attached to job progress.
UI automation runs on each worker's private desktop, with the previous native
performance pane closed before requesting a fresh optimization result.

Preparation retains saved-Original and before/after optimization controls, hashes,
native confirmation, per-input outcomes and producing-environment measurements.
The exact input baseline is copied and byte-verified before Excel admission,
retained as `baseline.xlsx`, and opened read-only. Its relative receipt is usable
after relocation of the preparation directory.
The initial saved copy uses SaveAs. Optimization controls share that working
filename, and this operation requests no rebuild. Source workbooks stay read-only,
macro execution and external-link updates are disabled, and AutoRecover is
disabled for owned instances and workbooks. Completion requires a positive native
optimization/no-work response and all expected artifacts. Generation never
certifies visual equality. A failed input remains failed and causes unsuccessful
command exit without discarding other completed inputs.

See `../visual-validation/experiments/performance-preparation/README.md` for
the bounded native tests, retained evidence and current integration scope.
`prepared-artifacts.md` specifies the pending stable source-manifest and portable
package contracts, including baseline mismatches and producer/local measurements.
## Corpus resume planning

The local Observatory offers `/api/live` as a shared WebSocket for the compact
run status and retained capture-job cards. Each connection receives one complete
baseline, then sequenced RFC 6902 patches. Comparison objects are keyed by attempt
UUID so a changed card does not replace the completed history. The compact queue
is replaced as a unit. Existing HTTP readers remain compatible.

The browser rejects revision gaps and unsupported patch paths, reconnects with a
fresh baseline, and falls back to HTTP while disconnected. A confirmed control
write invalidates the cached live state. Connections retain one previous
snapshot each, with at most four simultaneous connections and a ten-second send
deadline. Missed sampling ticks are skipped. The server samples every three
seconds and uses the existing bounded comparison registry.

The group controls distinguish requested concurrency, effective concurrency and
the running warm pool's supported group capacity. Older fixed pools disclose
when an increase requires restarting. Dynamic pools disclose on-demand growth.

New web-study configurations default to `warm_workers=true`. The configurator
exposes this choice and freezes `EXCEL_SHRINK_WARM_WORKERS` as `1` or `0` in the
launch receipt, overriding inherited environment values. Saved configurations
that predate this field deserialize it as false. Resume uses the existing receipt.
Warm studies permit at most 32 comparison groups and require the SheetShrink-only
comparison workflow. Integrated Check Performance requires disabling warm workers.
Independent Check Performance preparation retains its separate worker pool.

New study receipts explicitly bind their capture-assets directory. Runtime-root
resolution recognizes the source-checkout layout and the portable layout with
its release manifest and both archive-cleanup helpers. It rejects incomplete
portable layouts before producing a launch receipt. Resuming an existing receipt
continues using its recorded environment.

Saved record lookup uses an identity-to-position index during initial selection,
preparation reuse and comparison construction. Duplicate imported identities
retain the first-record lookup behavior. The index is rebuilt after preparation
and extended when a record is appended. Reuse eligibility, source identity and
comparison-policy checks continue to decide whether an attempt is required.

Startup telemetry distinguishes saved-result checks, prepared-artifact checks,
preparation classification and comparison planning. Bounded preparation and
planning loops publish counts at intervals of 256 records. These counters measure
planning work and do not count as successful visual comparisons.

