# Closed sheet/cache name-dependency fixture

Synthetic workbook generated locally with openpyxl and explicit OOXML additions.
It contains two worksheets, one redundant print alias, a two-member shared formula,
SUM/IFERROR expressions, one typed x14 conditional-formatting reference-error
expression, and its separately owned literal external-cache catalogue. The cache
locator uses the reserved `.invalid` hostname. The navigation placeholder is a
saved opaque label; neither locator is followed by the inspector.

The companion tests reject explicit named dependencies, malformed shared members,
unowned conditional-formatting expressions, cache redirects and ambiguous labels.
The fixture does not establish formula values or capture equality by itself.

Actual isolated native equal/value controls and independent source/pixel checks
are recorded in the local `owned-sheet-cache-native-independent-audit-20261217-4887`
evidence. The real Verkehrs case additionally contains overlapping shared master
rectangles. Those are not repaired or interpreted as missing-cell values; every
explicit master and other formula must independently close its name dependencies.
