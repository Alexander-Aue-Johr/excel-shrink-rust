# Long comparisons caused by removed blank-cell records

These are diagnostic observations of actual corpus comparisons, not new exclusion rules. No researcher review or whole-corpus equivalence is inferred.

## MORB: adjacent empty column

`MORB_Data_b2b3bf4db76f.xlsx`, Data.gov, current queue index 19446, completed without recorded visual differences. The full attempt, including retention, took 702.482773 seconds. Native selection/capture/transport took 284,222 ms and image comparisons 30,864 ms. There were 514 worksheet captures and one chart capture per side. These timings describe different scopes and must not be added as sequential stages.

On both `s3` and `s4`, 118,864 deleted empty records in column AE survived exterior filtering. AE is immediately outside the reported content margin through AD; the padded candidate intersects AD. This produces many row-spanning capture tiles. The selector reported zero potential cell-input changes and zero whole-sheet layout regions. Thus unsupported object qualification elsewhere in the workbook was not the cause of these 512+ captures. Native height checks for the relevant spans were complete and equal; actual image comparisons were equal.

Evidence: `J:/deltasieve-work/post-icde2027/paper-aligned/morb-closed-edge-capture-plan-audit-578-20261203.json`, bound to the closed receipt, report, XML-change artifact and frozen input files. Independent selector run 577 completed with return code zero and no active owned processes.

## Spearman: empty cells inside populated rows

Data.gov `1-s2.0-S0048969724061345-mmc3_06ded4c41e08.xlsx`, queue index 19135, planned 1,285 regions, including 1,280 on `Table S9 - Spearman correlation`. At the time of this static audit the native comparison was still producing captures; its visual verdict and final elapsed time were not yet available.

Streaming the two native rebuilt `xl/worksheets/sheet10.xml` parts found 551,301 corresponding rows. Exactly 2,133,970 removed cells were empty and used resolved cell style index 23. All 2,276,436 retained cells had matching payloads, non-style attributes and resolved cell-XF records. Shared-string XML was identical. Row attributes excluding `spans`, and the collected column/default-height, conditional-format, drawing, merge and extension metadata, matched. No retained cell-input change or row-layout candidate was reported by the independent selector. Style 23 has number format 164 with the default Calibri 11 font, no painted fill/border and no explicit alignment; this description is not by itself a visibility proof.

Evidence: preservation 579, selector run 580, and `spearman-static-cell-delta-audit-582-20261203.json` under the same evidence directory. Audit 582 completed in approximately 48.7 seconds and retained input hashes, counts and concrete changed-cell samples.

## Conditions still required before an exclusion

Do not infer that an empty cell is visually irrelevant from equal row heights or an unchanged neighbouring value. A removed blank can affect text baselines, overflow, inherited fills/borders, conditional formatting or a chart's source-linked number format. A future narrow rule must prove the applicable dependencies unchanged and include negative controls for each excluded effect. These observations identify expensive conservative obligations; they do not authorize omitting them. Raw comparison evidence and review-required status remain authoritative.

## Closed Spearman result

The actual paired comparison subsequently closed without recorded differences: 1,285 worksheet captures per side, no chart captures, and all owned native and retention jobs closed. The full attempt took 1,720.863 seconds (28 minutes 40.863 seconds). Reported capture-selection/transport time was 1,029,143 ms and image-comparison time 125,291 ms. The interval from the observed retention-process start through final verification was 413.448 seconds; it includes final verification and must not be presented as isolated encoder time. The retained package contains 1,285 WebP images totalling 83,220,650 bytes. All 1,289 image/artifact identities and the report identity were reverified.

The closed result is bound by `spearman-closed-long-comparison-audit-598-20261203.json`. This completes this actual comparison, not the whole corpus or a general proof that removed blank number formats can be ignored. Coverage reconciliation remains separate.
