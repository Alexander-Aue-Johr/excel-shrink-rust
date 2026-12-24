# Comparison-scoped reuse of immutable cell records

Status: local implementation;35focused tests passed, with9pre-existing ignored
tests left ignored. Actual native qualification remains pending.
Frozen production runtime94 is unchanged.

A resource-interrupted Data.gov comparison of
`Data_with_descriptions_clean_updated_oct15_6f34aeea351c.xlsx` retained six
approximately1.34GB cell-record streams for its unchanged large data worksheet.
The original source/candidate ZIP census identifies only a small dictionary
worksheet as changed. ZIP CRC equality is a census observation, not the reuse
criterion. Its resource-stop receipts and fingerprint cleanup manifests retain
the actual disk-pressure evidence. A subsequent runtime94 retry onVcompleted
without differences; it did not yet use this optimization.

`Snapshots` already caches complete archive analyses by archive SHA-256 and
shares cloned snapshot records through `Arc`. The local extension interns
completed cell streams within that same comparison lifetime. Its key is the
existing SHA-256 of every serialized40-byte record: row, column, visibility,
formula/nonnumeric-type flags and cell fingerprint. This is the same complete
stream identity already used by `Cells::changes` to skip equal-stream merges.
It is not a new equivalence rule for source XML, images or workbook layout.

After parsing and rechecking the archive hash, each sheet can replace a
duplicate stream with a shared handle. Dropping its duplicate handle invokes
the existing owned-file cleanup. Independent row/column/default styles,
conditional formatting, shared context, formula dependencies and capture
obligations remain in their own snapshots. The cache is comparison-scoped;
there is no persistent/global cell index and no profile or process change.

The implementation still parses and writes each new archive state once. It
reduces retained duplicate scratch and avoids keeping all six identical files;
it does not promise to eliminate XML parsing or the transient second copy while
one stream is written. `reused_cell_streams` reports handle substitutions, not
visual equality, capture savings or bytes saved.

Controls cover identical formula records and deletion of only the duplicate
file; changed value, style, coordinate and independent flags; retained snapshots
outliving their cache; six repeated20,000-cell streams; and equal cells under
different fixed row heights retaining their layout difference. Larger native
replay, actual peak-resource measurement, source/runtime admission and paper
updates must follow successful qualification. No production capture has been
waived by this draft.

## First native replay

The isolated runtime 95 replay completed on the same large Data.gov input pair
as the successful runtime 94 baseline. Both reported no differences and zero
selected capture candidates. Capture policy, partition, comparison verdicts,
coverage, conditional formatting, height checks and drawing bounds match
exactly. The retained XML-transition artifact identities match as well. Native
worksheet inventory content matches after explicitly excluding process IDs and
timing/heap telemetry; those observations are expected to differ between runs.

The replay parsed six versions, reused eight complete snapshot requests and
recorded 14 cell-stream handle substitutions. Two-second sampling observed a
maximum of 2,675,701,680 scratch bytes (2.492 GiB), including transient streams;
this is an observed high-water value, not an exact peak. The successful baseline
did not have comparable sampled scratch instrumentation. Its 323.4-second
attempt and the candidate's 325.3-second attempt do not establish a speed change.
Peak owned-job commit was approximately 3.01 and 3.03 GB, respectively, so this
experiment also does not establish a RAM reduction.

The input-bound audit is
`J:/deltasieve-work/post-icde2027/paper-aligned/native95-large-plan-and-resource-audit-1314-20261203.json`.
Both native and retention jobs closed. Separate native counterexamples then
detected the visible change from 111 to 222 and, with identical cell XML,
the row-height change from 15 to 30 points. The latter reused four cell streams
but retained both the native height discrepancy and the pixel difference.
All three control images were inspected by the assistant, not a researcher.

The combined proof is
`cell-stream-native-qualification-proof-1321-20261203.json`; local admission is
`runtime-cell-stream-v95-admission-1321-20261203.json`. This admission applies to
the comparison runtime only. Production queues must explicitly pin it, and the
producer is not admitted for corpus regeneration. No complete corpus or
48-hour stability qualification follows from these controls.
