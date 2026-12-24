# PFAS interactive Excel memory pressure - 2026-12-02

Status: operational observation; cause unresolved. Local draft, not published.

## Observation and limits

A point-in-time psutil sample of the separately opened PFAS Excel session (PID 24112, creation epoch 1796114475.2028935) reported **63.348 GiB private allocation and 62.888 GiB resident working set**. This is a measured sample, not an established peak or an allocation breakdown. The raw sample was displayed in the investigation tool output; it was not saved as a standalone receipt before the process ended. No exact sampling timestamp or byte count is claimed here.

The window identified `PFAS Universe Supplemental A Data_final_e0b539a99ca4.xlsx`. The original ZIP is 37.489 MiB, with 289.525 MiB total uncompressed members. Neither size explains the observed Excel allocation by itself. A memory leak, calculation cache, rendering allocation, or add-in contribution has **not** been established; no memory dump was captured.

This protected interactive session predated the current comparison controllers and was not a worker-owned descendant. The investigator did not terminate it. It subsequently disappeared; the actor and cause are unknown. Available host RAM recovered to approximately 71 GiB. A later Excel session has a different PID and creation time and must be treated independently.

A separate active comparison process-tree sample totaled approximately **1.426 GiB private allocation**, including Excel and WebView descendants. This is also a single sample, not a representative benchmark. Do not attribute the interactive session's 63 GiB allocation to that comparison.

## Operational effect and response

The host became slow. Comparison concurrency was reduced from six to two, the incomplete background Atlas build was stopped, and resident memory guards subsequently stopped the remaining work. Failed cases 14599, 14600, and 14771 were retained as resource failures, not visual regressions. One receipt reported 8124 MiB available physical RAM against the required 8192 MiB reserve.

The 12 GiB native job limit covers owned descendants; it cannot bound a separately opened Excel process. Shared physical-memory and commit reserves protect against this external pressure. The continuous observer records host availability and owned descendants; it does not supply continuous attribution or a peak for this interactive Excel session.

A runner classification defect was corrected so the explicit resident resource-guard exit stops the lane on its first occurrence. Input-bound retry authorizations preserve the failed attempts and require closed ownership before requeueing. Recovery initially used one comparison worker; a second was subsequently resumed after host memory recovered. This is not a controlled scaling benchmark. No foreign Excel process or registration was removed.

## Follow-up

If this recurs, capture timestamped PID-plus-creation-time measurements of private allocation, working set, host availability, and owned descendants before intervention. Record workbook/open/rebuild/capture milestones. Establish the allocation source before claiming a leak or changing capture policy. Keep this incident in the code repository's operational experiment log; a paper-level causal or performance claim requires reproducible evidence.

## Subsequent observer review

The later read-only review of the continuous host-resource log found a lowest recorded available physical memory of 407.0 MiB at 2026-12-02T13:02:44.358604 (host local time). Available commit in that same sample was 915.5 MiB. The sample listed 0 active comparison controllers. This host-level measurement does not identify which process held the memory. The operational investigation links it temporally to the pressure event, without claiming continuous per-process attribution.

## Earlier owned PFAS comparison

A separately retained completed paired comparison of the same original PFAS A workbook (case 10206, native policy v65) recorded a peak of 6.374 GiB committed memory for the whole owned job and 4.446 GiB for its largest process. Its native job ended with zero active descendants and eight worksheet image pairs without detected differences. These are committed-byte job counters, not working-set measurements or a controlled reproduction of the interactive session. They do not explain its 63 GiB allocation. The later producer output is covered only through its separate identical-ZIP-payload reuse certificate. The exact receipt binding is in `pfas-owned-native-memory-reference-153-20261202.json` in the local validation log directory.
