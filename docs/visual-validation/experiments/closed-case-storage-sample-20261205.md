# Closed-case storage sample

Read-only measurement2838 examined the latest 100 closed regular runtime112
cases. Each native and retention job had exited successfully with zero active
processes. Only files within the resolved case directories were counted; no
files were removed, moved or rewritten.

The sample totals 87,742,864 logical bytes (83.68 MiB). Median case size is
157,138.5 bytes, mean 877,428.64 bytes, and the sample 90th percentile is
1,592,922 bytes. The largest case, Destatis `31121968_Auszug_GV.xlsx`, contributes
43,198,506 bytes: 30,642,386 compressed archive bytes and 12,397,334 WebP bytes,
with the remainder in reports and logs. It explains almost half the sample.
Across the sample, logs account for only 21,595 bytes.

These are logical file lengths, not allocated physical storage. Future workbook
mix and large temporary workbooks may differ. The result supports continued
bounded execution, not a guarantee that every remaining case fits on I:.
At measurement time I: had about 6.5 GiB above its reserve, E: about 5.9 GiB,
and F: about 6.4 GiB. Resource guards remain unchanged; future unstarted batches
can use another eligible drive if required. Existing evidence stays intact.

Evidence base: `J:/deltasieve-work/post-icde2027/paper-aligned`.

- `closed-case-storage-sample-2838-20261205.json`: `e81c283fa4f0a72bca46d1811d1400d836afca1513ad3132de21ef92a35017ae`
