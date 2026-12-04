# Large save-control audit: Binnenschifffahrt

## Observed bottleneck

The current-input native comparison of
`statistischer-bericht-binnenschifffahrt-2080400231085.xlsx`
in runtime97 worker2 batch0005, case000730, completed without pixel differences.
It captured four worksheet regions per partner and no charts. Capture selection
and transport took 1,507 ms; image comparison took 68 ms. The report contains no
full-grid geometry checks. Reducing a full-capture fallback is therefore not the
appropriate optimization for this case.

The five sequential XML audits took 76,442 ms in total:

| Audit operation | Milliseconds |
| --- | ---: |
| Read snapshots | 36,273 |
| Generate changes | 14,961 |
| Attribute changes to the original save control | 11,845 |
| Write evidence | 13,321 |

The read-snapshot measurements are included in the audit totals; they must not be
added a second time. Small remaining overhead explains the difference between
the operation sum and the total.

The original opening/saving control recorded 4,885,816 changes; the transformed
opening/saving control recorded 4,884,378. The input-to-input audit recorded
1,661 changes. Both subsequent in-place rebuild/save audits recorded zero.
These are XML evidence entries, not counts of visually changed cells.

## Code path and unresolved cause

`targeted_comparison/staged.rs::audit` reads snapshots, collects changes,
attributes them, and writes compressed evidence. Its attribution set contains
32-byte SHA-256 keys. Each key hashes the JSON serialization of the sheet,
location, before/after digest, and before/after context tuple. It does not store
the complete serialized key as a string in the set.

`xml_changes.rs::Snapshot::compare` currently materializes individual change
records, including repeated sheet and context strings. This identifies work
worth measuring; it does not establish that allocation, hashing, tree lookup,
decompression, or disk throughput alone caused the measured time.

The saved scratch workbooks were removed after verified retention. The retained
cell-change entries contain digests rather than the original XML fragments.
The precise cell/style rewrite responsible for these millions of entries has
therefore not yet been established for this workbook. Style renumbering sampled
in a different workbook is not proof for this one.

No parser limit, fallback rule, provenance control, or production method was
changed by this investigation. Any optimization must preserve change attribution,
raw findings, and capture coverage, and must be measured against the same inputs.

## Bound evidence

The external local evidence file is
`J:/deltasieve-work/post-icde2027/paper-aligned/slow-binnenschifffahrt-audit-1613-20261204.json`,
SHA-256 `915606cc912ccf4ec3251e108c8e2744bc3af9287d20c10e4a0d831a7d163768`.
It binds the native receipt, report, and all five compressed change files by
checksum and records the raw timing and capture counters. It is a performance
investigation, not a researcher review or a corpus-completion certificate.

## Isolated key-serialization experiment

An external Rust microbenchmark used the first 16,384 recorded change tuples
and two additional Unicode/escaping/absent-value cases. Allocating a JSON buffer,
reusing a buffer, and serializing directly into the SHA-256 writer produced
identical keys for all 16,386 cases. Five alternating rounds measured a median
of approximately 618, 480, and 427 ns/key respectively. Individual timings varied
substantially while the native comparisons continued, so these numbers do not
establish an end-to-end speedup or a production admission.

The experiment leaves the production parser unchanged. Its execution and source
bindings are in `change-key-benchmark-proof-1631-20261204.json`; the decision and
all per-round timings are in `change-key-benchmark-decision-1632-20261204.json`
in the external evidence directory above. The first attempt had a Rust macro
syntax error. The second compiled but its generic wrapper did not handle an
owned compiler helper remaining alive. Both failed attempts are preserved;
the final run used the existing helper that records and closes only owned
`vctip.exe` residue, and both of its jobs closed with exit code zero.
