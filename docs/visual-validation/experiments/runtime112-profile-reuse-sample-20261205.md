# Sampled reuse of four WebView profiles

Audit2846 freezes 108 observer samples spanning 1.804 hours. The samples record
352 distinct leases and 180 distinct owner PID/birth pairs across exactly four
slots. Slots000 through003 contain 90,91,90 and81 distinct leases respectively.
All occupied profiles have a confirmed owner birth at observation time. No
lease changes its slot or owner identity across the sampled records, and no
sample contains more than four occupied slots.

This exceeds the former 128-allocation frontier in sampled lifetime count
while retaining four physical slots. Sampling cannot rule out every transient
between observations; cross-process safety also depends on the separately tested
lease protocol. This is not a completed 48-hour stability result.

Twelve flagged samples retain both original runtime-transition/unqualified-owner
flags. Each is bound to the exact frozen private automatic-rebuild experiment,
its recorded resident session under the case directory, and the closed receipt's
execution time interval. The private manifest and launcher hashes are checked.
Those flags are not deleted, renamed to success or used to admit the experiment.
The failed experimental mode change remains unadmitted.

The immutable gzip snapshot is retained on I:. The original observer continues;
its later data and original clock are untouched. The bounded audit exited zero
with no active owned process. Both regular workers remain in progress.

Evidence base: `J:/deltasieve-work/post-icde2027/paper-aligned`.

- `profile-reuse-sample-audit-2846-20261205.json`: `fbeb43bb2824d0b17c704df80b28e1e9ae0597ea3497a0e2c41b1c3fd6fd4f08`
