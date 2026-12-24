# Open-failure defined-name census

A bounded read-only census checked the 81 frozen R52 opening/processing investigations plus two newer runtime112 Original-opening failures. All 83 original/candidate pairs were freshly hashed and their workbook defined names parsed successfully; about 0.698 GiB of input bytes were read. No input was changed or worker started.

Seven originals contain exact reserved-name alias pairs with identical scope, expression and additional attributes: six Print_Area pairs and 28 Print_Titles pairs. All seven have recorded native name-conflict evidence. All 34 matching aliases are omitted from current SheetShrink candidates, which contain no remaining exact alias pairs under this rule. This is structural evidence, not proof that each candidate opens or that every original failure has been resolved.

The second recent original, `indikatoren-un-nachhaltigkeitziele-2018-xlsx.xlsx`, has 17 matching Print_Titles aliases. The candidate removes those 17 declarations (39 to 22 names) while retaining three unmatched Print_Area declarations. These unmatched names must not be deleted merely because their spelling looks old. No controlled native test of this second workbook has been run here.

Two further originals have name-conflict evidence but no exact alias pair: `operationen-prozeduren-5231401217015.xlsx` and `wassergefaehrdende-stoffe-5323301197005.xlsx`. They have six and four unmatched legacy names respectively. The other 74 open cases do not have the recorded name-conflict signal under this audit. The successful BAV diagnostic-copy test must not be generalized to these different cases.

All 83 actual cases remain open according to their existing native results. The census creates no successful visual comparison, unsupported-input classification, generic repair or researcher review. It separates source-specific name leads from other failure paths; it is not evidence that clearing a WebView cache would resolve them. Regular native workers continue unchanged.

## Evidence bindings

Under `J:/deltasieve-work/post-icde2027/paper-aligned/`:

- `un-indicators-name-conflict-source-2947-20261205.json` — SHA-256 `7c5d9f6061a8677926eecc6051e058a1ca733425055f8e8392b0cf58509a71e5`.
- `audit-open-defined-name-leads-2948-20261205.py` — SHA-256 `f6e9c84fa5c1d5e5601e9064411b66f69437026041207f2257692abbaf9139f0`.
- `open-failure-defined-name-census-2948-20261205.json` — SHA-256 `07f428460a02cd288773999ffdb538bdec6fe452c7832322f8fc40189223af5d`.

## Additional Original repair prompt, 6 December

The newer runtime112 attempt for Enron
`ccf7e81607970f7bf6ed37bf373166daa1763d53fab46f8c70789e64932e5ae5.xlsx`
stopped at an actual Original-opening repair prompt, without accepting it.
The blocking-dialog evidence records Excel's “We found a problem with some
content” message. Both Excel and the resident job subsequently confirmed exit.

The read-only bounded structural audit
`original-repair-structure-3068-20261206.json` freshly hashed both inputs.
It found no duplicate ZIP parts or sheet identifiers, out-of-range explicit
cell styles/shared-string indices, duplicate cells within a worksheet row,
or shared-formula users without a master under the inspected checks. This is
not a complete OOXML schema validation or proof that the workbook is valid.
Both files retain an unlinked very-hidden Module1 declaration. That feature
alone is not established as the cause of the repair prompt.

The first ad hoc diagnostic, `original-repair-structure-3066-20261206.json`,
incorrectly counted four DrawingML control-anchor `row` elements as worksheet
rows. Those apparent row-order anomalies are withdrawn. The corrected audit
matches fully qualified worksheet tags; independent inspection counted
65,536 ordered worksheet rows and four excluded DrawingML anchors. The
correction and ancestor paths are bound in
`original-repair-namespace-control-3070-20261206.json`. This was a diagnostic
script correction, not a production-parser or validation-verdict change.

All 22 internal relationship targets were present in each input. Both
calculation chains contained 980 entries referring only to actual sheet
identifiers 1 and 6. These additional checks did not establish the cause.
The workbook remains unresolved and receives no completion credit. No input
was repaired or changed, and no new Excel instance was started for this audit.

The subsequent namespace-qualified chain-to-formula audit
`repair-calculation-chain-3191-20261206.json` freshly rehashed these same
inputs. In both, all 980 calculation-chain entries resolve to explicit
formula cells: 963 on sheet identifier 1 and 17 on sheet identifier 6.
There were no duplicate chain references, unresolved sheet references,
implicit cell addresses, array-formula ranges or unknown chain children in
this inspected chain. The bounded audit job 3192 exited successfully with
zero active owned processes. This rules out the specific missing-formula
reference lead under these checks; it does not explain Excel's repair
prompt or constitute a general schema-validity claim. The case stays open.

## Orphan-sheet single-factor control, 6 December

Private control 3347 removes only the final `Module1` sheet declaration
whose relationship ID is empty. All remaining workbook XML nodes and every
other ZIP payload are identical. An exact UTF-8 byte-token scan finds no
other occurrence of that name; it does not resolve macro/name dependencies.
This is a counterfactual, not an approved source
normalization or a repair of the actual workbook.

Fresh CRC checks pass for both the actual source and this private copy.
An earlier preparation 3345 stopped during its own audit because the script
passed the reader's mutable `ZipInfo` objects directly to the writer. Writer
updates to those offsets corrupted the in-memory reader index, not the
source file. Preparation 3347 copies the metadata objects and independently
reopens both archives. No native test used the unqualified 3345 preparation.

The independent one-worker COM test 3348 attempts the actual Original and
the private copy sequentially. Both fail during workbook opening with
`Unable to get the Open property of the Workbooks class`; zero files are
prepared. The whole job takes 8.015 seconds and leaves zero owned processes.
The helper's retained source copies match the intended input hashes. The
actual Original and SheetShrink output remain unchanged.

Outcome 3349 binds these records. Removing this declaration alone does not
resolve opening through the tested helper. This is not a full schema audit,
proof that the declaration is irrelevant in combination with other defects,
or a successful visual comparison. The actual corpus case remains open.
