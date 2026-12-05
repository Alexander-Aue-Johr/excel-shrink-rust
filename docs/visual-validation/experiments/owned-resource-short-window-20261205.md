# Short owned-process resource observation

An immutable snapshot of the supplementary observer contains 82 samples spanning 1.442 hours, with 2,375 distinct PID/birth/name process identities. It includes 185 Excel identities and 973 WebView process identities. These are sampled processes over successive workbook sessions, not simultaneously active process counts and not profile-directory counts.

No controller-source/admission binding failures were recorded. There were 102 NoSuchProcess races while enumerating descendants; those processes vanished during sampling and were not treated as measured resources. Unrelated or unverified COM-broker processes remain excluded. Sampling gaps and processes outside verified ancestry remain limitations.

The highest sampled private memory was 1,927.55 MiB for Excel and 118.80 MiB for a WebView process. Highest observed handle counts were 2,718 and 1,530 respectively. These are sample maxima, not lifetime peaks. Across 82 samples the continuing lane 2 controller moved from 20,807,680 to 22,827,008 private bytes, with handles 304 to 302. The current lane 1 batch controller had 23 samples: 20,660,224 to 20,656,128 private bytes, handles 308 to 302. These endpoints concern different workloads; they neither establish nor exclude a leak.

The observer was verified live by PID and creation time when the snapshot was taken. The original observation stream continues unchanged. This short supplement must not be presented as the required 48-hour or multiday qualification; the independent runtime-transition observer and raw attention flags remain separate.

## Evidence bindings

- `J:/deltasieve-work/post-icde2027/paper-aligned/owned-resource-snapshot-audit-2895-20261205.json` — SHA-256 `27814f929e15097ba07064abe0e00a16fe19ac70077b3f50dd78c1496288b6ed`.
- `I:\deltasieve-work\post-icde2027\owned-resource-snapshot-2895-20261205.jsonl.gz` — SHA-256 `93c3b25f6d8d971c509039dc501db39fd725c4d01b07b9805becdd8727ec3ff1`.
