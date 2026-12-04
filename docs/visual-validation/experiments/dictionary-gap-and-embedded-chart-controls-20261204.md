# Dictionary gap and embedded-chart investigations

Date: 2026-12-04. Local only; no Origin changes.

## HSI dictionary baseline and retained controls

Data.gov `HSI_TB_BayClams_af3a214bee35.xlsx`, case 034349 in general runtime107
lane2, completed in 795.19 seconds without reported differences across 1,536
regions. Native height measurement covers rows 1 through 1,032,210 completely
and finds no changed heights. Four already saved archives were preserved
before the general runner's verified scratch cleanup, with matching source/copy
hashes and ZIP CRC checks. The first two preservation preflights rejected an
incorrect assumption about the launcher process command line; neither created
the destination. The successful attempt identifies the comparison child under
the exact active launcher and binds both process births.

A strict initial structural audit rejected byte equality of the styles parts.
The subsequent style-index-aware audit confirms all other style tables,
shared strings and theme bytes equal. CellXfs differ by an additional format;
indices are normalized only in the diagnostic representation. All 1,288
existing row records match after that normalization. The additional 1,030,922
rows/cells are empty, use default descent, and their cell formats match the
Original's inherited column format. The remaining non-row difference is
column A's format: the Original wraps text; the candidate's column default
does not. Widths match, and stored empty cells preserve the Original's wrapped
format. Therefore global layout equality must not be asserted by ignoring
this column-format difference. No capture-planning exemption is admitted.

Automatic review rejected writing the proposed full-image sparse-plan
counterfactual audit with only `blocked by policy`. That operation was not
retried through another route; no such pixel proof or faster native timing is
claimed. The valid saved-state and structural audits remain separate.

## Corrected Enron embedded-chart findings

Four corrected producer1919 cases (870032, 870034, 870035, 870036) have the same
retained Worksheet image pair on `Competitor Table`, differing by four pixels
at `[520,619,524,620)`. Full-image inspection places this inside the Canadian
Natural Gas pie chart, rather than worksheet cell text. In each workbook, all
ten chart XML parts match across raw and rebuilt states, and no resolved saved
source dependency changes, missing explicit source or unresolved direct formula
were found. All eight separately exported chart pairs on that worksheet refer
to byte-identical retained images. The worksheet-capture difference remains a
raw finding, provisionally rendering-suspected and requiring review.

Case 870026 has eight small chart findings (one to five pixels each). Its nine
chart parts differ across the Excel-save boundary but match between rebuilt
partners; all directly resolved saved sources match. Both images of all eight
findings were inspected by the LLM. This supplies no researcher review or
exclusive causal proof. The earlier raw-only audit2013 incorrectly inherited
a sentence saying saved states were unavailable. Private package0005 retained
them; the later four-state audit supersedes that scope sentence without
rewriting the frozen earlier artifact.

## Evidence

- `J:\deltasieve-work\post-icde2027\paper-aligned\sparse-dictionary-saved-controls-2019-20261204.json` — SHA-256 `5ca69cf345c2ece871f39baae162ca25e5810a64743e87db02ba6eb376764e6c`.
- `J:\deltasieve-work\post-icde2027\paper-aligned\hsi-empty-gap-style-normalized-audit-2023-20261204.json` — SHA-256 `2a6a3840a3a71db19bc09491b50f3624853ea8b6c9a0487d075c491e8811f9ad`.
- `J:\deltasieve-work\post-icde2027\paper-aligned\corrected-enron-five-case-chart-assessment-2040-20261204.json` — SHA-256 `fdbce1963aba49db93ae912696915448f26be3b34ed228a788201cd061d253cb`.
- `V:\deltasieve-work\post-icde2027\corrected-enron-four-state-charts-2036-20261204\summary.json` — SHA-256 `aad0cd6d7cd3dd22d91b0ee5c27a93c6aa253b337b16bbe769b9298722813c74`.
