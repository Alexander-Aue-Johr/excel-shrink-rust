# Destatis replay: long parent task with short parallel chunks

The recorded producer is e7b91538; the threshold was 16 MiB (16777216 bytes). See the adjacent JSON for the source hash and extracted start/finish events.

`statistischer-bericht-seeschifffahrt-2080500231045.xlsx`, `xl/worksheets/sheet16.xml` (worksheet display name `csv-46331-04` in the screenshot) did use three cells_range chunks:

| Task | Worker index (zero based) | Start ms | Finish ms |
| --- | ---: | ---: | ---: |
| Parent initial | 9 | 14100 | 29112 |
| Chunk 0/3 | 9 | 14425 | 14677 |
| Chunk 1/3 | 8 | 14429 | 14704 |
| Chunk 2/3 | 5 | 14429 | 14465 |
| Finalize | 9 | 29112 | 29367 |

The long parent interval overlaps its children. Calling the entire interval “Initial scan” is misleading: the scope includes preprocessing and building the cleaned worksheet, including parallel range cleaning. It is not evidence that chunking was absent. The display name does not make the input a CSV file; this is worksheet XML inside XLSX.

The recording does not identify which internal stage consumed the roughly 14.4 seconds after the last chunk ended. It also does not measure OS-thread CPU utilization: blank task lanes alone cannot prove idle logical processors. No precise bottleneck or speedup is claimed.

Recommendation: first expose separate timed preprocessing, range discovery, chunk cleaning, merge/output, and wait scopes, with parent/child distinction and actual CPU utilization. Then benchmark this fixed input. Only parallelize the measured serial bottleneck, preserving row-boundary and cross-row layout invariants. Lowering the threshold alone will not shorten work outside the chunked cleaning scopes; more tiny chunks can add overhead. No algorithm or replay data was changed in this investigation.
