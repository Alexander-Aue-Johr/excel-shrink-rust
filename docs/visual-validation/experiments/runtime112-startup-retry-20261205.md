# Actual startup timeout retry under unchanged runtime112

Enron `cc64020f7769834012f6e787905245a2752e29f9085f667aa3a502244f5d27d9.xlsx`
failed regular lane1 batch4 case25368 at the 180-second open_batch deadline.
Both native Excel processes existed, but their launcher metrics contain no
Office.js heartbeat or completed startup duration. The final launcher message
“session finished during workbook startup” follows the parent timeout and is
not evidence of an earlier independent cause. Both owned process trees closed.
The workbook and transformed copy are small; no unsupported status is inferred.

Private case899901 retries the exact same original and transformed input bytes
with unchanged admitted runtime112, unchanged profiles policy and no cache purge.
It completes the ordinary workflow in 30.08 seconds. Independent full RGBA
decoding confirms its one retained image pair is equal. Native and retention
jobs return zero with no active processes. The failed attempt remains intact.

This establishes successful retry, not an exclusive explanation of the startup
failure. The result requires explicit cohort mapping before matrix credit.
Regular lane1 batch5 resumes3645 unstarted assignments after the one-case retry
closed; lane2 continues. No production source, reserve or deadline changed.

Evidence base: `J:/deltasieve-work/post-icde2027/paper-aligned`.

- `startup-retry-inputs-2866-20261205.json`: `bf03c3a94a7a79feebab275925c382bda42d9d91606ea2dd11ad85b268c9e0b1`
- `startup-retry-native-proof-2869-20261205.json`: `83d3c2007f09eb445a48b3c9d1c29c2374a7a98d7acdf468a1324e650e649183`
