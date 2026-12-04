# Corrected Enron outputs and subsequent finding investigation

Date: 2026-12-04. Local development only; no Origin changes.

## Closed XML audit and ongoing native repetition

The complete Enron reclean has 30,301 supported outputs. The closed ZIP audit
finds 23,452 archive-identical outputs, 4,173 additional ZIP-payload-identical
outputs and 2,676 changed outputs, affecting 4,746 worksheet parts and no other
parts. The independent cell/row audit of those changed outputs closed in
1,018.45 seconds, with a peak owned-job commit of 1,501,224,960 bytes and zero
remaining owned processes. All prior retained cell XML and row attributes are
unchanged. The new outputs restore 4,730 source row headers and 4,962 source
empty cells; derived row spans remain explicitly recorded. This compares the
previous candidate with the corrected candidate and is not whole-corpus visual
validation against the Original.

Of the 2,676 changed outputs, 258 are now byte-identical to their Originals.
These are identity-qualification candidates, not automatically completed
native comparisons. A frozen census records every candidate and its previous
coverage status. Historical pixel comparisons against different old outputs
must not be relabelled as current paired observations. Reusing the Original
side of a successful historical workflow needs a separate qualified adapter;
Originals without suitable native evidence still need processing.

The first 200 of the 2,418 nonidentical changed outputs were prepared with
fresh input hashes. All remaining 2,218 nonidentical and 258 identity candidates
are named in the selection manifest. Handoff1995 closed the previous lane1
prefix of 76 attempts, froze its unstarted remainder of 5,743 assignments,
and started the corrected-output package. Lane2 continues independently;
the four-profile/two-comparison limit is unchanged. This package is still
running. Native completion and later revised-inventory reconciliation remain
separate requirements.

## Findings remain visible

The closed lane1 prefix contains 31 worksheet findings and one chart finding.
Independent decoding localizes all 31 worksheet differences to file-context
text bands; saved-state formula diagnoses establish filename dependencies,
with NOW dependencies also present in many workbooks. A common-context causal
control has not been performed for every file, so findings are not waived.
The Prices chart has 20 changed pixels. Its raw chart XML and 35 direct source
coordinates match between raw inputs; saved rebuilt archives are unavailable.

Two additional lane2 workbooks contribute one worksheet finding with filename
and time dependencies, plus three chart findings with 6, 1 and 3 changed pixels.
The chart workbook has nine unchanged raw chart parts and no changed resolved
direct source observations in the raw-input audit. This does not establish
unchanged saved/rebuilt states or exhaust indirect dependencies.

Both full images of each of the four chart findings were visually inspected by
the LLM. No obvious data-series or label-content change was visible at the
displayed scale. A separate assessment overlay records rendering suspicion,
`Visual review required`, `researcher_reviewed=false` and
`exclusive_cause_proven=false`. Native findings and images remain unchanged.
Neither small pixel counts nor an LLM inspection grant researcher review.

## Frozen evidence

- `enron-01-border-padding-payload-audit-1956-20261204-proof.json` — SHA-256 `06aa6e30936144d0e03f129315be0d0afcf7fe017a1a3859d48139b508bcb915`.
- `enron-border-padding-cell-row-audit-1977-20261204.json` — SHA-256 `643a34a04d23f037ddb5f895b104a570fcbef572a4626fca4f7f0f87848f9f10`.
- `corrected-enron-native-selection-1994-20261204.json` — SHA-256 `ded205b060b0a8ca49d719c2657e3c0f41ecd46c86b93f84ba039df50ae91423`.
- `enron-border-padding-control-handoff-bindings-1995-20261204.json` — SHA-256 `52c0647e8d1e392b1a90bd518b9496af633787f76d09c714c7826287b9425001`.
- `closed-lane-findings-pixel-audit-1996-20261204.json` — SHA-256 `d3977bde05e65513772814d7133cd989cd067eaa5cb85f9ff189ed23683a2fe2`.
- `prices-chart-raw-dependency-audit-1998-20261204.json` — SHA-256 `745c9d66fba60481a1009d203c2a121f71112552aafa007e23b793de2e300624`.
- `lane2-new-findings-pixel-audit-2000-20261204.json` — SHA-256 `ca9ed9997baa0621e940d0cb9c3bcdc6417bddf6ba781fc52902d8dcfd56dc73`.
- `three-chart-raw-dependency-audit-2002-20261204.json` — SHA-256 `1f32c8ccc6a5baa21d7e5568280af249bac137ee9af9d4d5e29e2a553d5f168c`.
- `corrected-enron-new-identity-candidate-census-2007-20261204.json` — SHA-256 `cdd7203e437dc3058b6b3f984c838d9e51ba8c01730f450e8ab30b219a2db8dc`.
- `four-chart-visual-assessment-2008-20261204.json` — SHA-256 `de76deeae2e5bc624273c95671f99a1d95a1b468728f5d356131c39f7e9a1904`.

Evidence root: `J:/deltasieve-work/post-icde2027/paper-aligned`.
