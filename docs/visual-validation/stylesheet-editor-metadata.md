# Stylesheet editing metadata and shared format identities

The Wave_Gen_Phase 2_Test_Summary_with_Data case completed its native comparison
in 237.6 seconds with one cell capture per partner. Capture selection and
transport took 1.018 seconds. The expensive part was its ordinary-save XML
audits, each containing approximately 3.66 million change records.

A separate owned native rebuild/save control retained the same number format,
font, fill, border and base-format definitions for an observed cell whose style
index changed from 64 to 48. Excel also added the stylesheet root declarations
for `xr` and `x16r2`, the matching `mc:Ignorable` tokens and a named-style revision
GUID. The existing style identity already resolves index permutations and
excludes named-style labels. Its shared byte context still retained the new root
metadata, making otherwise equal format identities differ globally.

Reduced one-cell packages carrying the actual style tables reproduce that
mismatch under the frozen v58 validator. Restoring only the original root header
and removing the named-style revision GUID removes the candidate. A changed font
size or changed `knownFonts` flag still produces a candidate. These are isolated
XML diagnostics, not native visual equivalence claims.

## Closed qualification

The v59 development implementation runs only after the existing style-table and
component-reference checks have succeeded. It recognizes the exact standard
stylesheet namespace and the known `mc`, `x14ac`, `xr` and `x16r2` bindings. Unknown
root attributes or bindings retain their original shared context.

It excludes the `xr` declaration only when every use of that prefix is a
named-style `xr:uid` attribute already accepted by the named-style analysis.
`x16r2` must be unused in element and attribute names. Only their corresponding
`mc:Ignorable` tokens are removed from the fingerprint context. Other root
bytes, every component definition and all applied format properties remain.
In particular, this does not ignore `knownFonts`, font sizes, number formats,
row heights or `dyDescent`.

The input workbook is never rewritten by this rule. The change concerns the
semantic fingerprint used for XML comparison. Unknown prefix uses keep the
conservative path. An actual changed format remains a candidate even when its
root contains recognized editing metadata.

## Evidence and reporting

`xml_snapshot_statistics.stylesheet_editor_metadata_qualifications` counts
parsed workbook versions with the recognized exclusions. Reusing an already
parsed snapshot does not increment these counts. They are qualification
witnesses, not counts of visual differences or human reviews.

Positive, negative and report-serialization fixtures accompany the source.
Native repeat controls and a measured audit-time comparison must succeed before
the frozen v59 build is admitted to production. Until then, running corpus
workers retain their previously qualified runtimes.
