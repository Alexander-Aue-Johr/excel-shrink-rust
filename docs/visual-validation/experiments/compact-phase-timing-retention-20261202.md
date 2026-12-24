# Compact phase timing retention

A completed 26-pair comparison (case 15598, Adage oilprice fixed factor) took 156.6 seconds, but retained capture selection/transport and image comparison timers explained only 6.8 seconds. Deleted scratch telemetry prevented a full operation-level diagnosis.

Future locally generated production queues now retain the final telemetry run identity, timestamps, status, digest and aggregate operation timings inside the attempt receipt before successful scratch cleanup. This does not retain large Office diagnostics, change captures, or establish a visual verdict. Operation totals can overlap between lanes and must not be summed as wall time. Missing telemetry is flagged; malformed telemetry raises an explicit attempt error and retains scratch.

The extraction was checked against closed case 15579 (157 aggregate timing rows), plus missing and malformed inputs. The currently running frozen queue was not modified. The first new-template native attempt (case 15702) completed successfully, retained 79 aggregate timing rows, verified native and retention job exit, and then removed scratch while preserving those rows in its receipt. The current native runtime and its stability-test configuration remain unchanged.
