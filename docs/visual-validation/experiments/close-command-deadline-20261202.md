# Close command deadline must cover resident cleanup

Status: local source fix verified by transport and native controls; admitted v75 is running on one production lane. No publication.

## Observed incomplete comparison

Enron case 15823 (`7ea6d8446929407a16588f331b960ad54c13c29f7b574558d3bdcfc55cf802a0.xlsx`) captured all three selected worksheet regions per side, then failed while closing SDR. The Rust host imposed a separate 15-second close deadline. The resident launcher was still finishing cleanup when that deadline expired. The attempt remains incomplete; completed captures alone do not qualify it.

The transformed resident recorded whole-job exit confirmation, but its retained Excel process handle did not signal within the separate ten-second client confirmation window. Subsequent archive cleanup also took time. The reason for the delayed process signal is unresolved. The final outer native job receipt records zero active descendants. These observations do not establish an ownership leak, visual regression or a harmless close failure.

## Local correction

The command transport now uses the configured operation deadline for closing as well. This permits the existing bounded job termination, process exit confirmation and archive cleanup to finish. It does not relax the checks for `closed` or `profile_reusable`, change capture selection, accept a timeout as success, or remove the overall deadline.

The CLI help now describes that same deadline. Existing production runtimes have not been edited in place. A separate v75 runtime passed native delayed-close and painted-cell controls before one production lane switched to it; the other lane retains its frozen v74 queue.

## Verification

An actual `ExcelHost` close call with a synthetic reply delayed by 16 seconds failed against the old transport. Its negative control, including an unconfirmed exit and a missing reply, passed. After the correction, the targeted Rust suite completed with **283 passed, 41 ignored, zero failed**; the ignored tests were not performed. The tests use a harmless input-pipe process and telemetry, not Excel or a leased browser profile.

The first baseline build reached the expected test failure but its outer build-job exit wait timed out before producing a final proof. A second baseline run reproduced the result and closed with zero active descendants. The successful post-fix build/test job needed explicit cleanup of an owned MSVC `vctip.exe` helper; this residual and the final zero-process receipt are recorded. No foreign process was terminated.

Evidence: `case15823-close-deadline-investigation-161-20261202.json`, `close-deadline-baseline-161-r2-20261202-proof.json` and `close-deadline-fixed-161-20261202-proof.json` in the local validation evidence directory. At initial admission, a successful native repetition of case15823 was still outstanding; that repetition is recorded below. Final-configuration stability observation remains incomplete. The v75 native admission is `runtime-close-deadline-v75-admission-20261202.json`; its synthetic controls do not certify that real workbook.

## Exact-input native repetition

After the frozen v74 queue owner finished its current case and exited, the exact original/candidate pair from15823 was retried with admitted v75 under the same four-slot pool. The new attempt completed in18.02 seconds with zero differing regions. Both native inventories contain all four worksheets; Module1 is very hidden with a null used range and zero charts/shapes. Native and retention jobs closed with zero active descendants, and every retained bundle artifact was verified. The old failed receipt remains unchanged.

SDR close took559ms and OR close348ms in this attempt. It therefore demonstrates successful processing of the real input, but does not reproduce the earlier delayed close or establish its OS cause. The delayed-close counterfactual is supplied by the separate native control. The new result still requires explicit coverage-matrix admission; no48-hour final-configuration claim follows. Evidence: case15823-real-close-retry-proof-167-20261202.json and its bound retry authorization, receipt and retained report.
