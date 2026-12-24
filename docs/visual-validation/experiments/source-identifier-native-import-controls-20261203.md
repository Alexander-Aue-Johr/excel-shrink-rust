# Duplicate worksheet identifiers and calculation-chain imports

Five Enron originals from failed native cases 18179, 18180, 18193, 18195, and 18215 contain duplicate worksheet sheetId values. The same invalid identifiers occur in their SheetShrink counterparts; this is source structure, not an identifier mutation introduced by cleanup. The originals also fail bare Excel import outside the add-in. OpenXML SDK validation reports duplicate sheet identifiers, while the reference census finds calculation-chain entries using those ambiguous IDs.

Fifteen isolated diagnostic copies form three perturbations for each original: remove calcChain alone; assign unique sheet identifiers alone without guessing ambiguous reference remappings; combine both changes. Every unrelated ZIP payload remains byte-identical. All five chain-only copies fail native Workbooks.Open, as do all five identifiers-only copies. All five combined copies import and complete full rebuild. The owned diagnostic helper closes with zero active descendants.

This factorial result shows that neither isolated intervention sufficed for these five files and that the combination permits import. It is not a semantics-preserving repair certificate: choosing how to resolve originally ambiguous sheet identifiers and their references requires information the raw package does not provide. No combined diagnostic copy is substituted into production coverage. These five controls do not establish native importability for all 128 sources found by the structural census.

Evidence: batch17-openxml-schema-diagnosis-365-20261203.json; duplicate-sheet-id-reference-census-367-20261203.json; corrected inputs 374 and schema proof 376; duplicate-id-native-proof-370-20261203.json. Superseded 368 copies were never executed.

## Further opening failures in the current queues

A later frozen snapshot of runtime94 lane1 batch43 and lane2 batch34 contained
17 repair-dialog cases. Every dialog occurred in the Original lane. A read-only
census found duplicate worksheet IDs and an existing calculation chain in all
17 raw originals. Their SheetShrink counterparts retain the same duplicate-ID
sets. The bounded Office2019 SDK probe checked all 34 original/candidate inputs:
it reported 46 `Sem_UniqueAttributeValue` errors, no SDK package-open exceptions,
and no reached 100-error limits. All source hashes remained unchanged and the
owned probe job closed with no remaining processes.

These observations establish that the ambiguous IDs already exist in the raw
inputs. They do not prove the exclusive cause of every repair dialog or extend
the earlier five-file factorial native result to these 17 sources. No repair
prompt was accepted, no identifiers or calculation-chain references were guessed,
and no file was promoted to visually validated or declared unsupported from this
census. The exact failed attempts remain open. Later failures in the still-running
queues are outside this frozen 17-pair snapshot.

Evidence: `current-repair-dialog-source-audit-1381-20261203.json`; bounded raw
schema output and input manifest in
`V:/deltasieve-work/post-icde2027/repair-required-source-audit-1381-20261203`.
