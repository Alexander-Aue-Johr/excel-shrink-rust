# Legacy shared workbooks in native comparisons

Policy `targeted-content-grid-v43` prepares legacy shared workbooks as exclusive
disposable capture copies. This changes the observation baseline and is recorded
in the retained report. It does not change the supplied original or producer output.

## Observed failure and controls

Enron workbook
`41b5ec70ed36f31135dc4c819e19c0f0c2b6ad5f554a8aa8fa998c786b672fba.xlsx`
repeatedly failed its first Office.js `Workbook.name` synchronization with
`GeneralException`, including with fresh browser profiles. Native Excel could open
and rebuild it. The separate rebuild worker observed `MultiUserEditing = true`.

A package control removed only the internal `revisionHeaders` relationship from
`xl/_rels/workbook.xml.rels`. Every other decompressed ZIP member was identical.
That control successfully opened through Office.js. The integrated preparation
then compared the actual original and SheetShrink output successfully, with one
worksheet image per rebuilt lane and no selected-image difference. An unshared
workbook control also passed, with seven images per lane.

The local evidence receipt is
`legacy-shared-opening-native-proof-20261201.json` in the December 1 validation
workspace and in the local paper's shared evidence directory. These controls are
bounded evidence; they do not prove corpus-wide equality or multi-day stability.

## Preparation and reporting

`CaptureWorkbook.PrepareCapture` unlinks exactly one recognized internal legacy
revision-header relationship. It retains the revision parts and worksheet cell
payloads during staging. External targets, missing target parts, duplicate headers
and unknown relationship attributes fail explicitly. Preparation restricted to
hiding error indicators does not unlink sharing metadata.

The resident records `legacy_shared_revision_headers_unlinked`. Opening responses
carry that observation alongside the confirmed Excel PID, and the scientific
report retains it under `capture_preparation.O` and `capture_preparation.SD`.
Missing observations from an older host are not converted into `false`.

The observed states are subsequently saved and rebuilt exclusive copies. The
comparison does not validate collaborative behavior or preservation of a shared
revision history. Ordinary opening/save and rebuild controls remain separate.

## Verification

Run the following from the code repository with Windows PowerShell available:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File excel-shrink-cli/office-capture/tests/legacy-shared-workbook.tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File excel-shrink-cli/office-capture/tests/workbook-selection.tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File excel-shrink-cli/office-capture/tests/workbook-preparation.tests.ps1
cargo test -p excel-shrink-cli --lib opening_preparation_tests
```

These checks passed before deploying the isolated v43 runtime. The first script
covers payload preservation, idempotency, invalid relationship rejection and
backward-compatible measurement handling. The Rust test checks preparation
provenance and preserves the existing requirement for a confirmed PID. The native
controls additionally verified the actual failing pair and an unshared input.

The local DeltaSieve manuscript and built PDF disclose this baseline in the
state-preparation section. No online repository or published Atlas was updated.
