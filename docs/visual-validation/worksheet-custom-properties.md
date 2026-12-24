# Worksheet custom properties and finite background bounds

Status: v65 is qualified for new local production batches. Existing queues keep
their previously frozen runtime and inputs.

## Observed amplification

The completed v61 comparison of `ausfuhrpreise-2170820221125.xlsx` selected
1,811 worksheet regions and two chart exports per rebuilt lane. It reported no
differences. The complete attempt took 1,389.144 seconds; capture selection and
transport accounted for 1,321.572 seconds and image comparison for 6.334 seconds.
These are observed times, not an extrapolation from an interrupted run.

For `Lfd.Nr. 2010-2015_3`, the initial visual extent covered the full Excel grid.
A diagnostic copy changed only the worksheet `customProperties` subtrees. In
that copy, the same analyzer bounded this sheet to 111 rows and 24 columns.
Removing metadata was an isolated diagnostic operation, not a proposed producer
change. The original source and SheetShrink output remain unchanged.

The raw-stylesheet-fallback hypothesis was rejected: the completed report already
records successful semantic stylesheet qualifications. The relevant column
formats resolve to the same font, solid fill and empty border despite different
style-table indices after Excel saves the files.

## Comparison-local rule

Microsoft's description of SpreadsheetML `customPr` identifies it as arbitrary
user-defined name/value metadata stored through a binary-part relationship:

https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.spreadsheet.customproperty

`custom_properties.rs` recognizes a closed `customProperties` subtree in the
standard worksheet namespace. Nonempty entries must be empty `customPr` leaves
with exactly a nonempty `name` and `r:id`, the known relationship namespace, and
unique property names. Unknown attributes, nested content, non-whitespace text,
CDATA, repeated containers and namespace rebinding do not qualify. Alternate
namespace prefixes and paired customPr start/end tags remain conservative.

Only the existing finite-background eligibility gate changes. Metadata bytes,
layout fingerprints, package dependencies and rebuild blockers remain present.
Changes in values, effective cell formats, geometry, conditional formatting and
drawings retain their separate obligations. No metadata is removed from native
capture copies. The report exposes
`custom_properties_background_qualified` separately from
`background_tail_sampling`; a qualified metadata shape does not establish that
the complete background proof succeeded or that pixels were equal.

## Qualification and remaining work

The targeted comparison suite passes 272 tests and the report suite passes 22.
The focused fixtures retain fallback for unfamiliar metadata and retain a layout
obligation when a relationship identifier changes. An ignored, input-bound test
checks the actual workbook: with metadata retained, v65 derives the same 111-by-24
extent as its diagnostic copy.

The exact original/SheetShrink pair has completed its v65 repetition with 791
worksheet regions and two chart exports per lane, no reported differences, and
593.968 seconds for the complete attempt. Independent decoding verifies all 793
image-pair observations, including the existing exact-white right/bottom margin
proof where image extents differ. Measured content-core sizes may differ under
that rule; matching origins, contained cores, equal common pixels and completely
white or transparent exterior pixels are checked separately. The year change
from 2010 to 2099 in A9 is detected in the actual workbook. A separate finite
fixture with the same metadata family and a real opaque property payload detects
an inherited white-to-red solid fill.

The two real-workbook controls replace one production lane at a normal boundary.
The small finite-paint fixture runs as a temporary additional controller at Idle
priority and reuses a closed two-slot profile pool. Completed controls have valid
owned-job exit receipts. A deliberately global repaint is rejected by the full
grid size guard; that attempt remains unvalidated. An initial two-fill fixture
normalizes to equal saved style contexts and produces no pixel observations; it
is excluded from negative admission. All of these attempts remain in the audit.
The observed before/after times have different cache and concurrent-load
conditions; they are not an isolated throughput benchmark or a corpus-wide
completeness result. Three worksheets with unqualified OLE objects retain their
conservative wide plans.

Local evidence is under
`J:\deltasieve-work\post-icde2027\paper-aligned`, including
`custom-properties-background-diagnostic-20261201-r4-proof.json`,
`custom-properties-background-qualification-20261201-proof.json`, and
`case8842-style-fallback-investigation-20261201/completed-native-observation.json`.
The initial compile-failure evidence is retained. The successful repeated
diagnostic completed with return code zero and an empty owned job.
