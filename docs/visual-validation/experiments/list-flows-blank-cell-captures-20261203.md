# Interior blank-cell changes in List of Flows

Local diagnostic; no new capture omission has been admitted.

Data.gov `Element or Compound_Analysis_ce18bd19e614.xlsx`, native case 18638, compares the rebuilt original with the rebuilt SheetShrink output. The native report contains 896 paired worksheet image observations, all on `List of Flows`, with no pixel or capture-geometry differences. The selection envelope extends to row 116596 and column Y. This is finite content selection, not an unconditional complete Excel-grid capture.

An exact cell-XML census of the rebuilt pair finds 1,398,821 cell records before and 1,362,194 after. All 36,627 differing cell records are removals. A separate streaming census confirms that none of those removed cells contains a value, formula or inline-string element: 36,279 use style 0, 324 use style 83 and 24 use style 85. Style 83 explicitly references font 1 and applies font/alignment. This does not by itself establish the effective inherited format after removal.

Current candidate discovery retains formatting-only interior cell changes. Its exterior-blank shortcut is deliberately limited to cells outside the content envelope. These interior removals therefore remain candidates; the planner pads and tiles their neighborhoods. The native height check separately examines row 7884 and reports no height difference. No direct cell-input changes or layout candidates were found by the offline rebuilt-pair selector, but there are 36,627 visual cell-XML changes.

A safe future optimization would need to prove effective before/after formatting, inherited row/column formatting, neighboring text overflow and chart-format dependencies, and preserve native geometry checks. Equal images in this one completed native comparison do not justify skipping all empty cells. The known E4 chart number-format regression is a required negative control. Do not equate style 0 with an absent cell without resolving inheritance.

Evidence in the local validation directory: `list-flows-cell-change-audit-432-20261203.json`, `list-flows-removed-cell-census-433-20261203.json`, and `list-flows-long-capture-observation-436-20261203.json`. The bounded offline selector has an exited-zero job receipt with no remaining owned processes. Native image comparison and post-comparison evidence retention are separate phases; the latter was still running when observation436 was recorded, so no complete end-to-end duration or new corpus coverage is claimed here.

## Closed end-to-end result

The attempt subsequently finished successfully in 1008.995 seconds (native telemetry 687.344 seconds; 321.029 seconds from the native telemetry endpoint to the final receipt). The latter interval includes close/retention/housekeeping and is not reported as pure image-encoder wall time. Both owned jobs exited zero with zero active descendants. The retained bundle contains 896 full-resolution lossless images totaling 68,039,954 bytes (64.89 MiB); its report, all images and all four compressed audit artifacts were checked against bundle size and SHA-256 identities. The controller removed only its verified scratch afterward. Evidence: `list-flows-closed-performance-and-bundle-audit-438-20261203.json`. No researcher review or general blank-cell omission is inferred.
