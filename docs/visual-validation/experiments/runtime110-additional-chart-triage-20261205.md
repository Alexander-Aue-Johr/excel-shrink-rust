# Additional runtime110 chart triage

Local investigation, 5 December. Census2586 observed eight finding workbooks in the current two live lanes. Four worksheet cases have complete changed-value dependency explanations involving random/time formulas or file context; this does not prove that every changed pixel has that cause. The other four contain chart differences. No new researcher review or harmlessness waiver was added.

Two previously uninspected chart pairs were viewed in full and independently decoded in pixel audit2587. Data.gov case33890, DM-BC (B7) Metals Data, Chart3, differs at four pixels (maximum channel delta19), bounding box [21,429,33,438] in a 666-by-766 image. Enron case16740, Sheet6, Diagramm1, differs at six pixels (maximum delta18), box [334,66,346,75] in a 699-by-444 image. The visible locations are axis/title glyphs; both remain **Visual review required**, not Researcher reviewed.

Saved-package audit2589 found unchanged styles, themes, drawings and media for both cases. Some other chart parts changed in33890. Sheet-bound relationship audit2590 identifies the actual captured parts as chart5.xml and chart4.xml respectively; both are byte-identical across saved states, as are their drawing parts and relationships. An initial name-only mapping was refused because Diagramm1 occurs on multiple sheets; no ambiguous mapping was accepted. Effective source formatting and causal exclusivity have not been exhaustively proved. These observations support a rendering suspicion, not an automatic causal classification or corpus equivalence claim.

Evidence in the local paper-aligned directory:

- runtime110-new-findings-census-2586-20261205.json
- runtime110-two-chart-pixel-audit-2587-20261205.json
- runtime110-two-chart-source-audit-2589-20261205.json
- runtime110-chart-relationship-mapping-2590-20261205.json

The artifacts retain report/image or package identities. Native queues continued unchanged; no producer or capture policy changed. An attempted append to an older investigation stopped before writing because that existing file contains non-UTF8 bytes; its contents were preserved.


## Separate original-recalculation failure

Enron case5813, 271a8017e6ac2fede5aaaffd10fea595c00f4daebbc654be4814c43f9131d017.xlsx, timed out waiting 180 seconds for the original-side recalculate command. The attempt lasted 204.1959 seconds overall and closed its owned job with zero active descendants. Telemetry identifies OR as failed and SDR as not started; this is not a comparison result or a SheetShrink regression diagnosis.

Read-only audit2593 rechecked both input hashes and found 1,979 serialized formulas per input with an identical coordinate/formula/attribute digest, no _xll. formulas and no externalLink parts. The formula census includes EXPVOL calls, but their relevance has not been established. No permanent-hang, native-unsupported, or invalid-input classification is justified. The failed receipt, telemetry, source files and partial report remain preserved for a qualified diagnostic retry at a normal lane boundary. No third comparison worker was started.

Evidence: runtime110-recalculation-timeout-audit-2593-20261205.json and the exact case005813 receipt and comparison telemetry under production-v110-worker2-batch0001-resume-20261205.


## Two subsequent worksheet geometry findings

Cases27017 (2000 Peakers) and27056 (Residential) are separate from the eight-book census above. Saved-state census2602 preserved all four input/saved states for each. The producer removed empty trailing rows83-84 in the first case (stored height15.75pt; native fallback15pt), and54-56 in the second (stored11.25pt; native fallback9pt). Their last value/formula rows are82 and53 respectively. These are actual measured geometry changes, not chart antialiasing.

Full RGBA audit2607 found identical common image areas for Residential; its nine extra bottom pixels repeat the last common background row. In2000 Peakers, the112 changed common-area pixels are confined to [213,74,224,88], the displayed minute of an unchanged NOW() formula inA4. Its two extra bottom rows also repeat the last common background row. This supports an empty-tail explanation but does not by itself establish the safety of every object/print anchor or a general producer exemption. Both retain **Visual review required** and no researcher review. No producer change or corpus waiver was made.

Evidence: runtime110-new-row-height-findings-2602-20261205.json and runtime110-row-tail-pixel-audit-2607-20261205.json. These retain exact report/input identities and copied native saved states.


## Retained late client response narrows case5813

Case-specific audit2644 preserves five exact session/receipt artifacts. The Original-side targeted-3 response exists despite the host's outer did-not-reply error. It reports DIAGNOSIS_FAILED / Targeted rebuild did not finish after180039.1ms, with last progress rebuild_waiting_for_calculation. The client therefore dispatched fullRebuild, completed its first sync and entered the state-wait branch. This does not prove that every later sync returned promptly or that Excel was free of a modal. The last observed calculation-state value, number of state observations and sync gaps were not retained, so Pending versus Calculating and the cause remain open.

The workbook has one chartsheet (Chart1), one worksheet (ENE), four chart parts and no logarithmic axes. An initial conversational suggestion of four chartsheets was corrected; it is not an admitted finding. The qualified logarithmic-chart handler is therefore not a supported explanation or fix for this case. No native replay, timeout/reserve change, output rewrite or equivalence claim was made. A subsequent diagnostic extension should retain bounded state observations without changing calculation, save, timeout or comparison behavior, and must be qualified before rollout.

Evidence: rebuild-timeout-late-response-audit-2644-20261205.json and I:/deltasieve-work/post-icde2027/rebuild-timeout-response-evidence-2644-20261205. Historical host failure and source identities remain unchanged.
