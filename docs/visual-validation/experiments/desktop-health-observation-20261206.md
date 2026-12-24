# Bounded desktop-health observations after reboot

The local validation currently uses one native runtime112 worker. The second lane remains stopped after a desktop-health watchdog requested safe workbook-boundary stops when DWM stayed above80 percent of one logical CPU core for30 seconds. This is not80 percent of the whole16-core machine. WSLService is disabled and stopped; observed samples contain no VmmemWSL process. These observations do not establish that WSL caused the earlier DWM load.

The local watchdog samples every five seconds and requests boundary stops for sustained DWM, system CPU, available-memory or WSL pressure. Native job guards independently enforce RAM, commit and disk reserves. Thresholds were not relaxed during one-lane resumption.

A small UTC-dated JSONL history now records one observation per minute, in addition to the current snapshot and bounded recent window. It records free disks, system CPU, DWM CPU, available RAM, active controllers, controller handles/memory, descendant process count and aggregate descendant resources, and the shared profile-slot count. Process-exit races are skipped explicitly. Summed resident bytes can count shared pages more than once; they are an observation of process working sets, not exclusive physical-memory ownership. On Windows, psutil vms is recorded as committed bytes. The first DWM sample after monitor restart has no prior CPU delta and must not be interpreted as measured idle time.

Observed smoke check: the minute record included the live controller and27 sampled descendants, four shared profile slots and a parseable JSON line. The error log remained empty. This establishes that sampling runs, not multi-day stability. The required48-hour observation remains outstanding.

Local entry point: `I:/deltasieve-work/dwm-trace-analysis/Watch-ValidationHealth.py`. History: `I:/deltasieve-work/dwm-trace-analysis/validation-health-20261205/minute-observations-YYYYMMDD.jsonl`. The previous monitor source is retained as `Watch-ValidationHealth.before-minute-history-2988.py`. The change also replaces a deque-length-based recent-window flush with a monotonic60-second interval, avoiding repeated half-megabyte rewrites after the deque reaches capacity. No native capture method or verdict changed; nothing was published.

## First hour and actual WebView profile bindings

Observation3040 covers63 minute samples over61.6 minutes. The shared slot count remains four. The live controller has291–296 handles and19.6–20.6 MiB committed private memory across these snapshots; WSL is absent. These bounds describe the controller, not an assertion that all child processes use only20 MiB.

A separate passive process snapshot confirms two actual WebView browser roots using `slot-000/private/EBWebView` and `slot-001/private/EBWebView`. Their lease markers identify distinct Original and transformed sessions under the same current paired host. Both marker owner-start times agree with the live process creation time to within one millisecond. Slots002 and003 have no in-use marker. Unrelated Windows and WhatsApp WebViews were observed but not controlled. Process/lease sampling is not atomic; the evidence is a snapshot, not a proof against every race.

Packet: `J:/deltasieve-work/post-icde2027/paper-aligned/current-profile-runtime-observation-3040-20261206.json`. The48-hour qualification remains outstanding. The one-worker controller continues to run with the frozen native runtime and existing reserve thresholds.
