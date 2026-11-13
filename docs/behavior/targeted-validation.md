# Targeted visual validation behavior

## Full-grid requests before native partitioning

A request covering A1:XFD1048576 stays one rectangle before adaptive native
partitioning. The selector preserves its full cell union and the logical count
of 8,388,608 grid tiles, while avoiding that many temporary set entries before
coalescing. Clipping still happens first, so a full-grid request against a finite
content envelope retains the ordinary finite grid. Later overlapping requests
on the same worksheet do not duplicate the union. Existing unbounded-plan guards
and native image-size limits retain their behavior. This changes intermediate
allocation, with no claim of reduced final capture work.

## Formula explanations in the comparison viewer

Live and exported viewers show formula dependency explanations only when retained
pixel measurements for the selected capture report `changed_pixels > 0`.
An equal image, a geometry-only difference, or unavailable pixel measurements
does not open the formula inspector or request its live diagnostic endpoint.
Formula dependencies never independently select an entry for the differences
view. Retained diagnostic evidence remains available in the report artifacts.
One changed pixel is sufficient to offer an explanation. The explanation is a
possible dependency path and does not establish the cause of every changed pixel.

The fast corpus strategy is `paired-inplace-rebuild-v1`, with capture policy
`targeted-content-grid-v17`. It compares rebuilt Original (OR) with rebuilt Default
(SDR). Each workbook reuses its existing Excel process. Native Check Performance
is optional; when requested its rebuilt state (CPR) is compared with OR.

## States and order

1. Record exact input identities and inspect raw Original/Default XML. Identical
   inputs may omit the independent Default process with their identity proof.
2. Open Original and Default on owned private desktops with manual calculation
   and forced opening/save recalculation disabled. Ordinary-save their working
   copies and retain raw-to-saved XML controls.
3. When requested, optimize an independent saved Original copy with Check
   Performance. Retain its pre/post-optimization and ordinary-save XML controls.
4. Transfer O to OR, SD to SDR and optional CP to CPR. Full-rebuild and save each
   in the same resident process; retain the saved pre-state as an immutable file.
5. Discover candidate regions from the rebuilt comparison partners, their
   dependencies and effective row heights. Retain raw/save/rebuild changes for
   attribution and the union of relevant input bounds for clipping coverage.
6. Capture selected regions and charts selected by the configured chart mode in
   the rebuilt states. Compare OR/SDR
   and optional OR/CPR. Close every owned instance with confirmed process exit.

The minimum differing-input run uses two resident Excel processes. Check
Performance adds one. Each source/target PID must match. Pre-rebuild images are
omitted for throughput. XML controls expose transitions, while exclusive causal
attribution, volatile-rendering diagnosis and pre-rebuild visual evidence require
follow-up. Old reports retain their original execution strategy and coverage.
Current resume requires the current capture policy and execution strategy.

After O has transferred to OR, legacy save-change coordinates are not projected
onto nonexistent pre-rebuild images. The raw XML transition records and rebuilt
comparisons remain intact. This avoids expanding and matching potentially large
save-control coordinate sets for an unavailable legacy comparison. The focused
test exercises this branch without opening Excel. Whole-run savings require
separate measurement.

Original is explicitly rebuilt in this strategy. Both sides therefore receive
Excel's full rebuild, including clearing stale-calculation visual indicators.
A failure or timeout on either side prevents a completed comparison. Equal input
bytes do not bypass an independently requested Check Performance comparison.

## Visual acceptance policy

Owner clarification, 2026-11-04. The preservation target is the human-visible
presentation within the relevant data/visual area. Rare color/brightness pixel
variations that were imperceptible to human inspection have been observed,
especially on drawings/charts. Identified cases are accepted rendering variation
and excluded from Shrink's visual regression requirement. Flaky Excel rendering
is the suspected explanation; that attribution remains a hypothesis.

Retain the raw pixel/geometry observation and the reviewed acceptance reason.
A raw pixel difference requires attribution before it becomes a product-defect
finding. Within the retained comparison scope, every changed pixel remains a
reported difference. No global numeric color tolerance or changed-pixel allowance
is defined. Review even small differences affecting text, chart points, lines or
objects. Keep unreviewed differences unresolved and retain the underlying evidence.

Policy v10 compares captures with matching measured capture/content origins only
within their common top-left-aligned pixel rectangle. Right/bottom overhangs,
including colored fills and borders, are outside this comparison scope.
`capture_extent_ignored` records that scope. Raw geometries and both images are
retained even when the common pixels are equal. Any overlapping changed pixel
remains a difference. Missing measurements, shifted origins and chart captures
retain their conservative verdicts. Existing v9 reports retain their raw verdicts
until an explicit retrospective classification is performed.

The stronger historical white-margin proof remains separately recorded by
`blank_margin_ignored` and requires all nonblank pixels to match.

If both complete worksheet images contain only opaque white or fully transparent
pixels, differing origins or extents have no visible feature to displace. Such
pairs also receive `blank_margin_ignored=true` after both images are decoded and
validated. This exception does not apply to a uniform colored fill, a border,
text, missing images or chart captures. Visible pairs with shifted origins retain
their geometry difference. Historical raw findings remain retained for review.

The required data/visual boundary includes values and formulas, plus empty cells
with visible effective fill or borders, including inherited or conditional styles.
White fill can be visible by suppressing gridlines. Use the union across relevant
original/output states so removed values or visible formatting remain covered.
Charts/drawings retain independent visual coverage.

Below the last relevant row and to the right of the last relevant column,
otherwise empty trailing rows/columns may change height/width. Such exterior
geometry is allowed. A safety row/column around a capture is inspection context,
not an extension of the preservation requirement. Changes confined there must not
become product regression verdicts. Preserve actual overflow or objects extending
into that context. Row/column changes above or left of relevant content can move
it and remain significant.

The existing content-envelope implementation described in V6 does not yet fully
implement this boundary. It excludes pure fill/border cells and includes a margin.
See [R7](review-findings.md#r7-owner-clarifications-and-remaining-visual-boundary-gap)
for inspected code and the newer branch's partial blank-edge correction.

## Evidence and limitations

The required pairs are OR/SDR and optional OR/CPR, with explicit region, chart,
geometry and same-process rebuild evidence. Selection does not certify the whole
workbook. Raw and saved XML controls remain available for follow-up.

Historical `default-inplace-rebuild-v1` compared O/SD and O/SDR without an Original
rebuild. Its phase-specific evidence and limitations remain attached to those
reports. Those reports cannot satisfy this paired-rebuild strategy.

## Capture inactivity and prepared-workbook priority

In the targeted Control Room workflow, the job-timeout setting is a **capture
inactivity interval**, not a total workbook wall-clock limit. Every successfully
persisted, validated nonempty cell/chart image advances the monotonic
`capture_success_sequence`. Validated geometry results and completed capture jobs,
including verified zero-area results, also advance `capture_progress_sequence`.
Both the private-desktop launcher and independent parent watchdog reset inactivity
when either monotonic receipt advances. Heartbeats, phase changes, requests without
validated responses, repeated receipts and counter resets do not extend the interval.
This allows adaptive geometry planning to finish before its first image without
mistaking completed range measurements for a deadlock. Individual command deadlines
remain independent bounds. The parent allows launcher cleanup grace.

Before any verified work, or during a later phase without these receipts (including
rebuild or comparison), the same inactivity interval applies. The recovery configuration uses
120 seconds. This may exclude legitimate capture-free work taking longer than
that; it is a timeout, never an equality or Shrink-defect verdict. The guard
publishes failure evidence and releases the owned Excel job so other groups
can continue. Individual command deadlines remain independent upper bounds.

After a launcher timeout, process liveness is checked against the recorded PID
and creation time. A reused PID means the recorded process has exited; missing
creation-time evidence or an inaccessible process remains unknown. A timeout
receipt with live or unknown processes is `cleanup_unconfirmed`, not confirmed
cleanup. The dashboard refreshes frozen observations for both that status and
historical `failed` timeout receipts, without rewriting their durable reports or
original failure timestamps. An observed process exit is not a fabricated
workbook-success or capture-progress event.


An owned native repair dialog is recognized by its English/German content
prompt. It produces `opening-dialog.json` and a clear startup failure without
accepting a repair or changing the source input. Unknown dialogs are not
clicked automatically.

Disposable capture copies disable an explicitly enabled
`workbookPr.checkCompatibility` flag during their existing view preparation.
This is the automatic check for earlier Excel versions, not a repair or a
file-format conversion. Missing/false settings are left alone; formulas, values,
date system and object-visibility settings are preserved. Source inputs and
prepared Shrink variants keep their original setting. Other blocker detection
remains enabled; no repair/data-loss prompt is automatically accepted.
The generation-recipe fingerprint includes `CaptureWorkbook.cs`, so saved-control
and Check Performance artifacts prepared with different setup rules are not
silently reused under the new recipe.

Capture preparation also sets an explicitly enabled
`fileSharing.readOnlyRecommended` flag to `0` in the disposable copy. This lets
the resident save and rebuild without the author's optional read-only opening
recommendation. Tests check true/false/absent flags and verify reservation
passwords and sharing attribution. This staging operation applies to both
Original and Default observations.
See Microsoft's [CheckCompatibility property](https://learn.microsoft.com/en-us/office/vba/api/excel.workbook.checkcompatibility)
and [Open XML attribute mapping](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.spreadsheet.workbookproperties.checkcompatibility?view=openxml-3.0.1).

`tools/order-prepared-by-reduction.ps1` creates an explicit `--workbook-list`
and a CSV from ZIP-directory sizes. The score is `(Original XLSX - Default XLSX)
/ Original XLSX`, descending; ties use saved bytes, then corpus identity. It
reuses prepared outputs, does not shrink again and preserves original size-part
membership. The corpus launcher accepts the resulting path as `workbook_list`.
Regenerate the list when prepared outputs change.
## Commands and reuse

`regression targeted-compare --original O.xlsx --default SD.xlsx --output result`
uses the default no-CP strategy. Add `--check-performance` to enable CP. The old
`--skip-check-performance` remains accepted; the two flags conflict.

For a corpus, use `regression study --targeted-comparison --resident-capture`
and the usual corpus/output arguments. CP requires `--targeted-check-performance`.
The PowerShell launcher similarly accepts `-CheckPerformance`. The corpus launcher config uses `targeted_check_performance: true` for explicit opt-in.

Corpus result receipts include the execution strategy. Resume requires a compatible
capture policy and that strategy. A completed comparison including CP also satisfies
a Default-only request; the reverse requires new CP evidence. Historical six-state
results retain their own strategy and are not relabelled as this strategy.
Preparation ZIP reuse is independent of the visual execution strategy.

The optional `--prepare-artifacts-only` command remains a separate generation
path. It can prepare saved/rebuilt controls without rendering, and does not
claim a completed visual comparison. Its Original/CP rebuild artifacts do not
make those states part of the default visual strategy.

### Persistent Check Performance artifacts

`check-performance-artifacts-v1` caches generation artifacts, not visual verdicts.
Corpus workers use `.tmp/regression-cache/check-performance-v1` in the repository,
outside disposable worker caches and individual run directories. Override it with
`EXCEL_SHRINK_CHECK_PERFORMANCE_CACHE_DIR`. Standalone targeted comparisons use
the same subdirectory of the ordinary regression-cache root unless overridden.

The key binds exact raw Original SHA-256, the current saved Original's package
fingerprint, Excel executable SHA-256/version, machine/user, cultures, OS version,
controlled calculation/window mode, and a generation-recipe fingerprint. The
recipe hashes the native host scripts/helpers and Office.js sources, not the
shrinker executable or Default output. Changes to Rust generation semantics must
bump the generation policy. A shrinker-only update can therefore reuse CP.

The saved-package fingerprint streams actual uncompressed member contents and
retains their names. ZIP compression/order/timestamps do not count. All worksheet
XML, formula caches, styles, strings, charts, drawings and unknown parts count.
Only `docProps/core.xml`, `docProps/app.xml`, and narrowly recognized static
workbook absolute-path/revision tags are normalized. Unknown metadata is retained.
Changed saved Original contents, including volatile or externally updated values,
cause a cache miss rather than reusing an incompatible generation.

An entry retains the saved Original generation control, CP before optimization,
CP after optimization/before rebuild, and, when generated, the before/after full
rebuild copies. Rebuild reuse additionally requires the current CP parent's
package fingerprint to match the recorded rebuild parent. Otherwise rebuild CP
normally. A valid pre-rebuild entry does not imply a rebuild artifact exists.
Historical rebuild reuse also requires recognized deterministic dependencies.
Ordinary references/arithmetic and an explicit set of pure built-ins are supported.
Volatile calls (`NOW`, `TODAY`, `RAND`, etc.), external/structured references,
names, unknown functions/features, iterative calculation and unsupported package
parts retain a fresh rebuild. Optimized pre-rebuild CP reuse is independent of
this restriction. The skipped-rebuild guard remains a separate decision.

Native confirmation must be positive. Retain file sizes/SHA-256, creation time,
producer executable SHA-256, environment, and compact existing-launcher
measurements for CP and any cached rebuild. Preserve readiness/startup method,
startup time, memory samples and observed peaks; null means unavailable. Peaks
are observed through the stated sample, not promised full-lifetime maxima.
Later samples before closing update the generation's observations. No extra
Excel open is introduced to measure them.

Files are immutable cache-owned blobs; Excel opens verified copies in the attempt
directory. Publish only after copies are flushed and validated, with one atomic
manifest replacement. Concurrent writers can select different complete generations
but cannot interleave their files. Partial manifests, missing artifacts,
unsupported identities, checksum failures and unsafe object paths do not become
hits. Report cache failures explicitly and perform fresh native generation when
lookup is unusable. A failure during restore fails that attempt rather than
claiming valid evidence. Unreferenced blobs from interrupted publication confer
no authority; cache cleanup must preserve blobs referenced by live manifests.

The cache can be published after successful optimization/rebuild even if later
capture fails. It does not mark the workbook comparison complete. On a hit,
restore native confirmation and generation controls, open/save owned copies,
and discover candidates again. Record current-versus-generation and cached-copy
opening/save controls. Compare all required observed pairs, charts and geometry
under the current strategy. Current reopen differences remain capture candidates.

Reports and Observatory distinguish `generated`, `hit` and unavailable cache
states. `check_performance_cache.historical` preserves original measurements and
their provenance; `current_open_measurements` contains new cache-copy opening
observations. Historical values are never silently presented as fresh measurements.
Cached rebuilds use observed method `cached-rebuild`, with the recalculation step
explicitly skipped, not falsely marked as newly executed. A consumer requires the
cache policy, key, artifact checksums and matching positive native confirmation.

Artifact-only preparation may publish these controls before capture selection.
Its `artifacts_prepared` result leaves visual validation pending. Ordinary-save
and OR/SDR controls use the `excel-control-artifacts-v1` cache policy, with raw
input checksum, saved-parent package fingerprint and native environment binding.
Restoration verifies content checksums. Rebuild dependency restrictions also
apply to these controls. Reopening a restored control still requires current
opening/saving audits in a visual comparison.

The optional Check Performance Save As controls retain the saved baseline,
Optimize All plus Save As output, and the same-session full rebuild plus Save
output. These supplement the independently reopened CPR control. Preparation
records operation timings and process memory samples separately from visual
evidence. See [Prepared Excel controls](../visual-validation/prepared-excel-artifacts.md).

## V5. XML snapshots, contexts and transitions

Build workbook/sheet relationships and names, then stream worksheet XML into
disk-backed fixed-size cell fingerprints. Validate supported grid coordinates.
Retain layout attributes, column/default metadata and conditional formatting
catalogues separately. The cell stream is not a full decoded value object model.

Fingerprints observe serialized cell content. They are not Excel semantic value
evaluation: formatting/encoding changes can conservatively create candidates.
Both before and after coordinates are included, so a deleted real value remains
discoverable even if its new cell no longer exists.

Shared value/style context includes `styles.xml` and `sharedStrings.xml`. Changes
to shared context prevent assuming the same cell XML means the same input.
Conditional-format context additionally includes relevant workbook/theme/content
dependencies. The shrinker ordinarily leaves these tables unchanged, but Excel
saving or native optimization can change them.

Audit transitions separately:

- raw Original -> saved O;
- raw Original -> raw Default;
- raw Default -> saved SD;
- saved O -> CP-before;
- CP-before -> optimized CP;
- each parent -> its rebuilt copy's ordinary-save baseline;
- each rebuild baseline -> its explicitly rebuilt/saved result.

Each changed location stores before/after fingerprints or absence, sheet,
location, context identities and an overlap flag. A change also observed in the
Original opening/saving control is labeled as overlapping that transition.
The control itself records overlap while inserting its change keys. Subsequent
transitions look up each change against those keys.
Exact fingerprint/location/context matching supports **overlap**, not exclusive
causal attribution. It does not prove a difference is harmless or solely volatile.

The immutable snapshot cache is scoped to one comparison. It keys archive content
by SHA-256, verifies that the file did not change while parsing and never treats
a saved/rebuilt path as immutable just because its filename is unchanged.

## V6. Candidate discovery and the content envelope

Process cards retain phase wall times and aggregate host request latency by lane,
operation and sheet. The browser separately measures capture geometry, image
render synchronization and binary transfer, including PNG byte preparation.
Parallel request and phase durations may overlap and must not be added into an
exclusive total. Aggregation retains one entry per operation/sheet rather than
every request. Old results without these observations display unavailable data.

Opening and start-RAM comparisons use the existing resident's
`launch-to-addin-ready-v1` observation. They never open a separate benchmark
instance. Start RAM is the working set sampled at readiness, not a lifetime peak.
In-place rebuild cards retain the source process's single opening observation.
Relative bar colors describe that measurement against its partner and do not
change validation verdicts.

Changed cell locations, changed row metadata, column/default changes, conditional
dependencies and measured row-height changes feed candidate selection. Chart
captures are independent of the cell-envelope policy.

The implemented envelope is the bounding rectangle of content-bearing cells and
potentially visible fill/border/conditional-formatting extents, unioned across raw,
saved and rebuilt states. A value deleted by Shrink or Check
Performance therefore remains in the union. Add one row and one column of margin
at each available edge, bounded by Excel's grid.

A full-width, uniformly applied solid column fill without borders is an
unbounded background. It does not extend the envelope to the worksheet limits.
For this case the envelope retains every serialized cell, including explicit
blank/no-fill overrides, the content and merge extent, and an A1 background sample.
Row styles with the same solid fill and no visible borders preserve this proof,
including font and alignment differences on those rows. Explicit cells still
remain in the envelope. Other row-style overrides, unknown/overlapping column definitions, patterned fills,
unresolved conditional formatting, objects and unsupported worksheet features disable this
proof and retain the conservative extent. Changed column formats and effective
row heights inside the retained envelope still produce capture candidates.

An additional inherited-background rule applies when worksheet views have
supported gridline settings, inherited column formats and the default style
have no visible borders, and each visible inherited fill is a supported solid
fill. It requires resolved column definitions, supported worksheet markup and
no conditional-format effect on unserialized blank tails. The envelope retains every serialized cell,
content/merge/bounded-drawing extent, row transition and finite column interval
edge. It includes a following row and a column in the final interval as background
samples. A column interval ending at XFD has no additional finite right edge.
Beyond these transitions the empty background repeats. Different solid color
references are allowed because their pixels are still compared within the
retained extent, without assuming that the colors are equal.

Policy v17 additionally admits finite row borders. The envelope retains every
column through XFD when any inherited row style has a visible border, through
the last finite row transition and its following sample row. A border on one
row therefore does not extend a flat column background to all 1,048,576 rows.
This uses the existing style and row sets without an additional XML pass or
native query. Column/default borders keep their full-height fallback.

Coverage records expose `background_tail_sampling=true` when any included state
uses this rule. Pixels outside that extent were not captured. This records
representative background coverage and must not be presented as exhaustive
whole-grid pixel coverage. Gridline visibility is sheet-wide and adds no finite
transition after the last recorded row or column layout transition. Visible,
hidden and default gridline settings are supported. Missing views, unknown
gridline settings, unresolved CF, inherited column/default borders, patterned
fills, unknown styles or unsupported markup retain the previous fallback.

Drawing envelope guards inspect XML tags and attributes through the byte reader.
An explicit line width, rotation, effect list, effect graph or alternate-content
branch retains the unmodeled-object fallback independently of namespace prefix,
attribute order, quote style or whitespace around attribute assignments. Matching
words inside an object's name do not constitute such properties. A geometric
line with zero height can still have a visible stroke. A future bounded-line rule
must account for that stroke before enabling finite background-tail coverage.

Independent reference-object verification additionally supports a closed thin
horizontal-line template. It requires namespace-checked XML, a one-to-one native
name/frame match, zero rotation and containment of the frame plus half its
stroke and two points of rasterization context. Unknown line properties retain
failure. This opt-in reference qualification does not itself enable bounded
background tails in the production selector.

A standard CF catalogue consisting entirely of `cellIs equal` rules with
nonempty literal text operands cannot format unserialized blank cells. Such a
catalogue does not extend the content envelope to its whole application area.
Every serialized cell and formula remains covered by ordinary selection. The
proof requires supported namespaces and rule content, resolved column metadata
and supported worksheet features. Coverage records expose
`cf_blank_tail_excluded=true` when at least one included state used this proof.
Another state's fallback can still extend the union. Numeric operands, empty text, other operators,
dynamic expressions, extensions and unknown objects retain the extent fallback.
This also permits the existing inherited-background proofs when CF is inactive
on blank tails. It does not assert equality between the rule outcomes on actual
cell contents.

Intersect candidate neighborhoods with that envelope and put them on the shared
internal grid of **128 rows by 16 columns**. Deduplicate grid regions and clip
boundary tiles to the envelope. This is only a candidate index. Under capture
partition `visible-geometry-v2`, merge adjacent tiles horizontally, then vertically
where their column extents match, preserving their exact union and its holes.
Measure each merged rectangle through the existing Office.js workers in every
live state before requesting an image. Cell neighborhoods still use the existing
padding helper; overflow can extend farther than that fixed neighborhood.

A measured zero-width or zero-height rectangle retains geometry and an explicit
`zero-area-range` observation, with no PNG and no pixel comparison. If only one
partner is visible, retain its image and report the rendering/geometry transition.
When both partners have verified zero area, differences between their remaining
geometry coordinates do not create a visual finding. Version 16 records
`empty_geometry_ignored=true` when such measurements differ. Both measured
geometries remain in the evidence and `pixels_compared` remains false. This
rule requires validated image absence on both sides. It does not apply to a
missing response or a visibility transition.

The Data.gov workbook `Decentralized Life Cycle Cost Assessment_SF Reuse_69c5be921a2c.xlsx`,
worksheet `LCCA`, retained nine width-zero tail regions beginning at row 513.
Their measured heights changed from 2000.25 to 1827 points. Both sides had no
image. The focused evidence regression covers this geometry, zero-height and
mixed-axis zero areas, a visible partner, and an invalid missing image. The
retained version-15 observations remain historical evidence. A bounded version-16 native repeat completed 29 worksheet observations and
27 chart observations, with zero reported visual differences. Nine observations
retain `empty_geometry_ignored=true`. Both input hashes remained unchanged.
Capture selection and transport took 31.451 seconds and comparison took
1.385 seconds. The whole attempt took about 216 seconds including setup and XML
work. The first setup attempt stopped before Excel because its group directory
was absent. The corrected private-desktop repeat completed. The checksum receipt
is `docs/visual-validation/experiments/independent-reference/lcca-zero-area-geometry-20261110.json`.
A subsequent one-pair run through the ordinary `deltasieve run` entry point also
completed with zero failed or reused comparisons and no visual difference. Its
portable report retains all nine nonvisual geometry observations.
Indirect formula, conditional-formatting and rebuild discovery is unaffected.

Split only rectangles whose estimated visible image exceeds 30,000 pixels on
an edge or 32 million pixels total. Estimate conservatively at two pixels per
point plus rounding margin; this is a planning assumption, not an API promise.
Actual export dimensions are checked too: an unsupported scale fails instead
of certifying equality. Measured size excess determines a proportional cell-coordinate subdivision.
Each expansion creates at most 128 children, each independently measured in every
live state. This bounds temporary planning work, not final coverage. Uneven
geometry can trigger further subdivision. Zero-area leaves
remain explicit and generate no image. A single indivisible oversized cell fails
explicitly. Every state uses the same cell partition. Later candidates or rebuild
geometry can repartition; retained earlier states backfill all new leaves before
final comparison. Geometry is cached only within one immutable lane/range.

The envelope is a rectangle, not the exact set of nonempty cells: large internal
empty areas can remain within it. Visible fill/border cells, inherited row/column
formats and conditional-formatting application areas extend the envelope even
without values. Unknown style indices conservatively extend it. Contiguous center-across-selection
spans seeded by a value/formula extend it through their formatted blank cells. Font-only empty
cells do not. Changes outside this expanded envelope are counted as excluded,
never pixel-confirmed equal. Worksheet styles are resolved once per snapshot,
and the existing streaming worksheet pass accumulates the additional bounds.

`content_coverage` records requested, exterior-skipped, clipped and selected
region counts, with the envelope. `selected_grid_tiles` records the internal
index size; `selected_capture_regions` records the final adaptive partition.
Per-lane `skipped_zero_area_regions` distinguishes non-rendering observations
from rendered images. Exterior empty-cell changes can be counted
before allocating per-cell candidate objects. The later grid conversion does
not make earlier in-memory change accumulation free; see review finding R4.

A changed column does not automatically justify a visual “unchanged” claim:
column/default/context changes can require broad effective-height checks. All
selected images remain subject to the content-envelope policy. Changing that
policy requires a new capture-policy identity and review of result reuse.

## V7. Conditional formatting: dependency selection, not rule evaluation

Removing a cell with no value/formula/inline-string payload and no nonnumeric
type does not change its blank CF input. Its visual/style changes remain capture
candidates. Explicit nonnumeric types and payload-bearing cells remain potential
input changes. This distinction avoids turning blank-cell cleanup into a
whole-area dependency change for duplicate rules, scales or data bars.

`x14ac:dyDescent` is recorded as row-local layout metadata. A changed or removed
row still selects its affected CF intersections and height checks, without
invalidating the unchanged rule's entire application area. Other unfamiliar row
metadata retains the global conservative fallback.

The selector does not ask whether a changed input happens to leave a rule true
or false. It asks which inputs can influence which output areas. If relevant
inputs changed or are uncertain, capture the dependent target area.

First compare rule blocks, layout and shared visual context. Unrecognized
attributes/elements, changed rule/context, unsupported namespaces, unresolved
areas or pivot dependencies retain conservative fallback captures. Fallback
means the affected rule region within the comparison extent, followed by content
clipping; it is not necessarily the whole workbook or even the whole worksheet.

| Recognized class | Dependency footprint / exclusion condition |
| --- | --- |
| `cellIs` with supported literal operands | Target cell itself; unchanged input/context can exclude its contribution |
| Duplicate values, supported color scales and top/bottom/rank rules | Whole application area's inputs; a relevant change/uncertain formula retains that dependent area |
| Supported standard and x14-linked data bars | Known area/threshold dependencies; unsupported extension content falls back |
| Supported expression formulas | Parsed explicit references; map changed sources back to dependent target coordinates |
| Mixed supported blocks | Union dependencies of all members; one unsupported member invalidates that combined proof |
| Literal error/input-independent rules | Only specifically recognized unchanged cases, with context guards |
| Fixed dummy `INDIRECT` template | Exclude only the tested pattern when target absence is established in both workbooks |
| Pivot rules / external or unresolved references | Conservative fallback |

The expression parser supports relative/absolute A1 references, ranges and simple
sheet-qualified references, constants, known operators and a whitelist of functions
with explicit argument dependencies. Examples include `LEN(TRIM(A1))=0`, `ISBLANK`,
`IF`, logical/text tests, arithmetic and supported aggregate functions. It is not
a general formula interpreter. Unknown names, dynamic addressing, unsupported
external syntax or nesting beyond its bound do not establish absence of dependency.

Relative axes translate per target coordinate; `$` axes remain fixed. Changing
one source may affect a rectangle of targets. A formula-bearing input remains
uncertain even when its stored XML is identical; its dependent target cannot be
excluded on a stale cached value alone. Raw before/after rule catalogues are both
considered so removed rules and references are not lost.

The CF inventory preserves original node evidence for later examination. Its
corpus cost classifications are estimates of fallback scope, not elapsed capture
measurements or proof that a rule was visually changed by a particular tool.

## V8. Row heights and recalculation

Stored XML `ht` is not universally identical to Excel's effective row height.
Select relevant spans from cell/row changes; unchanged explicitly fixed rows
can be excluded from automatic-height scanning. Changes to columns, defaults or
shared style context check rows from the sheet start through the union of
content-bearing envelopes, minus identical fixed rows. The trailing context row
used by captures does not create a height dependency below actual content.
Empty rows above content are included because they affect capture positions.
The tail outside content and potentially visible formatting is excluded, not certified equal;
charts retain independent full-chart observations.

Measure effective height runs through the same Office.js instances. Responses
must cover every requested span exactly, in order, without gaps/overlaps or
invalid heights. Budget exhaustion/incomplete coverage is an error, not equality.

Compare height runs and retain every difference interval. Capture the interval's
start/end and following row, across the content-bearing columns. This is boundary
evidence for a reported height interval, **not a screenshot of every row inside
the interval**. Exterior ranges can still be excluded by the content policy.

Explicit rebuild uses Excel's calculation API and saves the same SD instance.
The resulting XML changes select indirect formula-result candidates. Original
is not explicitly rebuilt in this screening strategy; no Original-rebuild drift
control is claimed. `NOW`, `RAND`, external links and other
environmental behavior prevent assuming every resulting difference is exclusively
caused by Shrink. Rebuild and original-control observations do not restore a lost
raw pre-opening display state.

The current targeted flow uses these selected indirect changes and controls;
it does not unconditionally revert to the old whole-workbook pixel pass whenever
a hidden or whitespace value was removed.

## V9. Captures, transport and comparison

Capture partitioning batches independent ranges from one sheet. The live
`geometry_batch_ranges` API control defaults to 64 and accepts 1..4096.
Each live state loads all four geometry properties for those ranges before one
Office.js `context.sync()`. Oversized parents produce children for later batches.
Every child is still measured in every state that lacks a cached observation.
Responses must contain every requested address in order and finite, nonnegative
geometry. Missing, reordered or invalid observations fail the attempt. Batching
does not change selected cell coverage, image limits or zero-area handling.

Office.js captures the requested region and measured geometry in its workbook
instance. The independent `capture_batch_ranges` API control defaults to four
and accepts 1..64. Both controls are reread before the next package and retained
across run restarts. Submit at most one outstanding package per distinct open
lane; collect every result in request order. Responses must match the active
session and command. A late-added candidate is captured in all retained states
before their instances close. New late candidates cannot be compared with missing
partners and cannot silently overwrite earlier image filenames.

Each image package stays on one sheet and shares a conservative 32-megapixel
decoded-pixel allowance. Large regions therefore use smaller packages, including
single-image packages. Requested coverage is never truncated to satisfy the
package size. One synchronization obtains all range/core geometries, and another
obtains all nonempty image results. Binary uploads require a distinct validated
image index within that command. A failed member fails the package rather than
certifying incomplete evidence. The UI shows the actual range count per package.

Example live control update through `POST /api/control` on the Observatory host:

```json
{"geometry_batch_ranges":128,"capture_batch_ranges":3}
```

The standalone validation server exposes `POST /api/capture/control` under its
ordinary same-origin and session-token middleware. Include the currently
observed comparison `run_id` and at least one of `geometry_batch_ranges`,
`capture_batch_ranges` or `capture_batch_megapixels`. For example, a request
can set four ranges and 128 MP aggregate package budget independently of the
geometry range cap. Unknown fields and invalid bounds are rejected. Stale
comparison IDs, inactive runs and terminal comparisons are rejected before
writing controls. Successful updates preserve omitted settings and other
control-file properties, write atomically to the active report's
`logs/validation/control.json`, and take effect at the next package boundary.
The response explicitly identifies the active-report scope. The settings also
apply to subsequent comparisons within that report. Per-image limits, capture
selection and scientific reuse identities are unchanged.

`GET /api/capture/control` exposes the current active comparison identity and
effective settings, resolving omitted keys through the same worker defaults.
The standalone progress view offers a collapsed **Live capture batches** form.
It loads the server settings when the observed comparison changes and allows
explicit reload. Late reads or writes from an earlier comparison cannot enable
stale fields for its successor. An accepted update is distinguished from worker
application at the next package boundary. Unavailable or invalid controls remain
visible as an error in the form.

Transport image bytes to the resident Rust host, not a large Base64 JSON response.
Office's capture API may initially return Base64 internally; this does not mean
the host upload is Base64. The authenticated upload route validates command/client
identity, actual image format/dimensions and its existing body budget. Oversize,
invalid or missing uploads fail the attempt; no success is synthesized.

Compare full decoded RGBA pixels and dimensions with SHA-256 fingerprints, plus
the separately captured geometry. There is no perceptual tolerance or automatic
“looks close enough.” Reuse validated immutable image fingerprints within the
workflow; different PNG encodings of the same pixels can compare equal. Identical
invalid bytes are not treated as an equal image.

No current client hash-only mode silently discards potentially needed images.
Late rebuild discovery is why unrebuilt workbooks/evidence stay available until
backfill ends. Preview generation and retention follow the full-resolution verdict.

## V10. Charts and other objects

Consider every inventoried embedded chart and standalone chart sheet independently
of cell candidates. `--chart-capture-mode deterministic` is the default. It skips
an embedded chart only when its chart XML and caches, static package dependencies,
referenced cells and styles, source layout and visibility, supported CF inputs,
and complete live chart geometry are unchanged. A cache alone is insufficient.
Source references are checked against complete worksheet cell streams, including
coordinates outside the normal worksheet capture envelope.

The first supported references are explicit same-workbook A1 cells and finite
rectangles, including quoted sheet names and absolute coordinates. Defined names,
external links, PivotCharts, user-shape dependencies, unknown extensions or package
features, incomplete geometry and ambiguous object names retain captures. The
recognized static extension payloads are chart unique IDs and `dispNaAsBlank`.
Other charts in a workbook may also retain captures when a shared package
dependency cannot be proved unchanged.

Every actual exclusion has `dependencies_unchanged=true`, explicit
`unchanged-chart-dependencies` rendering states and `pixels_compared=false`.
`chart_dependencies` retains per-pair decisions, reasons and reference counts.
The result contract requires a matching dependency receipt and identical measured
geometry. A state shared by multiple pairs skips only charts proved unchanged
for every pair. The Observatory reports dependency exclusions separately.

`--chart-capture-mode conservative` exports all charts and can be supplied to
both `regression targeted-compare` and `regression study`. The private-desktop
wrapper accepts `-ChartCaptureMode`. The corpus launcher configuration accepts
`settings.chart_capture_mode`. The setting is recorded in run provenance and
reports. Existing full-chart results remain reusable in deterministic mode.
An explicit conservative request rechecks records produced in deterministic mode.

Charts requiring images use Office.js for embedded charts.
Standalone chart sheets use a COM export fallback bound to the existing owned
Excel instance and private desktop, not another measurement-only Excel process.

Added/deleted charts produce presence differences. A chart with measured zero
width/height produces explicit non-rendering geometry rather than fabricated
pixels. A rendering-state change is a difference; both non-rendering does not
claim that pixels were compared. Missing exports without a verified zero-area
explanation are errors.

Chart identity includes worksheet, chart name and chart kind. Renaming can
therefore appear as removal/addition rather than only a pixel difference.

Arbitrary non-chart shapes, pictures, VML, text boxes and all possible drawing
layout effects are **not exhaustively modeled by the targeted selector**. Some
legacy rendering experiments support bounded object capture; that is not proof
of complete integration into this workflow. The report retains this limitation.

## V11. Result semantics and acceptance cases

The final report must contain all requested unique pairs and the same unique
region set in each, with explicit Boolean pixel/geometry verdicts and evidence
references. Missing arrays/flags/pairs are errors, not empty successful comparisons.
Chart findings explicitly include presence and rendering flags. Zero selected
regions is valid only as a disclosed scoped result, not whole-sheet certification.

Required tests include: a deleted real cell outside the optimized used range;
exterior formatting-only deletions; a late formula candidate found after rebuild;
a formula input in an otherwise unchanged CF region; absolute/relative/cross-sheet
CF dependencies; incomplete height coverage; added/deleted/zero-area charts;
missing partner captures; invalid images; equal pixels with different encodings;
and a successful-looking but structurally incomplete report.

## Source map

Paths below are relative to `excel-shrink-cli/src/regression/` unless noted.

| Rules | Implementation |
| --- | --- |
| States and order | `targeted_comparison/staged.rs`, `workbooks.rs`, `check_performance.rs` |
| Historical rebuild eligibility | `targeted_comparison/execution_plan.rs`, `static_workbook_metadata.rs`; consumer: `archive/study/prepared/targeted/execution_contract.rs` |
| Check Performance reuse | `targeted_comparison/performance_cache.rs`, `performance_reuse.rs`; native provenance: `office-capture/TargetedPerformanceCache.psm1` |
| V5 | `targeted_comparison/xml_changes.rs`, `cell_stream.rs`, `snapshot_cache.rs`, `change_evidence.rs` |
| V6 | `targeted_comparison/candidates.rs`, `content_bounds.rs`, `evidence.rs` |
| V7 | `targeted_comparison/conditional_formatting/`, `cf_inventory/` |
| V8 | `targeted_comparison/heights.rs`, `staged.rs`; Office.js `office-capture/web/targeted-diagnosis.js` |
| V9 | `targeted_comparison/host.rs`, `image_comparison.rs`; `office-capture/TargetedResident.psm1`; `src/capture_host/resident_diagnosis_image.rs` |
| V10 | `targeted_comparison/charts.rs`; `office-capture/TargetedChartSheets.psm1` |
| V11 | `archive/study/prepared/targeted.rs`, `prepared/targeted/contract.rs` |

Office-capture paths are relative to `excel-shrink-cli/`, not the regression folder.

## Default-only screening and resume

A Default-only run retains Original and Default, compares their selected regions,
then rebuilds the same Default instance and compares it against the retained
Original. The process cards retain the Default card while its label advances
from Before rebuild to After rebuild. Omitted states remain in the workflow table.

Completed results from the same execution strategy that additionally checked
Check Performance satisfy a subsequent Default-only request. Their evidence and
provenance remain intact. A Default-only result cannot satisfy a later request
that includes Check Performance. Missing policy or execution metadata still
prevents reuse.

### Embedded chart export fallback

When Office.js enumerates an embedded chart but its export fails with `ItemNotFound`, the launcher attempts PNG export through that resident's PID-validated Excel application. It does not open another Excel instance. The previous active worksheet and visibility are restored without saving the temporary rendering state. Other Office.js errors and failed native exports remain failures. Reports record `export_method: native-existing-process`; zero-area charts remain explicit non-rendering observations.

### Informational log-chart warning during save

An owned modal `NUIDialog` is inspected through its native accessibility tree only after the PID-validated dialog enumeration. The exact English message about negative/zero values on logarithmic charts, with one enabled OK action and no other message text, may be acknowledged. The warning text, process identity, dialog handle and action are retained in `acknowledged-chart-warning.json`. Unknown messages, repair prompts and multiple-choice decisions remain untouched. Native accessibility operations share the outer operation deadline; a blocked provider cannot keep the comparison alive indefinitely.

### Uniform row-height measurement

A numeric Office.js `RangeFormat.rowHeight` establishes uniformity; mixed heights return null. Excel may round that property differently from measured range geometry. Uniform visible spans therefore use measured `Range.height / rowCount`, retaining exact hidden-row handling and recursive measurement for mixed spans. No pixel-comparison tolerance is introduced. API contract reference [RangeFormat.rowHeight](https://learn.microsoft.com/en-us/javascript/api/excel/excel.rangeformat?view=office-js#excel-excel-rangeformat-rowheight-member).

### Preparation disk reserves

Preparation admission also requires at least 8 GiB free on the Windows system
volume, even when the study output and temporary files are on another drive.
The existing output-volume reserve still applies independently. A disk guard
wait retains completed results and lets admitted work finish. Its diagnostic
identifies the constrained volume; reclaim space before resuming the run.

### Exact image storage sharing

Binary targeted uploads retain their command-specific paths and exact encoded bytes. Within each resident, byte-identical immutable uploads share a content-addressed blob through filesystem hard links. Pools are bucketed by 512 dispatched commands to bound link counts. Existing command retries and blobs are checked against the uploaded bytes before reuse. Unsupported links fall back to ordinary copies. Moving a command image into report evidence preserves its bytes and link; removing a pool entry does not invalidate retained evidence. This storage sharing changes neither candidate selection nor pixel comparison, and requires no special reader when results are copied to another machine.

### Chart-sheet viewport normalization

Standalone chart exports enable `SizeWithWindow` while applying the controlled 1000-by-750-point viewport and restore its previous value afterward. Freezing that property before resizing could retain a chart's initial window-dependent size. Native chart-area geometry remains recorded, so unequal exports remain differences.

Completed corpus comparisons remove temporary upload-pool links after both reports and retained image paths are durable. Retained PNGs remain valid independent hard links. Cleanup is restricted to hash-named `.image` files inside owned resident upload pools, and its removed-file count is recorded. Tests verify retained evidence, unrelated files and idempotent cleanup.

### Embedded authentication dialogs

Before grid expansion, `capture-selection-inputs.json` records each requested
sheet's candidate count and effective content envelope, including native drawing
qualification already applied to that state. The atomic diagnostic contains one
entry per requested sheet, rather than one entry per tile. Its
`before_grid_expansion` stage describes inputs only. It supplies no final capture
count or visual verdict and is separate from the executable capture-region
index. Failure to write this optional diagnostic is logged and does not change
selection or comparison behavior.
Drawing metadata rejected before native line qualification is also retained in
`native_drawing_bounds` with stage `xml_line_qualification`, the state hash and
the parser's reason. Such an entry records a conservative rejection and contains
no native object observation.

Consecutive changed inherited row formats share one requested rectangle for
their exact contiguous run. An unchanged or absent row splits the run. The
existing one-cell padding, clipping and tile selection then apply to that run,
preserving the same tile union as separate row requests, including grid-boundary
neighbors. This reduces intermediate candidate objects without excluding any
changed row or changing the final geometric image partition.

The targeted launcher observes the atomic `capture-regions.jsonl` index before
geometry partitioning. A literal `A1:XFD1048576` region produces an explicit
`unbounded_capture_plan` failure with unverified coverage. Owned processes are
closed through the existing launcher cleanup, and the raw plan remains retained.
This safeguard does not establish equality or classify the workbook as invalid.
It prevents a known whole-grid expansion from monopolizing a corpus worker while
bounded inherited-background/CF coverage remains unresolved. The observer reads
at most 4,096 index entries and rereads only when the index timestamp changes.
Large bounded-column plans, including `A1:P1048576`, remain eligible for the
ordinary geometric partitioner. Explicit independent reference commands retain
their own supplied-area and image-budget contract.

The persistent PowerShell command host receives a normalized Windows script
path, including when capture assets were resolved through canonical filesystem
paths. Windows verbatim prefixes must not reach its `-File` argument because
Windows PowerShell 5 can otherwise lose `PSScriptRoot` before host initialization.

The targeted resident classifies an owned dialog titled `Name Conflict` or
`Namenskonflikt` as `name_conflict`. It follows the same early-failure evidence
and owned-process cleanup path as other known opening blockers. It does not
choose a replacement name or accept the prompt. The standalone conversion and
Check Performance preparation pool uses the same dialog classification rules.

During opening and outstanding Excel commands, the native host inspects visible dialogs belonging to the exact owned Excel PID. This includes modal `BasicEmbeddedBrowser` windows, which do not use Excel's classic dialog classes. Accessible labels from these browsers are read by a disposable helper with a four-second process deadline and a five-second repeat interval. Editable fields and password values are excluded; email addresses in labels are redacted.

An observed Microsoft sign-in request is recorded as `authentication_required`; `AADSTS50020` or an explicit missing-tenant-account message is recorded as `tenant_access_denied`. The session retains `blocking-dialog.json` with the phase, PID, process birth time and observed labels. The existing early-failure cleanup closes the owned processes and the workbook remains an unverified skip. An empty or still-loading embedded browser does not establish an authentication error. A nonblocking external-links security bar likewise does not establish denied access.

The label reader is launched explicitly on the same named private desktop and assigned to a bounded cleanup job. Ordinary PowerShell child startup is insufficient for this accessibility probe. The integration test exercises the complete browser-dispatch path from a private desktop, including repeated-probe throttling.

### Worksheet names

Workbook-plan worksheet names decode XML entities and then SpreadsheetML Xstring escapes in one left-to-right pass before Office.js lookup. For example `_x0009_` denotes a tab, while `_x005F_x0009_` denotes the literal text `_x0009_`. UTF-16 surrogate pairs are joined and invalid pairs fail explicitly. Relationship targets retain ordinary XML attribute decoding. Encoded names remain conservative for CF proofs that require simple literal names. See [Microsoft's Xstring clarification](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oe376/bd0aa042-434a-4ca7-b25f-4e1fd25a954d).

### Embedded chart identity

Each embedded chart inventory retains its zero-based position in the worksheet's chart collection, alongside its name. Captures use `getItemAt` and verify the expected name after synchronization. Repeated names therefore retain distinct observations. Native same-process export translates the index to the one-based ChartObjects collection and performs the same name check. The chart finding records `chart_index`; older records without an index retain their legacy name-based shape. A missing or reordered observation remains an explicit difference or error. See [Microsoft's ChartCollection API](https://learn.microsoft.com/en-us/javascript/api/excel/excel.chartcollection?view=excel-js-preview), which documents that name lookup returns the first duplicate.

### Pending calculation with external workbook links

The launcher counts standard external-link parts from the ZIP directory. For inputs with such parts, a rebuild that remains continuously responsive in Excel's `Pending` state for 15 seconds fails explicitly with `RebuildPendingExternalLinks`. Active `Calculating` time retains the ordinary command deadline. Observations separated by more than two seconds reset the Pending interval, because opening another workbook can block Office.js. No external-link evidence means the ordinary deadline remains in effect. This short diagnostic budget is based on 5,926 retained successful rebuild-and-save operations: median 0.187 s, 99th percentile 0.787 s, maximum 3.652 s. The sample covers command-position-2 operations and may contain repeated workbooks.

The failed workbook stays unverified. Presence of external-link parts does not by itself establish causality. Breaking links changes formulas into cached values, so a comparison after that transformation requires separate interpretation. The regular validation path preserves those formulas; link-breaking experiments operate on disposable copies.


### Historical cleanup observations in the worker list

A failed attempt can retain `cleanup_unconfirmed` after its own telemetry writer
has exited. The Observatory refreshes these historical process observations
using both PID and creation time. Only confirmed exit of every possibly started
lane moves the attempt into failed history. Unknown or live processes remain
unconfirmed; the original timeout/error and durable report are preserved.
The original failure timestamp orders this history; no process-exit timestamp
or success is invented. Retired run IDs explicitly remove old browser cards
when their corrected failure lies outside the bounded recent history. Late
snapshots of a retired attempt cannot reactivate its card. This observation
does not control or reserve scheduler slots.

### Inspecting retained pixel differences

The result list lazily measures retained PNG pairs, with one image-inspection
request active at a time and an on-disk cache keyed by the immutable report and
selected region. These diagnostics do not run Excel, select captures, change a
verdict, or classify rendering noise as a pass.

`changed px` counts unequal aligned RGBA pixels in the overlapping image area.
`max Δ` is the largest absolute channel difference (0–255); `ΣΔ` sums absolute
channel differences. Workbook totals sum comparison-region observations, not
globally unique worksheet pixels. Pixels outside the overlap are reported
separately as unpaired, including their non-white RGBA count. Missing image
pairs are explicitly unavailable rather than measured as identical.

The atelier overlays changed pixels in red and outlines affected blocks. It
shows nearest-neighbor enlarged pairs with a switchable red pulse. Amber bounds
identify unpaired non-white content, which can result from a cropped edge rather
than a workbook change. Up to 64 highest-delta display blocks are retained for
navigation; all overlapping changed pixels remain in the mask. Clicking either
image permits manual inspection beyond these display blocks. Checkerboard in a
crop denotes absent image area. Reduced-motion settings disable the pulse.

`Copy Original file` extracts a fresh inspection copy from the immutable prepared
bundle and places that copy on the Windows file clipboard for Explorer paste.
It neither opens Excel nor exposes a live worker workbook for editing. Copies
use the host's temporary directory (configured on V: for this validation run).
The helper uses Windows PowerShell's installed clipboard support, without a
separate .NET SDK requirement. A failed clipboard operation is shown explicitly.

The atelier has separate previous/next controls for regions within the current
file and differences across all files. Cross-file navigation loads the paginated
differences index independently of the sidebar filter, rejects pages from a
different run, and stops at either boundary. Moving backward into another file
selects its last different region; moving forward selects its first. Enabling
checked regions does not insert identical regions into the overall-differences
navigation. No workbook is opened or recaptured by these controls.

### Formula dependency explanations

After differing cell regions have been compared and Excel has closed, the
optional diagnostic reads the actual saved states before their disposable files
are removed. It records changed saved values and one supported path to RAND,
RANDBETWEEN, RANDARRAY, NOW or TODAY. Direct/absolute A1 references, quoted sheet
names, hidden worksheets, ranges, shared formulas and literal A1 INDIRECT calls
are supported. Computed INDIRECT/OFFSET, external/structured references and
unsupported paths remain unresolved. The tracer does not evaluate Excel formulas.

The atelier renders separate cell cards and arrows below the images. Only the
balanced volatile call is highlighted, using browser UTF-16 offsets. Source
workbooks and live worksheets are never marked or edited. A dependency is not
exclusive causation: an unused IF branch can contain RAND, for example. Unknown
or mixed findings are not automatically moved below other findings or accepted
as rendering noise. The list annotation currently appears after a region's
formula explanation has been inspected; persistent classification/sorting is
separate follow-up work.

Older reports can show dependencies from the prepared Original instead. Their
source cached values are explicitly labeled and never presented as the values
rendered after a historical rebuild. The backend caches this read-only view.

Diagnostic budgets are independent of scientific coverage: at most 100,000
indexed cells/shared strings and 16 MiB of diagnostic text per workbook; 100,000
search operations per region; at most 64 nodes in a displayed path and 20
retained example paths. New reports inspect all changed values while the search
budget lasts, even after the example limit is reached. Retention is bounded to
32 diagnostic regions and 1 MiB per report. Exceeded or unsupported diagnostics
are explicit; no capture candidate or comparison is omitted because of these
budgets. They do not reinstate worksheet-size or capture-count limits.

The native Cluster2 control finds 722 changed saved values and supported volatile
paths for all 722. The source/default input payloads were equal before Excel
recalculation. This evidence is retained separately; raw pixel verdicts remain.

## Cell-format identity during XML selection

Excel may reassign cellXfs and cellStyleXfs indices while saving or rebuilding a
workbook. Selection resolves explicit cell, row and column format indices to the
complete referenced cell XF and its base XF. All formatting properties remain in
the fingerprint. Cells without an explicit style also include the implicit default.
Index-table counts, order and unused named-template labels are not applied visual
properties. Unrelated named templates therefore cannot change every cell's identity.

Cell and base formats resolve font, fill and border indices to their complete
definitions, and custom number-format IDs to their format properties. An omitted
component index still depends on component zero. Unused component definitions do
not change applied formats. Excel named-style revision GUIDs are editing metadata;
they are recognized only with the expected revision namespace binding.
Differential formats, colors, themes and other shared context remain dependencies.
Unknown XF/component properties or extension links retain the complete raw-style
fallback. Empty built-in slicer/timeline default declarations remain in the shared
context without preventing index resolution. Invalid referenced format indices
are explicit errors, not evidence of equality. Different serialization of a
component can still conservatively produce a candidate.

An empty custom number-format definition may use either a self-closing element
or an explicit closing tag with only whitespace in between. Both spellings have
the same identity. The format code and other attributes remain dependencies,
including when a workbook explicitly defines a built-in-range number-format ID.
Unexpected body content does not qualify for this equivalence.

Constant cellIs rules and recognized value-reference formulas have a narrower
rendering context: their comparison does not depend on unused cell-format templates.
Changed applied formats retain their own cell/row/column candidates. The complete CF rule,
differential formatting, shared strings, theme/workbook context and implicit default
must still agree; changed or uncertain cell inputs remain capture candidates. Other
rule families retain the complete applied-format safeguard. Real column-layout or
row-layout changes keep their existing conservative handling.

The CF workbook-property context excludes only `checkCompatibility`, which
controls an automatic compatibility-check dialog rather than rendering. Other
properties, including `date1904` and `showObjects`, remain dependencies.

Only internal comparison fingerprints are normalized. Original, Shrink and retained
Excel-saved files are not rewritten by this analysis. Raw audit transitions remain
available. The capture plan still includes the existing transition union; restricting
that union to the final rebuilt pair is a separate policy decision.

The retained `paleosol_hyland_2013a_b4f9a9e0b89c.xlsx` case demonstrated this
failure mode. Its seven x14 expression rules apply down to row 1,048,576 and refer
to fixed cells on the input sheet. The old rebuilt-pair analysis selected 73,728
CF grid candidates because its global style context changed. Resolving format
identities reduced that pair to 35 cell candidates and excluded all seven rules
with unchanged referenced inputs. With the existing transition union and adaptive
geometry still enabled, the native replay completed in 71.679 seconds: nine image
regions per rebuilt state, zero pixel/geometry/rendering differences, both owned
Excel processes confirmed closed. Selection/transport took 9.467 seconds and image
comparison 1.688 seconds. The previous attempt timed out after 900 seconds during
geometry planning. These are observations of one case, not corpus-wide timings.

For compact offline inspection of another retained pair, set `XML_DIAG_LEFT` and
`XML_DIAG_RIGHT` to the XLSX paths and run
`cargo test -p excel-shrink-cli inspect_retained_state_selection -- --ignored --nocapture`.
This reports candidate counts and bounded CF reasons without opening Excel or
changing a corpus result. XML candidate counts precede adaptive image partitioning.

The `National and Sub-national US Climate Assessment Social Science Incorporation.
_49db76db53b7.xlsx` replay exposed a second case. Excel removed the unused Percent
base template after Shrink removed the single blank percent-formatted cell F360.
The old global context selected 8,403,894 XML candidates, including an almost
full-grid constant cellIs area. Resolving applied base formats and separating the
constant-rule context reduced the rebuilt-pair selection to 25 candidates; two
small duplicate-rule areas retained their complete-context fallback in that replay.
With transition audits and adaptive partitioning still enabled, the native replay
completed in 51.500 seconds: eight image regions per rebuilt state, zero
pixel/geometry/rendering differences, both Excel processes confirmed closed.
Selection/transport took 6.320 seconds and comparison 0.958 seconds. Its previous
attempt was still measuring geometry after more than 40 minutes with no image.
No arbitrary region-count or worksheet-size exclusion was introduced.

Whole-area input proofs now resolve applied cell formats before deciding whether
their inputs changed. Removing an unused font or XF preserves the proof when
the rule catalogue, shared format context, cell inputs and applied formats agree.
A changed nonempty cell format is an uncertain input and selects the dependent
area. Changed inherited row formats also select that area when affected rows
contain value-bearing or explicitly typed inputs inside the rule's range.
Changed formats in empty rows and changed row heights remain local layout
candidates. Formula inputs retain their conservative whole-area dependency.
This applies to the already recognized duplicate, scale, rank and data-bar rules.
Mixed and input-independent rule proofs retain their full format-context check.

### Conditional-format column scope

Conditional-format layout guards compare column properties only through the
rightmost application column, including preceding columns that can move the
area horizontally. Changes exclusively to later columns do not invalidate an
otherwise established input proof. Column styles use semantic format identities.
Unknown attributes, invalid ranges and overlapping column definitions retain
the conservative fallback. Other worksheet layout guards and effective row-height
checks remain in force.

An offline replay of retained rebuilt states from
`Project Summary_SciHub_ASB_d5759637e48f.xlsx` eliminated eight layout-context
fallbacks caused by changed columns BK:BS beyond the affected CF areas. The
combined cell/CF candidate list fell from 15,261 to 7,384 entries, before native
capture planning. Remaining formula-input candidates still require observation.
The earlier native result remains reusable because it checked a superset.

### Bounded display registry

The Observatory returns recent completed attempts from the dedicated
`control-room/targeted-comparisons` registry. Its maintenance task keeps the
latest 200 finished mirrors and checks older entries every five minutes.
Archiving requires a matching run-ID filename, a known terminal status and
confirmed closure for every recorded PID. Unfinished, unknown and unconfirmed
entries remain available for diagnosis.

Older eligible mirrors move unchanged into unique sweep directories under
`control-room/targeted-comparison-history`. Run evidence remains under its
original report directories. Registry maintenance runs independently of HTTP
queries and scientific scheduling. The additional history buffer preserves the
UI's 100 most recent completed attempts while publishers finish concurrently.


### Optional equal-image retention

Corpus launches accept `--retain-equal-images true|false`. The corresponding
launcher setting is `retain_equal_images`. Existing configurations default to
`true`; the Enron run uses `false` to bound retained evidence storage.

With retention disabled, capture selection, native resolution and comparison
remain unchanged. Successfully compared equal images are removed only after
both durable result reports have been published. Receipts retain SHA-256,
encoded length, image dimensions and the positive comparison verdict. Missing,
unperformed or differing comparisons never qualify. Any image shared with a
differing comparison remains full resolution. Equal neighboring tiles are not
retained under this storage policy. The Atelier explicitly labels deliberately
discarded images. Dependency-proven chart exclusions remain distinct from pixel
comparisons and do not acquire an image receipt.

The storage policy was replayed against three native Excel experiment reports
(equal conservative captures, changed chart inputs and dependency-excluded
charts). Result-contract validation before and after retention agreed in each
case. Portable publishing exported no equal images in the equal cases and
retained differing evidence. Deletion occurs after publication, so failure
before publication preserves the original image files.

### Capture package pixel allowance

`capture_batch_megapixels` is an independent live API control, from 32 to 256 MP
per Excel lane and synchronization package. Its default is 32. Range-count and
geometry-batch controls remain independent. Increasing the combined package
allowance never increases the 32 MP / 30,000-pixel individual image limits.
Both host planning and the Office.js command validate the selected package
budget. See the real-workbook experiment in
`docs/visual-validation/experiments/capture-package-pixels`.

### Inherited-layout candidate guards

Policy `targeted-content-grid-v9` explicitly selects inherited row-format and
column-definition changes in the compared states. Cell XML equality alone
cannot exclude these changes. Column definitions are resolved with linear
cursors over Excel's bounded column domain. Only changed columns through the
content edge are selected; preceding changed columns and unknown metadata keep
conservative content coverage. Changed defaults, global rendering context or
unrecognized layout also retain content coverage. Effective live row-height
checks remain independent.

A height difference above the first content row explicitly selects that first
row, because clipping the changed empty rows must not hide displacement of real
content. Replayed Lysimeter rebuilt states retain the earlier 1,061 selected
grid tiles and eleven coalesced ranges after these additional guards. Prior
policy versions remain readable but are not silently promoted to v9 validation.

### Rebuilt-pair capture selection

Save controls and input/rebuild transitions retain their complete compressed
XML-change audit for attribution. They no longer append cell candidates to the
visual plan. The plan is selected from the actual rebuilt comparison partners,
including cell values/formulas, resolved style properties, inherited layout,
conditional-format dependencies, measured effective heights and chart guards.
Original and Default still rebuild independently in their existing processes.
Check Performance, when requested, remains an independent rebuilt partner.

The raw and saved inputs remain available to content-bound discovery, so deleted
real content cannot disappear from the clipping envelope. Unknown inherited
layout keeps conservative content coverage. No region-count, file-size or
cell-count shortcut changes the equality verdict.


### Independent legacy conversion capacity

For XLS selections, `conversion_processes` controls a run-owned pool of persistent
Excel sessions independently of concurrent Shrink stages (`prepare_processes`)
and `shrink_threads`. Conversion capacity may exceed the logical-core count.
The UI offers up to 128 sessions and retains larger configured values. The API
accepts positive 32-bit counts. Missing settings default to one.

Each session starts a native Excel process on its own private desktop, binds COM
to that owned process and keeps a seed workbook open between conversions. Input
workbooks open read-only with link updates, macros, events and AutoRecover
disabled. Each input closes before its converted output is published. Conversion
opening metrics describe this warm-session opening and include the session ID,
Excel PID and number of converted workbooks. They are distinct from subsequent
visual-validation opening measurements.

XLSX conversion explicitly saves with `xlExclusive` access. The new conversion
copy drops legacy shared editing and its revision history, recorded by the optional
`shared_editing_removed` metric. The input remains read-only. Keeping legacy shared
mode had prevented 58 Enron inputs from saving because Excel could not apply their
revision history. Three retained examples saved with exclusive access. Complete
used-range value/formula checks matched after reopening for two examples. The
third preserved every formula and changed one cached value belonging to `TODAY()`
to the current date. This is an observed conversion-time calculation effect,
separate from Shrink and from the later rebuilt comparison.

The ordinary standalone converter also passes two generated shared-BIFF8 controls.
Independent source/output reopening confirms shared editing is removed, the
selected values/formula/result remain equal, output revision XML is absent and
the source bytes remain unchanged. The reproducible fixture and bounded receipts
are linked in [the relocation acceptance](../visual-validation/experiments/runtime-relocation-20261111.md).

Idle sessions immediately accept another queued workbook. Increasing capacity
starts additional sessions asynchronously. Decreasing it retires excess sessions
after their current workbook. A failed or stalled session is replaced after its
owned processes are stopped. A disconnected COM server receives one fresh-session
retry, recorded in the conversion metrics. Password, access and content failures
retain their specific failure outcome. PID creation times and retained process handles
protect cleanup from PID reuse. Windows jobs also bound process lifetime to the
coordinator. Failed cleanup remains an error, never a successful conversion.

New sessions require at least 512 MiB available memory, or the configured global
reserve when larger. The check also considers available commit. It is a current
availability check, not a prediction of future workbook memory consumption.

The preparation scheduler admits at most conversion capacity plus Shrink
capacity for XLS selections. Capacity waits are reported separately and credited
against the preparation deadline. Each conversion phase has its own inactivity
deadline. A frozen wait counter cannot extend that deadline. Parent heartbeat
expiry and explicit termination remain effective. Prepared bundles and completed
results retain their existing reuse rules. The pool drains before preparation
finishes and visual comparisons begin.
### Unreferenced format catalogue entries

Layout selection and effective-height selection use shared rendering dependencies
and the resolved default format. Used cell, row and column styles are compared
through their resolved properties. Removing an unused XF from Excel's saved style
catalogue therefore does not select the entire content envelope. Unknown style
structures retain the raw conservative context. Conditional-format and chart
proofs retain their existing, broader catalogue guards.

This matters for sheets with a fill inherited across every column. Their visible
formatting envelope can reach the sheet boundary even when only a few cells hold
values. Local changes still select local evidence. A change to the default format
or an unresolved rendering dependency still requires conservative coverage.
Previously completed comparisons remain usable because this refinement removes
unnecessary candidates without weakening their retained evidence.
### Filename-dependent formula results

`CELL("filename")` can display the temporary workbook path. Separate comparison
copies therefore produce different strings after rebuilding, even when their
formula XML is identical. Preserve the pixel difference and distinguish this
input-environment effect during investigation. It does not justify changing the
shrinker or declaring unrelated differences equal.

The two Enron `3.555790.FLAR4E54UTFJIDD155M3RVLRNOVFKM4VA` examples contain this
formula in `Tab 1!A13`. Their retained 512 by 239 captures differ only in the
filename text at pixel rows 212 through 218. The dependency explainer recognizes
literal `CELL("filename")` requests, including an optional reference argument,
and follows the existing supported references to those cells. It records
`environment_paths` separately from `volatile_paths` and provides UTF-16 call
spans for the shared live/static formula presentation. The list and Atelier
label filename/environment paths separately from random/time paths. An unused
branch can contain either kind, so a path does not prove exclusive causation.

Dynamic information-type expressions and other CELL modes remain unsupported.
Function-like text in string literals or quoted sheet names is not classified
as a call. Raw saved values, pixel evidence and comparison verdicts remain
unchanged. The retained source for Enron case `113d464e38aa934a9c7d` was checked
through the actual diagnostic reader and identifies `Tab 1!A13` as an environment
path, with zero random/time paths. This follow-up is source evidence and does not
replace captured-state values. Older retained diagnostics remain unchanged.
Explicit live inspection supplements an older diagnosis that lacks environment
classification with `source_supplement`, containing a separately labelled source
check. Saved-state counts and values remain in the original diagnosis. Missing
or unsupported source evidence remains explicitly unavailable in the supplement.
Current diagnostics already carrying `environment_paths` use their retained
evidence directly. A negative older diagnosis cannot exclude an environment-dependent
formula.

Supplemented views use a separate `formula-v3` cache keyed to the evidence,
selected region and prepared source provenance. Scratch copies stay within the
study's diagnostics directory and only their exact owned file/directory is
removed. Inspecting an old result does not rewrite its report or start Excel.
The shared presentation keeps source cached values separate from captured-state
values. Static reports can display a retained supplement, but exporting an older
report does not itself run additional source analysis. See the
[isolated API acceptance](../visual-validation/experiments/filename-enrichment-20261108.md).

### Process timings and manual region inspection

Before registering a capture add-in, missing-only cleanup examines GUID entries
in the current user's WEF Developer key. Eligible paths use the known capture or
legacy parallel-test naming under the user temp, process temp or current staging
parent. Only positive file/directory absence qualifies. Existing manifests and
unrelated entries are preserved. A flushed backup in the staging parent's
`registry-backups` directory must precede deletion. Each value and missing path
is checked again immediately before removal. Cleanup errors produce warnings
without preventing the normal registration attempt. This automatic procedure
does not remove existing abandoned manifests. The separate manual cleanup tool
requires Excel to be closed for that broader operation.

Process cards show the measured opening duration and the working set sampled at
readiness, paired with the other workbook's measurement. The primary bar belongs
to the current card. A ratio at least 2 is red, above 1.2 is amber, below 0.8 is
green, and intermediate ratios are neutral. These are relative cost indicators.
Historical attempts without measurements show them as unavailable.

Expandable timing tables retain phase wall times and per-sheet request totals.
Geometry, image rendering and upload have separate measured durations when the
worker reports them. Shared batch timings are not multiplied across images.
Overlapping durations must not be added to estimate total elapsed time.

Completed XML audit transitions record separate millisecond durations for reading
snapshots, detecting differences including content-bound updates, attributing
changes to the original save control, and writing durable compressed evidence.
Their total includes orchestration overhead and can exceed the component sum.
Compact telemetry exposes only the transition label, change count and durations.
Both process cards display these as shared comparison work. Historical audits
without these measurements do not acquire invented durations. An in-progress
audit retains the existing phase clock until its completed breakdown is available.

`Capture regions` loads at most 100 addresses per explicit request. An atomic
JSONL index records the coalesced plan before geometry measurement and the final
measured partition afterward. The index is separate from live status snapshots.
Older completed reports expose retained compared ranges. Failed attempts without
an index do not borrow a previous attempt's region list.

`Inspect pair in Excel` opens read-only prepared Original and Default copies,
selects the worksheet and range, and arranges their windows in the left and right
halves of the monitor's work area. It is available from the region list and the
atelier for cell ranges. These copies are not retained rebuilt states, so cached
formula values can differ from a rebuilt capture. Opening does not recapture or
change comparison results.

One host-owned COM helper reuses two Excel applications. Closing one application
recreates only that side. Closing a workbook reopens only the missing workbook.
Switching groups closes the previous inspection books without saving and opens
new copies in the same applications. The helper disables macros, link updates
and AutoRecover. It does not bypass access or repair prompts. A timed-out helper
and its owned Excel applications are terminated. Host exit also closes them.
Copies and helper files use the configured TEMP directory, which is on V: for
the Enron launch, and are removed when the inspector is disposed.

### Uniform backgrounds with drawing anchors

A solid, uniform whole-sheet background has no finite lower or right edge.
Supported DrawingML objects with fully bounded anchors contribute their finite
extent to the content envelope and allow the existing uniform-background proof.
They remain rebuild blockers. Unknown worksheet markup, unbounded drawings,
rotated objects and unsupported drawing effects retain the conservative extent.
The proof does not authorize dropping drawing comparisons or treating a failed
attempt as equality.

The Enron investigation of group `cade66d204a8e1b3760d` found 69 objects,
including rotated shapes and lines. Its full-sheet planning remains unresolved
by this bounded-anchor improvement. The interrupted attempt requires a retry.
# Startup probe boundaries

The internal `capture-host inject-addin-probe` command creates a new diagnostic
workbook and preserves worksheet payload bytes. Its alternative relationship
location and catalog settings are experiment inputs. They do not select a new
production injection policy. The optional resident-host `probe_access_log`
setting observes only taskpane GET, config GET and ready POST, with counts,
timestamps and status codes. It is disabled by default and excludes query
strings. Readiness requires a successful Office.js workbook identity query.
Ordinary resident launches can opt in through `EXCEL_SHRINK_PROBE_ACCESS_LOG=1`.
The launcher passes that setting into the existing bounded host instrumentation.
Workbook visibility alone does not establish add-in readiness. Native startup
timings include process and add-in initialization, distinct from warm COM open
timings. See the dated add-in startup investigation for measured controls.

The workbook-switch experiment optionally captures a small range and compares
RGBA hashes across repeated source visits. A deliberately changed workbook is
the positive difference control. These readiness observations do not establish
that the resident command protocol can retire a completed comparison and safely
reuse its Excel process. Production reuse requires its own generation boundary
and rejection of stale commands and uploads.

The subsequent resident-command probe preserves this protocol boundary by
closing each workbook and replacing its owned HTTP host, with a fresh session
directory and client credentials at the same local origin. Excel remains alive
with a seed workbook. Old-token ready, result and image requests must fail in
the new session. Capture PNG receipts and release resource counters are checked.
This remains a single-worker experiment pending pool and rebuild acceptance.

The experimental C# workbook session accepts one application reference from the
existing owned-window binding. It opens only read-only comparison workbooks with
link updates disabled, verifies native process and workbook identities, and
requires the seed alone after close. Any operational identity or COM failure
faults the session. The caller must discard the process after such a failure.
COM-reference disposal does not replace native process ownership or termination.

The experimental workbook worker wraps this session in a separate process with
serial GUID-tagged UTF-8 JSON-lines commands. The worker owns its Excel process
job and desktop, while its caller owns the worker process job. Any failed command
retires the worker and terminates its Excel job. A caller timeout requires worker
discard and must not trigger an unverified replay of an open command. Command
framing rejects truncated input and frames exceeding 16,384 characters. HTTP
capture sessions and immutable evidence remain separate from workbook control.

The internal Rust workbook-worker adapter assigns the helper to its process job
before sending the bootstrap gate that permits Excel startup. It verifies the
reported native birth identity. Bounded UTF-8 reader/writer channels apply one
deadline to command write and reply. Response GUID and Excel PID must match.
Closing the owned job is followed by bounded cleanup confirmation. A stopped
process with the same numeric PID but a different birth identity does not count
as the original process still running. Unknown liveness remains unconfirmed.
This adapter does not yet alter the corpus scheduler's worker lifecycle.

Native targeted operations resolve the private desktop from their workbook
session. Older sessions fall back to the group's expected-desktop environment
setting. Missing, interactive or malformed names are rejected. Dialog helper
processes receive the same explicit desktop identity for both process launch
and window inspection. A desktop identity alone does not establish that an
external caller can acquire the workbook's COM application. Failed acquisition
remains a failure and does not authorize a global application lookup.

The experimental worker's `rebuild` operation uses its retained C# application
and requires completed calculation state. `save_copy` serializes an XLSX format
51 snapshot without changing the open workbook name. Pending output is unique
and published without replacing an existing file. A save or rebuild failure
retires the worker. Manual calculation and CalculateBeforeSave=false preserve
separate pre-rebuild caches in the deterministic control. Raw snapshots retain
probe add-in metadata. This contract does not claim Save As equivalence or
coverage of external-link and volatile recalculation cases.

### Experimental warm pool lease contract

The internal workbook pool assigns one comparison exclusively to a worker. Pool
and lease credentials are separate. Every owner is identified by PID and birth
time. Active acquire retries reuse their lease. The most recently released token
may repeat release without changing a newer lease, but cannot issue commands.
Capture origins remain reserved while idle and must be free before release.
Confirmed owner exit retires only its worker. Unknown cleanup quarantines it.
Health readiness requires native process liveness and confirmed cleanup. A busy
slot is reported as busy rather than probed through its active command lock.
This service is experimental and is not yet the corpus scheduler execution path.

The experimental worker also exposes `save_as` through its retained application
reference. It requires an open format-51 workbook, an XLSX target and a target
that does not already exist. Excel receives explicit exclusive access mode and
the worker verifies the resulting FullName and nonempty output. A native failure
retires the worker and retains any partial output for diagnosis. This operation
changes the live workbook identity, unlike `save_copy`. Callers must supply a
comparison-owned destination and serialize access to it.

The Save As path passes the no-Excel guards and command transport compilation.
Native acceptance is pending the user's requested reboot. It remains outside
the production corpus path until the pool probe and independent serialized-cache
checks pass. No CELL(filename), volatile-formula or chart equivalence is inferred
from guard tests.

The worker's `open` command remains read-only. `open_working_copy` opens an
explicitly staged copy writable and checks its exact path and ReadOnly=false.
Both disable link updates and reject the seed. The caller owns staging and must
preserve source bytes. Pool trial 04 passed writable-copy, rebuild, Save As and
snapshot checks with unchanged source hashes. This supersedes the pending native
Save As gate above only for the small deterministic formula controls.

For an explicitly configured pool connection, one resident borrows exactly one
worker and creates a comparison-owned capture host on its assigned origin. Its
owned job excludes Excel. Closure confirms the workbook and lease release while
reporting that the native Excel process is retained by the pool. Warm readiness
uses warm-workbook-open-to-addin-ready-v1 rather than the cold-launch measurement
label. Background error checking is confirmed by the retained C# owner.
The normal worksheet capture/rebuild path passed two serial comparisons reusing
both worker identities. Chart fallback and scheduler integration remain pending.

Pooled native chart enumeration/export executes through the retained C# workbook.
It follows the existing normalized chart-sheet viewport and restores temporary
view state. Embedded fallback checks the requested collection index and chart
name, preserves geometry and treats zero area as non-rendering. Any native export
or restoration failure retires the worker. Two complete controlled comparisons
and forced repeated native embedded exports passed with shared worker identities.
Module imports in the JSON host must remain warning-free, enforced by the worker
protocol test. Corpus scheduler ownership remains a separate gate.

### Scheduler-owned pool acceptance on 2026-11-09

EXCEL_SHRINK_WARM_WORKERS=1 enables the pool for manual targeted SheetShrink-only
corpus comparisons. The scheduler starts two native workers per configured group,
passes its private connection explicitly to comparison jobs and supports live
admission changes up to 32 groups. Uninitialized slots reserve their capture
origins without starting Excel. Admitted jobs initialize extra workers on demand.
The pool observes the run's control file once per second and retires idle workers
outside twice the requested group count. A leased or initializing worker remains
protected until its work completes. A zero target drains the already admitted
jobs, then retires their idle workers.

Group admission belongs to the scheduler. Reducing the idle-worker target must
still let an already admitted pair acquire its second lease, including after a
pause request. Initialization reserves its request identity before releasing the
global admission gate, allowing other slots to initialize concurrently. Retried
HTTP admission timeouts retain that identity. Legacy pool settings without a
control-file path preserve their fixed slot count.
Lease release retries HTTP 409 and transport timeouts for at most ten seconds,
with a two-second bound per request. Each retry retains the same lease token.
The server's repeated-release guard acknowledges completion without mutating a
new lease. Authorization failures and other errors remain immediate failures.
Optional Check Performance cannot select this pool path yet.

The pool process waits for a startup gate. Its coordinator assigns a kill-on-close
job before granting the gate, verifies native PID/birth identity and bounds startup.
Loss of the pool stops admission and cancels active comparisons. Closing the owner
job terminates the pool tree. The shared empty-seed writer preserves conversion
behavior. Capture-script paths are normalized for PowerShell 5.1 at the Rust boundary.

A three-workbook run through the real corpus scheduler completed with all records
unchanged and complete, six released resident leases and exactly two reused Excel
identities. After runner exit, both Excel processes and the pool process were
confirmed absent. Warm readiness observations ranged from 0.700 to 0.923 seconds
for these tiny fixtures. Initial attempts failed before comparing because extended
Windows prefixes reached Join-Path in the Excel resolver and capture script. Those
boundary conversions were fixed before the successful run. Eight focused manual
scheduler tests passed, including fixed-capacity admission and prefetch handling.
## Independent reference OLE observations

Worksheet OLE observations retain each child element's attribute map in document
order, including repeated children and unknown attributes. Anchor movement and
size flags therefore remain available alongside coordinates. A child-name set
alone cannot establish that an anchor has supported behavior. These observations
do not authorize bounded capture coverage.

The explicit native-reference workflow retains OLE metadata even when object
qualification fails. Worksheet, DrawingML identity and VML shape namespaces are
resolved in their lexical scopes. External relationships are recorded without
fetching their targets. Local payload and preview identities retain byte counts
and SHA-256 hashes. VML point frames have explicit absent, parsed or unsupported
states.

The nested `correspondence` observations group worksheet Choice/Fallback records
by shape ID. A `matched` observation requires consistent branch attributes,
known namespaces, one anchored worksheet record, unique DrawingML/VML identities,
matching local preview target and hash, eight equal anchor coordinates and a
parsed VML point frame. Legacy pixel offsets must correspond exactly to the
worksheet EMU offsets. Ambiguity, external targets, foreign namespaces, malformed
or inverted anchors and preview conflicts produce `unresolved` with a reason.

This match concerns the recorded package relationships and anchors. It does not
qualify rendering effects, account for every other object, establish native-frame
agreement or certify pixel equality. The native reference object guard and
production capture policy retain their previous supported-object requirements.

VML observations additionally recognize a closed Office picture-template subset.
It requires the standard type-75 path and formula sequence, known namespace
bindings and attributes, explicit positive point geometry, and complete unique
picture/anchor properties. Shadows on the shape or inherited from its type,
cropping, rotation, external image-source attributes, unknown elements and
missing/repeated properties remain unsupported. `recognized_template` concerns
this VML subset only. OLE activation properties, native-frame agreement and
all-object accounting still require their own checks before coverage can change.

## Capture job list and pinned details

Warm-pool startup verifies that the deployed capture directory has its sibling
`src/regression/archive_processes.ps1` and `ArchiveProcesses.cs` dependencies.
A missing dependency rejects pool startup before Excel is launched or workbook
comparisons are admitted. The error identifies the missing deployment path.

The Observatory retains a compact, vertically scrollable capture-job list.
Initial history is ordered by start time. Newly observed attempts append below
existing entries. Completion updates the entry in place without moving it.
Active entries have an explicit label and colored marker.

Selecting an entry opens its existing detailed workbook card in a modal dialog.
Telemetry continues updating that card through completion. A selected attempt
remains retained when the server retires its registry entry or the ordinary
100-completed-attempt history limit is reached. It then shows its last received
snapshot. Closing the dialog releases its detailed views and signal canvases.
Worker Overview remains available independently.

### Retained pixel-diagnostic paths

Portable image references use paths relative to the study directory. Publication
resolves retained image and audit paths before relativizing them, including when
Windows upload paths and study paths use different verbatim prefixes. Missing
retained files prevent successful publication.

Historical reports can contain absolute image paths. Pixel diagnostics resolve
those paths and accept them only within the current study's `evidence/<workbook>`
directory. A path outside that workbook remains an error. This compatibility
does not alter raw reports or comparison verdicts. Missing measurements must
remain distinguishable from zero changed pixels.

Native chart exports can retain the `.image` suffix. Diagnostics accept this
suffix inside the same confined workbook evidence directory and explicitly
decode PNG content. The filename suffix does not bypass image decoding or allow
references to another workbook.

### Native-qualified horizontal lines and background tails

A saved or rebuilt state with a full-grid visual extent can qualify a closed
horizontal-line drawing through both XML metadata and the native object
inventory. Every object must belong to that family. Names and point frames must
match one-to-one, with zero rotation. The finite worksheet rectangle must contain
each line plus half its stroke width and two points of rasterization context.
Unknown drawing templates and additional objects retain the existing fallback.

The report retains the workbook SHA-256, lane, sheet, supplied rectangle, measured
geometry, complete native inventory, line metadata and qualification outcome in
`native_drawing_bounds`. The qualified snapshot is separate from the archive-only
XML audit cache. Each observed state must establish its own native qualification.
The archive hash is checked again after reading its qualified snapshot.

Qualification permits the existing inherited-background proof to run. It does
not discard explicit cells, column-style boundaries or other worksheet blockers.
The supplied object rectangle is always requested for capture, including when
cell XML is unchanged. Failed native commands remain errors. A failed envelope
qualification retains the ordinary fallback and its reason in the report.

This state-specific selection rule introduces policy v11. Historical v10 reports
retain their producer and policy identities. A v11 runtime does not automatically
accept their completion as v11 coverage. A live study upgrade therefore needs an
explicit selection/revalidation plan. The two current long Destatis attempts
remain on their immutable v10 runtime while native acceptance is pending.


## Empty trailing row exclusion

Policy v12 clips cell capture rectangles at the last content row in the union
of raw, saved and rebuilt states, matching the existing height dependency scope.
Upper and side context remain. The legacy `content_envelope_with_one_cell_margin`
field records these effective capture bounds, with no lower context row.
Content and potentially visible formatting in any included state extend the
boundary. The planner reuses its existing envelope and adds no Excel calls.

In Wanderungen, Tabelle 2.6.1 ends at row 84. The empty original row 85 has
12.75 point height and becomes hidden after cleanup. Capturing IG1:JL85 formerly
reported that trailing height change even though the columns have zero width.
The region now stops at row 84. Frozen reports retain their original policy.

Native revalidation on 2026-11-10 completed with 38 regions and 37 pixel
comparisons. IG1:JL84 measured 1086 points high in both rebuilt workbooks.
No capture region reported pixel, geometry or rendering differences. Separate
height observations in Tabelle 1.1 and Tabelle 1.6 remain recorded. This result
uses the targeted capture scope and retains its existing coverage limitations.


## Unfilled column partitions within a repeating row background

Policy v15 treats known, borderless, unfilled column formats as transparent to
solid inherited row backgrounds. Width and font partitions in those columns
cannot introduce a horizontal edge into a blank solid row band. The existing
supported-background checks still apply. The finite content/CF envelope, row
transitions, every explicit cell and one following column remain selected.
A visible column fill, border or unknown style keeps the existing transition
or conservative fallback. This introduces no pixel tolerance or report rewrite.

In kulturfinanzbericht-gesamtmaterial-1023003229005.xlsx, Tabelle 8.2-1 had 127
selected regions under v14. Its 125 far-tail findings depict a repeating grey
row band across changing column widths. Focused tests retain distant explicit
cells, finite fill edges, border blockers and unknown-style blockers. Retained
rebuilt snapshots under v15 bound visual formatting to A1:BO114 and A1:BO61,
instead of extending to column 16,235 in their union. An independent native
A1:BP114 reference covers the finite union plus context. Both images were
4625 by 2080 pixels with identical SHA-256 and measured geometry. The reference
completed in 14.585 seconds. The subsequent complete v15 workbook comparison
completed 350 selected regions without a pixel, geometry or rendering difference.
The sheet contributes one region, compared with 127 under v14. Whole-workbook
capture selection/transport took 119.009 seconds, compared with 624.755 seconds
in the retained v14 observation. These are separate development runs with
different producer versions and concurrent load, not a matched performance
experiment. Historical v14 findings and their original images remain retained.


## Native chart repeat controls

A same-content control must force real chart exports. The current generic
Observatory configuration does not expose the conservative chart mode, so the
qualified controls use `targeted-compare --chart-capture-mode conservative`.
A ZIP comment change bypasses byte-identity elision while SHA-256 checks verify
that every uncompressed package member is identical. No SheetShrink operation
is applied between these control inputs. Every control retains its images,
measured geometry, rebuilt packages and report, with a per-case deadline and
owned-process cleanup.

Five selected Enron chart cases completed this control on 2026-11-10. The ten
chart comparisons included two differing observations. Input
106bb183b73704d6e7324eb6c879ad6e8536e52b1f5643f8c725e2ca7a74cb7e.xlsx,
Run Query, Diagramm 4, differed in two pixels (maximum channel delta 35).
Input 806f1a068f4e9ca4802d2833cfd5c511765ef5759efd25cb8b85df446e32e06c.xlsx,
Results, Chart 1, differed in seven pixels (maximum delta 36). Geometry was
equal. All rebuilt worksheet, style and chart parts were byte-identical;
remaining package differences concerned workbook metadata, core properties
and, in the first case, calcChain. The other three controls had equal chart
images. These observations establish native path variability without the
cleaner for these controls. They do not classify every prior small discrepancy
or authorize a pixel tolerance. Original transformation findings remain visible.

## Inactive list validations and bounded backgrounds

Capture policy v20 recognizes one worksheet extension containing list data
validations with direct, in-workbook A1 sources. It checks the extension URI,
element namespaces, attributes, rule count, finite application areas and every
recorded active cell. List targets must exclude all those active cells. Input
prompt text, functions, external references and unknown markup retain conservative
background bounds. The range-image capture path preserves worksheet selections.
Metadata bounds admit up to 64 rules, 32 application ranges per rule and 8 KiB
per text field. An incorrect declared count stops qualification immediately.

The qualifier consumes worksheet metadata in the existing token stream. Cell
payloads bypass it. Validation metadata remains part of layout hashing and
rebuild blockers. Coverage records `inactive_list_validation_extensions` alongside
`background_tail_sampling`; the Atlas displays both qualifications.

The motivating file is
`EPA Phase II Cookstove LCA Results - KE_c905b4d033a1.xlsx`, worksheet `Input Tab`.
Its four list validations target finite cells while the recorded selection is
`D42`. The previous comparison stopped with an unresolved `A1:XFD1048576` plan.
The retained rebuilt states produce visual bounds `A1:XFD122` for Original and
`A1:XFD115` for SheetShrink under v20. Row-border coverage retains the complete
column span. Native geometry subsequently accounts for hidden columns.

Separate bounded snapshot diagnostics took about 3.51 seconds per state,
including test-process startup. Full-grid capture timing was never measured
because the prior planner refused that scope. The complete native workbook
comparison subsequently completed with 45 Original regions, 43 candidate regions
and 54 charts per state. Capture selection and transport took 15.339 seconds;
image comparison took 2.635 seconds. All chart comparisons were equal. Two
worksheet observations remain `Visual review required`: white 22-pixel-high
strips at `KE Single Fuel Charts!A257:X285` and
`KE Single Fuel Summary Chart!A129:AA149` collapse to zero-area candidate ranges.
Their disappearance is retained as geometry evidence, without a fabricated pixel
comparison or an automatic researcher-review label. The related GH workbook
still fails the bounded-background qualification on `Input Tab`; v20 preserves
that exception.

## Repeated hidden rows and zero-length line drawings

`verkehrsunfaelle-zeitreihen-xlsx-5462403.xlsx` retains worksheets with up to
1,048,576 row definitions. The snapshot reader now shares immutable attribute
maps between consecutive rows with identical metadata. It preserves every row
coordinate and the serialized change identities. A bounded debug diagnostic
using the same source SHA-256 and 180-second timeout reached 3,276,054,528 bytes
of Job commitment before sharing and 134,467,584 bytes after sharing. Both runs
hit that timeout, so these censored measurements establish no speedup or complete
snapshot memory bound. The six-GiB Job limit and eight-GiB system RAM/commit
reserves remained active.

The release native retry proceeded through opening, saving and full rebuild,
with peak Job commitment 9,963,188,224 bytes. It stopped before capture because
worksheet `10.1` still requested `A1:XFD1048576`. Its `drawing191.xml` contains
nine effect-free, 0.75-point line shapes with zero width and zero height. The
previous closed line recognizer required positive width and rejected them.

Capture policy v21 admits zero-width members of the same closed horizontal-line
family. Every shape must still match a named native geometric shape one-to-one,
with identical horizontal position and width, zero rotation and zero height.
The supplied capture rectangle must cover both stored and native vertical
positions, half the stroke width and two points of rasterization padding.
Zero-length geometry therefore retains a positive capture envelope. Unknown
markup, effects, arrows, mismatched objects and incomplete native inventories
retain their fallback. The retained drawing test names this workbook and sheet;
the actual native retry remains required before claiming successful coverage.

Capture policy v22 applies Excel's documented `A1` default when a recorded
selection omits `activeCell`. Empty or invalid explicit values remain unsupported;
a list validation targeting `A1` remains active and keeps its fallback. This
addresses the missing active-cell metadata in the GH Cookstove workbook's
`Input Tab`, whose validation targets begin at row 28. The rule follows
[MS-OE376 section 2.1.677](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oe376/aa7da0da-b17f-4005-bd03-1c6584e699e0).
Native completion is verified separately.

The v21 native traffic retry passed the former `10.1` rejection and then stopped
at `10.3`. A complete XML inventory found 116 drawing-bearing sheets: two matched
the closed line family, 71 retained unsupported namespaces and 43 retained
non-unique template paths. On `10.3`, nine zero-length lines coexist with a
white-filled, zero-height text box containing the publication footer. That mixed
family remains unsupported. Its clipped text and dormant line extension need
separate native qualification; the line rule does not silently admit it.

The v22 GH retry passed `Input Tab` and performed native chart-capture operations
before stopping at `OLCAexport`. That worksheet includes a legacy VML drawing,
list validations and full-width column formatting. No complete GH comparison is
claimed. Failed-run working evidence now also retains
`native-drawing-bounds.json` with the recorded native/XML qualification reasons.

## Measured full-width row-border case

The Enron workbook
`d10f2dad3ef314f161679e45d76cddc2761dc758e7d9d3b7c549da7b29b2afa1.xlsx`
completed its v22 native comparison on 2026-11-13. Each rebuilt state retained
3,828 worksheet regions and one chart. All compared images were equal within
that retained scope. The measured native duration was 3,800.960 seconds.
Capture selection and transport took 3,677.476 seconds, and image comparison
took 79.849 seconds. These are completed measurements.

On `WTI_I-Prior`, content reaches column Z and row 142, while the selected
envelope reaches `A1:XFD159`. Visible row-style borders extend through all
16,384 columns. The planner preserves this finite-height painted background,
and the native image-pixel budget splits its width into many regions. The
workbook-level region count includes the other worksheets as well.

Retained Original and candidate rebuild snapshots have identical column
metadata on this sheet and matching border definitions on fifteen bottom-border
rows. Their row metadata also contains changes. A safe reduction of the distant
background needs a paired proof covering those row changes, inherited styles,
geometry and rendering dependencies. The measured comparison preserves the
full-width envelope. Its snapshots and native timing receipt remain available
in the local diagnostic artifacts for a subsequent optimization experiment.

### Keep report inspection inside the resource budget

A remote PowerShell report-inspection command for this case continued after its
SSH client timed out. The command loaded the 3,128,767-byte report and selected
metadata for JSON serialization. Its private allocation reached 6,552,018,944
bytes. The capture supervisor stopped its own active batch when available RAM
fell to 2,133,356,544 bytes, below its two-GiB reserve.

The diagnostic process was identified by its creation time and decoded command
line before termination. Available RAM subsequently measured 8,296,751,104
bytes. The interrupted journal retained two completed comparisons. Those were
exported as an explicit observation selection, and the remaining eighteen
inputs were assigned to a fresh guarded Gotham run. Historical failure records
and the interrupted source journal remain intact.

Subsequent identity inspection transferred the small identity file through SFTP
and checked its SHA-256 and ZIP-member maps locally. Large report inspection can
use the same opaque transfer followed by a bounded local reader, keeping remote
capture capacity available. The incident concerns the diagnostic orchestration
and has a separate resource receipt from the native comparison timings above.

### Full-width table headers in the PFAS supplemental workbook

The stage-three comparison of
`PFAS Universe Supplemental A Data_final_e0b539a99ca4.xlsx` plans 50,364 measured
regions. `Excel Table AS1` accounts for 49,152 regions. Its serialized first row
contains shared-string headers such as `Column131`, extending through column
XFC. The table definition spans `A1:XFC1048576` and enables striped rows with
`TableStyleMedium3`. The populated-content envelope reaches row 14,739 and
column XFD after the one-cell margin.

These distant cells contain real header text. Clipping the envelope to the
narrower body would omit visible content and potentially table formatting.
Unlike the WTI example above, the distant AS1 cells have no row-style border
explanation. Preserve this distinction when investigating spatial capture
unions.

The retained rebuilt partners have byte-identical table definitions, shared
strings and theme. Their style sheets differ in the font and cell-format
tables. In particular, the fonts-table `x14ac:knownFonts` attribute appears on
the candidate. The current style identity preserves that table attribute in
the shared context, so component equality alone cannot release the region.
Microsoft associates this attribute with typographical descent information.
Any narrower proof must account for the applicable font and geometry effects.
[MS-XLSX knownFonts](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-xlsx/72e7aca2-9e8c-4435-a052-6e5b83cdd72c).

The diagnostic artifacts `pfas-capture-spatial-envelope-diagnosis-001.json`
and `pfas-style-context-sections-001.json` record the region distribution and
style-section comparison. Both rebuilt snapshots are retained with SHA-256
receipts. The comparison remains active, with its existing capture policy.

### Repeated scanlines in line-extension review candidates

Enron workbook
`60a30e7e0f4d712f46099919555fb693d1618474f12f12e1c844abbf585adf54.xlsx`
has two changed captures in stage three. The affected ranges are
`W. VaR & Off-Peak Pos By Trader!A129:AA256` and
`W. VaR & Peak Pos By Trader!A385:Y512`.

Each image consists entirely of one repeated RGB scanline. The scanline is
byte-identical between partners, while image height and measured vertical
origin differ. The images show continuous vertical lines. These are candidates
for the empty-extent or line-continuation category. The existing origin check
retains their conservative difference verdict. The diagnostic records the
exact scanline hashes and keeps both raw captures with `Visual review required`.
It grants no researcher-review status and changes no native verdict.

### Source name conflicts in the 80–90 percent cohort

Six initial Destatis failures stop while opening the Original lane with an
Excel `Name Conflict` dialog. The source workbooks contain aliases of built-in
defined names in the same sheet scope, including both `Print_Area` and
`_xlnm.Print_Area`. A literal name-and-scope duplicate check reports zero groups
because those spellings differ. A separate alias diagnostic records these
groups in the unmodified sources.

| Original workbook | Built-in alias groups |
| --- | --- |
| `rechtsformen-erwerbscharakter-2030215209005.xlsx` | 3 |
| `statistischer-bericht-verdienste-5623601233245.xlsx` | 8 |
| `statistischer-bericht-verdienste-5623601233235.xlsx` | 8 |
| `bevoelkerungsbewegung-2010110157005.xlsx` | 49 |
| `indizes-verdienste-lange-reihe-xlsx-2160220.xlsx` | 50 |
| `aquakulturbetriebe-2030460217005.xlsx` | 3 |

The observations preserve the native dialog classification, Original lane,
comparison identity digest and complete stderr. Original and SheetShrink
whole-file hashes were checked against the frozen stage inventory. The
diagnostic artifact is
`stage80to90-initial-failure-input-provenance-001.json`.
These comparisons remain opening exceptions with their original evidence.
Any future repaired-input experiment needs its own input identities and scope.

### AutoFilter controls expose otherwise empty column widths

Enron workbook
`0daa3fbc5b9d1a729bb3e9d8f23e78ba6995215eaf660e264f3a771618616880.xlsx`,
worksheet `Price`, retains an AutoFilter over `A4:AT4`. Its original O:AT
column width is 21.140625. The frozen SheetShrink candidate collapsed that
empty-column range into the following default-width range, with width
38.5703125. Native captures show shifted filter buttons. The raw source and
candidate metadata establish a layout regression in this historical candidate.

The column cleanup now preserves existing column definitions when worksheet
metadata contains an AutoFilter. Detection scans metadata chunks independently
of cell payloads. This conservative guard also covers prefixed filter tags and
keeps the existing whitespace-cell reference policy. The regression test
exercises both filter spellings through the normal sheet-output entry point.
Its companion reference-scanner test continues to pass.

Historical captures and candidate identities remain available. Regenerating
and visually validating the corrected candidate provides separate evidence
before replacing the selected producer for this workbook.

The corrected producer at `349e3306` retains the original `Price` column
metadata. Its independent native v22 comparison completes with twelve selected
regions per rebuilt partner and zero differing regions. The Original SHA-256,
candidate ZIP-member map and native identity receipt are verified in
`stage80to90-autofilter-fixed-native-proof.json`. The corrected inventory and
observation-supersession receipt preserve the frozen ranking and historical
three-difference result while identifying the replacement candidate explicitly.

### Elterngeld PDF-icon fallback investigation

`elterngeld-leistungsbezuege-wohnsitz-kreisebene-j-5229211187005.xlsx`,
worksheet `Erläuterung`, accounts for 104,833 of 104,836 measured regions in
its stage-three comparison. Its rebuilt cell dimension is `A3:I6`. An OLE
PDF icon has a small worksheet anchor, while the unqualified DrawingML/VML
representations retain full-sheet visual bounds. The initial retained timing
sample records 4,642 successful captures after 1,233 seconds.

The existing read-only OLE inspection matches worksheet shape ID `2050`,
DrawingML name `Object 2`, its local preview hash and the VML anchor. The VML
representation satisfies the closed picture-template recognizer. Its point
frame is left 65.25, top 114.75, width 114, height 85.5. These observations
identify a candidate for native object-frame qualification. A rendering
qualification still needs an independently complete native object inventory,
matching identity and geometry, and containment of the padded frame in the
captured area for every compared state.

Both rebuilt partners and the pre-save inputs are retained with hashes in
`diagnostic-snapshots/elterngeld-2018-erlaeuterung-unbounded`. The diagnostic
output is `elterngeld-ole-inspection-001.json`. Its inspection test passes
under the guarded twelve-GiB job limit. The ongoing comparison retains v22
coverage while native qualification is investigated.

Capture policy v23 adds a closed PDF-icon family. It requires exactly one
matched choice/fallback object, a local embedded PDF payload and preview,
the recognized effect-free VML picture template, and its single hidden
DrawingML compatibility identity. Unknown object properties, visible DrawingML
representations and mixed drawing families retain conservative coverage.

Every saved/rebuilt partner must expose exactly one native `Unsupported`
object whose name, rotation and point geometry match that qualified icon.
The measured capture rectangle must contain its frame with two points of
padding. Its worksheet anchor extends the bounded content envelope so later
clipping retains the icon below the last serialized cell. Qualification,
geometry, frame and rejection evidence are retained in `native_drawing_bounds`.

The focused tests cover the retained Elterngeld metadata, active OLE properties,
visible compatibility representations, unsupported VML effects, native identity,
geometry, extra/missing objects and padding. The targeted-comparison test suite
also passes. A fresh native comparison provides the subsequent runtime check.

The first native v23 experiment qualified the icon in all four saved/rebuilt
states, but two independent worksheet-background gates still rejected its
legacy OLE metadata. It retained 104,836 regions and was stopped after 513.782
seconds and 1,384 captures. Its receipt is
`elterngeld-v23-initial-narrowing-failure.json`. These are partial measurements
from an interrupted experiment.

The follow-up keeps icon qualification separate from line qualification in the
snapshot reader. Only the independently qualified icon's `oleObjects` subtree
and `legacyDrawing` declaration pass the background gates. Its choice/fallback
subtree has the closed OLE proof, while unrelated worksheet extensions retain
their existing validation. The retained-workbook test demonstrates full-height
fallback without icon qualification, including when only line qualification is
supplied. With icon qualification, the same background has finite bounds.
Synthetic unknown-table markup still forces conservative coverage.

The corrected native v23 comparison completes in **13.644 seconds**, with
**four selected regions per rebuilt partner**, eight successful captures and
zero differing regions. `Erläuterung` contributes one region. The icon is
qualified independently in O, SD, OR and SDR, and its capture envelope extends
through row 17. The Original file hash, candidate ZIP-member map and native
identity receipt are verified in
`stage80to90-elterngeld-v23-native-proof.json`.

The original v22 run was interrupted after **3,701.541 seconds** and **13,476
captures**, with **104,836 planned regions** across the workbook. Extrapolating
its observed mean rate to two partners gives approximately **16 hours** for
completion. That is an estimate from partial execution, including startup
overhead and the host load during that run. The measured v23 duration and
interrupted v22 measurements are retained separately in
`stage80to90-elterngeld-bounded-capture-timing-comparison.json`.

Fifteen completed observations from the interrupted batch were exported as an
explicit selection. The four remaining inputs were assigned to a fresh guarded
v23 run. The interrupted journal and partial capture evidence remain available.

### Absolute VML icon lengths and inherited fills

The Destatis workbook `finanzvermoegen-oeffentlicher-haushalt-2140510217005.xlsx`,
worksheet `Erläuterungen`, stores its PDF icon frame with `height:1in` and an
inherited disabled fill. Policy v24 recognizes absolute inches as 72 points
and permits the closed picture template's inherited or explicitly disabled
fill. Relative lengths, unknown fill flags and unsupported effects retain
conservative coverage. Native object identity, measured geometry and padded
containment remain mandatory for every saved/rebuilt state.

The retained metadata inspection is recorded in
`finanzvermoegen-v24-ole-inspection-001.json`. Unit tests cover inch conversion,
invalid lengths and inherited/disabled fills. The targeted-comparison suite
passes 196 regular tests. The retained finance icon frame test also passes.
The subsequent native comparison on Computer Susann completes in 213.735
seconds of whole-run wall time, including Excel startup and control saves.
It selects seven regions per partner, records 14 captures and finds zero
differing regions. All three PDF icons independently qualify in O, SD, OR
and SDR. Capture selection and transport take 20.211 seconds. File identities
and candidate ZIP-member hashes are verified in
`stage80to90-finanzvermoegen-v24-native-proof.json`. The earlier Gotham attempt
encountered an Original name conflict;
the Susann v23 attempt opened the Original but rejected the unsupported icon
frame. Both failures remain retained.

The capture-cache source fingerprint now includes the OLE metadata parsers and
native object qualification, so changes to these proofs invalidate prior
cached capture decisions.

### Multiple native windows and capture gridlines

Enron workbook
`19bbac23e3effc18f0b184750d2cc5fc66d6bfb88fbf43ebd4e1e3e0b3b2dd25.xlsx`
contains two workbook views. The historical comparison reports 34 differing
regions, including `Agave!A2:N128`. One partner's capture contains gridlines
while the other does not. The input worksheet view declarations, column styles
and fill catalogue agree. An independent Original-to-Original reference also
renders visible gridlines despite the worksheet-level hide request. Activating
the worksheet alone leaves those reference images unchanged.

On hosts supporting ExcelApiDesktop 1.1, the capture helper activates the target
worksheet, enumerates all native windows, clears their gridline flags and reads
those flags back before rendering. Missing windows or a rejected update fail
the capture. The shared helper is used by targeted and ordinary capture paths.
Older hosts retain the previous worksheet-level normalization and explicitly
return that narrower scope. Window-level guarantees do not extend to that path.
The distinction follows Microsoft's worksheet and native-window display APIs.
[Microsoft Window API](https://learn.microsoft.com/en-us/javascript/api/excel/excel.window)

The assembled source asset bundle passes a fresh native Original-to-SheetShrink
comparison with the same input identity receipt as the historical run. It
records 34 captures per partner and zero differing regions. The images visibly
omit gridlines. The measured guard lifetime is 34.017 seconds. The proof is
`stage80to90-agave-gridline-normalization-proof.json`. Eighteen focused JavaScript
tests cover the helper, missing/rejected window updates, older-host behavior
and the existing targeted operations. Runtime asset hashes participate in the
capture reuse signature, so these updated assets have a distinct recipe.

Historical findings remain retained. A corrected capture supersedes only its
exact input pair. It does not assign a researcher-review decision or clear
unrelated findings in similar workbooks.

### A diagnostic health request must not end a healthy capture session

The Enron workbook
`4e0fbc328e344ebfed093e90aa3a41d04a7cfacaf35f2072faf491c313fc9467.xlsx`
selects 4,099 regions per rebuilt partner. On Computer Susann, the attempt
fails after 3,737.172 seconds and 7,966 of 8,198 planned images. The pending
sheet is `US INTEGRATEDS`. The retained resident error points to the launcher's
five-second `/health` HTTP request, while the capture command itself was only
recently dispatched. This is an incomplete attempt with no successful verdict.
Its proof is `stage80to90-enron-4e0-health-timeout-proof.json`.

The launcher now retries transient health transport failures up to three
five-second requests, with a 200 ms pause between attempts. Each retry performs
the existing RAM, commit, coordinator and owned-process checks. Retry events
remain recorded. Persistent transport failures, protocol errors and reported
client errors still fail. Focused Windows PowerShell tests exercise recovery,
persistent failure, protocol errors, memory-guard propagation and native client
errors without launching Excel.

The separate capture-planning diagnosis for `LARGE E&P` identifies 22 DrawingML
rectangles with outer shadows and multiple extension records. These objects
are outside the closed effect-free line family. The rejected object proof also
prevents finite sampling of the inherited solid-fill background through XFD.
A future bounded rectangle/shadow proof must account for the complete native
inventory and stroke/shadow envelopes. This diagnosis does not remove regions.

The fresh Gotham recovery with the health-retry and native-window gridline
assets completes in 1,800.830 seconds. The original SHA-256 and the complete
candidate ZIP-member identity match the selected workbook. All retained image
references are present. Eight targeted pixel findings remain marked
`Visual review required`. Completion establishes coverage of the recorded plan.
The change of host prevents treating the elapsed-time difference as a controlled
speedup measurement. The immutable recovery receipt is
`stage80to90-enron-4e0-health-recovery-proof.json`.

### PFAS shared-font context and spatial feasibility

For `PFAS Universe Supplemental A Data_final_e0b539a99ca4.xlsx`, the retained
`Excel Table AS1` plan contributes 49,152 of 50,364 measured workbook regions.
Those measured AS1 regions span rows 1 through 14,739. The table declaration's
million-row extent and the measured capture extent are distinct observations.
The generated distant headers also contribute to the sheet's wide envelope.

The retained regression diagnostic
`retained_pfas_font_hint_changes_shared_context` confirms that removing only
`x14ac:knownFonts` in an in-memory copy of each styles part makes the default
format/shared context agree. The complete resolved format catalogues still
differ. The production style identities and capture selection remain unchanged.
The diagnostic receipt is `pfas-font-hint-diagnostic-001.json`.

A separate metadata pass finds unwrapped rightmost text in 14,738 AS1 rows,
including body values near column E. A sparse value-cell rectangle therefore
needs an explicit text-overflow bound as well as an immutable-background proof.
The pass is retained in `pfas-rightmost-text-overflow-feasibility-001.json`.
These observations do not establish that the distant background can be omitted.

### Embedded charts that require activation before export

`MonoterpeneHydrolysisBarriers_2_2021-03-01_DataInPaperAndSI_4d4315847373.xlsx`
fails twice on the Desktop because refresh followed by PNG export produces an
empty image. Activating the exact enumerated ChartObject before refreshing
allows the fresh native comparison to complete in 39.429 seconds with zero
targeted differences. The source original and complete candidate ZIP-member
identities are verified in `stage80to90-verified-observations-015.json`.

Both the direct PowerShell renderer and the pooled native worker now activate
the selected embedded chart. The PowerShell call discards its COM return value,
which otherwise contaminates the structured response. Existing worksheet
visibility restoration and zero-area evidence remain in effect. The focused
PowerShell fixture requires activation, returns a value from the activation
mock and checks successful export, failure propagation and view restoration.
The pooled worker protocol test also compiles the changed C# source.

### Fill-aligned text extends through explicitly formatted blank cells

For Enron workbook
`4e0fbc328e344ebfed093e90aa3a41d04a7cfacaf35f2072faf491c313fc9467.xlsx`,
`EUROPEAN E&P!B25:S25` contains underscore strings with `horizontal="fill"`.
Removing contiguous, equally aligned blank cells shortens the repeated text.
The resulting missing line segments reproduce in an Original-versus-candidate
reference capture. An Original-versus-Original control for `A1:AG40` is identical.

The cleaner now retains source-contiguous fill-alignment spans seeded by an
actual value, using the existing alignment-span tracker. A gap, row change or
other alignment still ends the span. The regression test covers an underscore,
contiguous blanks, a gap and an unseeded row. The 301 core tests pass.

After regenerating this candidate, all eight previously different retained
regions have byte-identical native reference images. The renderer still reports
range-height differences for these regions, which remain separately recorded.
The complete corrected-candidate production-policy comparison subsequently
finishes in 1,812.989 seconds, with 4,099 captured regions per partner and zero
recorded differences. The proof is
`stage80to90-4e0-fill-alignment-proof-003.json`. Historical candidates, native
reports and frozen selection ranks are preserved.

### Suspected formula variations remain reviewable

Atlas annotations can mark a suspected formula or environment variation with
blue-violet dots while retaining `Visual review required`. The suspicion is
bound to the current candidate SHA-256. It does not promote the finding to
an explained variation or assign researcher review. For example, the stage4
Enron workbook `56247f4d724545738abe12d848d7c1d7af48d94d53b134186e9f91a317b92a8b.xlsx`
has 57 changed values in `MonteCarlo!A1:AV238`, each with a recorded dependency
path to `NORMSINV(RAND())`. Its diagnostic explicitly leaves exclusive causal
attribution unproven, so the visual difference remains in the review queue.

### Interrupted PFAS captures and guardian status writes

The PFAS attempt under `stage80to90-disk-recovery-001` stopped at its
three-GiB C-drive reserve. Its retained command/response pairs identify 18,452
completed regions per partner. Every retained PNG matches its response SHA-256,
and all 18,452 Original/SheetShrink pairs have identical PNG bytes and native
geometry. Another 31,912 planned regions remain unobserved in that attempt.
The audit is `pfas-interrupted-capture-audit-002.json`. These partial results
do not establish a completed workbook comparison.

The local stage4 guardian subsequently exited on a Windows sharing violation
while replacing its status JSON. Closing its owned memory job also terminated
the capture worker. The runtime guardian now retries replacement twenty times
at 50-ms intervals. A persistent replacement lock produces a separate durable
degraded-state receipt while resource monitoring continues. Tests inject both
transient and persistent replacement failures. The recovery receipt is
`gotham-guardian-write-lock-fix-001.json`.

The interrupted attempts remain immutable. Fresh native runs use separate
output directories because the current capture workflow cannot import a
partial capture checkpoint into its completion protocol. This recovery repeats
some captures. It preserves the distinction between retained partial evidence
and a terminal native comparison.

### Acrobat registration variants in Arbeitskosten PDF icons

`arbeitskosten-fb-2163202209005.xlsx` and
`arbeitskosten-nl-2163203209005.xlsx` were rejected with unbounded plans on
`Qualitätsbericht!A1:XFD1048576`. The Original quality sheets each contain 29
cells in `A1:H15`, full-column background formatting, and one PDF icon.
The closed-icon rule rejected its `AcroExch.Document.DC` program identifier.
The same workbooks use `AcroExch.Document.7` on `VO_1737-2005`.

Policy v25 accepts those two observed PDF registrations through the existing
closed-icon proof. Matching payload/preview/anchor correspondence, the closed
VML template, the hidden DrawingML compatibility branch, and the complete
native object inventory remain required for every saved or rebuilt state.
The registration identifier alone grants no bounded capture area.

`retained_acrobat_document_icon_requires_closed_metadata` exercises both sheets
in both retained Originals. It also rejects active-loading/link/update
properties and content-mode objects. An ordinary unit test keeps unknown OLE
programs rejected. The four retained cases pass in
`arbeitskosten-acrobat-document-closed-template-tests-003.json`.

Both complete native v25 comparisons now finish with zero recorded differences.
The `fb` workbook takes 213.219 seconds with 376 regions and one chart per
partner. The `nl` workbook takes 80.265 seconds with 120 regions and one chart
per partner. These elapsed times come from each native telemetry start/finish
pair. Every saved and rebuilt partner independently qualifies
`Qualitätsbericht!A1:H16`. `VO_1737-2005!A1:WVO14` retains its finite-height
background coverage. The previous attempts rejected an unresolved whole-sheet
plan before completing a visual comparison, so their runtime is not a completed
full-capture baseline. The native proof is
`stage50to80-acrobat-v25-native-proof-002.json`, with original and full candidate
ZIP-member identities checked in `stage50to80-verified-observations-003.json`.

The subsequently encountered `arbeitskosten-bund-2163201209005.xlsx` also
completes under this qualification with 120 regions and one chart per rebuilt
partner, with zero recorded differences. Its Original SHA and complete candidate
ZIP-member inventory are checked in `stage50to80-verified-observations-006.json`;
the native proof is `stage50to80-document-v25-native-proof-003.json`.
The accompanying `kennzahlen-monetaer-2110432207005.xlsx` recheck encounters an
Original-opening name-conflict dialog before capture selection. Its historical
unbounded `Anhang 3` plan and this subsequent opening blocker are retained as
separate observations. This workbook remains unverified.

### Discarded input and save candidates before paired rebuilds

`Element or Compound_Analysis_ce18bd19e614.xlsx` completed on Gotham in 205.096
seconds with 70 regions per rebuilt partner and zero recorded differences.
Its raw-input transition contains 3,822,235 XML changes. Earlier preparation
also allocated 3,822,234 provisional cell candidates before opening Excel,
then extended that set with opening/save drift. The paired workflow discards
those candidates before rebuilding and selects its actual capture coverage
from the rebuilt partners.

Preparation now records raw byte identity and retains the pre-save copies.
The existing independent Original-save, raw-input and Default-save XML audits
remain in place, including attribution hashes and change counts. Discovery of
capture regions starts from the rebuilt comparison states. Check Performance's
own candidate discovery remains available to its existing callers.

The focused identity test verifies that different ZIP containers with identical
XML cause zero snapshot reads and allocate no preliminary capture candidates.
The independent per-workbook save-drift test remains covered. All 198 focused
targeted-comparison tests pass.

The fresh native recheck completed in 176.672 seconds with the same 70 exact
worksheet/cell regions per rebuilt partner and zero recorded differences.
All five XML-control change counts match the previous run, including 7,369,132
Original-save changes, 3,822,235 raw-input changes, 3,546,898 Default-save changes
and zero changes in either rebuild transition. Snapshot reads decreased from
20 to 14 while both runs parsed six distinct versions. These sequential runs
include different background work and fresh profile startup, so their elapsed
times provide descriptive observations. A controlled speedup measurement remains
outstanding. The report hashes, exact region comparison and producer identity
are retained in `element-input-controls-native-proof-001.json`; the new run also
retains its working XLSX copies and compressed XML-control traces.

### Legacy notes can keep a uniform background unbounded

For Enron workbook
`a207d201f2b3eaf748a206bc7c9021f09e93c8bcf8bd3d8d216f77aa1e21daf1.xlsx`,
`inputs` stores 80 rows and 1,130 cells inside `A1:O80`. Its legacy relationship
resolves to `xl/drawings/vmlDrawing1.vml`, containing 15 note shapes. The current
uniform-background proof does not qualify this legacy metadata, so the painted
column background extends the content envelope to `A1:XFD1048576`. The launcher
rejects that unresolved whole-grid plan and records an unverified exception.

The saved native snapshots and relationship inventory are retained in
`stage80to90-a207-legacy-note-fallback-diagnosis-001.json`. A future finite-note
proof must establish the complete note template, relationships, geometry,
visibility and cell indicators. Other worksheets in the workbook contain button
controls, which require separate treatment. This diagnosis changes no capture
selection or validation verdict.

### Optional number-format table and duplicate-rule fallback

`liste-extrahaushalte-2023-stand-30-juni-2023-xlsx.xlsx`, sheet `Abgang`,
contains 142 content-bearing cells through row 48 and stored rows through 54.
The v24 native plan allocates 2,304 of its 2,327 measured regions to this
sheet, covering `A1:E1048576`. All 15 duplicate-value rules have unchanged
inputs. The shared-context safeguard instead detects the disappearance of the
last custom number-format table after its unused XF was removed. Retained
native inputs and planning evidence are in
`stage50to80-extrahaushalte-live-diagnosis-001`.

Policy v26 resolves number formats through their referencing XFs as before,
and omits the presence marker of an optional count-only `numFmts` table from
the shared context. Additional table metadata remains significant. A
differential number format without its own `formatCode`, or an unresolved
number-format link outside the supported XF owners, retains the raw fallback.
Used definitions, built-in format overrides and actual applied-format changes
remain covered by their resolved identities and capture candidates.

Two focused tests cover table disappearance, actual applied-format changes,
built-in overrides, unknown metadata and unresolved differential links. All
200 targeted-comparison tests pass. The retained-rebuild regression test
checks the actual `Abgang` case and confirms that its 15 rules produce no
CF capture candidates.

The completed old-policy comparison on Computer Susann takes 3,102.119 seconds
from one native telemetry start/finish interval, with 2,327 regions per rebuilt
partner and zero recorded differences. Capture selection and transport account
for 2,981.271 seconds and image comparison for 53.063 seconds. These are measured
phase values from the retained report. The baseline and full input identities
are retained in `completed-v24-baseline-proof.json` beside the diagnostic files.
The first Gotham replacement attempt stops at an Original-opening name-conflict
dialog. It supplies no pixel verdict.

The fresh source comparison on Computer Susann completes in 60.469 seconds,
with three regions per rebuilt partner and zero recorded differences. All 15
`Abgang` rules retain explicit unchanged-input exclusion receipts. The remaining
captures are `Erläuterung!A1:M29`, `Liste_der_Extrahaushalte !A7553:F7614`
and `Titelseite!A1:I61`. Capture selection and transport take 6.591 seconds;
image comparison takes 0.302 seconds. Original SHA and the complete candidate
ZIP-member inventory match the old comparison. Both complete observations and
their raw evidence remain retained. The producer, identities and measured
times are recorded in `stage50to80-extrahaushalte-v26-native-proof-001.json`.
These sequential runs use the same host with different profiles and background
work, so their elapsed times are descriptive observations.

### White captured surface versus measured zero area

`strafgerichte-2100230217005.xlsx`, sheet `Inhalt`, records
`A129:F246` as a 763-by-35-pixel opaque-white image in the rebuilt Original.
The rebuilt SheetShrink partner measures the same region at zero height and
produces no image. The old verdict reports a rendering-presence transition.
Raw evidence and geometry are retained in
`strafgerichte-white-zero-area-proof-001.json`.

Policy v27 accepts this empty-surface transition only after validating both
measured geometries and examining every retained pixel. Opaque white and
fully transparent pixels qualify. A visible pixel, an off-white value or
partially transparent white retains the conservative difference verdict.
Missing images for positive-area regions remain errors. The report records
`empty_geometry_ignored`, preserves the original rendering-state strings,
image path and measured geometries, and makes no paired-pixel equality claim.

The Atlas carries these proofs through `empty_extent_observations`. Complete
observations with no other recorded difference receive the grey edge-marked
`Empty extent variation` category. Incomplete or differing observations keep
their existing review status. This deterministic category assigns no researcher
review. The legacy study contract recognizes policies v25 through v28 and
permits a captured-to-zero-area exclusion for v27 and v28.

Focused tests include both comparison directions, transparency, near-white
pixels, a single visible edge pixel, missing positive-area evidence and the
actual retained Strafgerichte image. The targeted-comparison suite passes
201 tests, the study contract eight tests, the Atlas exporter four tests and
the Atlas model 19 tests. A fresh full-source comparison on Computer Susann
completed under v27 in 228.540 seconds, with 45 Original and 44 SheetShrink
captures and zero differing regions. The retained `Inhalt!A129:F246` Original
image is exactly opaque white at 763 by 35 pixels. The SheetShrink side has a
measured height of zero. Its `empty_geometry_ignored` decision retains both
rendering states and the available image, with `pixels_compared` false.
`strafgerichte-v27-native-white-zero-proof-001.json` records the exact image
hash and decoded extrema. This is a deterministic empty-surface observation
and assigns no researcher review. Other hosts can still fail to open this
source because of a name conflict, which remains a separate recorded failure.

### Horizontal continuation review evidence

`P EMergy 2018_Latest_2606261350a8.xlsx`, sheet `UEVs`, records 63
different-width captures beyond column 256. Both source variants contain 621
content-bearing cells and their rightmost content column is 19. For every
recorded differing capture, the decoded interior is horizontally constant on
each row. The two images have identical row-color profiles and identical
two-pixel left and right edge bands. Their measured widths and horizontal
origins differ after column metadata cleanup. These observations are retained
in `uemergy-horizontal-continuation-proof-002.json` and
`uemergy-source-geometry-triage-001.json`.

The Atlas supports a grey edge-marked `empty_clip_suspected` annotation with
the label `Suspected empty extent or line continuation`. It retains
`Visual review required`, is bound to the exact candidate SHA, and preserves
the original pixel and geometry verdicts. The evidence does not assign a
researcher review or change capture selection.

### Atlas markings for deterministic exclusions

A sheet with no retained pixel comparison receives the blue-grey shield only
when every selected observation is complete, has no recorded error and retains
its detailed report. Each content-coverage receipt must explicitly classify all
requested candidates as outside the recorded content envelope, with zero
selected regions and grid tiles. Unknown, failed or partially accounted-for
observations keep their unavailable/review state. The label describes that
recorded exclusion decision and makes no pixel-equality claim.

For example, `Figure_8_data_4af3f2ff1f7d.xlsx`, sheet `README`, records one
requested candidate and one exclusion outside its `A1:B12` capture envelope.
The Atlas derives its shield from this receipt. Focused model tests cover a
complete receipt, failed observation, recorded errors, incomplete exclusion
counts, a remaining grid tile and mixed unknown evidence.


### Fixed column width provenance

Policy v28 resolves `customWidth` as provenance when a column has an explicit,
finite nonnegative width and auto-fit is absent or explicitly false. The width,
resolved style, visibility and remaining column properties still participate in
layout equality. Auto-fit, absent or invalid widths and unknown flag values
retain the conservative comparison. The policy retains the v27 blank-surface
contract.

The retained Data.gov case
`weighing-lysimeter-data-for-the-bushland-texas-maize-for-grain-datasets__ce7c7e9f-fab8-41d3-8f89-7f8c64a0da59_c793517044b8.xlsx`,
sheet `2018 W Maize Lys 5-m`, has equal explicit column widths through AJ.
Resident saves add `customWidth="1"` to columns A:D and T:AJ. The former
column-context comparison treated those flags as layout changes. Two otherwise
unchanged literal conditional-format blocks, including H2:J1048576, then
selected 9,014 logical regions. A diagnostic copy removing only fixed-width
provenance flags selects zero conditional-format regions. The complete native
comparison and its raw evidence remain preserved. The diagnostic copies are
excluded from validation coverage.

`retained_maize_fixed_width_flags_avoid_conditional_tail` exercises the original
retained OR/SDR rebuilds through `XML_DIAG_LEFT` and `XML_DIAG_RIGHT`. Unit tests
also retain changed widths, auto-fit, missing/invalid widths and unknown flags.
The fresh source comparison under v28 completed in 276.180 seconds with
263 regions and 73 charts per partner and zero observed differences. The old
v24 comparison completed in 2,191.556 seconds with 3,460 regions and the same
73 charts per partner, also with zero differences. Capture selection and
transport took 1,957.063 seconds before and 111.495 seconds afterward. Image
comparison took 30.626 seconds before and 0.703 seconds afterward. These are
sequential Gotham observations with different background load and fresh
profiles. They establish the retained plans and observed timings, without a
controlled causal speedup claim. `maize-full-height-diagnosis-001` retains both
native receipts, exact rebuilt-file hashes and the isolated metadata experiment.

Microsoft describes customWidth as the flag recording a nondefault or manually
set width. The explicit width remains the column-width value.
https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.spreadsheet.column?view=openxml-3.0.1


### Lossless storage of identical captures

Portable report packaging prefers a smaller lossless WebP representation for
PNG captures whose references all have a completed, identical pixel comparison.
It verifies exact decoded RGBA equality before accepting the new bytes. The
source dimensions are preserved. Captures shared with differing or unverified
findings retain their original encoded bytes. Explicit source-encoding
preservation remains supported. PNG optimization is the fallback for oversized
WebP dimensions, larger WebP output or a decoded-pixel mismatch.

The encoder uses libwebp through the `webp` crate, with lossless mode, method 4,
effort 75, exact transparent-color preservation and near-lossless level 100.
The image crate supplies an independent decoder for the equality check.
Manifest identities address the actual retained encoding. Package copying,
static report serving, live Atlas images and thumbnail generation accept WebP.
Existing portable bundles retain their verified content during copying.

The technical sample `equal-capture-webp-study-002` contains eight size-stratified
identical captures per corpus. Its 24 existing images total 5,625,606 bytes.
Pillow/libwebp method 4, selecting the original whenever smaller, totals
1,126,448 bytes after 2.274 seconds of encoding. Every decoded RGBA image is
identical. This sample characterizes codec behavior across sizes and corpora.
The retained Rust fixture is separately verified through
`retained_equal_capture_storage_encoding_preserves_all_pixels`. Its detailed
Maize dictionary capture decreases from 650,563 to 83,034 bytes. Package tests
cover transparent RGB values, the WebP dimension limit, protected differing
references, repeated retention and verified package copying. The portable-report
suite passes 48 tests plus the separately invoked retained fixture.
