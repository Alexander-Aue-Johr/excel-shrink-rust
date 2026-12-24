# Six opening exceptions reproduced without the capture add-in

Local diagnosis; no visual coverage credit or unsupported-file classification.

The completed runtime80 batch17 contained six opening exceptions: cases 18179, 18180, 18193, 18195, 18204 and 18215. Five Enron comparisons stopped on a repair prompt on the original side; Destatis `produktionsdaten-monat-5421201231025.xlsx` stopped on a name-conflict prompt. No prompt was accepted.

Read-only checks found intact ZIP CRCs, well-formed XML, no out-of-range cell style or shared-string references, no missing internal relationship targets, and no duplicate case-insensitive defined names in the same scope. These partial structural checks do not prove complete Open XML or native Excel validity. Each retained comparison-original copy exactly matched its raw source. The temporary injected add-in package had been cleaned, so this copy check alone could not distinguish a source problem from an injection problem.

At a verified closed comparison boundary, the existing owned-recovery v3 Rebuild helper opened separate checksum-bound copies of all six originals and all six current SheetShrink outputs without the capture add-in. Eleven inputs failed opening. Both sides of all five Enron pairs returned Workbooks.Open automation failures. The Destatis original reproduced the name conflict; its SheetShrink output successfully opened, rebuilt and saved. The aggregate helper exited one because individual files failed, with zero active descendants; all twelve explicit outcomes were retained. No raw source changed.

This reproduces failures without add-in injection and rules out injection as their sole explanation. It does not establish a shared root cause, prove that the originals are unsupported, authorize repair acceptance, or establish that a failed candidate is visually equivalent. The Destatis source contains several unprefixed Print_Area/Print_Titles names, but their causal role remains unproven. All six workbook comparisons remain open for investigation.

Evidence in the local validation directory: `batch17-opening-static-source-census-327-20261202.json`, `batch17-opening-preparation-copy-audit-331-20261202.json`, `batch17-opening-package-reference-census-332-20261202.json`, `batch17-bare-import-inputs-352-20261203.json`, and `batch17-bare-import-proof-352-20261203.json`. The helper manifest and executable, raw input identities, individual outcome files and closed owned-job receipt are bound by the native proof.

## Independent schema diagnosis

A read-only Open XML SDK 3.5.1 probe, targeting the Office2019 schema, found duplicate workbook `sheetId` values in every one of the five Enron originals and their corresponding SheetShrink outputs. Two pairs duplicate identifiers 32 and 101; three pairs duplicate identifier 2. A separate raw XML census confirmed the actual repeated sheet declarations. The workbook payloads were not rewritten.

Both build and probe jobs exited zero with zero active descendants; all twelve source checksums remained unchanged. The SDK package lock, source, executable, individual schema errors, input manifest and job receipts are bound in `batch17-openxml-schema-diagnosis-365-20261203.json`. The probe reports schema errors as diagnostic records; process success does not mean all inputs are valid.

The repeated identifiers establish concrete source structural violations and are a plausible explanation for the native repair prompts. Their exclusive causal role still needs an isolated native control. Renumbering identifiers in production is not justified: other workbook parts may refer to them, and ambiguous references cannot safely be guessed. The cases remain open. The Destatis pair produced no SDK errors under this schema version; its name-conflict failure therefore requires a separate explanation.

## Controlled import diagnosis prepared

The read-only reference census confirms thousands of calculation-chain entries carrying the repeated identifiers. Those references are ambiguous when two worksheets share an identifier. A successful opening after renumbering would not prove that dependencies were remapped correctly, so such a perturbation must never substitute for the raw original in a corpus comparison.

Fifteen separate diagnostic copies cover five originals and three perturbations each: remove only the calculation-chain part and its package declarations; change only repeated workbook identifiers; or combine the two. All other ZIP payloads are preserved and changed-part lists are recorded. The original source archives remain checksum-identical.

Preparation set368 was superseded before native execution because ElementTree namespace serialization made the OPC Types root unacceptable to the SDK loader. Corrected set374 preserves the default namespace. The SDK can read all fifteen corrected copies: chain-only copies retain the original duplicate-ID errors, while identifier-normalized copies report no errors under the selected schema. That is a structural diagnostic result, not a native fidelity claim. Evidence376 records the correction, both manifest and result hashes, the closed SDK job, and the pending runner binding.

Native diagnostic370 is scheduled after every owned job in regular batch18 closes, using the existing bounded import helper and the corrected set374. It runs in the released lane before batch19; the other comparison lane may continue. Its results are still pending. No runtime, producer, raw source, visual coverage or repair-acceptance policy has been changed.

## Whole-inventory identifier census

The bounded read-only census checked workbook XML in all 40,106 originals with current producer outputs: 1,182 Destatis, 30,301 Enron and 8,623 Data.gov. The remaining 494 inventory entries had no current supported producer output and were explicitly skipped. There were no read errors. It found 128 originals with repeated worksheet identifiers, all in Enron. For every match, the whole source and candidate archive hashes matched the frozen inventory, and workbook.xml was byte-identical across the pair. These identifier defects therefore predate SheetShrink in the checked pairs.

This does not prove that native Excel rejects all 128 files, and it changes no supportedness or coverage classification. The frozen R22 matrix still leaves these matches open: 116 payload-reuse qualifications pending, 11 changed-output repeats pending and one identity-attempt investigation. The separate source census and status join are bound in `all-corpus-duplicate-sheet-id-census-385-20261203.json` and `duplicate-sheet-id-coverage-crosscheck-389-20261203.json`. The owned census job exited zero with zero active descendants; observed scan time was 327.64 seconds.
