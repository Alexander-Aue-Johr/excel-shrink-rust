# Closed padding reclean: complete payload and cell audits

Local development evidence only. No Origin operation or publication was performed.

The producer1919 reclean has closed outputs for all 40,106 previously supported
inputs. Its six shard audits now cover exactly that output inventory: 30,927
archives are byte-identical to the previous producer output, another 6,409 have
identical ZIP-member payloads, and 2,770 have changed worksheet payloads. None of
the changed outputs has a changed non-worksheet ZIP member.

The four independent cell/row audit packets cover precisely those 2,770 changed
outputs and all 4,935 changed worksheet parts. Existing cell XML records and
existing row attributes remain equal. The fix restores 4,924 empty rows and
5,054 empty cells from the original; restored row layout is compared with the
original while retaining explicitly recorded `spans` differences. These are
structural checks, not a visual-equivalence verdict. Native repeats and opening
failure investigations remain necessary.

The newly staged inventory retains all 40,600 cohort identities, including the
494 inputs without a supported producer output. It does not declare those 494
inputs proven unsupported. Historical producer lineage is retained, candidate
hashes and worksheet sizes are updated, and every supported row starts pending
explicit native-evidence reconciliation. No old observation is relabelled as a
comparison of changed bytes.

## Future output routing

V: approached its 32 GiB reserve. Existing data was neither moved nor deleted.
Lane2 finished its active comparison and closed all 81 attempts in its old queue
prefix. The remaining 5,678 assignments were bound to actual producer1919 output
identities and resumed in a fresh I: root with a G: recovery junction. Closed
failures stay in the old evidence ledger. The new launcher retains the four-slot
shared profile pool and the existing memory guards, adds an I: 16 GiB reserve,
and checks V: against 32 GiB. Successful native results have been observed on I:.

Lane1's separate controller waits for the entire 200-case corrected-output
control package before requesting a closed boundary for its remaining queue.
Its subsequent I: handoff was still pending at this documentation snapshot.
There is never an additional comparison slot introduced by these controllers.

The earlier pinned observers remain unchanged. A new supplemental observer
accepts only explicitly trusted V:/I: production roots and retains the same
lease-owner birth checks. Two positive root controls and three rejection controls
passed; actual I: leases have been sampled. Missing-process observations remain
recorded as observation gaps. This does not establish an error-free 48-hour run.

## Evidence

Artifacts are under `J:/deltasieve-work/post-icde2027/paper-aligned/`:

- `all-corpus-border-padding-payload-proof-2056-20261204.json`, SHA-256
  `327e496689ca7faf0c6671f6ac84d8377607aab837ee7a93a3627bc02c5d25f9`.
- `all-corpus-border-padding-cell-proof-2059-20261204.json`, SHA-256
  `602f635a55de306873299f1c04da6271a1e2d828b66be14bac5bb11e499ed54b`.
- `border-padding-inventory-stage-proof-2057-20261204.json`, SHA-256
  `1c58963b8a531adb4db3aca1a840d771ec6a12de952327a82faf86658e1fd507`.
- Staged inventory SHA-256
  `08b27fb607c9e01c519f8343263a79d57a303b6e880500d61e8126cee17dc0db`.
- File-job receipts2049/2055/2058 establish exit zero and zero remaining owned
  processes. The final Data.gov payload audit took 58.05 seconds; its cell audit
  took 166.09 seconds. These timings describe audits, not native captures.
- `lane2-volume-handoff-2050-20261204-state.json` and the immutable old/new queues
  bind the closed prefix and resumed suffix. Each execution rehashes its actual
  original and candidate before native processing.

Check Performance has not started. Researcher-review flags were not assigned.

## Subsequent closed control package and lane1 handoff

The 200 corrected Enron attempts subsequently closed: 172 without differences,
22 with findings, and six failed attempts requiring investigation. Qualification
2060 independently binds the 194 completed paired reports and the successful
corrected Data.gov E4LB repeat to current inventory2057, freshly verified inputs,
retained bundle hashes and the admitted107 native method. Its 195 paired records
include 22 findings; it retains all six failed attempts separately. This does not
assign researcher review or classify every small difference as rendering noise.

After the control package closed, lane1 completed one comparison from its old
remaining queue and stopped at its requested boundary. Controller2053 resumed the
other 5,742 assignments on I: with current producer inputs. Successful results
have now been observed from both I: lanes. Controller2052 is terminal; neither
handoff moved or removed an existing dataset or evidence directory.
