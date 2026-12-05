# SAP Coding: ordinary save versus compared Full Rebuild

Enron `a1008b4e0b10ace6f11640bb8b1c7b1996521791732bfda28b84ffd7766a5d50.xlsx`, SAP Coding A1:J90, has 1,842 changed pixels in one bottom band [553,1522,852,1532] of equal 970 by 1534 images. Native capture geometry agrees. Both changed-band images were viewed and contain staging paths; full-pair visual inspection is not claimed.

Native saved-compared-state diagnostics trace the only changed value to A90 `CELL("filename")`. Coverage is complete for the changed values, but the diagnostic explicitly does not claim an exclusive visual cause. Independent XML inspection distinguishes six input states rather than conflating all saved files.

- Raw original and current SheetShrink A90 formula, cache and stored XF agree.
- The ordinary-save controls original.xlsx/default.xlsx also have equal A90 caches, formula and stored XF.
- The actual compared post-Full-Rebuild files OR-rebuilt.xlsx/SDR-rebuilt.xlsx retain equal formula and stored XF, while their filename caches differ. This agrees with the native traced staging paths.

The first source proof deliberately records that ordinary-save cache values do not differ. A separate extended proof adds the actual rebuilt states; the original proof is preserved. Cache contents are bound by hashes rather than unnecessarily copying old embedded source paths into this evidence.

A pending formula-suspected annotation retains Visual review required and researcher_reviewed=false. It does not suppress pixels or change the native verdict. Atlas046 remains frozen; this finding is prepared for a future snapshot. Native workers continue unchanged.

## Evidence bindings

Under `J:/deltasieve-work/post-icde2027/paper-aligned/`:

- `sap-coding-finding-pixel-and-formula-audit-2937-20261205.json` — SHA-256 `404f83d9c6bdc6e06ab8251b89e0a2b69d79d1373bca144f8bfc7f5ae42c745d`.
- `sap-coding-source-audit-2938-20261205.json` — SHA-256 `93426eedbcacf70c54471e614fb2210a193d41cb0d437fcccc73b4ba2cefe1d6`.
- `sap-coding-full-rebuild-source-audit-2939-20261205.json` — SHA-256 `d3eb6b86f7782a4f1179df4eb410acca0df70bc886e7c7967ea50a4185f6390e`.
- `atlas-next-sap-coding-assessment-2940-20261205.json` — SHA-256 `549d5b443ad74cb0fae5a7139936f04db60d35f78b6c951832e5675358388ca7`.
