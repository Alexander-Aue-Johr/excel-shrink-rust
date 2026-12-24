# Cell-free solid-background tail qualification — 2026-12-02

Status: local policy69 qualification completed; no publication. The chronological investigation below preserves failed assumptions and intermediate gates.

The candidate excludes cell-free font/automatic-height hints beyond the finite content/dependency extent only when the non-font row format matches a known full-width solid column background. Stored cells, fixed heights, unfamiliar attributes, borders and unresolved dependencies retain capture obligations. This reduces planned captures; it does not establish pixel equality for omitted areas.

## Default-hidden rows

A synthetic worksheet with `sheetFormatPr zeroHeight="1"` exposed a missing visibility condition in policy68. Its original has a stored visible row137; its candidate omits that row. The independent native reference measured original height13.5points and candidate height0. Policy68 produced no capture. Runtime79 was stopped at a closed case boundary after ten corpus attempts, whose raw results remain preserved and excluded from the latest qualified matrix.

The initial investigation called this a visible false negative. That description was too strong: native policy69 now captures the affected region, and its retained surface is exactly opaque white. The pre-existing exact-white/zero-area rule records `empty_geometry_ignored`, while preserving the original image, rendering states and row-height difference. No changed visible pixel has been demonstrated in this blank fixture. This is a missing geometry-observation counterexample, not proof of a corpus SheetShrink regression.

Policy69 disables empty-row omissions under default-hidden semantics and includes stored non-hidden row headers in the relevant frontier, even without cells or styles. Both styled and bare default-hidden controls require actual capture and retained native height evidence. They are distinct from the visible text, formula, fill and border negative controls, which must produce differences.

## Qualification in progress

The frozen policy69 runtime has SHA256 `d248ce0f843617d2283c6ea6d9deb379b2fa3bc8b4889b87a5fa3a5241fae02c`. Its targeted tests recorded291passed,41ignored,0failed. Fifteen static input pairs completed. Nine native ordinary-background/dependency controls completed; the two empty positives require zero captures and the seven negative/dependency cases retained one capture each. The styled default-hidden control completed native execution and retention with zero owned descendants, but the controller then failed an incorrect assertion requiring a visible finding on its white surface. Existing outputs were audited rather than rerunning Excel. A separate continuation checks the bare control and exact-input Finance comparison; no final result is claimed here yet.

Operational receipts and exact input/output identities are retained under the local `paper-aligned` validation directory. Historical policy68 proofs must remain labelled with their limited scope and the subsequent quarantine. The paper evidence package is not final until corrected-source and final native proofs are included. No48-hour stability claim follows from these controls.

## Final local qualification

The exact Finance input pair completed under policy69 with781native image pairs and zero differences. Native execution plus retention took372.23seconds; capture selection/transport accounted for326578milliseconds and image comparisons1271milliseconds. The earlier baseline retained2317pairs. Different timing endpoints and host conditions prevent a controlled end-to-end speedup claim.

A further default-hidden fixture changed the common white solid background to opaque blue on both inputs, leaving the row137 difference intact. Policy69 captured `A129:C138` and reported one rendering/geometry difference: original13.5points tall, candidate zero-area. The retained blue strip was visually inspected. `empty_geometry_ignored` is false. Thus the white controls exercise the exact-blank exemption separately from the visible painted counterexample.

All thirteen native workflows (including Finance), fifteen static input pairs, the source-bound291-test suite and retained bundle members were audited before writing the separate local runtime80 admission. Native/retention jobs ended with zero active descendants. The full qualification binds `solid-tail-v80-combined-native-proof-181-20261202.json`; it is not a corpus-wide or48-hour stability claim. The ten retired79attempts are now scheduled for dedicated exact-input repetition and remain excluded from qualified coverage until separately admitted. The frozen next production queue contains200workbooks (153Enron,37Data.gov,10Destatis) and starts only after the exact preceding lane exits normally with closed native ownership.
