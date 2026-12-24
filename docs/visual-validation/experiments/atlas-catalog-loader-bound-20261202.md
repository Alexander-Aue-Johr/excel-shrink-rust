# Full-cohort Atlas catalog: bounded loading beyond 128 MiB

Status: local fix, unit tests and actual browser click verified. Not published.

Atlas027 contains all 40,600 cohort workbooks and 8,678 retained observations from frozen coverage R19. Its catalog is 134,637,591 expanded bytes (128.4004 MiB), compressed to 22,338,565 bytes. The browser correctly refused the former 128 MiB limit, leaving the overview unavailable despite valid retained-image links. The failure was reproduced in the browser rather than inferred from the link audit.

The catalog now uses an explicit 256 MiB expanded/receive budget through `readCatalog`. Ordinary detailed reports retain the 128 MiB default. The shared streaming transport bounds received compressed or host-decoded bytes and decompressed bytes, rejects invalid limits, and permits no limit above 256 MiB. No report, capture, coverage entry, or review requirement was removed to reduce the catalog size.

The Node model suite passed all 29 tests. New transport controls use real gzip and already decoded JSON at a 64-byte limit and one byte beyond it; additional controls reject oversized receive buffers and invalid limits. This tests the same boundary behavior without allocating huge test payloads. The real 128.4 MiB catalog was then loaded in the local browser. Clicking the Uinta Data2 A238:AS256 finding opened both actual retained images, context/details, and its “Visual review required” marking. This is UI verification, not researcher review of the visual difference.

Proofs in the local validation log directory: `atlas027-catalog-limit-fix-308-20261202.json`, `atlas-catalog-loader-tests-proof-308-20261202.json`, and `atlas027-browser-comparison-proof-309-20261202.json`. The screenshot is `atlas027-browser-comparison-309-20261202.jpg`. Raw catalog, coverage, provenance, run, and review hashes remained unchanged during the asset replacement. Atlas026 and public artifacts were not modified. Larger catalogs remain bounded; this does not establish unlimited-cohort or low-memory-device performance.
