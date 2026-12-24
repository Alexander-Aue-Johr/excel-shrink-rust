# XML audit scratch placement (local candidate)

Large worksheets produce disk-backed cell records in addition to retained gzip
change evidence. These records are transient; reports, workbook copies, captures,
profile sessions and process-exit certificates must remain persistent.

The optional `--xml-scratch-root` CLI argument and `-XmlScratchRoot` PowerShell
launcher argument choose only the cell-record directory. Omitting the option
preserves `OUTPUT/xml-scratch`. Independent comparisons use independently owned
scratch files even when their configured root is shared. An invalid configured
root produces an error rather than silently switching to another disk.

## Qualification so far

Frozen source manifest:
`E:/deltasieve-work/post-icde2027/xml-scratch-root-tests-3495-20261206/source-manifest.json`
(SHA-256 `3793b5a55345de67f96ca3ee3af77129698ec94474ded0933410a2c39b882b62`).

Two real file-I/O tests pass: default versus external placement with independent
cleanup and continued A1 value-delta detection, and rejection of an existing
file as the root without modifying that file or falling back. The existing
snapshot-cache saved-path/reuse/scratch-release test also passes by exact name.
The initial cache selector matched zero tests; its original receipt is preserved
and is not test coverage.

PowerShell parsing and Windows CommandLineToArgvW round trips pass for omission,
a drive root, spaces with a trailing separator and a Unicode path. Reference-plan
mode rejects the option before creating outputs or starting Excel. These are
argument-transport tests, not proof of native placement.

Proof: `J:/deltasieve-work/post-icde2027/paper-aligned/xml-scratch-root-tests-3496-20261206.json`.
Private release build 3497 is in progress. Native placement controls, large GLKN
raw-pair comparison and production admission remain outstanding. No corpus
credit or RAM-disk durability guarantee follows from these focused tests.

## Resource interruption

The admitted runtime114 worker batch0005 stopped at case040072 when I: free space
fell below its unchanged 16-GiB reserve. The interrupted owned job drained to zero
and an exact profile-exit certificate was published. Its 132 successful earlier
cases remain retained; the interrupted workbook remains open. Compilation and
native scratch share disk capacity, so their preflight checks alone do not
reserve future peak space. Before resumption, recover headroom or place transient
scratch on a sufficiently large separate volume. Do not lower the disk guard.

## Native116 caught a second scratch writer

Build3497 completed, but native3501 did not qualify the full storage contract.
Both the default and external invariant comparisons completed with zero pixel
differences. Each retained report contains 558 decoded audit records identical
to the corresponding runtime115 control. The external run actively used R: and
cleaned its owned records, but also created `OUTPUT/xml-scratch` during native
qualified-drawing reanalysis. The observation assertion therefore failed before
the visible-negative control started. This is a real configuration-path omission,
not a visual regression or a successful qualification.

The retained partial-control proof is
`J:/deltasieve-work/post-icde2027/paper-aligned/runtime116-partial-control-review-3506-20261206.json`.
It preserves both closed native receipts and reports. Runtime116 remains private
and unadmitted. Correction3503 centralizes directory selection on the comparison
arguments and calls it from both snapshot-cache preparation and qualified-drawing
reanalysis. Frozen-source tests3504 and a subsequent release/native qualification
are required before admitting that correction.

The production runtime114 resumed its 182 unstarted assignments as batch0007,
under the same live watcher (no watcher restart). Interrupted case040072 and the
earlier unresolved GLKN cases remain open. No completed result was replayed.

## Corrected117 native controls

Native3508 completed all three controls: default invariant, external invariant
and external visible negative. The first two retain zero differences, the third
retains one. The selected cell-record directory was observed live, owned records
were gone after normal closure, and an unrelated sentinel survived. Independent
decode3519 verifies all 1,674 audit records equal115, including attribution flags.
No historical quarantined lease was modified. These facts do not prove crash
cleanup or multiple-day stability.

The shared streamed-audit method note in both local papers now includes the
storage separation and these controls. Build3521 succeeded; rendered review3522
inspected SheetShrink22 and DeltaSieve3–4. No publication or push occurred.

Actual raw GLKN retry3513 is running with persistent outputs on E: and transient
cell records on R:. Live checkpoint3523 records completion of the original-save
audit with18,592,418 records. Full native comparison and final resource counters
remain outstanding; this checkpoint is not a successful corpus observation.

The coverage matrix is nowR87 (I:),34364 admitted /40106 supported,5742 open,
plus494 inputs without supported producer output. This includes117 newly bound
paired observations and one separately verified exact-input Original rebuild;
the latter is explicitly not a paired pixel comparison.

## Completed raw GLKN comparison and local admission

Native3513 completed in351.038s, with12.022s additional retention. The selected
Information!A1:K61 capture has no geometry or pixel difference. Peak committed
bytes:1222410240 for the largest process,3700613120 for the owned job. Observed
scratch peak4462444440B, then no owned scratch files. Original-save and SS-save
audits contain18592418 and18592436 records. Both full gzip archive hashes equal
the independently decoded file-only archives; this reuses that complete decode,
not an independent semantic recomputation or matched debug/native benchmark.

Qualification3526 first failed on the transformed/default transition label
mismatch; corrected3528 maps the labels explicitly without repeating native
work. Four completed native records (three controls plus GLKN) pass60 workflow
mutations. Registration3531 accepts4 current and17 legacy native observations
and rejects16 changed bindings. Local admission3530 permits comparison runtime117
with unchanged producer and capture/verdict policy. Runtime115/116 are not
separately admitted. Production3533 resumed170 unstarted assignments with117,
original guards and default scratch. The live watcher was not restarted.

Integration3534/R89 adds only the actual raw GLKN observation; failed historical
attempts are retained. The other GLKN file has different worksheet payload CRCs
and sizes, so this observation cannot simply stand in for that input. Its own
validation remains open. Current coverage34365/40106 supported,5741 open, plus
494 without supported producer output. Human review and48-hour proof remain open.

Both local papers include the concrete measurement and limitations. Build3537
and rendered review3538 verified the changed pages. No commits or pushes.
