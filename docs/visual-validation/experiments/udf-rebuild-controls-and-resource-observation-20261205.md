# UDF rebuild controls and process-resource observation

## Three matched diagnostic pairs

Actual Enron cases5594,9211 and11949 repeatedly failed the explicit180-second
rebuild command. Diagnostic copies replace118 `_xll.AMERB`,1417 `_xll.EURO`
and one `_xll.IMPVOLAB` call per file with SUM. Arguments, formula attributes,
cached values, calculation-chain entries and other ZIP payloads are preserved.
An independent lexical check verified that none of the substitutions changes
quoted string literals. SUM is intentionally not semantically equivalent.

Six ordinary native identity-rebuild controls on admitted runtime112 closed:

| Source case | Original total seconds | Original result | Altered-copy total seconds | Altered-copy result |
| --- | ---: | --- | ---: | --- |
| 5594 | 204.17 | Rebuild command timeout | 34.08 | Rebuilt |
| 9211 | 200.18 | Rebuild command timeout | 38.10 | Rebuilt |
| 11949 | 204.18 | Rebuild command timeout | 30.07 | Rebuilt |

Times include the native workflow, not just calculation. Each successful
identity control observes O and OR; its duplicate candidate is omitted by the
existing identical-input rule. No paired pixel comparison is inferred.
The result associates failure with the replaced expression set; it identifies
neither a specific function nor a missing provider and grants no actual-corpus
verification or unsupported status. The three actual workbooks remain open.

Regular lane1 stopped at a verified boundary after64 successful cases. All six
diagnostic jobs then closed before lane1 batch3 resumed its3720 unstarted
assignments. Lane2 continued throughout. Maximum concurrent comparisons stayed2.

## Resource measurement gap

Inspection found the older system resource feed's owned-process list omits the
new worker names. System RAM/commit and disk samples remain available, but this
cannot support a claim about missing per-process growth observations.
Read-only supplement2821 now binds current112 controller sources to their frozen
summaries/admission, checks PID birth and live ancestry, and samples RSS, private
memory, virtual memory, handles, threads and CPU for their descendant trees.
The first sample captured the private Excel process and preserved a lane2
between-case sample with no descendants. Processes outside these trees are not
inferred owned. Missing historical metrics are not reconstructed. The older
observer clock is untouched; neither sampler proves48-hour stability yet.
No process is stopped or modified by the supplement.

## Evidence

Base: `J:/deltasieve-work/post-icde2027/paper-aligned`.

- `udf-function-only-controls-2812-20261205.json`: `87e9d3cc31563dc2fea6ad7ba0dc709081802e893c89834d4fa5ce978b92e019`
- `udf-function-token-audit-2817-20261205.json`: `c2de2c0d0b6df5cf0064df64e8a780d689735770018b86f69ec6bbb0c4f29073`
- `udf-three-native-pairs-2822-20261205.json`: `0b025c94f24f6a8eb3e9e127c241e85536aa16ee0d9962c1eb0763d3231227d2`
- `regular-queue-r43-membership-audit-2819-20261205.json`: `9397816f83fe5c191e67a00b0a022f82756dd93c50812a0d912b7c7afbaae80a`
- `observe-owned-process-resources-2821-20261205.py`: `0fe5192234e44b44d42b21d7034419f772d8378a2add2d606fa333d7fef073c0`

## Automatic-during-rebuild counterexample

The older COM rebuild helper temporarily enables automatic calculation. This
reopens the earlier calculation-mode hypothesis: common manual staging alone
did not justify ruling it out. A private copy of runtime112 therefore changed
only targeted-diagnosis.js to read the current runtime mode, enable automatic
calculation before fullRebuild, and restore the old mode after completion and
before saving. The production assets were not changed.

Five focused Node tests passed: restore Manual, Automatic and
AutomaticExceptTables before save; do not calculate for a plain save; never
save when Pending fails to complete. These mock tests establish control flow,
not native completion. Microsoft's application API documents runtime mode
control: https://learn.microsoft.com/en-us/javascript/api/excel/excel.application

Five native controls then closed. The known E4 negative completed in48.09s and
the actual corrected E4 pair in46.07s. Independent full RGBA decoding of all18
paired captures confirmed the negative Chart2 still differs by1585pixels and
the corrected pair remains equal. Actual unmodified problem input pairs5594,
9211 and11949 still failed the180-second recalculate command, after212.18s,
204.18s and204.18s total respectively. Thus this particular mode change does not
resolve those failures. The generic host timeout does not establish whether the
mode-setting sync, calculation dispatch or completion polling blocked.

No new production method is admitted, no actual corpus result is credited and
all three cases remain open. The earlier function-only counterfactual still
associates the failures with the replaced expression set without identifying a
single function/provider. After every experimental job closed, ordinary
runtime112 lane1 batch4 resumed3709 unstarted assignments. Lane2 continued.
Raw observer flags for the unadmitted private asset path remain in the history;
they are not silently treated as a completed clean stability interval.

- `automatic-rebuild-runtime-candidate-2827-20261205.json`: `33d8a4b5c86e9b34e12e7bbb97cd8d99becd6a63ad956c0cf7be9ea0944c5059`
- `automatic-rebuild-candidate-tests-2829-20261205.cjs`: `5f28782e69989b3f8994d17447fea33031970aea002060e84b2fea4e610aeeb2`
- `automatic-rebuild-native-proof-2832-20261205.json`: `cfe419283beff46a0bcea9da5117801cd2e25eec4d4391e5d0c37a99895fcd4a`
