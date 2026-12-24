# Native chart-sheet export without activation

Status: native controls passed; full-pipeline qualification is pending. This change is local and is not yet admitted for corpus coverage.

## Observed failure

The two Data.gov EGI workbooks ending in `bd2d5d553300.xlsx` and `b08bcab9668c.xlsx` exceeded the regular 180-second chart command deadline. Owned Excel processes were CPU-busy. Isolated native exports on the ordinary desktop were fast, including after an explicit Full Rebuild.

A native-worker experiment reproduced the delay on its private Windows desktop without an Office.js session. Merely hiding Excel did not fix it. Instrumented private experiments showed delays in restoring the old window and active sheet; keeping the export view removed those delays, but activating `Chart3` still exceeded the deadline. The PNG export itself had already succeeded in some timed-out commands.

## Capture method

`CaptureWorkbookSession.ExportChart` dispatches chart sheets and embedded charts to separate methods. The warm-worker C# method and the non-pooled PowerShell fallback both obtain the chart directly from the owned workbook's `Charts` collection and calls its native PNG export. It does not activate the chart sheet or change its window, zoom, visibility, `SizeWithWindow`, or page chart size.

The reported frame is the native `ChartArea`, accompanied by visibility, page-size metadata, and `export_method = native-unactivated-chart-sheet-v1`. The retained PNG keeps its actual exported dimensions. This deliberately replaces the older fixed-window normalization for this worker path; it does not assert pixel equivalence to the old normalized-window images. Geometry and pixel differences remain significant.

The process/birth ownership checks, faulted-session handling, existing-output rejection, complete-PNG verification, and bounded export retries remain in force. Embedded chart acquisition retains its previous behavior. Source workbooks are never saved by an export.

## Evidence and limits

The source-bound native audit is `native-chart-sheet-direct-controls-audit-20261211-200.json` in the local experiment directory `J:/deltasieve-work/post-icde2027/paper-aligned`.

- Both actual EGI Original/current-SheetShrink pairs produced equal images for all three chart sheets.
- Six native cases produced 36 PNGs, including repeat exports in the same sessions. Repeated images and reported geometry were equal.
- Changing a numeric input cell referenced by Chart3 produced 13,447 changed pixels in that chart.
- Changing its axis number format produced 11,027 changed pixels.
- The first EGI Original exports were byte-identical to independent native controls on the ordinary desktop.
- All six accepted native-control jobs closed with zero active owned processes. The controls add no corpus coverage and do not establish human review.

An earlier axis fixture was rejected by Excel because its construction rewrote namespace prefixes. It is retained as a failed test setup; the accepted counterexample modifies the original XML bytes without rewriting namespaces. Initial fixture construction also exposed in-memory `ZipInfo` mutation when reusing entries for output; corrected fixtures copy the entry descriptors and verify every ZIP payload afterwards. Neither failure changed a corpus source.

The next gate is a separate build from the admitted runtime125 source with only the C#/PowerShell chart-sheet methods, policy version, and report limitation changed. An initial full-pipeline attempt exposed the still-old PowerShell fallback; that attempt is retained and cannot qualify the method. Full-pipeline controls include both EGI pairs, both new negatives, the known E4 number-format and row605 font negatives, and positive/negative grouped-chart controls. Until these are qualified, the canonical coverage matrix and current admitted runtime remain unchanged.
