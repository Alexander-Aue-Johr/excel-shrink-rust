# Original-only recurrence in nine Enron chart findings

Local development investigation, 2026-12-04. No publication or researcher review.

Three current runtime97 comparisons retained nine chart pixel differences:

| Workbook prefix | Sheet / chart | Changed pixels |
| --- | --- | ---: |
| `45cd8cbc` | Chart / Chart 1 | 109 |
| `45cd8cbc` | Sheet3 / Chart 2 | 26 |
| `4c6ff157` | Sheet1 / Chart 2 | 22 |
| `a2400b45` | Data / Chart 10 | 21 |
| `a2400b45` | Data / Chart 12 | 41 |
| `a2400b45` | Data / Chart 7 | 58 |
| `a2400b45` | Data / Chart 8 | 47 |
| `a2400b45` | Figures / Chart 5 | 42 |
| `a2400b45` | Sheet1 / Chart 1 | 75 |

The native pairs were visually inspected without finding an obvious changed
label, number format, curve value or object geometry. This observation alone
is not a clearance. Independent image decoding and source context are retained
in `pending-chart-pixels-1838-20261204` and
`pending-chart-source-context-1839-20261204.json`.

A read-only four-state investigation found identical chart XML in the opening
and rebuilt original/candidate packages. Directly referenced explicit cell
payloads and resolved format components match in the rebuilt partners. The
first workbook also has missing explicit Chart!C12:C55 source cells on both
sides. Their inherited formats were not resolved by this diagnostic. Complete
results remain in `pending-chart-dependencies-1840-20261204`; these limited
checks do not establish all transitive rendering dependencies.

Six private controls then compared each original against a copy with exactly
the same ZIP members and payloads, changing only the ZIP comment. There were
two independent original-only comparisons per workbook. All six native and
retention jobs closed successfully, reported no differences and retained their
images. No SheetShrink output was used as either partner in these controls.

For every one of the nine charts, the four independently decoded control
images match the actual **candidate** image pixel-for-pixel. None matches the
actual original image. Thus the candidate-side appearance can occur without
SheetShrink; the actual difference does not by itself prove a producer
regression. This supports a provisional rendering/session-variation suspicion,
not an exclusive causal explanation or a proof of randomness. All nine raw
findings retain **Visual review required** and no researcher review is inferred.

Evidence bindings:

- `chart-original-controls-qualification-1847-20261204.json`: six closed jobs,
  exact assignment and source identities, equal ZIP payloads and native bundles.
- `chart-original-control-pixels-1848-20261204/proof.json`: 18 independently
  decoded control chart pairs, each measured against both actual images.
- `chart-original-control-provisional-assessments-1849-20261204.json`: nine
  source/report-bound provisional assessments for a future Atlas refresh.

Controls ran at a verified closed lane-1 boundary. The other lane continued.
The 6,099 unstarted corpus assignments resumed in a new queue; the controls
contribute no corpus coverage and do not replace the original observations.
Existing Atlas041 is unchanged and does not yet include these annotations.
