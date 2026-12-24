"""Bound native Excel controls and retain proof needed to recover their profiles."""

import json
import os
from pathlib import Path
import time
import uuid

import psutil


MEMORY_LIMIT_BYTES = 12 * 1024**3
POLL_SECONDS = 2


def publish_json(path, value):
    """Publish a complete new artifact without replacing an earlier result."""
    pending = path.with_name(path.name + "." + uuid.uuid4().hex + ".pending")
    with pending.open("x", encoding="utf-8") as stream:
        json.dump(value, stream, indent=2)
        stream.flush()
        os.fsync(stream.fileno())
    try:
        os.link(pending, path)
    finally:
        pending.unlink()


def observe_owned_processes(job):
    """Sample membership before termination; never infer historical owners later."""
    owners = []
    for pid in job.process_ids():
        try:
            process = psutil.Process(pid)
            owners.append({
                "pid": pid,
                "birth": process.create_time(),
                "name": process.name(),
            })
        except (psutil.NoSuchProcess, psutil.AccessDenied) as error:
            owners.append({"pid": pid, "inspection_error": type(error).__name__})
    return owners


def observe_and_terminate_owned_job(job):
    # Inspection failure must not prevent draining our job. The strict recovery
    # helper will reject a lease whose owner could not be established.
    sampling_error = None
    try:
        owners = observe_owned_processes(job)
    except Exception as inspection_error:
        owners = []
        sampling_error = repr(inspection_error)

    job.terminate()
    return owners, sampling_error


def run_control(command, directory, *, native, profile_pool,
                publish_profile_exits, require_healthy_desktop, timeout_seconds=900):
    """Return closed native results, including expected nonzero workbook failures.

    The caller supplies the existing Windows job adapter and strict profile-exit
    publisher. Health, memory and elapsed-time failures terminate only this job.
    No recovery certificate is attempted until its active-process count is zero.
    """
    directory = Path(directory)
    require_healthy_desktop()
    started = time.time()
    environment = dict(os.environ, TEMP=str(directory / "temp"), TMP=str(directory / "temp"))
    with (directory / "native-control.log").open("xb") as log:
        with native.MemoryJob(native.HELPERS, MEMORY_LIMIT_BYTES) as job:
            try:
                process = job.spawn(command, cwd="D:/DSV2", env=environment,
                                    stdout=log, stderr=log)
                psutil.Process(process.pid).nice(psutil.BELOW_NORMAL_PRIORITY_CLASS)
                while process.poll() is None:
                    require_healthy_desktop()
                    if job.memory_events():
                        raise RuntimeError("Native control reached its owned-job memory limit")
                    if time.time() - started >= timeout_seconds:
                        raise RuntimeError("Native control exceeded its elapsed-time budget")
                    time.sleep(POLL_SECONDS)
                counters = native.wait_for_owned_job_exit(job)
                if counters["active_processes"] != 0:
                    raise RuntimeError("Native control job is not drained")
            except BaseException as error:
                owners, sampling_error = observe_and_terminate_owned_job(job)
                counters = native.wait_for_owned_job_exit(job)
                if counters["active_processes"] != 0:
                    raise RuntimeError("Cannot confirm aborted native job exit") from error
                proof = {
                    "command": command,
                    "started": started,
                    "finished": time.time(),
                    "error_type": type(error).__name__,
                    "error": str(error),
                    "owned_processes": owners,
                    "membership_sampling_error": sampling_error,
                    "job_counters_after_cleanup": counters,
                }
                stop_path = directory / "native-control-resource-stop.json"
                publish_json(stop_path, proof)
                try:
                    certificates = publish_profile_exits(directory, Path(profile_pool), stop_path)
                except Exception as recovery_error:
                    publish_json(directory / "native-control-profile-recovery.json", {
                        "status": "recovery_not_confirmed",
                        "error_type": type(recovery_error).__name__,
                        "error": str(recovery_error),
                    })
                    raise RuntimeError("Native job drained; profile recovery remains unconfirmed") from error
                publish_json(directory / "native-control-profile-recovery.json", {
                    "status": "closed_profile_exit_certificates_published",
                    "certificates": certificates,
                })
                raise

    receipt = {
        "command": command,
        "started": started,
        "finished": time.time(),
        "returncode": process.returncode,
        "job_counters": counters,
    }
    publish_json(directory / "native-control.receipt.json", receipt)
    return receipt
