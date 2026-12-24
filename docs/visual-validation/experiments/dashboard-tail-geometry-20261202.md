# Dashboard tail geometry: background extent is not pixel noise

Status: investigation, visual review required. Local only; no researcher review assigned.

The current native comparison of Data.gov workbook
`2018_fevs_aes_us_international_trade_commission_modified_no_asi_024d7a43754e.xlsx`
(case 17436, runtime 80, capture policy 69) took 390.43 seconds including the
runner's retention and cleanup work. It retained 767 worksheet findings:
383 on `DASHBOARD` and 384 on `DASHBOARD_TRENDING`. These findings reduce to
nine distinct image pairs, not 767 independent visual patterns.

Every pixel in the common coordinates of each of those nine pairs is identical.
The candidate's DASHBOARD images have 20 additional bottom scanlines. The
original's DASHBOARD_TRENDING images have 30 additional scanlines, split as
24 and 6 for one partition. Each extra strip contains only RGB (89,89,89),
apart from one white edge column. This is exact raster evidence, not a
brightness threshold or an inference from chart location.

The native height probes nevertheless show real geometry changes. For example,
DASHBOARD row 196 measures 0 points in the original and 12.75 points in the
candidate. Source XML has `hidden="1"` on that original row; the candidate
omits it. Other removed rows have explicit or stored heights that differ from
the 12.75-point worksheet default. Calling these changes rendering noise would
be incorrect.

Both worksheets' last value/formula element occurs in row 120. The candidate
retains rows through 120 and removes the subsequent stored rows. Examined
DrawingML row anchors reach rows 40 and 42, respectively; VML anchors reach
24 and 26. The examined merged ranges also end before row 121. Thus the
observed row-height changes occur after these source content and object bounds.
This does not prove that every print, formula, or interactive behavior is
unchanged.

The maintained producer has an explicit trailing-layout cleanup path in
`excel-shrink-core/src/sheet/output.rs`:
`trim_trailing_layout_only_rows_vec_preserving_rows_through` determines a
boundary, preserves required sparse format sources, and truncates the suffix.
Its comment names content, borders, merges, and drawing bounds as normal cutoff
inputs. This is consistent with the observed trailing-row removal; a causal
per-case cleanup trace has not been recovered here. No producer change or
capture exemption was made during this investigation.

The next decision must distinguish permitted trailing-background normalization
from content-affecting geometry loss. The raw geometry and pixel findings must
remain available even if a later review accepts the former. Small differences,
uniform extra strips, and common-coordinate equality alone do not authorize a
general capture-planning exemption.

Local evidence is stored under
`J:/deltasieve-work/post-icde2027/paper-aligned/`:

- `recent-long-comparison-triage-201-20261202.json`
- `case17436-unique-image-pixel-audit-202-20261202.json`
- `case17436-extra-strip-audit-203-20261202.json`
- `case17436-source-row-geometry-audit-204-20261202.json`
- `case17436-tail-object-frontier-audit-205-20261202.json`

The retained report and image paths are bound in those audits. This operational
note does not replace portable evidence for a paper claim.
