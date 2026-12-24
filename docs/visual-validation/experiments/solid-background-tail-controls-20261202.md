# Native controls for identical solid-background row tails

Status: local investigation, not a capture-rule admission or publication.

Eleven frozen macro-free fixture pairs were rebuilt, saved and rendered by the native v75 reference comparator. Each pair used three explicit windows: A125:H145, XEW125:XFD145 and A145:H170 on Tail. All eleven commands returned successfully, their complete owned jobs ended with zero active descendants, and every reported image hash and byte count was verified. The fixtures are diagnostic controls, not corpus coverage or researcher review.

The original has an empty styled row137 with a 10.5-point font and height hint; the candidate omits its row properties. Both inherit a white solid column background. With gridlines enabled or disabled, the first two windows differ in height by one pixel, but their common areas are identical and each image contains only one color. This reproduces a uniform-background extent change without establishing a general safe exclusion.

Counterexamples in the first window produce real common-area differences: retained text223 pixels, a formula112 pixels, a changed row fill9216 pixels, and a row border513 pixels. Empty cells and row metadata cannot be disregarded globally.

The content-below control is particularly important: A145:H170 images are pixel-identical while their worksheet top coordinates differ by0.75 points. A range-relative image alone does not establish unchanged worksheet placement. Any future exclusion must preserve downstream content/object geometry and dependencies.

Merge, conditional-formatting, drawing-below and outline variants also completed. Their three common image areas did not differ. These observations do not prove that the corresponding features are harmless or provide visible negative controls for every feature; some changes may remain outside these windows or appear only as geometry changes. Do not waive these families on this evidence.

The reference plan covers only its supplied windows, not the entire worksheet. No selector optimization was implemented or admitted. Before changing production capture planning, establish a closed XML rule, independently verify geometry and downstream effects, and test the actual selector with visible counterexamples and the real expensive workbook.

Local evidence: J:/deltasieve-work/post-icde2027/paper-aligned/solid-background-native-controls-audit-166-20261202.json. Raw native reports and images: G:/deltasieve-work/post-icde2027/solid-background-native-controls-166-20261202. Fixture hashes remain bound by the manifest. The first complete text-control image pair was visually inspected; no researcher-reviewed label was assigned.

## Follow-up on the conditional-formatting control

Three additional native pairs hold row geometry fixed and compare a conditional solid-red fill with an otherwise identical file without the rule. In these fixtures, a differential fill with fgColor alone does not paint the red stripe. A bgColor-only fill and a fill with both colors do paint it, and the renderer detects the difference. Their complete native jobs exited, and all report/image hashes were checked. The original CF-tail fixture therefore was not a visible negative control; it must not be used to admit an exclusion. The background-only original image was visually inspected and shows the stripe. This test corrects the fixture evidence, not the production capture policy. Evidence: cf-fill-native-controls-audit-167-20261202.json.

## Candidate implementation and parser integration

The first isolated candidate (v76, policy66) passed287 unit tests, with41 ignored, but its thirteen actual-input selector comparisons exposed an ineffective positive control: row137 was still retained. The existing blank-row style identities deliberately include font attributes. A mock non-font identity could not establish that the real parser would satisfy the new rule. Version76 was not admitted or deployed.

A separate font-independent identity is now supplied by the supported StyleIdentity reader, without mutating the font-sensitive identities used by existing inheritance proofs. A portable stylesheet extracted from the native fixture exercises both paths. The subsequent complete targeted suite passes288 tests, with41 ignored and zero failures. Native qualification remains pending. Existing v75 corpus workers remain unchanged.

Before admission, inspect all selector counterexamples and require a main-namespace row tag explicitly in the local candidate predicate, matching the existing unpainted-row guard. The outer worksheet background gate also remains required. Do not treat the current build or passing unit suite as a capture exclusion admission.
