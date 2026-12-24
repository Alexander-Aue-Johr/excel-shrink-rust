# Independent near/far observations for patterned rows

Eight native reference controls completed using runtime80 with the explicit reference command. Each rebuilt both input copies and rendered exactly A57:AZ60 and XFC57:XFD60, independently of production candidate selection. All eight native jobs closed with zero active descendants and all aggregate expected-difference checks passed. This does not qualify a new production exclusion rule.

| Controlled input | Near pixels | Far pixels | Geometry |
| --- | --- | --- | --- |
| Identical pair | Equal | Equal | Equal |
| Pattern type | Different | Different | Equal |
| Foreground color | Different | Different | Equal |
| Background color | Different | Different | Equal |
| Row height | Different | Different | Different |
| Hidden row | Different | Different | Different |
| Column fill and width (mixed control) | Different | Equal | Different |
| Explicit far-tail cell at XFD58 | Equal | Different | Equal |

The column-fill input also gave column30 an explicit width12 where the original used its implicit default. Its far-range geometry difference therefore cannot isolate fill behavior. Preserve this mixed control; do not silently relabel it. A corrected pair with width12 on both sides and only the column style changed was prepared separately under `pattern-column-fill-only-fixture-260-20261202`. Its XML and exact changed-byte checks passed; native execution is still pending.

The far-tail cell control confirms that checking only near the data would miss a real difference at XFD. Any future tail omission must retain explicit cells and style/geometry transitions. Tests at two fixed positions are not proof for every intervening pattern phase, color resolution, zoom or inherited override. Continue the existing conservative patterned-background behavior until those conditions are qualified.

Evidence: local logs `patterned-row-reference-proof-246-20261202.json` and `pattern-reference-region-audit-260-20261202.json`; fixture inputs, per-region geometry and native images are retained in the control directories. No corpus input, production capture policy or human review status changed.
