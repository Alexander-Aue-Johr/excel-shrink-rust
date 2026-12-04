# Fiber workbook: error-expression CF extends the live capture tail

Local investigation, 4 December 2026. Runtime108 remains unchanged; no capture omission is admitted.

The active Data.gov comparison Figure 4 three month exp lung fiber data Gavett 2016 PFT_73f1cde76dfa.xlsx (queue33931, worker2 batch0004) expands fibers per tissue to row1,048,576 although the saved worksheet dimension ends at AY193. Its far-reaching conditional-formatting block contains a single expression rule with formula #DIV/0!, dxfId7, priority7. The saved Original and SheetShrink rule declarations agree. Other CF blocks on that sheet have finite ranges.

Read-only inspection preserved both saved rebuilt workbooks, both pre-save staged workbooks, selection inputs and a bounded live telemetry snapshot under fiber-cf-tail-diagnostic-2371-20261204. These copies bind exact hashes and remain available if ordinary scratch cleanup later runs. They are diagnostic states, not substitute Originals or new validation outcomes.

The unchanged XML/CF/layout selection rules were replayed on these saved states using the isolated source from2367; only chart-sheet package handling differs from the admitted baseline and this workbook has no charts. Offline results show612 cell candidates,17,091 total candidates and16,389 pre-native grid tiles. The far-reaching error-expression rule is captured because format-string-theme-or-workbook-context-changed; it reports zero changed inputs and zero formula-input observations. The blank-tail guard currently accepts only narrow cellIs equality forms and therefore includes the full CF extent. The live native partition separately reports3,075 candidates. These are distinct planning/partition counts, not interchangeable capture totals.

At419 seconds of the current attempt, telemetry still showed an active paired capture batch, capture_success_sequence1140 and candidate_count3075. This is an observed in-progress sample, not the final runtime or total captures. The active comparison has not been terminated.

A possible next rule is to recognize only structurally closed, always-inactive error-expression CF rules separately from input-independent rules that can still apply (for example row parity). Such a rule must retain unknown syntax, active or finite non-error CF, actual cell changes, base formatting, geometry and native guard requirements. The full-tail extent and the CF context fallback both need examination; changing only one may not reduce captures. Native positive/negative fixtures and a repeated real comparison are required before admission. No error-expression inactivity is yet used to waive this case.

## Evidence

- `J:\deltasieve-work\post-icde2027\paper-aligned\fiber-cf-tail-diagnostic-preservation-2371-20261204.json` — SHA-256 `3baf6b05bce3a87b3bf3d887ce29c97e3dfddf0ec07499b83f34c4490b06c78b`
- `J:\deltasieve-work\post-icde2027\paper-aligned\replay-fiber-cf-tail-selection-2372-20261204.py` — SHA-256 `defb1db6950b363ba0cc2ebd6867dcdefe9e2913d3b7f205cc4c8739c48e1465`
- `J:\deltasieve-work\post-icde2027\paper-aligned\fiber-cf-tail-selection-proof-2372-20261204.json` — SHA-256 `7a110d87f3319b5d95447b8805f2af2b9d5f65ccfa229895164663c22ea0db16`

## Isolated candidate and native controls, 5 December

A private candidate based on the exact runtime108 source separates always-inactive errors from possibly active input-independent rules. It recognizes only expression rules consisting of #REF! or #DIV/0!, with at most a leading equals sign and surrounding whitespace. It rejects CDATA, truncated/multiple formulas, operators, unknown attributes, pivots, unknown child content and namespaces. ISERROR, IFERROR, row parity and appended cell references are not accepted as inactive. Changed catalogues still capture. The rule cannot contribute a dxf or stop later rules, so it does not depend on unchanged format/layout context; real cell and layout differences retain their independent capture paths. Existing column, range, namespace and uniform-background guards remain required for tail clipping. Other finite CF blocks still contribute their complete bounds.

The first private build did not compile because a test-only inventory-audit match lacked the new enum case. That source, log and closed failed-job receipt are retained under2373/2374/2375. A new copy2376/2377 adds the explicit inactive-error inventory category. Focused tests then passed43 CF,20 XML-selection and13 content-bound tests. The saved real-pair replay retains all612 original cell candidates while reducing total candidates from17,091 to680 and pre-native grid tiles from16,389 to7. The chart-sheet experiment is not included in this candidate.

The candidate release binary SHA-256 is92c7c3e5969d5842d05b13613f006f91c703f0756aca351e11e448102af00fb2. Runtime files are copied into an isolated directory; live runtime108 and repository production source are unchanged.

Four corrected native synthetic controls all produced paired captures: changing only an inactive error rule's dxf and an empty cell number format yielded no pixels; changing7 to8 yielded49 pixels; changing the error expression to active1 yielded61,470 pixels; wrapping it in IFERROR(...,1) also yielded61,470 pixels. Full retained images were inspected: the lower-priority yellow rule remains visible under the error rule, and the active counterexamples render green. The first fixture set is retained separately: its lower-priority black fill hid the numeric change, so the intended value counterexample was not visually observable. This was an inadequate fixture, not a demonstrated validator miss.

The actual current Original/SheetShrink fiber pair completed in24.0575 seconds with three captures on each side and zero pixel differences. Its envelope ends at row193; six CF decisions explicitly report constant-error-expression-never-applies. This is a private qualification result, not yet admitted corpus evidence. All native and retention jobs closed with zero active descendants.

A separately sampled ongoing baseline had spent1,599.87 seconds with2,239 images per side out of3,075 planned regions per side. Unchanged-throughput linear extrapolation gives2,197.23 seconds total and597.36 seconds remaining at that sample. These are projections, not measured full-baseline time or a general benchmark. The old comparison had not completed or been aborted at that sample.

Production admission and method-gate mutation tests, integration into the maintained source, the required paper/PDF evidence, and a qualified restart of the remaining workload are still pending. Main lane1 resumed its4,608 unstarted assignments on runtime108 after all corrected controls closed; lane2 continues the original long comparison. No public artifacts or Origin refs changed.

Microsoft's [conditional-formatting documentation](https://support.microsoft.com/en-us/excel/use-conditional-formatting-to-highlight-information-in-excel) states that invalid formulas do not apply formatting. The qualification above tests a deliberately narrower concrete error-literal family rather than assuming this for arbitrary formulas.

- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-preparation-2373-20261204.json` — SHA-256 `b2288f218a95b91411a11f327305acfcb3b917513348434cea274b4b73b0ddd3`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-source-stage-2374-20261204.json` — SHA-256 `c51b5c811124b92b48993b37dce5636849f896f455b426cc9425d4950e47f998`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-source-stage-2377-20261204.json` — SHA-256 `48f568b721dde3a6049c479a1cabec51ccd0adfade4ab4b71f0ffe0b9d2e58d6`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-test-proof-2378-20261204.json` — SHA-256 `4a7986dd315dab2807290fd92d6346bd185a488cd140e526de5d9d300e86682a`
- `J:\deltasieve-work\post-icde2027\paper-aligned\fiber-cf-tail-selection-proof-2379-20261204.json` — SHA-256 `a493ce81380eab8f6575c1376eaa06ade713a1a75bd3fcfba3870b18aabfcaea`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-build-proof-2380-20261204.json` — SHA-256 `5926dc7853d2baa8a853be557eb4ff231bd737e3c62d18e9d41e053f4d84957e`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-native-fixtures-2381-20261205.json` — SHA-256 `6ffcd9aa849ef745776343e67fe86b294be829a7e182563359871e96635519c8`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-native-fixtures-2384-20261205.json` — SHA-256 `a4efb007cbbd777c0025364a1e01c229473fb6f54eaa6751777973f04ab5a6af`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-native-qualification-2387-20261205.json` — SHA-256 `8521205d800add08c37c10d8c0e84631239350d8c7e864aa4281d27fa90fe751`
- `J:\deltasieve-work\post-icde2027\paper-aligned\fiber-baseline-live-timing-2388-20261205.json` — SHA-256 `86eafad36ba0299a7deb7f6c5ee9e04e0ce6d808a6bcbaf3b28051a468b65c87`
- `J:\deltasieve-work\post-icde2027\paper-aligned\resume-after-inactive-error-qualification-2383-20261205.json` — SHA-256 `b52ef0793e1b450294bd5f4732a9f5b783a3e827b79a62a10c38fe5792ee0daf`
- `J:\deltasieve-work\post-icde2027\paper-aligned\resume-qualification-prerequisite-update-2386-20261205.json` — SHA-256 `be002c9e0d6fb3b6876866588edc954baedd8a22ed2aa815c5ce094b1a717fa5`

## Local admission, complete baseline, maintained source and papers

The full old baseline subsequently completed:2,349.3516 seconds including retention,3,075 captures per side, zero differences. The actual candidate repeat took24.0575 seconds with three per side. Both native and retention jobs closed, both full portable bundles were independently verified, and Original/candidate input hashes match across runs. The observed case-time ratio is97.66; concurrent corpus/build activity and one observation per configuration preclude a general or isolated scaling claim. Earlier linear projections remain separate.

The pure v109 method gate accepts five actual workflows and rejects32 independently invalid workflow/error-exclusion facts. Its first mutation driver accidentally selected a finite cellIs decision rather than the error decision and failed its assertion; the corrected driver locates the actual reason code and passes. The integrated adapter accepts five v109 plus three legacy observations and rejects six corrupt input/artifact bindings. It preserves all earlier runtime scopes. Runtime109 is locally admitted with binary92c7c3e5969d5842d05b13613f006f91c703f0756aca351e11e448102af00fb2; the nonbinary runtime assets match108.

The five intended maintained Rust files now contain the tested semantic edits. Before integration all four existing files matched the admitted baseline; pre-edit bytes were retained. Integration previews were rustfmt-checked against the frozen tested files after CRLF/LF normalization, preserving other source edits and existing formatting. Two rejected integration preparations changed no repository files (ambiguous repeated test text, then LF/CRLF mismatch); their scripts and preview directories remain. Existing unrelated worktree changes were not staged.

Lane1 closes its28-result prefix and resumes4,580 assignments on109; lane2 closes its206-result prefix, including the complete fiber baseline, and resumes4,507. Same producer1919, resource guards, bounded-owner helper and four shared profiles remain. The original recovery-window clock and all flags are preserved. A frozen138-sample prefix has11 owner-runtime transition flags, all explained by the two checksum-bound admitted capture binaries; no other flag remains in that prefix. Companion observer2398 records both admitted runtimes and their supervisor bindings. This does not establish48 hours or completed stability.

Both local papers now describe the rule, exact file/sheet, complete observed times, boundaries and corrected counterexamples. The6.27MB evidence packet includes six complete native bundles, their inputs, focused source/test evidence, and a standalone verifier. It verifies all122 checksum-listed files and decodes3,082 retained image pairs (16 unique images). The initial paper commit omitted four ignored compiler/test logs; exact forced staging plus index-blob checksum verification corrected this before the local commit was amended. Paper commitac9506f2 includes the complete packet and both named PDFs plus aliases. SheetShrink remains23pages (new paragraph18); DeltaSieve36pages (paragraph15). Every page was rendered, five contact sheets and both changed full pages were inspected. No new layout defect or undefined reference was found; existing title/float warnings and the4.09782pt DeltaSieve bibliography overflow remain. No Origin operation occurred.

- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-method-controls-2390-20261205.json` — SHA-256 `945af96591b90902f6b1ba39c4728a54e6eadc9a38c0520d49f0d39b50dc492b`
- `J:\deltasieve-work\post-icde2027\paper-aligned\runtime-inactive-error-cf-v109-admission-2391-20261205.json` — SHA-256 `3d06db449cd03450b13268f5f4e2b4bdd78736af499127494a9346edc0808c9c`
- `J:\deltasieve-work\post-icde2027\paper-aligned\native-method-v109-integration-controls-2392-20261205.json` — SHA-256 `6471f9e399943a29bc4beefa2570343b204266492031ccf6280202b7ba61cf47`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-maintained-source-integration-2395-20261205.json` — SHA-256 `1d6e9e2e80bbbd341d69fd8bfc6d5884b120c370f87760c2f5397597bff5f0b8`
- `J:\deltasieve-work\post-icde2027\paper-aligned\runtime109-lane1-preparation-2396-20261205.json` — SHA-256 `a45e003ac1ebcabb6532da8ee50b2ddfa07f7bfd08a22e615593abdffaf9929b`
- `J:\deltasieve-work\post-icde2027\paper-aligned\runtime109-lane2-preparation-2399-20261205.json` — SHA-256 `1142eaa81982e475435ff58f6c76947c79eafb0865d502ec5f185c0eb07db4a3`
- `J:\deltasieve-work\post-icde2027\paper-aligned\recovery-runtime-transition-prefix-audit-2397-20261205.json` — SHA-256 `554dc64ca01a15a4ae35990dab6bca19f696e5a026ec542fae48939bbd79a78b`
- `J:\deltasieve-work\post-icde2027\paper-aligned\fiber-completed-time-comparison-2400-20261205.json` — SHA-256 `885b4a7778bbbad91ed20a2f2e9a77c82c0adcf1c10ad5b8eabf23d312250254`
- `J:\deltasieve-work\post-icde2027\paper-aligned\inactive-error-cf-paper-layout-inspection-2404-20261205.json` — SHA-256 `43aa1dc3dd40af0469918fa41eb4ecc5ccfc511b20795cced94a6e05f1e5fbfa`
