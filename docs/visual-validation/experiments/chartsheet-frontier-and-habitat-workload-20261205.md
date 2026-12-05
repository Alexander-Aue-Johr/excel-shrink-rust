# Chartsheet dependency frontier and Habitat workload

## Private dependency-gate candidate

Current E4 controls capture the known regression through a conservative package
fallback. A private copy of qualified111 source permits chartsheet parts as
byte-identical static package context. It still captures chartsheets themselves;
external relationships, changed static parts and changed referenced cells fail
closed. Maintained source and production runtime112 are unchanged.

Focused tests passed: seven tests, one deliberately ignored file-driven test.
The latter was then run on both actual raw E4 pairs using the measured native
chart inventories. Both retain captures, but the next unsupported package part
is `xl/ctrlProps/ctrlProp1.xml`. Thus this change alone does not establish a
specific automatic explanation of the E4 regression or a saving for that case.
The initial file-driven invocation had the wrong nested inventory JSON shape
and failed deserialization; corrected flattened inventories ran both tests.
Those attempts and their closed-job receipts are preserved separately.
No further unsupported part is allowlisted and the candidate is not admitted.

## Habitat long-running comparison

Data.gov `Habitat ZEH 1-hour May 2016 - Used for AEEE paper draft_cef27166d80a.xlsx`
has 6,008,299 original cells and 1,921,952 formula nodes. The current SheetShrink
input has 6,005,028 cells and the same formula-node count. Equal counts are not
a formula-map or result-equality proof. The largest worksheet XML is about
262 MB. Streaming audit2861 records lexical call spellings and cached errors
without loading whole worksheet trees or altering either input.

The workbook also has 117 chart XML parts and 117 chartsheet parts. Chart XML
alone totals 129,934,306 bytes. Native telemetry2865 records completed original
and transformed rebuild phases of 78.675 and 83.676 seconds. Opening took about
62 seconds per input; the shared save-inspection phase records 118.588 seconds.
These phase observations are not an end-to-end benchmark or a proof of exclusive
bottleneck attribution. Sampled owned Excel CPU activity confirms real work in
several intervals. The live operation then advanced to chart capture.

The static-chartsheet candidate still retains chartsheets by design, so it does
not supply an exclusion rule for those 117 charts. Final capture decisions and
terminal results remain to be inspected. No capture is skipped, no timeout is
extended, and no completion or unsupported status is inferred from this audit.

Evidence base: `J:/deltasieve-work/post-icde2027/paper-aligned`.

- `static-chartsheet-source-candidate-2859-20261205.json`: `5db2726163a57d844248b84fcb754f1aa7c96bcd3031963232c7c38283de2732`
- `static-chartsheet-tests-2860-20261205.json`: `62e91785d6124f467de5996d384c654df7503467e99800cd957b2eb0484cd941`
- `static-chartsheet-real-e4-proof-2864-20261205.json`: `03fc71df62ac490d5f6e7f36cabf684b3bb1ad8d007aa87b62065c444676aaae`
- `habitat-long-rebuild-source-facts-2861-20261205.json`: `e85b686f9ecf4362b880f56df3187157288583d647df256a50185ae92c934b69`
- `habitat-workload-phase-audit-2865-20261205.json`: `a4bca6bb5b4231acd47c0448dc6c0780a46417af5b6a7562f492179fe6c3a96d`
