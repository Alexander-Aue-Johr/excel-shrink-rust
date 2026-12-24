# Natural JavaScript cache maintenance during corpus validation

Metadata-only observations of the existing four-slot pool saw slot001's
JavaScript code cache grow to8,184 files. A later maintenance record reports
removal of8,196 files (10,324,004bytes), followed by an observed empty cache and
subsequent growth to26 files. The byte size is below64MiB, so the recorded
footprint crosses the existing8,192-file threshold. No observer deleted cache
files or changed the running validator.

The maintenance owner PID matches the Native run-log filename of queue5
case031944, whose Native and retention aggregate receipts each record return0
and zero active owned processes. Sampling did not catch that particular owner
live before cleanup; no historical owner birth or job membership is reconstructed.
Evidence3987 freezes the actual point observations, maintenance record and
closed receipt binding. Earlier live samples separately bound other owners to
the running controller by process birth.

The user reports that the PC remains responsive after several hours. This is
useful subjective usability evidence, recorded separately from CPU/RAM/DWM
measurements. It is not a worksheet review, an exclusive WSL-causality result,
or the still-outstanding48-hour stability proof. The two older quarantined slots
remain untouched.
