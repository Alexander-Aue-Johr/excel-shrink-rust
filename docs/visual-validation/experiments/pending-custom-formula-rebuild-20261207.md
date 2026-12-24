# Original rebuilds remain Pending while Office.js responds

Two Enron inputs in the first runtime118 ordinary batch reached the 180-second
recalculation deadline:

- `99833ebfe6a170fa0c82ef46de3e10a91b22731bd23896c348b09f25ca4277b0.xlsx`
- `9c106ccbe3d42c2d9594fe6f5b94c4066165d54975e74cecff81abec0436ce0f.xlsx`

Both Original and SheetShrink lanes opened and saved. The timeout occurred in
the Original full-rebuild operation, before the transformed rebuild or any
capture. Native owned jobs subsequently closed with zero active members. These
are failed attempts, not visual differences or successful validation results.

The preserved Original session snapshots show 36 distinct calculation-progress
samples per input. The final snapshots report Pending after 175.5 and 175.7
seconds, respectively, with 4,213 and 4,217 state observations. The maximum
reported synchronization times were 25 and 24 milliseconds. Thus the missing
final command reply does not mean that Office.js stopped responding: calculation
state queries continued, but Excel did not report Done before the host deadline.

Each Original contains 464 formula cells, and the complete maps of formula text,
attributes and cell addresses are identical. Both declare manual calculation.
Formula text includes custom-looking calls such as `swapprice2(...)`, alongside
OFFSET and TODAY. There are no defined-name entries or external-link XML parts
in these inputs. The custom function names are a diagnostic lead; no controlled
intervention has established their role. Other package members differ, so these
are not byte-identical workbook payloads.

After the batch stopped at the requested boundary, a previously successful
Original/SheetShrink contact-list pair was repeated using the same runtime and
four-slot pool. The paired comparison and retention both closed successfully,
with no differences. This demonstrates that the infrastructure could still
complete that control; it does not rule out intermittent infrastructure faults
or identify the cause of the two failed rebuilds.

No production capture rule, calculation-completion requirement, input or
researcher-review marker was changed. The 97 successful and two failed attempts
remain distinct. The next batch prepends 53 previously unresolved scope/extent
cases to the exact 3,558 unattempted ordinary assignments; neither timeout gains
completion credit or disappears from the follow-up accounting.

Local evidence under
`J:\deltasieve-work\post-icde2027\paper-aligned`:

- `two-original-rebuild-timeouts-assessment-4164-20261207.json`
- `two-timeouts-calculation-progress-readback-4174-20261207.json`
- `imed-runtime118-canary-result-4173-20261207.json`
- `controlled-scope-first-boundary-4165-20261207.json`

The first two bind actual receipts, telemetry and session logs. The canary
record binds its separate native and retention receipts; it adds no canonical
corpus result. The boundary records preserve all ordinary assignments and the
53 additional pending cases. No Origin update occurred.
