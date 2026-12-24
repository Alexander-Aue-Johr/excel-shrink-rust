# Dashboard background capture cost

Workbook: `2019_usitc_fevs_results_report_f6529cde5c2f.xlsx`, current native case 15606. The closed comparison took 312.35 seconds and retained 646 worksheet pairs and six chart pairs. It reported 639 changed worksheet contexts.

The native height checks found real tail-row changes: DASHBOARD rows 195 and 196 changed from 12 and zero points to 12.75 points; DASHBOARD-Trending rows 128–130 changed from 15 to 12.75 points. The current SheetShrink output ends the serialized rows of both sheets at row 127. This is not a claim that the visible dashboard data changed.

Exactly 638 changed contexts match a solid RGB(89,89,89) surface with a one-pixel white top/left export border. Fourteen distinct image files cover all 639 contexts. The remaining context, DASHBOARD-Trending A1:BL256, contains the dashboard; its common image rectangle is exactly pixel-identical and the exclusive lower strip contains only the gray surface and white edge. Both previews were inspected. Raw observations remain Visual review required; no researcher review or workbook-wide visual waiver is inferred.

The capture-planning reason is a conservative drawing boundary: the mixed drawing family does not qualify under the closed line, PDF-icon or note templates. The source includes grouped shapes, pictures, charts and connectors. Finite background sampling is therefore disabled. Native height changes select full-width boundary rows, which expand into many background tiles. The full-sheet envelope is not a full-grid pixel capture.

Relevant code: `heights::Check::compare`, `staged` native height selection, `visual_bounds::finish_background_bands`, and worksheet object qualification. A safe optimization needs a supported drawing family with finite overflow bounds, complete object census, source/style dependencies and native positive/negative controls. Finite conditional-formatting areas or gray sample images alone do not justify skipping unknown drawings. No capture policy or SheetShrink producer changed in this investigation.

Machine-readable source/package/image measurements remain in `J:/deltasieve-work/post-icde2027/paper-aligned/case15606-uniform-background-extent-investigation-20261202.json`.
