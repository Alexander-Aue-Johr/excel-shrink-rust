# Form control blocks narrow capture qualification

Status: measured operational case; no capture exclusion implemented. Local draft.

## Completed case

Enron workbook `f71c947e670fddb47c5cf3f73ecdc9d541294b0cee5e7f31240a0e9d7d1240dd.xlsx`, case 15811, completed in **212.75 seconds** with no detected differences. Both native and retention jobs exited successfully with zero active descendants. The paired run captured 409 worksheet regions and one chart per side. Of these, **384 worksheet regions** belong to **Bid vs. Award**.

Its planned envelope spans A:XFD through row 238. The original worksheet dimension is A2:BI238; the wide planned envelope is not evidence that data occupy the entire sheet. Row-height checks for this worksheet were complete and found no differences.

## Why the narrower object bounds were unavailable

The worksheet contains a combo-box form control. Its package combines DrawingML `AlternateContent`, a VML fallback, and a `ctrlProp` relationship. The control properties link `$F$185` to the list `$B$185:$B$194`. The DrawingML name is `Drop Down 9`; its hidden attribute alone does not establish that the VML control is invisible.

The supported closed line, PDF-icon and note qualification families reject this combination. The native receipt records those reasons explicitly. The four checked drawing/control/worksheet-relationship parts are byte-identical between original and SheetShrink input. That does not prove equal rendered placement after layout changes, and therefore is not sufficient to bypass capture.

The retained receipt includes actual operation timings. Per-lane operation durations overlap and must not be added as wall time. This case was allowed to finish; 212.75 seconds is an observed duration, not an extrapolation.

## Next safe optimization

Investigate a separate closed form-control qualification: resolve matching DrawingML/VML/control-property records, visibility, anchors, linked cell and list-source dependencies. Test rendered positive and negative fixtures, including layout changes and mismatched fallback records. Do not broaden note qualification to arbitrary relationships or ignore all controls because source XML matches.

No capture rule, native runtime or visual verdict was changed by this investigation. The exact input/report hashes, closed-job counters and timings are recorded in `case15811-form-control-capture-cost-investigation-160-20261202.json` in the local validation evidence directory.
