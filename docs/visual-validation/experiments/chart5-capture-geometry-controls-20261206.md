# Chart5 capture geometry controls

Enron workbook
`21791e2c958d27fac4810604cbcd7af0c74e893da6093ce6e1d03c695c94060a.xlsx`
produced a retained difference on standalone chart sheet `Chart5`. Both full
images were inspected. The displayed percentages and title look unchanged,
but the chart is visibly taller in the transformed capture. Recorded geometry
is 724.5 × 442.5 points versus 732.0313 × 478.1250 points. This is not a
few-pixel antialiasing difference and remains **Visual review required**.

Raw ZIP payload comparison finds only `xl/worksheets/sheet3.xml` changed. Chart,
chart-sheet and printer-setting parts are identical. The chart formula strings
refer to `Front`; the changed worksheet part maps to `Data`. These facts narrow
the investigation but do not prove exclusive visual causation.

## Exporter constant and private controls

The PowerShell exporter sets `PageSetup.ChartSize = 1`, while its comment
incorrectly called this `xlFullPage`. Microsoft's
[XlObjectSize documentation](https://learn.microsoft.com/en-us/office/vba/api/excel.xlobjectsize)
defines 1 as `xlScreenSize` and 3 as `xlFullPage`. The C# exporter also uses 1.
Only the misleading worktree comment was corrected. No production behavior was
changed on this evidence alone.

A private prototype changes only those two constants to 3. All other runtime
files were hash-verified unchanged; shared hardlinked files were never edited.
The changed files were independent copies. A second private input repacks the
Original with different ZIP container bytes and identical part payloads, avoiding
the byte-identical-input shortcut while preserving spreadsheet XML.

Worker 2 finished its active workbook normally and exited before the controls;
worker 1 continued corpus validation. The controls therefore reused the existing
four-slot pool without adding a third comparison's Excel instances. Four native
jobs completed, each with return code zero and zero remaining owned processes:

| Exporter | Pair | Chart5 outcome |
| --- | --- | --- |
| Admitted114, size 1 | Original / repacked Original | geometry and pixels equal |
| Private size-3 prototype | Original / repacked Original | geometry and pixels equal |
| Private size-3 prototype | Original / actual SheetShrink output | geometry and pixels equal |
| Admitted114, size 1 | Original / actual SheetShrink output, repeated | geometry and pixels equal |

All eight decoded Chart5 images also match the initial Original capture exactly.
All source input hashes remain unchanged. Because the unchanged exporter also
produced an equal actual pair, these tests do **not** establish size 3 as a causal
fix. The prototype was not admitted or deployed. The initial outlier is retained;
it is neither a confirmed producer regression nor waived as harmless rendering.
A future investigation should observe actual viewport/layout stabilization
without normalizing away potentially meaningful geometry changes.

## Evidence and resumption

Evidence under `J:/deltasieve-work/post-icde2027/paper-aligned`:

- `chart5-geometry-triage-3401-20261206.json`
- `chart5-repacked-control-3403-20261206.json`
- `chart5-fullpage-prototype-3404-20261206.json`
- `chart5-native-controls-3405-20261206.json`
- `chart5-native-controls-3409-20261206.json`
- `chart5-native-control-outcome-3411-20261206.json`
- `atlas-next-chart5-repeat-assessment-3412-20261206.json`
- `chart5-worker2-resume-start-3410-20261206.json`

Worker 2 resumed its exact 565 unstarted assignments under the original
admitted114 runtime after all four private jobs closed. Its previous 103 closed
attempts were not replayed. The health watcher was restarted to register the new
controller, with a recorded 6.532-second observation gap and unchanged thresholds.
That gap is explicit; it is not continuous 48-hour monitoring evidence. No corpus
credit, researcher review, Origin change or publication was inferred from these
private controls.
