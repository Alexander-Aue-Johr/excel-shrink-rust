# Streamed cell comparison verification

The production cell writer and merge now expose a test-only verification module
under `regression::targeted_comparison::cell_stream::verification`.
The harness bytes were imported from the frozen preliminary paper artifact
`papers/deltasieve/evidence/cell-stream/measured-code/verification.rs`.
The preliminary artifact's canonical LF snapshot has SHA-256
`ba184e552d7960dcabce0e0dbee05913cc403f1b0cd5d67dc3a9e3936b6d9a88`.
The production writer, fingerprint and merge behavior is unchanged.

The independent coordinate/value oracle enumerates 6,561 pairs of small grids,
including the Z/AA boundary and the last legal Excel cell. Other controls cover
byte-fragmented XML, styles, formulas, typed blanks, invalid order and XML,
scratch cleanup, truncated disk records and consumer errors. The focused suite
passes seven tests and retains one explicitly ignored measurement entry point.

The opt-in release measurement uses `CELL_STREAM_BEFORE`, `CELL_STREAM_AFTER`,
`CELL_STREAM_SCRATCH`, optional `CELL_STREAM_STYLES` and `CELL_STREAM_COLLECT`.
Run the exact ignored test in a fresh process for every sample. The retained
paper runner generates inputs before timing and checks emitted difference counts
against its independent expected mutations. Preserve source, compiler, binary,
host, input and repetition identities for each additional measurement lane.
The measurement compares immediate consumption with retaining emitted
`CellChange` records. It does not represent all full-pipeline evidence storage.

### Worksheet sort-map parts

Excel can place `wsSortMap1.xml` beside worksheet parts. Cell comparison excludes
a part only when its content-type override declares
`application/vnd.ms-excel.wsSortMap+xml` and its root is `worksheetSortMap`.
A workbook sheet referring to that part remains an error. Unknown part types
and a worksheet disguised as a sort map remain errors as well.

The Enron input with SHA-256
`2d99a7027a84b392674a6ff25fe7b458630c7228aa3f465c7dc6c70fe2eb1913`
contains seven worksheets and one sort map. The previous cell audit rejected
the sort map as an invalid worksheet root. After the correction, the native
Rust audit compares all seven worksheets with zero cell-content differences.
The sort-map bytes are identical in both packages. This result concerns cell
contents and does not certify sort-map semantics or rendered equality.
The focused test also rejects a mismatched root and an unknown content type.
