# Controlled recovery from a logarithmic-chart warning

Glassmeyer et al Geo Health Figures _e04dac9ee465.xlsx (Data.gov), Figure 4 / Chart 1,
contains a left logarithmic base 10 axis and 31 zero cached y values in the Original.
Its `chart20.xml` is byte-identical in the SheetShrink input. A native Excel warning
about nonpositive log-scale values blocks rendering. Passive observation ties the modal
to the exact Original Excel PID and creation time, on its private desktop. This is a
preexisting rendering warning, not a new SheetShrink data-change finding.

The existing exact-warning recognizer runs from the host's job-polling loop. A
synchronous COM export blocks that loop, preventing acknowledgement when it is needed. A
private concurrent supervisor invokes the unchanged recognizer on the owned private
desktop. Only the complete known informational text with one enabled OK button is
accepted. Additional text, alternate actions and ambiguous decisions remain rejected. No
source data, chart axis or group is edited.

| Controlled attempt | Outcome | Actual elapsed time |
| --- | --- | --- |
| Direct-export runtime, passive observation only (2484) | `capture_chart` times out at 180 seconds; incomplete |208.18seconds |
| Same runtime/assets and input pair, exact-warning supervisor (2489) | completed; no recorded differences |48.08seconds |

The supervisor acknowledges one warning in Original and one in SheetShrink. The
completed case captures 29 charts and one worksheet region on each side. Native and
retention jobs close with zero active processes. Portable bundle verification finds no
unavailable XML audits. An independent Pillow decode checks all 30 retained OR/SDR pairs
at full resolution, without crops or thresholds: their RGBA bytes match exactly. Fresh
source hashes remain unchanged.

The first row is an incomplete timeout control, so these numbers are **not a
completed-baseline speedup benchmark**. This is one controlled recovery, not whole-grid
equivalence, global cohort completion, human review, production admission or multi-day
stability. The external prototype is not yet incorporated into the regular pipeline;
that integration still needs resource/lifetime tests, non-warning controls, report
provenance and a native replay of the final implementation. The current matrix does not
receive automatic credit from this private run.

Local evidence in J:/deltasieve-work/post-icde2027/paper-aligned:

- original-log-chart-modal-diagnosis-2483-20261205.json binds the actual dialog text,
  Original PID, chart axes/caches and source hashes.
- existing-log-chart-warning-matcher-controls-2487-20261205.json records the unchanged
  recognizer's positive and five negative tests.
- exact-log-warning-native-recovery-proof-2494-20261205.json binds both native attempts,
  runtime manifest, closed jobs, watcher events and source hashes.
- log-warning-native-pixel-verification-2493-20261205.json binds all30independently
  decoded image pairs.

The complete retained bundle is
I:/deltasieve-work/post-icde2027/qualification-log-warning-handler-2489-20261205/case-894001/retained/.
Exact owned-warning events and private-window snapshots are under
I:/deltasieve-work/post-icde2027/glassmeyer-log-warning-handler-2488-20261205/. Failed
prior hypotheses and the initial dialog-probe compile failure remain separately
documented in chart-option-restore-rejection-20261205.md. No Origin or published
artifact changes.
