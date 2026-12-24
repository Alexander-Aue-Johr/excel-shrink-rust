# Excel diagnostic log ownership

## Current native applications

`excel-automation::diagnostics::remove_closed_logs` removes disposable
`Additional*.log`, `Primary*.log` and corresponding `.etl` files below the
application's temporary `Diagnostics/EXCEL` directory. It uses exclusive
Windows handles with delete-on-close, skips reparse points and retains files
held by any process. A missing writer header no longer prevents removal of
these closed diagnostic files. No backup or archive is created.

The converter pool runs cleanup every 30 seconds during reconciliation and
after stopping an owned worker. Resident visual comparisons run it when the
capture owner is dropped after group cleanup. The targeted comparison host also
runs cleanup after its private host exits, covering targeted and explicit-reference
comparison entry points. Locked files remain available for a subsequent pass.
Cleanup errors are reported separately from comparison
results. The Windows regression test includes a live handle that permits
delete sharing, verifies its protection, then verifies removal after closing.

## Historical corpus launcher helper

The separate PowerShell helper below predates native application cleanup.
Its stricter header requirement retained blank preallocated logs even after
their writers exited. Its default root also missed application-specific TEMP
directories unless configured explicitly. Keeping that helper's policy alone
was insufficient to bound storage across converters and validators.

The corpus launcher periodically cleans `%LOCALAPPDATA%\Temp\Diagnostics\EXCEL`.
Age alone never permits deletion. A log must be exclusively open throughout
inspection and deletion, and its known owner must have exited. This also protects
live loggers that allow other programs to delete their open files.

The header identifies the writer; observed file users provide additional protection:

- A bounded read of the Excel log header supplies `EXCEL (0xPID)` and a UTC
  timestamp. A missing PID proves that writer has exited. If the PID now belongs
  to a process born more than five seconds after both the header and the file's
  creation time, the older writer has exited. A live or ambiguous PID is retained.
  Header and file creation times must agree within a minute.
- Blank preallocated logs have no header. Windows Restart Manager can identify
  their live file users by PID and process creation time. The cleanup helper
  records those identities beside its status file in `*.owners.json`, together
  with the volume, file ID and file creation time. These users may be readers,
  so their exit does not establish that the writer exited. Headerless logs remain
  untouched even when all observed users have exited. For logs with a header,
  both the identified writer and recorded users must have exited before deletion.
  Replacing a path invalidates recorded observations. Restart Manager is queried
  only; cleanup never requests shutdown or restart.

Opening the same file without sharing prevents a new reader or writer from
acquiring it between verification and deletion. File deletion is set on that
handle; it is not a separate path-based `Remove-Item` operation. Paths outside the
diagnostic root, reparse points, unreadable files, ambiguous timestamps and logs
without ownership evidence are retained. In particular, old blank logs cannot be
assigned to a process using the GUID in their filename alone.

Old unknown logs of at least 64 KiB may receive NTFS per-file compression while
held exclusively. This retains their path, logical length and every byte; no
ownership is inferred and nothing is deleted. It is especially effective for
blank 16 MiB preallocations. Known live writers and files with active holders are
left alone. Compression defaults to 32 files per pass and never sets a directory
default. Unsupported filesystems or failed compression leave the file intact.
The helper accepts `-MaximumCompressionFiles 128` for high-concurrency runs
whose log production exceeds that default. Zero disables compression. This
changes the per-pass storage budget only; deletion and live-writer checks remain
the same. Owner discovery retains its independent limit of 32 queries per pass.
The Windows APIs and transparent behavior are documented in
[FSCTL_SET_COMPRESSION](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-fsctl_set_compression)
and [NTFS compression](https://learn.microsoft.com/en-us/windows/win32/fileio/file-compression-and-decompression).

The status JSON reports retained live, unknown and locked bytes, cleanup outcomes,
ownership-query counts and free disk space. At most 32 previously unknown logs
are queried per pass, with newly created logs considered first. Historical unknown
logs may remain; a low-space warning must not be interpreted as permission to
delete them.

`retained_bytes` is the logical size. `retained_allocated_bytes` reports actual
storage from `FILE_COMPRESSION_INFO`, using the logical size as a conservative
estimate when a file cannot be inspected (`allocation_unknown_files`). The status
also reports `compressed_files`, `compression_attempts` and space recovered by
compression separately from deleted bytes.

On native Windows, the interactive scheduler samples free space on the Excel
diagnostic volume at most once per second. Below 2 GiB, or when the query fails,
it stops admitting new groups while existing work finishes. It preserves the
user's group target and resumes admission automatically when the query reports
enough space. `queue.admission_guard` and the Observatory show the reason and
available space. WSL does not infer Windows free space from Linux counters.

Run `powershell.exe -NoProfile -ExecutionPolicy Bypass -File
tools/corpus-launcher/diagnostics-cleanup.tests.ps1` for the native ownership tests.
They cover live/dead/reused PIDs, delete-sharing handles, persistent file-user
observations, a reader exiting while the writer remains alive, blank logs that
remain unassigned, and replacement of the same path.

`tools/corpus-launcher/diagnostics-compression.tests.ps1` verifies SHA256 and length
before/after compression, future ordinary and memory-mapped writes, protection of
active files, allocation reporting and the per-pass limit.


## Office graphics cache

The run-owned cleanup helper checks the current user's
`Microsoft/Windows/INetCache/Content.MSO` every five minutes and once after its
runner exits. This also covers XLS conversion. A running Excel, Word,
PowerPoint, Outlook, Access, OneNote or Publisher process defers the pass.
Only direct-child temporary and graphics files (`.tmp`, `.emf`, `.wmf`, `.png`,
`.jpg`, `.jpeg`, `.gif`, `.bmp`, `.tif`, `.tiff`) with creation and modification times at least
one hour old are eligible. Each deletion rechecks Office processes, requires
exclusive file access, rejects reparse points and verifies the resolved path.
Deletion uses the verified file handle. Other extensions and subdirectories
are retained. The helper's status includes `graphics_cache` outcomes.
Continuous Office activity can defer cleanup until the final pass. Cleanup does
not interrupt Office to create an idle interval.

`tools/corpus-launcher/graphics-cache-cleanup.tests.ps1` verifies the running
Office guard and, in an Office-free pass, age, sharing and root restrictions.
