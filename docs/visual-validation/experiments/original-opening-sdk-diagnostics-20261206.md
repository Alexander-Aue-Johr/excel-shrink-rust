# Original-side repair-dialog investigation

The retained-failure audit 3728 verified 222 source artifacts for the 136 open problem/scope cases. Namespace and relationship census 3765 then inspected seven Original-side repair-dialog inputs outside the 127 calculation-chain ambiguity candidates. None had missing internal relationship targets, stale content-type overrides, or duplicate ZIP part names in the checked scope. Six had no duplicate worksheet IDs; the seventh, Enron `d2bdcac7…0fab.xlsx`, repeated sheet ID 2 but contained no calculation chain. They remain open.

## SDK observations, not native causes

An isolated .NET 8 diagnostic uses the official [Open XML SDK 3.5.1 package](https://www.nuget.org/packages/DocumentFormat.OpenXml/3.5.1) and [OpenXmlValidator](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.validation.openxmlvalidator?view=openxml-3.0.1), targeting Microsoft365, read-only, with a 200-issue limit and per-document cancellation. It is not a production dependency. Package sources are restricted to NuGet.org and exact resolved dependencies are locked. Source, application/library binaries, lock file and output hashes are recorded in 3771. The owned build and schema jobs closed with no active processes.

The valid minimal workbook had no SDK errors. An invalid integer sheet-ID fixture and a duplicate sheet-ID fixture were both detected. Every immutable Original and its working copy retained its input hash after the SDK run (3770).

| Original workbook prefix | SDK-reported property | Worksheet part |
| --- | --- | --- |
| 0380f887 | verticalDpi=0 | sheet1.xml |
| 5b403bb7 | horizontalDpi=0 | sheet3.xml |
| 87987fed | verticalDpi=0 | sheet2.xml and sheet3.xml |
| cbd501f8 | verticalDpi=0 | sheet1.xml |
| d9f6ee7d | verticalDpi=0 | sheet1.xml |
| eaaf091d | verticalDpi=0 | sheet1.xml |
| d2bdcac7 | repeated sheetId=2 | workbook.xml |

These are schema/semantic findings, not proof of what caused Excel's dialog. Schema nonconformance alone does not establish that Excel cannot render an input or justify excluding it. No workbook has been marked validated or unsupported from these diagnostics.

## Counterfactuals and native follow-up

Preparation 3772 removes only zero horizontal/vertical DPI attributes in six copies. In the seventh copy, which has no calculation chain, it changes only the repeated workbook sheet identifier to a fresh unused identifier. All other ZIP-member payloads remain identical. Namespace/parent-aware Expat offsets constrain the patches; a CDATA string and foreign-namespace pageSetup lookalike remain untouched. Repacked partner archives preserve all member payloads. None replaces a frozen corpus original.

SDK controls 3773 report no remaining SDK errors in the seven edited copies or the 300/600-DPI fixtures; the zero-DPI fixture remains detected. Native opening and print/screen equivalence are still unproved.

Input plan 3776 separately retains frozen-byte and matched-repack phases. The unchanged-XML baseline is repacked with the same writer as the edited copy so a ZIP-container or source-file-context effect is not automatically attributed to an XML edit. The prepared runner 3775 accepts one named case and one phase: raw-frozen, raw-before, fixed, or raw-after. Raw-before/after use the matched-repack baseline; fixed uses the metadata-edited pair. A reproducible before/fixed/after sequence is still required for causal interpretation. Nothing runs automatically from this preparation.

The native runner requires the exact current500 and calculation-chain control supervisors to have finished, all 500 Native/retention receipts to be closed, a quiet health window, free usable profile slots, unchanged quarantined markers, and runtime117 admission. It uses the qualified owned-native-job guard and strict recovery publisher. Health/admission controls 3777 cover WSL, stale/foreign telemetry, sustained DWM pressure and refusal while the actual current500 is live. Normal workbook failures are recorded only with a real Original-side opening repair dialog; unexpected failures require inspection. No human-review label is assigned.

## Diagnostic correction

Preliminary local-name-only census 3767 incorrectly counted six DrawingML anchor row elements in three inputs as worksheet rows. Namespace-scoped audit 3768 supersedes those row flags: it found no explicit row-index violations in SpreadsheetML sheetData. This was an investigation-script issue; no production parser, workbook, capture plan or coverage status changed.
