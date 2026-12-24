# Power Curves: real height changes with equal shared pixels

Status: three current native findings audited; geometry differences and visual-review requirements remain open. No new producer fix or capture exemption.

Cases2843,17679 and24333 in `production-v97-worker1-batch0002-next200-20261204` have the same observed family on worksheet `Power Curves`, range `A385:BR523`. Exact input identities, report hashes, source worksheet hashes, native height checks and pixel measurements are bound in `power-curves-empty-tail-geometry-audit-1540-20261204.json` in the local validation evidence directory.

The originals contain119 rows404–522 with one empty cell each and stored height12.75 without a fixed-height flag. The optimized inputs omit these rows; both sides retain defaultRowHeight11.25. The last stored cell value or formula is on row359. Office.js independently measures the119 affected rows as12.75 points in rebuilt Original and11.25 in rebuilt SheetShrink. Thus the geometry change is real; it is not merely a different image encoder or an inferred XML risk.

The retained captures share3967×2124 RGBA pixels exactly. The larger image has238 additional bottom rows, each identical to the last shared scanline. This agrees numerically with119×1.5 points at the observed rendering scale. It does not establish that all worksheet layout dependencies are irrelevant, nor does the last value row exclude drawings or other formatting dependencies. The raw pixel and geometry flags remain true. No researcher review, semantic harmlessness or full-sheet pixel equality is inferred.

These observations extend the existing repeated-bottom-image diagnostic to a larger measured extent. They do not justify weakening the diagnostic into an automatic equivalence rule. The current native production runtime remains97; the isolated diagnostic and combined taskpane candidates have not been admitted through these observations.
