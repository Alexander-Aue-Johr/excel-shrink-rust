# Chart title word order remains a review obligation

The corrected empty-tail producer's actual Enron output for
`3ff710d0e774d69a342181cf0d7e3c4c90146475720957c58e392233f4682e6a.xlsx`
was compared in runtime 94, worker 2 batch 30, case 008795. Both native and
retention jobs closed. The chart-sheet images have equal geometry, but their
top title visibly reads `Rate %` in the original rendering and `% Rate` in the
SheetShrink rendering. Both images were inspected by the assistant.

This is not described as an insignificant antialias difference. The source
chart XML is byte-identical across the two inputs. The chart XML in the two
native rebuilt outputs is also byte-identical. Only four worksheet XML parts
differ between the source and SheetShrink archives. These facts constrain the
investigation but do not by themselves prove rendering variability or rule out
indirect dependencies.

Two original-versus-original controls were prepared with identical ZIP entry
payloads and a changed ZIP comment to require separate native imports. They use
conservative chart capture. They are queued for a free comparison lane, not run
as an additional concurrent worker. Their outcomes must be examined before any
causal classification is assigned.

The finding remains **Visual review required**. No researcher review or benign
waiver is recorded. The investigation, including full input and rebuilt chart
hashes, is
`J:/deltasieve-work/post-icde2027/paper-aligned/rate-title-order-investigation-1275-20261203.json`.
The controls are
`production-v94-worker2-batch0033-next2-20261203` and were prepared by
`prepare-rate-title-original-controls-1273-20261203.py`.
