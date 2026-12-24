# Shared profile pool: interim reuse and size evidence

Status: bounded reuse observed; final 48-hour test incomplete. Local draft, not published.

Two native-80 production batches share a four-slot pool. The checksum-bound closed-receipt census in `profile-pool-reuse-current-workflow-audit-297-20261202.json` contains 315 successful workflows, with native and retention return codes zero and zero active owned descendants at their closure. This exceeds 128 workflows; it is not a complete per-workflow lease event log.

Three current samples span 4.003 seconds. All four lease owners matched integer Windows kernel creation times in every sample. The pool exposes the same four slot names as earlier audit 253. This supports ongoing bounded reuse under two concurrent comparison controllers; it does not independently establish exclusive locking, uninterrupted sample coverage, or the absence of all leaks.

A live read-only size baseline (`profile-pool-logical-size-baseline-298-20261202.json`) measured approximately 49.75, 40.91, 55.08 and 56.45 MiB of logical file content in the four slots, about 202 MiB combined. No reparse points were followed and no traversal errors were observed. These are logical sizes while files can change, not NTFS allocated-byte measurements or a growth trend. No cache or profile was deleted.

Candidate final-configuration epoch 279 started at epoch 1796246654.5552719. Its required 48 hours have not elapsed. Prior mixed-runtime observations remain separate. Completion still requires actual sample-continuity, resource-growth, cross-process exclusion and failure-recovery audits against the final admitted configuration. The corpus comparisons continue during that observation period.
