# R48: recover pending direct-payload reuse across historical coverage

A read-only audit examined 4,782 pending reuse rows in R47. Of 212 rows with a directly qualified historical observation item, 208 actual observed candidates had identical uncompressed ZIP payloads to their current outputs. Three candidates exceeded the bounded 8 MiB compressed audit limit and one receipt used a different input schema; these four were deferred, not declared unsupported. The other 4,570 pending rows had no direct qualified historical item at that level. Nested history was retained throughout.

Payload equality alone added no validation credit. Independent qualification collected frozen native bases from explicitly named historical ledgers, freshly checked current and observed input hashes, verified producer lineage and closed audit records, admitted the native method, and checked complete retained bundle contents. 136 certificates passed; 72 of the 208 leads lacked an admissible frozen complete-method base in the selected ledgers and remain open. No missing frozen bundle hash was manufactured from today's filesystem. Each certificate rejected an altered original binding.

R48 integrates the 136 certificates without changing observed candidate hashes: 128 no-difference results, three workbooks with retained findings, and five with unresolved worksheet declarations. Those five are not fully validated. The integration rejected 408 certificate identity mutations and preserved all 40,600 workbook rows, source identities and prior evidence. The two bounded jobs returned zero with no remaining owned processes. No Excel rerun, pixel suppression or researcher review was created by this reconciliation.

The initial matching audit allowed only candidates up to 8 MiB compressed and 256 MiB expanded. These are bounds on this diagnostic experiment, not file support limits. Its matches were subsequently rechecked by the existing unmodified direct observed-payload bridge and complete method gate. This recovers evidence hidden behind intermediate producer-revision coverage; it does not infer validity merely from an old success label.

The 131 workbook cases with qualified native results do not intersect either active queue's unstarted tail at this snapshot; the running queues need no interruption. Remaining supplemental assignments must be reconciled against R48 before launch. The local Atlas046 remains frozen at R44. Nothing was published.

## Evidence bindings

Under `J:/deltasieve-work/post-icde2027/paper-aligned/`:

- `pending-historical-payload-audit-2896-20261205.json` — SHA-256 `09b7e5ed37e5143e9c6289e475a8a94e80b8f168e7d80846b41ea462f02ccb0c`.
- `qualify-pending-historical-reuse-2898-20261205.py` — SHA-256 `509c28de77e9d9e613c83536eeaa6f8470703be5f0fd32779e727e3c7ba0b0dc`.
- `qualified-pending-historical-reuse-2898-20261205-state.json` — SHA-256 `8d4d04ae0bfe64257e0142659c417d8bc69b78fe8ac5fd31cfdfa877bb3d9b6c`.
- `integrate-pending-historical-reuse-2900-20261205.py` — SHA-256 `7d2383519410609e8e773a5a665c7fb24be9dac2591f0ebd506a1f2a8ba34dd4`.
- `pending-historical-reuse-integration-2900-20261205.json` — SHA-256 `9f68203f4dc13635495c300c34125b0ac64c2f65e9b020d9245b8448f4e5c6ae`.

R48 matrix SHA-256: `3d09ee4008d513fa90180994397cf09147f566653f976605316e21c6a2ab7aa0`.
