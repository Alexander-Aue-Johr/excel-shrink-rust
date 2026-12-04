# Missing producer outputs: exact XML-root census

The494 missing producer outputs in the R19 full-cohort matrix are all Data.gov inputs with the prior reason Skipped XLSX with unsupported XML namespaces: xl/workbook.xml. A fresh read-only checksum-bound census found493 well-formed workbook roots with the ordinary SpreadsheetML namespace represented as x:workbook, and one with the Strict OOXML namespace. Total source archive bytes are1,035,759,808.

A prefixed ordinary namespace is valid XML; the exclusion message describes a supported-representation boundary of the current parser, not evidence that the file is corrupt or native Excel cannot open it. This census does not test all package XML, native opening, or current producer behavior. The old exclusion evidence and absence of current producer outputs remain explicit. No completed comparison or final unsupported-input classification was added. A fresh current-producer replay and a decision whether to extend prefix support remain open.

- `J:\deltasieve-work\post-icde2027\paper-aligned\audit-missing-producer-roots-2370-20261204.py` — SHA-256 `f3b2d0a6ae6a4d5128b5aec2f601c6741776827ea44251269ff49c15f2b2b8cd`
- `J:\deltasieve-work\post-icde2027\paper-aligned\missing-producer-root-census-2370-20261204.json` — SHA-256 `73db506c877412ede8f5ea693b6ddc5ea2be5d5511911c803d35918cd6d1990b`
