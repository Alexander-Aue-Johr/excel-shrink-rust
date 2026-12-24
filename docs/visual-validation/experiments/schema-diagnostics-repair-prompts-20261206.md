# Schema diagnostics for unresolved Excel repair prompts

The R80 processing-failure census contains 31 unresolved attempts. Reading the
actual hash-bound failure files, rather than only their wrapper messages,
separates them into three opening timeouts, one name conflict, ten recalculation
timeouts, nine external-link Pending outcomes, five repair prompts, one Office
internal error, one inaccessible workbook window and one resource stop. All 31
attempt candidate hashes still match the current producer outputs. These are
investigation categories, not successful validations or unsupported decisions.

The five repair-prompt Originals have intact ZIP CRCs and no empty/missing sheet
relationship declarations. Thus the earlier CCF empty-relationship observation
does not explain this group.

## Independent, read-only SDK diagnostic

A private diagnostic was built against pinned
[DocumentFormat.OpenXml 3.5.1](https://www.nuget.org/packages/DocumentFormat.OpenXml/3.5.1).
It uses [OpenXmlValidator](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.validation.openxmlvalidator)
with the Microsoft365 schema target. Packages are opened read-only with AutoSave
disabled; input hashes are checked before and after each scan. A clean fixture
has zero errors, while a fixture differing only by `ht="not-a-number"` produces
the expected attribute-type error. Both controls completed.

The six actual Originals inspected include the five repair prompts above and
the previously investigated CCF file:

| Original workbook prefix | SDK observation |
| --- | --- |
| `87987fed63cb` | `verticalDpi="0"` in sheets 2 and 3 |
| `cbd501f8380d` | `verticalDpi="0"` in sheet 1 |
| `ae9146a5202b` | duplicate workbook `sheetId` values 8 and 4 |
| `d2bdcac7467a` | duplicate workbook `sheetId` value 2 |
| `9f205b7ee2f8` | no SDK errors |
| `ccf7e8160797` | no SDK errors |

All six scans completed without source modifications. Error counts were below
the diagnostic's limit. The findings identify structures to investigate; they
do not establish the causal repair that Excel requires. In particular, zero SDK
errors do not prove that Excel can open a package normally: CCF and `9f205...`
are observed counterexamples to that inference.

## Native controls against overinterpreting zero DPI

A bounded search of the already qualified incremental native observations found
three successfully opened Original packages containing `verticalDpi="0"`:

- `007a31e724e91fb0a45a3332b9b0f8d517a66f7a89795c2b936ca19639991b3a.xlsx`
- `2dff1fc04ccac0878593a7a214d489a85472e1936b71a698e22c210fe6e174bb.xlsx`
- `692e04c28e28060ddbf84f21bb2d905fa0c86cd6b8d3f7eef98dfc730313e52b.xlsx`

The same SDK diagnostic reports the same zero-DPI constraint error in all three.
Their actual native and retention jobs had completed successfully and closed;
input, receipt and report hashes were rechecked. Therefore that SDK finding
alone cannot classify a workbook as unopenable or explain the other repair
prompts. The search examined 34 small Originals before finding three examples;
it was not a corpus-wide prevalence study.

## Evidence and limits

Evidence under `J:/deltasieve-work/post-icde2027/paper-aligned`:

- `open-processing-census-3390-20261206.json`
- `open-processing-refined-census-3391-20261206.json`
- `openxml-schema-requests-3394-20261206.json`
- `openxml-schema-diagnostic-outcome-3396-20261206.json`
- `native-openable-zero-dpi-census-3397-20261206.json`
- `openxml-zero-dpi-native-counterexamples-3400-20261206.json`

The private project, dependency lock, caches and immutable per-input results
are under `E:/deltasieve-work/post-icde2027/openxml-schema-diagnostic-3392-20261206`.
The outcome manifest hashes its source, project, lock file and runtime DLLs.
Build and scans ran in owned, resource-bounded file jobs with the existing
reserves. Scans permit at most 101 observed errors (100 displayed), request
cancellation after 30 seconds in the validator, and have an additional owned-job
timeout. The outer bound remains necessary because parsing/opening is not
guaranteed to honor the validator cancellation token.

No package was repaired, no native validation was rerun by this diagnostic, and
no coverage result was added or waived. All processing/opening cases remain
open. The SDK is an investigation aid, not a new capture-elision or causal
classification rule in DeltaSieve. No Origin or published artifact changed.
