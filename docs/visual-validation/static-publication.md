# Publishing a DeltaSieve result snapshot

The static explorer uses retained report JSON, relative image paths, and bundled
browser scripts. It supports ordinary HTTP hosting without a validation runner,
Excel installation, or control API. Opening `index.html` locally also keeps the
embedded report data available. Each comparison's integrity manifest covers its
scientific report and retained images.

## Retain rendering observations

Pixel differences in charts remain visible findings even when follow-up controls
attribute them to native rendering variability. Retain both images, exact pixel
measurements and the original comparison outcome. A small changed-pixel count
does not suppress the finding. The report describes an observed visual change;
attribution to a SheetShrink regression requires separate evidence.

Document repeated original-versus-original and original-versus-output controls
alongside the finding when available. An unreproduced small discrepancy may be
accepted as a rendering observation while remaining in the report. Unchanged
chart XML alone does not prove unchanged dependent values, layout or rendering.

## Freeze a private export

Use the standalone report root produced by DeltaSieve. Corpus studies first need
their existing retained comparisons imported into that format. A source study's
working-directory tree is unsuitable as a web root.

```powershell
& 'V:\deltasieve-build\debug\deltasieve.exe' export `
    'V:\deltasieve-data\completed-report' `
    'G:\deltasieve-releases\enron-2026-11-08-buildid'
```

The destination must be a new directory outside the source report. Export verifies
package checksums and copies referenced evidence. It preserves incomplete and
failed outcomes. `publication-review.json` lists metadata concerns and the overview
displays its review requirement. This operation leaves the source report intact.

## Review the material to be published

Inspect every flagged metadata location and decide whether the observation may be
shared. Review workbook names, formulas, image contents, machine descriptions,
corpus rights, and anonymity requirements separately. The inventory is heuristic
and does not detect arbitrary secrets inside workbook content or images.

Do not edit a report underneath an existing integrity manifest. A future redacted
package needs an explicit derivation record, new checksums, and verification of its
retained observations. Keep the current private export until that review succeeds.
Public exports should identify CPU, core count, RAM, Excel build and method version
using an approved environment description. A machine's personal hostname is
unnecessary for that purpose.

Record the selected corpus manifest, software commit, producing binary checksum,
configuration, coverage cutoff, outcome denominators and unresolved findings in
the release notes. Keep the exact original source and raw evidence privately when
distribution rights prevent releasing them. Record such omissions explicitly.

For the three-corpus Atlas, associate each proposed public screenshot with
its original dataset. Data.gov directs users to the dataset-level terms,
including exceptions and non-federal publishers. Destatis permits reuse
of its standard publications with attribution, subject to product-specific
notices. The EDRM Enron v2 XML archive entry supplies the acquisition
source. EDRM's separate announcement of a privacy-cleansed PST release
does not establish that the XML inputs used here were privacy-cleansed.
Inspect visible cell content and embedded report text before releasing
any Enron image or detail page.

- [Data.gov licensing policy](https://data.gov/privacy-policy/#licensing)
- [Destatis copyright and attribution](https://www.destatis.de/DE/Service/Impressum/_inhalt.html)
- [EDRM Enron v2 XML acquisition](https://archive.org/details/edrm.enron.email.data.set.v2.xml)
- [EDRM announcement of the privacy-cleansed PST release](https://edrm.net/2013/05/nuix-and-edrm-republish-enron-data-set-cleansed-of-more-than-10000-items-containing-private-health-and-financial-information/)

The Adage Fixed Factor example in the DeltaSieve opening figure comes
from the EPA catalogue record for dataset DOI `10.23719/1529164`. That
record lists the fixed-factor workbook by name and links to EPA's
non-EPA-generated-data disclaimer. The notice directs questions to the
data owner and supplies no explicit reuse grant for the workbook.
The companion article has its own publication license. Record the
workbook's applicable reuse terms separately from that article license
when preparing the interactive release.

- [ADAGE source dataset and workbook listing](https://doi.org/10.23719/1529164)
- [EPA notice for non-EPA-generated data](https://pasteur.epa.gov/license/sciencehub-license-non-epa-generated.html)
- [Companion article](https://doi.org/10.1016/j.eneco.2023.106710)

## Serve and inspect the approved snapshot

For a reviewer-facing export of a completed static Atlas, generate the
publication directory from the private Atlas:

```powershell
& 'V:\deltasieve-build\debug\deltasieve.exe' public-atlas `
    'G:\deltasieve-releases\private-atlas' `
    'G:\deltasieve-releases\reviewer-atlas'
```

This directory keeps the comparison pages, report observations and retained
images. The native configuration and replay archives stay in the private
export. Use `public-provenance.json` to trace the displayed observations to
their source reports. Wait for `.incomplete` to disappear and review
`publication-review.json` before serving the directory.

Renderer recipe hashes exclude the static `sheet-atlas` and `control-room`
directories. Changes to report navigation and magnifiers can therefore retain
capture compatibility. Native PowerShell, C# and taskpane assets remain hashed.
The [retained diagnostic](experiments/host-recipe-viewer-20261111.json) reproduces
two earlier recipe hashes by changing only the Atlas app and comparison modules.
Historical report signatures retain their recorded values.

Check the size of the complete reviewer directory against the hosting budget.
The Atlas displays its estimated size and whether it exceeds the configured
GitHub Pages budget. A larger release requires a static host with sufficient
capacity. Verify the complete directory on the intended host so that both
the overview and its linked native image evidence remain available.

For an image-heavy export, run `python tools/compact-public-atlas.py SOURCE DESTINATION`
with a Pillow build that supports lossless WebP. Use a completed
`public-atlas` directory as the source and a new directory as the destination.
The compact projection keeps report JSON unchanged. It pools presentation
images by encoded hash and verifies each WebP encoding against the original
RGBA channels. Oversized captures use lossless WebP tiles embedded in an SVG.
The exporter retains PNG when the derived image is larger. Keep the native
evidence and use `image-derivation.json.gz` to trace presentation assets
to their source PNG hashes. Check the overview, thumbnails, direct links
and per-comparison detail pages over static HTTP after conversion.

The equal-image encoding probe in
`experiments/equal-capture-lossy-encoding-20261111.json` tested nine captures
whose source PNG hashes matched in positively measured equal contexts and did
not participate in a differing or unresolved context. JPEG qualities 80, 65
and 50 with no chroma subsampling produced larger files than the existing
lossless assets for every sample. Three follow-up samples also grew with lossy
WebP qualities 80, 60 and 40. The sample emphasizes large assets and includes
three size quantiles. It does not estimate a corpus-wide compression ratio.
No lossy preview mode was enabled, and all source captures remain intact.

### Reencode existing private evidence

Use a fresh destination when upgrading a completed private report or merged
Atlas to the current equal-image storage format.

```powershell
& 'deltasieve.exe' export 'private-atlas' 'private-atlas-webp' --reencode-equal-images
```

The exporter verifies the source bundle and its image hashes before converting
eligible, positively compared equal PNG captures. It accepts a smaller lossless
WebP only after independently decoding it and checking exact RGBA equality.
Resolution and existing colors are preserved. PNG remains available as a
fallback, including images beyond WebP's dimension limit. References shared
with differing or unverified contexts retain their original encoding.

Each changed package records its prior report and bundle hashes and an image
identity mapping in `evidence_reencoding`. Source snapshots, workbook
identities and findings remain traceable. Repeating the export preserves the
already converted package. The original source directory stays intact during
export. Verify the completed replacement before retiring its old PNG backup.
Incomplete raw capture caches remain available for diagnosis and recovery.

### Shared images across static project sites

`tools/partition-public-atlas.py CONFIGURATION.json` prepares two new output
directories from completed compact Atlas snapshots. Its configuration names
the snapshots and their relative publication destinations, the two output
directories, `site_base_url`, `shared_base_url` and a positive
`shared_budget_bytes` limit. The image host and Atlas host must use the same
HTTPS origin so the browser can inspect comparison pixels. Separate project
paths under one GitHub Pages account satisfy this condition.

The tool verifies each content-addressed presentation asset before selecting
shared files, prioritizing images referenced by multiple snapshots. Only the
generated presentation URL maps change. All other input files are verified
byte-for-byte across the outputs. Each output retains an incomplete marker
until the copy and integrity checks finish and both outputs fit below one GB.
`publication-shards.json` records shared image paths, lengths and checksums.
The remaining site content, such as earlier replays, must also fit within the
final deployed site's budget. Keep the complete compact snapshots for local
verification and offline distribution.

For Git-based deployment, disable text conversion for generated Atlas assets
with `/atlas/** -text`, and use `* -text` in an image-only publication branch.
An archive of a prior publication should be produced with
`git -c core.autocrlf=false archive` so its SVG bytes retain their recorded
hashes. A Windows text checkout may otherwise alter SVG line endings. The
partitioner rejects that changed image instead of normalizing it silently.

Run `python tools/compact-public-atlas.py SOURCE DESTINATION --verify` after
the compact export finishes. This read-only check verifies every source PNG
hash, mapped presentation asset hash and byte length, the scientific catalog,
and the exact bytes of each linked detail payload and native report JSON.
It rejects incomplete exports and paths outside the two supplied directories.
Its output reports package bytes and the numbers of checked payloads and images.
Browser navigation and decoded-pixel checks remain additional verification steps.

The complete three-corpus first-stage export passed this check on 2026-11-11.
It contains 678,463,612 bytes, 125 byte-exact detail payloads and 9,975 mapped
source PNG paths served through 8,358 pooled presentation assets. The
[export receipt](experiments/static-atlas-compact-20261111.json) also records
browser checks for all three corpus overviews and the Adage detail, with
external origins and validation API requests blocked. Publication review
remains separate from these integrity and execution checks.

A retained 573-by-19,981-pixel capture exercises the tiled SVG path beyond
WebP's single-image height limit. The browser decoded the embedded tiles into
a full-size canvas. Its SHA-256 over RGBA bytes matched the original PNG's
decoded pixels exactly. The derived image occupied 189,082 bytes compared with
1,580,482 bytes for the PNG. The
[browser receipt](experiments/independent-reference/tall-static-image-browser-20261111.json)
records both hashes and dimensions. This control qualifies that retained
capture in Edge, while the full export still requires its own static-HTTP check.

```powershell
python -m http.server 18890 --bind 127.0.0.1 `
    --directory 'G:\deltasieve-releases\enron-2026-11-08-buildid'
```

Inspect the overview, a differing comparison, pixel details, incomplete outcomes,
and relative image links. Stop this test server afterward. The validation runner
is independent of this read-only HTTP server and is unnecessary for the viewer.

Place the approved directory under an immutable GitHub Pages path such as
`runs/enron/2026-11-08-buildid/`. Include an anonymous hardware label in its metadata
and use a stable landing page to link releases. Preserve all relative directory
relationships. The exported site has no external package-loader dependency and
does not fetch private API endpoints. Publish only reviewed artifacts, leaving
corpus ZIPs, workbooks, build trees and telemetry scratch files outside that tree.

Generate a release-level SHA-256 inventory before upload and verify the hosted
downloads against it. Keep the release immutable so a paper's link continues to
identify the evaluated snapshot. The publication destination and its access
policy remain deployment choices.
# Live capture inspection and retained equal images

New configurations retain verified-equal images by default. Setting
`capture.retain_equal_images` to `false` explicitly keeps the discard policy.
Saved configurations retain their explicit choice.

Packaging may recompress verified-equal PNG images with lossless PNG DEFLATE,
the encoder's best compression setting and adaptive filters. It accepts the new
encoding only when it is smaller and its decoded RGBA pixels exactly match the
capture. Images referenced by differing or unverified observations preserve their
original encoding. Integrity manifests describe the final retained bytes.

The live Sheet Atlas reads bounded image receipts from the active comparison.
Worker signal timelines put capture glyphs on the heartbeat line. Capture glyphs
take visual precedence over nearby heartbeat pulses, while recorded heartbeat
events remain intact. Clicking a glyph opens that receipt in the live Atlas.
The selected spatial view stays pinned when later receipts evict older sheets
from the bounded history. Enabling follow mode resumes the live sheet updates.
The live view reuses the Atlas spatial renderer, shows available native states,
and labels them as received captures without claiming a comparison verdict.
Recent inspection retains at most 128 receipts per native state. Completed static
reports and merged reports remain independent of this live inspection window.

## Atlas presentation and evidence categories

The static Atlas offers a light/dark toggle and accepts `?theme=light` for a
print-oriented initial view. Theme changes affect presentation canvases and UI
colors. Native capture pixels remain unchanged.

Worksheet tiles combine an outcome symbol with independent planning badges.
Amber `Δ` means an observed difference with unclassified cause. Green `=` means
no difference in the retained compared captures. `?` means that no retained
pixel comparison is available. `P` records a selected capture plan. `I` records
conditional-formatting capture candidates with observed formula dependencies or
changed referenced inputs. `F` records the explicit unsupported-rule-semantics
capture decision. This last badge can concern a small rule range. It does not
establish a whole-sheet fallback. Dashed borders retain incomplete-run status.

The current source reports retain content envelopes and selection counts,
native height differences, conditional-formatting decisions, chart dependency
decisions and workbook-level XML transition counts. New Atlas indexes preserve
the per-sheet coverage object and the applicable rule/chart decisions.
Older indexes without these fields keep their unknown status.

The current public reports do not consistently retain a per-candidate chain from
direct XML change through dependency propagation to the final rectangle. Their
workbook-level transition counts cannot establish that chain for an individual
sheet. A future producer extension needs the native state pair, sheet identity,
changed semantic property, direct source range, dependency target, decision code,
fallback scope and final selected ranges. A full-sheet fallback must be recorded
as an explicit decision, separately from clipped or sampled coverage.

Rendering variation, volatile-formula causation and confirmed transformation
regressions require an additional evidence-backed review record tied to the
finding and source report digest. Formula presence and pixel difference flags
alone do not establish these causes. Existing formula diagnostics remain
explanations. They do not silently reclassify findings.

The presentation uses color together with text/symbols and keeps provenance
separate from comparison outcome. Relevant published designs include the
following examples. These examples motivate the display choices and do not
validate the Atlas's classification accuracy.

- DQProv Explorer uses color for quality-metric types and linked provenance views.
  [Bors et al., IEEE CG&A / IEEE VIS 2020](https://virtual.ieeevis.org/year/2020/paper_f-cga-11.html).
- Data Tweening uses visual emphasis to explain data transformations over time.
  [Khan et al., PVLDB 2017](https://www.vldb.org/pvldb/vol10/p661-khan.pdf).
- Provenance for Interactive Visualizations connects displayed marks with their
  source records and interactions.
  [Psallidas and Wu, ACM HILDA 2018](https://www.cs.columbia.edu/~fotis/pubs/papers/iprov-hilda18.pdf).

For a richer reviewed dataset, direct XML evidence can use a blue square,
dependency evidence a purple diamond, fallback scope an amber `F`, rendering
variation a cyan `R`, volatile-formula evidence a purple `V`, and confirmed
regression a red `!`. These are proposed review encodings. The current Atlas
does not populate absent causal categories or turn unknown sheets green.

## Identity-based case-study collections

A derived catalog can declare an optional `cohorts` array. Each entry has an
`id`, a displayed `label`, and `members` containing the exact `corpus` and
`original_identity` SHA-256. The Collection selector retains the ordinary
corpus views and adds these case-study views. A link can select a view with
`?collection=cohort/opening-memory&theme=light`.

Membership requires both the corpus and original identity to match. A
normalized-baseline workbook stays in its separately labelled corpus. It is
never substituted automatically for a selected raw original. Missing members
are counted explicitly. Workbook navigation and native-comparison headings
continue to show the source corpus. Cohorts select existing books and retain
their observations, statuses, evidence paths and comparison-context rules.

This optional metadata is supplied when deriving a study-specific publication
snapshot. The ordinary exporter does not infer scientific case-study membership.
Keep the cohort manifest and presentation derivation alongside the snapshot.
The four-case opening/memory view uses the original identities in
`experiments/opening-memory-native-case-audit-20261111.json`.

## Compact comparison reports

Public comparison JSON uses compact serialization. Pretty-printing the completed
QT/RR package expanded its roughly 77-MB report to 135,523,855 bytes, exceeding
the exporter's own 128-MiB reading bound. The compact representation preserves
the same JSON values and keeps the existing bound. Source packages retain their
original bytes. The public-export regression checks compact output, retained
comparison values and images, projected private paths and source immutability.
Oversized-report errors identify the path and byte length.

Public comparison pages load their adjacent `report.json` on demand. The loader
accepts exactly that relative filename, rejects redirects and reports HTTP errors
in the viewer. This avoids duplicating scientific JSON inside each HTML page.
The 500-observation export previously contained 260,832,074 bytes of index HTML
across its two Atlas stages; the report site exceeded its one-GB budget.
Scientific JSON and image qualification remain separate from this presentation
transport. Native portable comparison pages carry their data inline for local
file viewing. Public pages link back to the Atlas and expose the scientific JSON.

## Preparation replay path projection

`tools/export-preparation-replay.py` preserves the exact compressed event stream
by default. For a public candidate, pass `--redact-local-paths` to replace
standalone absolute Windows drive and UNC path values with their final basename.
Nested payloads are included. Worksheet names, relative package parts, timestamps,
sequence numbers and numeric measurements remain unchanged. The source recording
is never rewritten. The exported manifest records separate source and projected
event checksums and identifies the projection policy.

This option leaves embedded paths inside diagnostic prose untouched. It also
retains corpus filenames and worksheet labels. Publication therefore still
requires review of the decompressed events and metadata. The manifest continues
to say `review_required`. Full preparation history still loads into browser
memory, so static playback alone does not establish bounded long-run memory.
