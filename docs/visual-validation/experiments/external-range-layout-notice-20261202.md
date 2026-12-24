# External-range layout notice — 2026-12-02

Status: isolated runtime81 qualification in progress; production remains on runtime80. Local draft, not published.

## Observed failure

Destatis `31122003_Auszug_GV.xlsx` (case17368) timed out after180seconds in `open_batch`. Its original is2.48MiB compressed and16.42MiB uncompressed with two worksheets and no VBA or macro-sheet parts. Retained accessible dialog text identifies an external-data-range layout notice, not evidence that the file is simply too large to open. Both owned jobs closed; following production cases completed. The old attempt remains incomplete.

The notice says that sorting, filtering and column-layout changes for external ranges are no longer retained and describes a separate Refresh All step. The input pair has52query/connection XML parts with identical payloads. Microsoft documents external-range layout properties and connection refresh as separate operations (https://support.microsoft.com/en-us/excel/how-data-journeys-through-excel); this does not prove that dismissing a dialog has no implicit Excel side effects.

## Isolated change

The classifier recognizes only the complete observed English message, allowing whitespace variation. Repair, password and other known blocker categories retain precedence. Acknowledgement is limited to opening, a modal NUIDialog in the exact owned Excel PID and birth identity, one complete accessible message and one enabled OK button. Editable fields, additional buttons, mixed ownership and incomplete inspection reject the action. The accessibility work runs on the explicit session desktop in a separate process with a four-second outer bound. No Refresh All, repair or external-link update is requested by this code.

Classification tests, existing opening-dialog tests, parser checks and a foreign-owner refusal test pass. The first foreign-owner test harness stopped on expected PowerShell stderr; a separate Python harness verified the rejection without any acknowledgement file or Excel/UI operation.

Runtime81 built with the unchanged policy69 capture logic; its binary is `2f0d99f99dd472c1ed0655807968f6acfbd19e995eec134f6e82374b54fa606a`. Build ownership closed after cleaning only its known MSVC helper. It is not admitted for production.

## Native observations so far

The exact real input pair now opens after two recorded single-notice acknowledgements and completes22image pairs with zero differences in64.11seconds including retention. This is a successful isolated workflow, not a researcher review or full-corpus claim. Automatic Excel side effects still require source/native saved-value inspection.

The first visible-negative fixture used ElementTree serialization and triggered a repair prompt. The helper correctly refused repair, and its owned job closed. That invalid fixture remains retained; it does not qualify as a pixel negative. A second fixture changes only the existing A4 shared-string index bytes to another existing nonempty string, preserving every other worksheet byte and other ZIP payload. Its native comparison completed and detected a visible pixel difference; both lanes again retained acknowledgement records. The full combined evidence still needs method admission.

The general resource observer continues, but the mixed80/81 diagnostic interval cannot be called a completed48-hour final-configuration run. A new final epoch is required after the eventual final configuration is admitted. No public artifacts or origin branches were changed.

## Saved-value follow-up

For the actual input pair, the original and SheetShrink source each contain192,197nonformula values. Comparing each source with its own native saved/rebuilt workbook found zero decoded nonformula-value differences and zero formula-membership changes. The audit resolves shared/inline text and compares numeric lexemes through Decimal normalization; empty text/absent-value cells and formula cached values are outside this count. This supports preservation of the observed saved data in this run. It does not prove that no networking or implicit refresh was attempted. The exact identities and audit limits are retained in `external-range-notice-native-values-197-20261202.json`.
