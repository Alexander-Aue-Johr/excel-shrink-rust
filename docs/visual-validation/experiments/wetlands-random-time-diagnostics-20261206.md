# Treatment Wetlands: saved values and bounded dependency searches

Status: the exact saved-state cell audit completed. The range-lookup optimization passed focused tests and is not deployed to native comparison workers.

The Data.gov workbook `Treatment Wetlands LRV Database_0bdbc8585046.xlsx`, worksheet `Figure 2`, produced two pixel-different captures in runtime112 case036547. The raw report retained 25 examined changed cells in one region containing 3,990 changed saved values. This was incomplete diagnostic coverage, not an absence of volatile dependencies.

The dependency map orders addresses by worksheet, column, then row. A single map interval from the first range endpoint to the last also visits unrelated rows in intermediate columns. Those visits consume the bounded search budget before row filtering. The local change performs a bounded map lookup per column instead. It retains row and column bounds, explicit search limits and unresolved outcomes. It does not change capture selection, pixel comparison or native verdicts. Positive and negative tests cover dense unrelated middle-column rows and a volatile cell outside the referenced row bounds; the focused test run passed 16 tests, with 3 existing ignored tests and no failures.

An independent file-only audit compared three exact state pairs without opening Excel:

| State pair | Cell-content differences |
| --- | ---: |
| Raw Original versus raw SheetShrink | 0 |
| Ordinarily saved Original versus ordinarily saved SheetShrink | 0 |
| Captured full-rebuilt Original versus captured full-rebuilt SheetShrink | 7,770 |

The audit examined all 7,770 changed-cell records. Every record has a supported random/time dependency, including paths through `_xlfn.NORM.INV(RAND(), …)`. This establishes saved-value dependency coverage. It does not establish exclusive causation for every changed pixel, and it does not assert that a random dependency can excuse unrelated formatting changes.

The native images and verdict remain unchanged. The finding remains **Visual review required**; no researcher review was assigned.

Local evidence:

- `J:/deltasieve-work/post-icde2027/paper-aligned/wetlands-random-time-cell-proof-2971-20261206.json` binds all three audit reports, exact input hashes and the closed owned-job receipt.
- `E:/deltasieve-work/post-icde2027/wetlands-state-audit-2970-20261206/` contains the complete audit outputs.
- `I:/deltasieve-work/post-icde2027/formula-range-tests-2967-20261206/` contains the build and passing test output. Its compiler job required forced cleanup after an owned-job exit timeout; the recorded cleanup confirms zero active processes. A separate direct test-binary run in `I:/deltasieve-work/post-icde2027/formula-range-direct-tests-2972-20261206/` completed normally with return code 0, the same 16 passing tests and zero active owned processes.

The source edit preserves existing local work in the formula module. Frozen production runtime112 and both live native queues continue to use their previously admitted binaries and assets. Nothing was published.
