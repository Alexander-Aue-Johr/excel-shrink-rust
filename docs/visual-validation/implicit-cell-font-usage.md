# Implicit cell coordinates in original font-use analysis

The font-use prepass records explicit font references, not a worksheet's complete
cell grid. An unstyled cell contributes no explicit font witness. A styled cell
with content can contribute its raw font identifier without a coordinate. Only an
empty styled cell needs a validated address to create a preservation anchor.

This distinction is required by two real Data.gov workbooks. Their worksheet XML
uses implicit cell addresses. The first, `cstove-spectra_53efde5d31e4.xlsx`, has no
explicit cell styles. The second, ending in `de117b18eb1a.xlsx`, contains fifteen
styled numeric cells with implicit addresses. The original v55 prepass rejected
both before producing an output.

The extension does not infer a coordinate or modify cell serialization. The
ordinary cleanup continues to preserve cells it cannot address. Explicitly styled
empty cells without an address remain unsupported by the prepass rather than
receiving an invented anchor. Malformed explicit styles and out-of-range addresses of explicitly styled cells
retain their guards, as do incomplete XML and the existing CDATA handling.

Raw font identifiers remain distinct. A content witness discharges an empty
witness only when the enabled cleanup cannot remove content; otherwise all
selected empty witnesses remain protected. Row or column inheritance alone does
not supply an explicit content witness.

Local v63 qualification completed: 322 core and 41 pipeline tests passed. Twelve
preservation controls retained every prior v55 ZIP part payload and had zero
original/output cell-content differences. Both real retries completed with
byte-identical original/output files; existing native original full-rebuild
controls are reused, with no new paired pixels claimed. The intermediate v62 build
handles unstyled implicit cells only: it reproduced a byte-identical output for cstove and still
rejected the second input's styled implicit cells. It is not admitted for corpus
production. No published artifact or active corpus input was replaced.
