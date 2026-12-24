# Patterned inherited rows retain wide capture bounds

Case17851, Enron workbook `8e22a00d5bae5f31313915dc3561811241f7ebf13554144a3fb5e1b493e4f3a2.xlsx`, completed runtime80/policy69 with777 captures per lane, zero detected differences,365.267seconds overall and332767ms selection/transport. The retained report stores a limited receipt subset; counting that subset is not the capture total.

`PG&E Corp.  ` accounts for771 selected regions and2048 selected grid tiles. Its XML declares columns21–16384 with a font-only style468. That column record alone does not explain safe background qualification: inherited row style495 uses fill8, pattern `gray0625`, on rows58–63 and72–78 in both source packages. These patterned rows paint beyond serialized cells. Both sources have653 stored value/formula element cells; equal counts are not value equality.

The `VisualBounds::finish_background_bands` supported-style predicate requires all inherited visible fills to be recognized plain solid fills. `gray0625` fails this predicate. This is a demonstrated independent rejection for the source inputs, not an exhaustive runtime trace of all private open/save/rebuild states, which were cleaned after successful retention. Native hidden-note qualification was successful and therefore is not evidence that these repeated full-width backgrounds were qualified.

Do not treat the patterned region as empty, and do not generalize plain-solid background omission to it. A possible future optimization is to prove equivalence of the repeating pattern with explicit checks of resolved colors, pattern type, row geometry, visibility, column overrides and native pattern phase. It needs fixtures with changed pattern/colors/heights/overrides and captures beyond the finite content region before admission. No new rule or policy was installed here.

Evidence: local logs `case17851-wide-capture-source-audit-243-20261202.json`, `case17851-legacy-objects-audit-243-20261202.json`, `case17851-inherited-style-audit-243-20261202.json`, `case17851-background-guard-census-244-20261202.json`, `case17851-patterned-row-blocker-244-20261202.json`.
