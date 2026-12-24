# Calendar formula rebuild controls

Local diagnostic, not published. Real corpus cases17467 and17468 timed out during original rebuild with unchanged original/candidate serialized formula structures. Both contain181 `_xludf.EOMONTH` occurrences; that observation was a hypothesis, not a proven timeout cause.

Six small fixtures test manual/automatic calculation crossed with constants, builtin EOMONTH, and legacy `_xludf.EOMONTH`. Each has a181-step monthly chain (or corresponding constants) and an intentional visible B1 change1to2. Runtime80/policy69 completed every fixture in approximately16–18seconds native wall time, excluding retention. Every case detected one differing region and both owned native and retention jobs closed with zero active descendants.

The rebuilt state audit finds only B1 different between the paired workbooks. Constant and builtin cases have no NAME errors. Legacy cases preserve `_xludf.EOMONTH` in the formula anchor and yield181 `#NAME?` values on both sides after Full Rebuild. Those outputs are not proof that this legacy function is supported: the original cached date values change to errors too. They demonstrate that this isolated unsupported-function chain completes rather than reproducing the corpus timeout.

Do not rewrite the real formulas, waive a rebuild, classify the corpus failures as resolved, or infer a SheetShrink regression from this experiment. Further diagnosis must retain the original workbook context and distinguish transient host state from calculation or document-specific causes.

Evidence: local logs `calendar-udf-native-diagnostic-235-20261202.json`, `calendar-native-manual-formula-state-audit-258-20261202.json`, and `calendar-native-all-formula-state-audit-259-20261202.json`. The fixture inputs and complete rebuilt outputs are retained under the calendar control directories; corpus inputs were not modified.
