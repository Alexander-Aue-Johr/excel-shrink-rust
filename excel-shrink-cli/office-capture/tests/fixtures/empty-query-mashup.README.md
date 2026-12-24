# Empty-query alias fixture

`empty-query-mashup.xlsx` contains artificial worksheet values (10 and 20), a
bar chart, a built-in print area and one unused plain `Print_Area` alias. Its
three custom XML parts are the exact observed empty-query bundle qualified by
the local native controls on 2026-12-17. The M section contains only
`section Section1;`; it has no query or function body.

SHA-256: `35bf603ece9e76b82132f938579349dc670e2827bab6c97ad5ab5683a52f18c1`.

The portable package tests exercise the known bundle, changed payloads, unknown
custom XML, duplicate ownership and another datastore consumer. Native controls
separately compared an unchanged pair and an intentional value change, detecting
the latter in both the worksheet and chart. The fixture alone does not establish
native rendering, arbitrary M-code safety or corpus coverage. The permission
binding is preserved as an opaque, pinned byte sequence; it is not decrypted or
authenticated.
