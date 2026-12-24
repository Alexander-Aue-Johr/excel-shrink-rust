# Empty-fill apply flag qualification

Status: v61 qualified for local production, with the additional chart observation
below retained for review. Existing production workers keep their pinned v58
runtime until a normal batch boundary. The intermediate v60 build is unadmitted.

The NFRL Composite Floor Test No. 2 workbook contains a worksheet with
1,006,807,349 XML bytes. Its v58 comparison failed while requesting another
5,100,273,664 bytes inside the bounded job. System RAM and commit were still
well above their reserves. The failed attempt remains open.

In a 256 KiB sample, 5,649 numeric cells use raw cell format 37. Excel saves those
cells with format 36. The relevant format definitions differ by `applyFill="1"`;
both the explicit cell format and its referenced base format use fill zero.
That fill is explicitly `<fill><patternFill patternType="none"/></fill>`.
A reduced fixture carrying the complete real style tables reports one format
change. A private diagnostic removal of those redundant flags reports none.
This diagnostic is not itself a native visual proof.

Microsoft distinguishes the flag's editing-inheritance behavior from the current
stored fill. A true flag preserves the explicit fill when the named style later
changes; a false or omitted flag permits that later edit to propagate. See
[the Excel implementation notes for xf](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/68362a4b-5589-4504-b566-e8154dce1de3).
The qualification concerns only the current saved/rebuilt rendering. It does not
claim equivalence after future named-style edits.

The v61 guard removes the flag only from comparison-local cell-format bytes,
after the ordinary style-table and component-link guards succeed:

- The stylesheet has the standard namespace and only the known root metadata.
- The explicit cell fill and the referenced base fill both explicitly use zero.
- Fill zero has exactly the supported empty pattern shape, without colors,
  extensions, extra attributes, or non-whitespace text.
- The cell's flag is `1` or `true`, and relevant attribute lists are unique.
- The referenced base format still contributes its full identity to the cell key.

Unknown roots, foreign bindings, painted fills, differing base fills, unsupported
format structures and unqualified flags retain the conservative representation.
The input XML is never rewritten. Snapshot statistics record
`redundant_empty_fill_apply_flag` once for a qualified parsed stylesheet version,
not once per cell or cache lookup.

The qualification proof covers nine native comparison controls, the real NFRL
pair, the earlier chart-format and row-font controls, a deliberately painted-cell
negative, and two independent fixed-area native observations. There are also
four real-style-table inspections and 270 passing targeted tests. NFRL completed
in 754.6 seconds with four regions per partner and no reported differences. Its
owned job peaked at 3.50 GiB. Two captures use the existing blank-margin rule:
their complete common prefixes are byte-identical RGBA pixels and their extra
right strips contain no visible nonwhite pixels. Whole-PNG equality is not claimed
for those two observations.

One Enron positive-control observation on `sigF(T) plot` had different export
dimensions (966×590 and 976×637) despite equal reported native geometry. The exact
input repeat was equal. This additional finding remains `Visual review required`;
its cause has not been exclusively established and it was not suppressed to make
qualification pass. The native exporter is byte-identical to v58. A frame-stability
improvement is under investigation and has not been implemented.

The failed v58 allocation and v59 opening-timeout attempts remain separate from
the successful NFRL result. The failed allocation attempt is not a completed
timing baseline. Immutable local proof and admission files are named
`empty-fill-v61-native-qualification-proof-20261201.json` and
`runtime-empty-fill-identity-v61-admission-20261201.json` in the local work ledger.
