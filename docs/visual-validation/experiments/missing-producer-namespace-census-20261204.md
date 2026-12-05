# Missing producer outputs: exact XML-root census

The494 missing producer outputs in the R19 full-cohort matrix are all Data.gov inputs with the prior reason Skipped XLSX with unsupported XML namespaces: xl/workbook.xml. A fresh read-only checksum-bound census found493 well-formed workbook roots with the ordinary SpreadsheetML namespace represented as x:workbook, and one with the Strict OOXML namespace. Total source archive bytes are1,035,759,808.

A prefixed ordinary namespace is valid XML; the exclusion message describes a supported-representation boundary of the current parser, not evidence that the file is corrupt or native Excel cannot open it. This census does not test all package XML, native opening, or current producer behavior. The old exclusion evidence and absence of current producer outputs remain explicit. No completed comparison or final unsupported-input classification was added. The fresh current-producer replay is recorded below. A decision whether to extend prefix support remains open.

- `J:\deltasieve-work\post-icde2027\paper-aligned\audit-missing-producer-roots-2370-20261204.py` — SHA-256 `f3b2d0a6ae6a4d5128b5aec2f601c6741776827ea44251269ff49c15f2b2b8cd`
- `J:\deltasieve-work\post-icde2027\paper-aligned\missing-producer-root-census-2370-20261204.json` — SHA-256 `73db506c877412ede8f5ea693b6ddc5ea2be5d5511911c803d35918cd6d1990b`


## Current-producer replay, 5 December

The frozen producer1919 was actually invoked on all 494 inputs, staged as hardlinks with checksum verification before and after the run. The owned file-only job closed with exit 0 and zero active processes. Its batch report records 494 namespace skips, zero processed/preserved/failed files and zero output workbooks. Source content remained unchanged. This directly reproduces the current parser representation boundary; it is not evidence that native Excel cannot open the packages or that the complete packages are invalid.

Evidence: `missing-producer-replay-proof-2405-20261205.json`, the replay's `batch-report.json` and input manifest, and the closed job2406 receipt. R20 attaches the new producer attempt to exactly 494 rows while retaining historical exclusions and every prior visual status. No visual coverage or final native-unsupported classification is added. All artifacts are local under the paper-aligned evidence directory or the explicitly recorded I: replay directory.
