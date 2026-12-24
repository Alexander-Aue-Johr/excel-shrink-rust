# Overwide source columns: separate parser rejection from native import failure

Status: source census, 16 native import diagnostics, parser correction, eight paired visual repeats and two visible counterexamples complete. Runtime82 admitted locally; regular lanes still use80. Local draft, not published.

## Current exception frontier

The frozen R19 coverage matrix has 15 workbooks in its native-attempt or identity-opening exception categories. A checksum-bound, read-only source census found eight original Enron workbooks with a column width rejected by the current `office_plan::parse_column_width` guard. Six contain width `402.28515625`, one `393.140625`, and one `273.5703125`. Each has one such column declaration. The remaining seven cases have opening or calculation failures; they are not explained by this width check. These counts describe the R19 exception categories, not every incomplete attempt in the ongoing queues.

The current parser accepts finite widths from zero through 260. Its comment accounts for stored padding beyond Excel's 255-character UI limit. The rejection is our planning error before native comparison; it is not evidence that native Excel cannot open the source. Conversely, removing the guard or clamping the width would not establish safe geometry. Source inputs and existing failed attempts remain unchanged and open.

The exact eight names, input identities, rejected column attributes, and historical failures are in `current-native-exception-source-census-281-20261202.json` in the local validation log directory. The frozen matrix SHA-256 is `98287a01cd6ebf577d113cfe6c0a302341c00d301e24e3e31f150c91f6868e17`.

## Native diagnostic

A separate manifest freezes all eight original and corresponding current SheetShrink paths and checksums: 16 inputs, approximately 0.179 MiB in total. The diagnostic copies them under unique role-specific names. It invokes the existing owned-recovery v3 full-rebuild helper with one worker, a 12 GiB owned-job limit and 8 GiB physical/commit reserves. The outer diagnostic has a 900-second budget. No capture-planning parser or width clamp is applied to those source copies.

Execution ran only after lane 1's exact owner exits and its 200 attempt receipts show closed jobs, followed by the already scheduled declaration retries and 14 reference controls. At most the other comparison lane remains alongside this one diagnostic job. This is not a third comparison worker. All 16 inputs produced successful full-rebuild receipts; the aggregate native job exited zero with zero active descendants. The saved columns retained widths 402.28515625, 393.140625 and 273.5703125. The current 260 guard therefore rejects files that this Excel installation successfully imports and resaves.

Every input must produce exactly one prepared or failed receipt. Successful prepared outputs must bind their original checksum, full-rebuild flag, converted-file checksum, and complete saved column declarations. Individual import failures remain explicit diagnostic results. Resource exhaustion, missing outcomes, changed input/runtime bindings, or unclosed jobs stop continuation for investigation. The diagnostic is not an exact-identity certificate for the distinct SheetShrink output and is not admitted into visual coverage.

## Decision after execution

If native import fails, retain the actual opening error and investigate it without declaring the file unsupported solely from a parser limit. If Excel imports and saves, inspect the measured saved declarations and then test how to admit the source to the comparison pipeline without fabricating geometry. Any parser change needs finite/nonfinite/negative and oversized-width controls, native correspondence, a visible difference counterexample, and repetition of the actual affected files. A successful rebuild alone does not establish visual equivalence. No production parser or policy version was changed in this investigation.

## Observed result and remaining validation

The closed proof is `overwide-column-native-diagnostic-proof-282-20261202.json`, SHA-256 `ae9728aa4a73ec785209e9b0dd135f79cde147180ccd96821d89a708b191ca4a`. Peak committed memory was approximately 590.8 MiB for the whole owned job and 407.4 MiB for its largest process. These are job peaks for this diagnostic, not resident working sets. All source copies and their inputs remained checksum-identical.

A parser correction is warranted, but no production limit was changed yet. Review every width consumer and retain finite-number, arithmetic and physical capture-budget checks. Then repeat the actual eight pairs through the complete visual pipeline with the corrected runtime. Successful opening and rebuilding alone does not close their visual-validation requirements.

## Local correction and tests

The working parser now preserves any finite nonnegative stored width rather than applying the UI character limit. Its consumers store the metadata or test zero/hidden status; image budgets use independently measured native geometry. The isolated candidate retains the admitted80 dependency and native-asset sources, excluding the unadmitted81 notice handler. The visual-plan suite passed18 tests; the capture-layout suite passed12 with one pre-existing ignored native fixture test. The tests preserve the three observed wide values and reject negative/nonfinite input; existing indivisible oversized/native-invalid geometry checks still reject the capture. A width-only release candidate has been built but is not production-admitted. Actual eight-pair visual repeats and visible counterexamples remain required.

## Completed paired qualification and coverage admission

The isolated runtime82 (binary SHA-256 `78399dcd0025a7514de365b5528321d774b26be8c60bd639065b4b79e36d4bc0`) compared the actual eight raw original/current-SheetShrink pairs through the complete native rebuild and capture workflow. Each pair retained one capture per side and reported no differences. Inputs were checksum-bound before and after execution. Native comparison and retention jobs all exited zero with zero active descendants. These eight results, unlike the earlier import-only diagnostic, qualify as corpus comparisons.

Two independent overwide-column controls still reported differences: changing B2 from 1 to 2 changed image pixels; changing column A from 402.28515625 to 393.140625 changed measured image width from 2965 to 2901 pixels and visibly moved the value. The retained original/candidate images were inspected. These are negative controls, not corpus cases or researcher review. Physical image limits remain 30,000 pixels per edge and 32 megapixels; stored width metadata is neither clamped nor converted into invented geometry.

Evidence: `overwide-native-qualification-proof-312-20261202.json`, `overwide-visible-controls-image-audit-319-20261202.json`, `runtime-overwide-column-v82-admission-320-20261202.json`, and `eight-overwide-v82-evidence-qualification-321-20261202.json`. The R21 matrix admits these eight results with exact input/report/runtime bindings. Unknown binaries, mixed native/retention binaries and the unadmitted81 runtime are rejected. The R20-to-R21 audit preserved all 28,445 prior report-bound observation dictionaries. This is a local parser correction and concrete eight-case result, not a corpus-wide equivalence claim or a completed 48-hour stability qualification. Earlier pending statements above describe the investigation chronology.
