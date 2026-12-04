"""Publish exact profile-exit certificates after an external owned job is drained."""
import ctypes
from ctypes import wintypes
import json
import math
import os
from pathlib import Path
import uuid
import time

def live_process_birth_ms(pid):
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    kernel.GetProcessTimes.restype = wintypes.BOOL
    kernel.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    kernel.WaitForSingleObject.restype = wintypes.DWORD
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    # A terminated process can remain queryable while another handle is open.
    # SYNCHRONIZE lets us distinguish that object from a genuinely live owner.
    handle = kernel.OpenProcess(0x1000 | 0x100000, False, pid)
    if not handle:
        error = ctypes.get_last_error()
        if error == 87:
            return None
        raise OSError(error, 'Cannot establish profile owner identity')
    try:
        times = [wintypes.FILETIME() for _ in range(4)]
        if not kernel.GetProcessTimes(handle, *[ctypes.byref(value) for value in times]):
            raise OSError(ctypes.get_last_error(), 'Cannot read profile owner birth')
        wait = kernel.WaitForSingleObject(handle, 0)
        if wait == 0:
            return None
        if wait == 0xFFFFFFFF:
            raise OSError(ctypes.get_last_error(), 'Cannot establish profile owner exit')
        if wait != 258:
            raise OSError('Unexpected profile owner wait result: ' + str(wait))
        ticks = times[0].dwHighDateTime << 32 | times[0].dwLowDateTime
        return (ticks - 116_444_736_000_000_000) // 10_000
    finally:
        kernel.CloseHandle(handle)

def validate_closed_lease(lease, stop, case):
    if stop.get('job_counters_after_cleanup', {}).get('active_processes') != 0 or not stop.get('finished'):
        raise ValueError('External job is not proven drained')
    if lease.get('version') != 1 or not lease.get('lease_id'):
        raise ValueError('Incomplete profile lease identity')
    if Path(lease['session']).parent.parent != case / 'comparison':
        raise ValueError('Profile session does not belong to this exact case')
    owners = [owner for owner in stop['owned_processes']
              if owner['pid'] == lease['owner_pid'] and owner['name'].lower() == 'deltasieve.exe']
    # The historical external-job sample stores float seconds; the allocator uses
    # integer FILETIME milliseconds. Job membership and the exact session also bind it.
    if len(owners) != 1 or abs(owners[0]['birth'] * 1000 - lease['owner_started_ms']) >= 1.01:
        raise ValueError('Profile owner is not a member of the closed external job')


OWNER_EXIT_TIMEOUT_SECONDS = 2.0
OWNER_EXIT_POLL_SECONDS = 0.05


def wait_for_owner_exit(owner_pid, owner_started_ms):
    """Allow bounded OS teardown after job drain; never certify a live owner.

    Callers must first validate the exact lease against a drained owned job.
    A zero job-member count can precede the owner's signaled process handle.
    PID reuse is harmless here: the original owner has ended, and the marker is
    checked again before an exit certificate is published.
    """
    deadline = time.monotonic() + OWNER_EXIT_TIMEOUT_SECONDS
    while live_process_birth_ms(owner_pid) == owner_started_ms:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise ValueError('Exact profile owner remains alive after bounded exit wait')
        time.sleep(min(OWNER_EXIT_POLL_SECONDS, remaining))

def publish_closed_profile_exits(case, pool, stop_path):
    import hashlib
    case, pool, stop_path = Path(case), Path(pool), Path(stop_path)
    stop_raw = stop_path.read_bytes()
    stop = json.loads(stop_raw)
    if stop.get('job_counters_after_cleanup', {}).get('active_processes') != 0 or not stop.get('finished'):
        raise ValueError('External job is not proven drained')
    grouped = {}
    for slot in sorted(pool.glob('slot-*')):
        marker = slot / 'in-use'
        try:
            raw = marker.read_bytes()
        except FileNotFoundError:
            continue
        lease = json.loads(raw)
        if Path(lease.get('session', '')).parent.parent != case / 'comparison':
            continue
        validate_closed_lease(lease, stop, case)
        wait_for_owner_exit(lease['owner_pid'], lease['owner_started_ms'])
        if marker.read_bytes() != raw:
            raise ValueError('Lease changed during recovery inspection')
        key = lease['owner_pid'], lease['owner_started_ms']
        grouped.setdefault(key, []).append({
            'lease_id': lease['lease_id'], 'profile_directory': str(slot), 'session': lease['session'],
        })
    results = []
    for (owner, birth), leases in grouped.items():
        target = case / 'comparison' / f'owned-job-exit-{owner}-{birth}.json'
        identity = {'owner_pid': owner, 'owner_started_ms': birth,
                    'whole_job_exit_confirmed': True, 'profile_leases': leases}
        if target.exists():
            existing = json.loads(target.read_bytes())
            owner_matches = all(existing.get(key) == identity[key] for key in (
                'owner_pid', 'owner_started_ms', 'whole_job_exit_confirmed'
            ))
            recorded_leases = existing.get('profile_leases', [])
            leases_match = all(any(all(recorded.get(key) == lease[key] for key in (
                'lease_id', 'profile_directory', 'session'
            )) for recorded in recorded_leases) for lease in leases)
            if not owner_matches or not leases_match:
                raise ValueError('Existing profile exit receipt conflicts with the exact leases')
            results.append({'path': str(target), 'status': 'existing_matching_receipt'})
            continue
        value = dict(identity, version=1, certifier='external_resource_guard_drained_job',
                     resource_stop_proof=str(stop_path),
                     resource_stop_proof_sha256=hashlib.sha256(stop_raw).hexdigest(),
                     job_counters_after_cleanup=stop['job_counters_after_cleanup'])
        temporary = target.parent / ('.recovery-' + uuid.uuid4().hex[:12] + '.pending')
        temporary.write_text(json.dumps(value, indent=2), encoding='utf-8')
        os.link('\\\\?\\' + str(temporary), '\\\\?\\' + str(target))
        temporary.unlink()
        results.append({'path': str(target), 'status': 'published_closed_job_receipt'})
    if stop_path.read_bytes() != stop_raw:
        raise ValueError('External stop proof changed during certification')
    return results
