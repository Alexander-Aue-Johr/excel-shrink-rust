# Sparse-pixel rendering triage

The 17-workbook-sheet review entries contain 24 image pairs. Measurements use
decoded pixels at native resolution, without scaling or registration. Eighteen
pairs contain only sparse grayscale changes: 1–82 differing pixels, maximum
grayscale delta 36/255, and largest eight-connected component of eight pixels.
Six pairs do not fit this description; they include shifted labels, stronger
connected differences, or changed image dimensions. These are measurements,
not researcher review decisions or proof of rendering causality.

An illustrative candidate rule requires unchanged dimensions, no alpha changes,
at most 0.01 percent changed pixels, maximum channel delta 40, and connected
components of at most three pixels. It selects 13 pairs, rather than all 18
grayscale pairs. These thresholds have not been calibrated for production.

Six constructed controls test the rule's boundary. A removed black single-pixel
marker, removed black 2-by-2 marker, and alpha-only change fail the rule. A
removed faint single-pixel marker (gray 221 becoming white 255) passes it, just
as a small shading change does. Therefore sparse, low-contrast differences can
support a deterministic *rendering candidate* label but cannot establish that
no chart content was lost. Even a high-contrast change does not by itself prove
a transformation regression: label placement can vary between exports.

Production classification must retain the original findings and evidence.
Matching XML dependencies and same-input repeated captures can strengthen an
assessment but must not silently waive changed chart-source number formats or
row-default fonts. A researcher-reviewed label requires an actual review; none
was assigned by this experiment. No production comparison or capture rule was
changed, and no existing review page or feedback draft was replaced.

Local evidence under `J:\deltasieve-work\post-icde2027\paper-aligned`:

- `review17-pixel-components-3993-20261207.json`: all 24 native-resolution
  measurements and illustrative candidate limits.
- `review17-gray-difference-summary-3994-20261207.json`: descriptive grayscale
  grouping, independently of the stricter candidate limits.
- `pixel-rule-negative-controls-4024-20261207.py`: reproducible constructed
  controls. These are synthetic interventions, not native Excel fixtures.
- `pixel-rule-negative-controls-4024-20261207.json`: six checked outcomes,
  source-measurement hash and script hash. The deliberately demonstrated
  false-positive prevents treating this rule as a no-regression certificate.
