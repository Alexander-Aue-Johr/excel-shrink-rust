# TAB-16: a full-height conditional-format extent blocked by unqualified shapes

Status: diagnosed conservative capture expansion; no new omission rule admitted. Local draft, not published.

## Closed native observation

Destatis `kennzahlen-nichtmonetaer-2110431227005.xlsx`, case 17882, completed with 1,731 worksheet image pairs and zero detected differences. The native operation took 1,094.133 seconds; the complete attempt including retention took 1,123.233 seconds. Both native and retention jobs closed with zero active descendants. These timings describe this attempt, not a controlled optimization comparison.

The original SHA-256 is `237f7a380fb26bcc810ea693a0aaf23cb24adb46a191d89d74a32ac15a5cc6ad`; the candidate SHA-256 is `a73c92778e3812333081417c1134c474295a248ff7917401e71e30fbff9df5ed`. The receipt and complete source drawing census are bound in `case17882-closed-drawing-census-273-20261202.json` in the local validation log directory.

## Why planning reached the last row

TAB-16 (`xl/worksheets/sheet28.xml`) has a conditional-format block on `L1:Q1048576`: `cellIs`, operator `equal`, formula `TRUE`. The original-rebuilt and SheetShrink-rebuilt state audit found this rule in both saved workbooks. It requests a red font and background through differential format 0.

The existing `conditional_formatting::blank_tail_inactive` implementation already recognizes the supported Boolean literal. Boolean support is not the missing feature. In `xml_changes.rs`, this proof also requires `uniform_background_supported`. An unqualified worksheet drawing makes that prerequisite false. As a result, the full conditional-format application rectangle contributes to the finite capture extent, despite the supported inactive-on-blank rule. This is a conservative coupling, not evidence that all those blank rows changed visually.

The native object qualification for all four states rejected the drawing: the closed horizontal-line parser reported an unsupported namespace, while the independent PDF-icon and note families did not match. Merely accepting the namespace would be insufficient: these objects also fall outside the supported horizontal, zero-height geometry family.

## Complete source drawing census

The complete original and candidate `xl/drawings/drawing27.xml` payloads are byte-identical (22,144 bytes; SHA-256 `e74f8684a0c324b5818d2a097ee011181818e2a08307613b7f3af6923bf29354`). Each contains 16 two-cell anchors: 15 `rightBrace` shapes and one `bevel` shape. The highest stored destination row is 2736, zero based, far before the final worksheet row. The bevel contains the text “Zum Inhaltsverzeichnis” and a hyperlink. Source anchor positions alone do not prove native painted bounds, resolved style effects, text clipping, or resaved-state correspondence. The temporary resaved archives were already removed after verified retention; their earlier bound audits remain available, but this complete census is explicitly of the source pair.

## Required qualification before reducing captures

Prefer extending the existing independent object-bound qualification with a small closed family only if native controls substantiate it. The family must validate every shape, namespace, relationship, preset, transform, stroke, style effect, text-overflow property, and extension it accepts. It must compare the complete native inventory against XML identities and use a padded envelope containing both stored and native geometry in every compared state. Unknown effects, rotation, text overflow, group shapes, external relationships, or unresolved styles must retain the conservative path.

Controls must include identical shapes; moved or resized braces; altered stroke or fill; changed bevel text; overflowing text; shadow or glow effects; unknown extensions; extra objects; and a conditional-format rule that really does affect blank cells. Mutants must be captured where their ink changes, including near the proposed envelope boundary. A broad independent reference capture must test the actual workbook before any reduction is admitted. Finally repeat the actual workbook and compare capture count and elapsed time, preserving this 1,094.133-second baseline. Do not waive drawings because their XML is unchanged, and do not infer ink bounds from anchors alone.

An alternative is to separate the conditional-format inactivity fact from object coverage, but only if the object fallback independently covers all potentially visible object ink. Removing the shared guard without that proof would lose the safety invariant. No production code, policy version, coverage credit, or visual-review verdict was changed by this investigation.
