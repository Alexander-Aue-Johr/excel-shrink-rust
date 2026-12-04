# Remaining assignments and reserved-name opening controls

Local diagnostic record, 4 December 2026. No publication or new unsupported-input classification.

The queue audit separates 27,917 existing observations or identity controls, 9,412 pending active assignments, 60 closed attempts awaiting matrix admission, 2,717 cases outside active queues, and 494 missing producer outputs. The supplemental queue freezes 2,642 regular comparisons and remains unstarted; the other 75 cases require failure investigation. These are frozen audit counts, not live coverage.

The 75-case census retains all historical failure evidence. Two candidate-side historical opening failures were repeated with runtime108. Both still failed. Original-only add-in controls also failed. Four direct read-only COM controls, with no add-in injection and alerts enabled, then tried each Original under its original basename and under one.xlsx. Destatis reported Name Conflict for both names; Enron failed Workbooks.Open for both. No dialog was accepted, all exact owned Excel instances ended, and input hashes remained unchanged. This establishes that neither blocker requires SheetShrink, add-in injection or the one.xlsx basename; it does not establish the Enron cause or unsupported status.

For operationen-prozeduren-5231401217015.xlsx, two diagnostic ZIP copies changed only xl/workbook.xml. Removing all six unprefixed legacy name declarations allowed read-only opening and a saved diagnostic snapshot. Removing five but retaining Print_Titles at localSheetId=9 reproduced Name Conflict. That alias refers to rows 1:9 on sheet 1.3.1; the canonical _xlnm.Print_Titles refers to rows 2:9. The conflict therefore involves different print settings. Removing or normalizing names is not established as semantics-preserving and was not applied to production inputs or credited as visual validation. Both diagnostic jobs closed with zero active descendants and exact Excel exit confirmation.

Lane 1 stopped at comparison boundaries for these controls; lane 2 continued. Its last segment closed 16 no-difference comparisons. The remaining 4,691 assignments resumed as batch0011 with the same producer, runtime108, resource guards, bounded-owner recovery and shared four-profile pool. The first launch was rejected by the launcher checksum guard before comparison work; the summary was corrected to bind the actual new launcher bytes, then restarted. No successful receipt or source input was overwritten.

The corrected recovery observation window remains incomplete; elapsed time alone is not a 48-hour qualification. Original-opening failures remain open. No Check Performance stage has started.

## Checksum-bound local evidence

- `J:\deltasieve-work\post-icde2027\paper-aligned\validation-queue-coverage-2321-20261204.json` — SHA-256 `067041f7555f06ef35afbc327772f995ea30de8707e66e45b3a128b4f8f48ac4`
- `J:\deltasieve-work\post-icde2027\paper-aligned\supplemental-native-assignments-2323-20261204.jsonl.gz` — SHA-256 `69061287b847c9a5b8f24254e9c0acd6c4107c8a800a0e7b8d8c9bf421bf39ff`
- `J:\deltasieve-work\post-icde2027\paper-aligned\open-native-failure-census-2327-20261204.json` — SHA-256 `22bec830b589992be838687b4c7989625ea46b0512e089c7a214b05a13934da8`
- `J:\deltasieve-work\post-icde2027\paper-aligned\direct-opening-filename-controls-2334-20261204.json` — SHA-256 `5f6854d4eece199ebc2c97fdbe51e29007feb9eee0b9b3651c8898c842040025`
- `J:\deltasieve-work\post-icde2027\paper-aligned\reserved-name-opening-controls-2341-20261204.json` — SHA-256 `a6a392c6ce6f2017a4f1779e800c0d5cb37a6639657a24b1633fee446131d1b6`
- `J:\deltasieve-work\post-icde2027\paper-aligned\resume-after-reserved-name-controls-2343-20261204.json` — SHA-256 `eb01567d60f9014bb0c8a354c854dbba6e69f389b9f199c82c1895896e8c1718`

## Census across all 75 unresolved inputs

A read-only, freshly checksum-verified census of both sides of all 75 unresolved inputs found six Originals with unprefixed reserved aliases; three have references conflicting with canonical names. All six are Destatis inputs. Only the controlled operationen case above has a demonstrated name-conflict counterfactual; the other cases remain hypotheses.

Four candidate workbooks differ in defined-name declarations: 14 aliases were removed, each with an identical canonical declaration and reference retained in the candidate. One also has an invalid #REF! reference. No new or changed name reference was found in these four pairs. This narrow declaration check neither establishes visual equivalence nor clears the opening failures. The census does not explain the Enron repair failures.

- `J:\deltasieve-work\post-icde2027\paper-aligned\audit-unresolved-input-names-2344-20261204.py` — SHA-256 `64ad8c99b35b05c68d0ae74c5f6c6e0d7953894c280a61e0749931c70664e55e`
- `J:\deltasieve-work\post-icde2027\paper-aligned\unresolved-input-name-census-2344-20261204.json` — SHA-256 `2c8083896b3ace31a901383f443975eac25d55cf64e270fb2ec772391da9c873`
- `J:\deltasieve-work\post-icde2027\paper-aligned\unresolved-name-declaration-deltas-2345-20261204.json` — SHA-256 `3b0cc9f1cc4b78eab8d7ff902299c2ffb6db2662c691d06563e2c9a6e5b69757`
