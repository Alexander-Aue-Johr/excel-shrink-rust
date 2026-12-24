# Original-only controls for the opening failure cluster

Production runtime 94, worker 2 batch 29, was stopped at a closed comparison
boundary after ten opening failures. Its 185 unstarted comparisons remain
separate obligations; stopping this queue did not validate them.

An independent control opened private, hash-verified copies of the ten unchanged
originals with the admitted native rebuild helper. This control did not inject
Office.js or prepare capture views. It used one owned worker and retained the
opening errors without accepting dialogs. Two previously successful originals
were included as positive controls.

All six Destatis originals reproduced `name_conflict` during opening:

- `fallpauschalen-krankenhaus-2120640167005.xlsx`
- `grundstuecks-wohnungswesen-2090430197005.xlsx`
- `nettoverdienste-modellrechnung-2160250217005.xlsx`
- `operationen-prozeduren-5231401217015.xlsx`
- `unfaelle-gewalt-kinder-tabellenband-xlsx-5230001.xlsx`
- `wanderungen-2010120217005.xlsx`

The four Enron originals beginning `0649f31a`, `7542048c`, `9632bf8d` and
`a1c8250d` failed with Excel's inability to obtain the `Workbooks.Open` property.
Their earlier paired attempts had reported repair-required blockers. Source
inspection found duplicate sheet identifiers, but that observation alone does
not establish the entire cause or authorize automatic repair.

Both healthy original controls completed: Destatis
`verkehrsunfaelle-zeitreihen-xlsx-5462403.xlsx` and Enron `7bb32edf…`. The owned
control job ended with zero active processes. Original file hashes were checked
again after the run. These outcomes support continuing other comparisons rather
than treating this cluster as a shared Office.js startup failure. The ten
workbooks remain unresolved; none is silently declared unsupported or validated.

Evidence is retained under
`V:/deltasieve-work/post-icde2027/identity-com-native-batch0064-20261201`.
The input-bound result ledger is
`J:/deltasieve-work/post-icde2027/paper-aligned/opening-cluster-original-control-proof-1270-20261203.json`.
Saved positive-control outputs are opening/rebuild controls, not proofs of
unchanged visual or formula semantics.
