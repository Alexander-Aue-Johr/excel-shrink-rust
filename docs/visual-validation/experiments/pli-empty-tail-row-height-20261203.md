# Empty tail height exposed by column borders

Status: native difference retained; local producer correction, core tests,
actual corrected output and independent restoration controls qualified.
Full corpus regeneration and changed-output repeats remain pending. Nothing published.

Data.gov `plibuildingpermitsaugust2018_91650b1633cf.xlsx`, worksheet
`PLI_Public Website Monthly Summ`, has a cell-free row1190 after the last stored
cell. Its columns inherit style1, whose border10 draws thin lines on all sides.
The original contains this actual header (extension prefix abbreviated):

```diff
- <row r="1190" ht="22.5" customHeight="1" x14ac:dyDescent="0.25"/>
+ <!-- absent in producer90 output -->
```

The native original/rebuilt-SheetShrink comparison measured22.5versus15points
for row1190. Both retained `A1153:J1191` images show table borders; their overall
heights differ by7.5points. This is a worksheet geometry finding, not a chart
antialiasing classification. It retains `Visual review required`; no researcher
review or completed causal repair is claimed.

The existing output-stage guard already preserves stored heights when inherited
column borders make them visible. However, the earlier range-selection pass can
discard a cell-free suffix before the output guard sees it. Its tail-header
search considered hidden rows and relevant row styles, but not a stored height
on a row without an explicit style.

The local correction extends that existing search to visible height-bearing rows
when effective column borders exist. It preserves the row through the initial
range split, so the existing output decision can act on it. It does not retain
ordinary height-only tails on borderless sheets. Existing hidden-row and row
format masking rules remain independent.

Two regression tests cover initial range selection and complete sheet-output
construction, including a cell-free fixed-height row followed by an irrelevant
empty row. Range controls include stored automatic height, hidden height,
height-free headers and a borderless sheet. The core suite passed335tests with
one pre-existing ignored test; all five allocation tests passed. The first
complete-output fixture failed because it omitted the preprocessing column map;
the fixture now supplies the map that normal preprocessing produces.

Local evidence:
`pli-row-height-investigation-1230-20261203.json` binds both source checksums,
the closed native/retention receipt, report checksum, actual row/column/default
XML, native height observations and retained finding paths. Raw attempts remain
under `production-v94-worker2-batch0021-next200-20261203/case-039174`.

The isolated producer was built over frozen producer90 with only the range
correction and two tests changed. Its actual output is byte-identical to the
original workbook. A separately repacked earlier candidate restoring just the
original row has identical ZIP-part payloads to the original. Both closed native
workflows reported no differences; no new pixel captures or live height checks
were requested for these identity-equivalent controls. This does not pretend
that another image comparison occurred. Evidence is bound in
`pli-row-height-qualified-controls-1235-20261203.json`; both local paper sources
include the case and distinguish detection from follow-up causal inspection.

Next: regenerate all corpora and repeat changed outputs while preserving
qualified evidence for unchanged payloads. Do not edit the frozen producer or
active comparison runtime.
