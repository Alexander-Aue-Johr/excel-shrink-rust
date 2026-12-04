# Additional chart findings after policy70 qualification

Local investigation, 2026-12-04. All listed findings remain **Visual review required**.
No researcher review or exclusive cause is inferred.

## Four additional runtime97 workbooks

| Case | Workbook prefix/name | Different charts | Changed pixels per chart | Observed seconds |
| --- | --- | ---: | --- | ---: |
| 016473 | `813a4e55…` | 1 | 20 | 36.10 |
| 023724 | `be9bc6ab…` | 1 | 5 | 42.09 |
| 024523 | `c504a765…` | 1 | 29 | 26.07 |
| 034666 | `LEAF-Thorneloe-A-zw4h- 20200814_9a24bdc3ee65.xlsx` | 14 | 6–7 | 36.12 |

All 17 differing chart pairs have equal image dimensions. Side-by-side native
images were inspected; small pixel counts alone do not establish harmlessness.
Independent decoded measurements and report/image identities are retained in
`new-findings-pixels-1873-20261204`.

The first three workbooks captured 13, 5 and 2 charts per partner, respectively,
because the closed chart dependency model does not admit their Chart-Sheet
relationship parts. LEAF captured 24 charts per partner because its package has
Custom-XML relationships. These are chart-specific capture obligations, not
whole-worksheet Full Capture. The completed case times do not identify an
extreme-duration fallback worth changing merely to remove these findings.

Across 44 chart parts, opening and rebuilt original/candidate XML is identical.
Inspected direct explicit cell payloads and format components match in the saved
partners. The third workbook still has 112 missing-explicit-cell observations
across two charts. LEAF has 48 unresolved formula observations, including paired
union references such as `(Percolation!$J$17,Percolation!$J$17)`. Those counts
include both saved partners and repeated chart references; they are not 48
unique unknown cells. This read-only diagnostic supports only single direct A1
references. Extending that diagnostic alone would not remove the production
Custom-XML gate. Results remain in `new-chart-dependencies-1874-20261204`.

No capture rule was relaxed, no raw finding cleared and no producer change made.

## First finding on the newly admitted runtime106 lane

Data.gov `DataSet_LegionellaBathroom ESPR_18c71f776181.xlsx`, case 033367,
has one differing `DataSet2 / Chart 1` pair: 10 pixels at equal 699-by-366
image dimensions, with no reported geometry difference. Its complete comparison
finished in 28.1 seconds. Other worksheet observations did not report differences.
The paired native images were inspected and independently decoded; evidence is
in `new-findings-pixels-1884-20261204`.

The chart XML matches across four saved states, but its formulas refer to
external workbook sheets such as `[1]LogLp` and `'[1]sum3-fig'`. Therefore the
same-workbook diagnostic resolves zero direct source cells and explicitly keeps
these dependencies unresolved. This is not a proof of unchanged external data,
a regression or a harmless renderer cause. Results are retained in
`policy70-first-chart-dependencies-1885-20261204`.

The observed finding also demonstrates that runtime106 still retains and
reports chart pixel differences. It is not a counterexample proving every
possible regression remains detectable. Current source/input/report identities
must be qualified separately before coverage or Atlas updates.
