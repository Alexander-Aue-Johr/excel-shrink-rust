"""Verify a closed producer prefix while reporting its actual startup progress."""

import hashlib
import json
from pathlib import Path
import time


def file_hash(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def verify_resume_checkpoint(rows, report_progress, *, interval_seconds=2):
    """Report before I/O, periodically between files, and after full verification.

    The callback may raise to honour a stop request before another file is read.
    Shared closed-job receipts are checked once per invocation; contradictory
    bindings to the same receipt still fail. Every candidate is freshly hashed.
    """
    receipts = {}
    last_report = None
    for verified, row in enumerate(rows):
        now = time.monotonic()
        if last_report is None or now - last_report >= interval_seconds:
            report_progress(verified, len(receipts), row['name'])
            last_report = now
        if file_hash(row['effective_candidate']) != row['effective_candidate_sha256']:
            raise ValueError('Previously retained candidate changed: ' + row['name'])
        path = Path(row['producer_receipt'])
        expected = row['producer_receipt_sha256']
        if path in receipts:
            if receipts[path] != expected:
                raise ValueError('Shared producer receipt has contradictory bindings')
            continue
        if file_hash(path) != expected:
            raise ValueError('Previously closed producer receipt changed')
        receipt = json.loads(path.read_bytes())
        if receipt['returncode'] != 0 or receipt['job_counters']['active_processes'] != 0:
            raise ValueError('Producer job is not proven successful and closed')
        receipts[path] = expected
    report_progress(len(rows), len(receipts), None)
    return {'verified_candidates': len(rows), 'verified_closed_receipts': len(receipts)}
