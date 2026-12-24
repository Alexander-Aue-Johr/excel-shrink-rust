# Existing taskpane conflicts with capture instrumentation

Data.gov `surveying-establishment-success-a-capstone-survey-of-ifloracarus-perrepae-i-and-ineomusoti__12d41c4f-cf7c-49f4-a9ba-aaebe66166af_341c741a85c8.xlsx`
failed in production batch 21, case 039752. The native owned job closed. No visual
comparison result was obtained for this attempt.

The original and current SheetShrink output contain identical taskpane package
parts, including an existing web extension with ArcGIS map configuration.
`CaptureSetup.psm1::Add-AutoOpenTaskpane` rejects an existing
`xl/webextensions/taskpanes.xml` or `webextension1.xml`. This explains the
preparation failure; it does not establish that Excel cannot open the workbook.
It is not a SheetShrink visual regression or a reason to waive the comparison.

The input-bound audit is
`J:/deltasieve-work/post-icde2027/paper-aligned/existing-taskpane-capture-conflict-proof-1222-20261203.json`.
It retains archive and part hashes, the existing package relationship, the
failure identity and the closed-job observation. Corpus inputs and the running
runtime 94 were not modified.

## Required fix and verification

Injection and removal must be changed together. `Remove-TargetedTaskpane` currently
assumes exclusive ownership of the web-extension parts. Simply relaxing the
opening guard would leave cleanup unable to preserve another add-in safely.

The implementation needs to:

- Add our taskpane with unique package and relationship identities, preserving
  existing add-ins, their settings, bindings and relationships.
- Record which parts, relationships and metadata entries belong to this
  injection. Remove only those entries from saved capture copies.
- Preserve foreign updates made by Excel; restoring an original metadata backup
  over a legitimately updated saved part would lose evidence.
- Reject malformed, ambiguous or dangling package references before modifying
  the private copy. Keep the existing behavior for ordinary workbooks without
  web extensions.
- Keep source files unchanged and retain raw XML audits. Do not silently remove
  or disable the existing add-in to make the comparison pass.

Focused package tests should cover ordinary injection/removal, an existing pane,
name and relationship collisions, multiple panes, preservation of foreign
settings, malformed metadata, selective cleanup after a simulated save and a
failure before mutation. Native controls must then exercise actual opening,
save, rebuild and cleanup on private fixtures and this workbook. Observe any
additional WebView processes and confirm the same bounded ownership and profile
rules. A package test alone cannot establish native coexistence.

## Package implementation and initial checks

`excel-shrink-cli/office-capture/CaptureTaskpanePackage.psm1` now contains an
isolated candidate for insertion and selective removal. It is not connected to
the production entry points or admitted as a native runtime yet. Each injection
uses a fresh extension instance identifier, separate from the reusable manifest
identifier. A durable sidecar binds the instance to the private staged workbook,
manifest version and original package hash before any package mutation. A
temporary ZIP is fully written and closed before replacing the private copy.

Removal searches current relationships for that instance and manifest rather
than assuming a fixed extension filename or relationship identifier. It edits
the current container instead of restoring old foreign metadata. Unknown
dependencies and other package references to the owned extension are rejected
without changing the output. XML parsing prohibits DTDs and limits metadata to
16 MiB. Duplicate entries, ambiguous relationships and conflicting content
types fail closed.

Package tests passed ordinary insertion/removal, preservation of a foreign
pane and updated foreign settings, and simulated Excel renaming of the owned
part and relationship identifier. Negative controls covered dangling references,
DTD input, wrong ownership, duplicate relationships, external extension targets,
duplicate content types, owned-extension dependencies and foreign references to
the owned extension. The private copy of the actual ArcGIS original also passed
insertion/removal: all 33 original parts remain, unaffected payloads match
exactly, and the four rewritten XML metadata parts are semantically equal.
The source archive hash remained unchanged.

The version-bound receipts are
`J:/deltasieve-work/post-icde2027/paper-aligned/taskpane-package-tests-1280-20261203.json`
and `taskpane-adversarial-tests-1281-20261203.json`. The module SHA-256 is
`7464890563a272b6e18dd3ac854f8962fd94e6cf4c404266e8c8e6406f5496ee`.
Earlier failed test attempts are retained: the first invocation omitted the
process execution-policy argument, and subsequent tests exposed Windows
PowerShell's null-string overload conversion and an unavailable hashing cmdlet.
The implementation now uses an explicit null string and .NET SHA-256.

An isolated script-only runtime candidate was subsequently frozen over runtime
94. Exactly three assets differ: `CaptureSetup.psm1`, `TargetedResident.psm1`
and the new package module. The executable and all other assets are unchanged.
The two existing entry points delegate to the ownership module in this candidate
only; the running production runtime remains unchanged. Windows PowerShell
parsed all three modules successfully.

Two additional entry-point tests passed with zero and two foreign panes. They
invoke the candidate's actual `Add-AutoOpenTaskpane` and
`Remove-TargetedTaskpane` functions rather than calling only the package helper.
The staged live copy keeps its instrumentation, the exported copy loses only
our instrumentation, and both foreign extension payloads and pane widths remain.
The tests do not instantiate Excel. Their result is
`J:/deltasieve-work/post-icde2027/paper-aligned/taskpane-wrapper-tests-1295-20261203.json`;
the frozen runtime manifest is `taskpane-runtime-v96-stage-proof-1283-20261203.json`.
Three native controls are prepared separately: an ordinary workbook, an
independent import of the ArcGIS original, and the actual failed comparison.

Native opening, save/rebuild, selective cleanup after a real Excel save,
additional foreign WebView ownership and repeated workbook transitions remain
unqualified. Package tests are not evidence of those behaviors. The case remains
an open processing obligation. Runtime 94 and its ongoing stability observation
remain unchanged.

## Retained native package qualification and local source integration

The later clean-assignment repeat, runtime96 batch0002 case639752, completed
the actual ArcGIS pair without pixel findings. Both native and retention jobs
closed with zero active processes. The original source hashes still match the
private before-save packages. In all four saved states (`original.xlsx`,
`default.xlsx`, `OR-rebuilt.xlsx`, `SDR-rebuilt.xlsx`), the foreign extension
identifier, settings, bindings, taskpane configuration and relationships match
their corresponding input under XML canonicalization. Package root relationships
and content types also match; only the original three webextension parts remain.
The raw native packages are retained, so this conclusion does not rely on a
zero-pixel result alone. The bound record is
`taskpane-retained-package-qualification-1408-20261204.json` under the local
paper-aligned evidence directory.

The local source entry points now delegate insertion and removal to the qualified
ownership helper. The conversion pool also emits `CaptureTaskpanePackage.psm1`
beside its embedded `CaptureSetup.psm1`; otherwise a packaged worker would lack
the new import. These edits preserve other local source changes and do not alter
the frozen runtime94 or runtime97 corpus workers.

Current-source entry-point tests pass for zero and two foreign panes: the live
staged workbook keeps the instrumentation, while the exported copy loses only
our extension and preserves both foreign panes and their widths. Their receipt
is `taskpane-source-wrapper-tests-1423-20261204.json`. This integration is not a
production-runtime admission. Broader foreign-add-in behavior, registry/profile
coexistence and the multi-day stability requirement still need their own
evidence. No researcher review or corpus-wide success is inferred.

`cargo check --offline --locked -p excel-automation --lib` also passes for this
local source, including the newly embedded module. The first bounded check
finished compilation but did not satisfy whole-job exit within the watchdog's
deadline; its job was terminated and confirmed closed. It remains recorded as
an incomplete check, not a successful lifecycle test. A controlled repeat with
the existing compiler-helper cleanup runner exited successfully with zero active
job processes (`taskpane-source-integration-check-1425-20261204.json`). The repeat
reuses the compiled target cache and proves source compatibility and closure of
that check, not a fresh native Excel stability run.

## Combined isolated candidate

Candidate102 combines the frozen100 source with the selective taskpane insertion/removal helper, its conversion-pool embedding and the neutral Atlas legend. The complete617-file source manifest and all runtime assets are checksum-bound. Exactly five source files differ from100. The original source wrapper fixture runs against this frozen candidate, including zero and two foreign panes. Both package cases, four focused Rust adapter tests and34 Atlas model tests pass; the release build and all five owned jobs close with zero active descendants.

The preceding candidate101 failed its first wrapper import before any Excel invocation: copying the whole local resident module also copied an unrelated external-range-notice import absent from the frozen baseline. Its failed log and closed job receipt remain retained. Candidate102 instead starts from the frozen resident module and replaces only the taskpane cleanup function plus its helper import. No external-range acknowledgement is introduced. This preserves unrelated local development without admitting it into the candidate.

`taskpane-combined-build-proof-1538-20261204.json` and `combined-taskpane-candidate-scope-qualification-1542-20261204.json` bind the source, runtime, test tools and preceding failure. The binary SHA-256 is `00a09d84536795129595aef86fd15bf7288f279db380d750523318cfd699eeb3`. This is not a native qualification or production admission. The existing96 ArcGIS comparison is not silently transferred to102; actual foreign-WebView/registry coexistence, recovery and relevant current-input repeats remain required. Active corpus comparisons continue with97 and their unchanged four-profile pool.

A closed, read-only census1535 examines all40,600 original ZIP directories and40,106 supported producer outputs, retaining494 absent outputs explicitly. It finds conventional taskpane parts in four Data.gov pairs: the three `Coral Structure` ScienceHub workbooks (FGB, PR10 and PR11) and `surveying-establishment-success-a-capstone-survey-of-ifloracarus-perrepae-i-and-ineomusoti__12d41c4f-cf7c-49f4-a9ba-aaebe66166af_341c741a85c8.xlsx`. Each pair retains byte-identical foreign taskpane/extension payloads. There are no ZIP read errors. This is a conventional-part-name census; arbitrary relocated metadata still requires relationship-graph discovery. It does not prove that the foreign add-in actually loaded.

Preparation1543 freezes these four exact current-input pairs as private candidate102 native controls and rehashes all eight inputs. It reuses the bounded retained-package launcher with a new manifest binding and preserves the two-comparison/four-profile limits. Census and preparation jobs close with zero descendants; qualification1547 binds their receipts. The controls are prepared but unstarted, awaiting a separately verified vacant lane. Their assignment grants neither corpus coverage nor a foreign-WebView lifecycle certificate.

Relationship census1564 independently follows root package relationships and binds their taskpane and extension targets across the same40,600 originals and40,106 outputs. It finds exactly the same four pairs, no relocated additional targets, no unlinked conventional taskpanes and no read/relationship errors. External targets are never fetched; ambiguous or missing targets remain errors. Thus the conventional-path census leaves no additional relationship-discovered taskpane frontier in this frozen inventory.

The generalized saved-package verifier deliberately retains meaningful XML text. Its first test run1549 rejected the fourth source family because that metadata contains text, exposing the limitation of the earlier text-free qualification. The same run also caught an ineffective visibility mutation: the fixture already had visibility0. Both failures remain recorded. Verifier1553 canonicalizes namespace representation without stripping text; the corrected mutation toggles visibility. Seven test methods cover all four actual source families, namespace-prefix reserialization, changed IDs/settings/relationships/content types, significant text, extra instrumentation and duplicate ZIP members. The positive reserialization test does not authorize arbitrary whitespace changes. Tests1554 and their closed owned job1555 bind this verifier; no native result follows from these package tests.

Dispatcher1556 is restricted to lane2. Fourteen synthetic boundary/dispatch controls pass, including changed bindings, failed native children, failed controls preventing subsequent repeat dispatch, exact input checks and preservation of finding counts. Replacement1562 retires only the exact idle Python controller32804 and its verified console after suspending it for the ownership check; native runners8356 and47652 are unchanged. The new controller27116 waits for lane2's current200 to close, runs the four candidate102 controls, qualifies all sixteen saved packages, and only then resumes the already frozen300 repeats and6547 assignments. A failed control or package qualification leaves the lane open for investigation rather than granting coverage or admitting the candidate to production. Broader live foreign-WebView/registry and recovery tests remain separate requirements.
