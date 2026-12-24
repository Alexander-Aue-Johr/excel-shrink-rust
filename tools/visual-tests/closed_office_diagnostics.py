"""Remove disposable Office logs only after a bound preparation job has exited."""

import hashlib
import json
from pathlib import Path
import re


LOG_NAME = re.compile(
    r'^(?:Additional|Primary)\d+_[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\.log$',
    re.IGNORECASE,
)


def clean_closed_preparation_logs(run_root, receipt_path, receipt_sha256):
    """Keep inputs/results and locked files; never recurse or clean global temp."""
    run_root = Path(run_root).resolve(strict=True)
    receipt_path = Path(receipt_path).resolve(strict=True)
    case = receipt_path.parent
    case.relative_to(run_root)
    if not re.fullmatch(r'case-\d{6}', case.name):
        raise ValueError('Expected an individual preparation case directory')
    raw = receipt_path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != receipt_sha256:
        raise ValueError('Native closure receipt identity changed')
    receipt = json.loads(raw)
    if receipt['returncode'] != 0 or receipt['job_counters']['active_processes'] != 0:
        raise ValueError('Preparation job closure is not proven')
    command = receipt['command']
    for argument, expected in (
        ('--output', case / 'generated'),
        ('--source-manifest', case / 'source.json'),
    ):
        if command.count(argument) != 1:
            raise ValueError('Native receipt lacks a unique preparation path')
        actual = Path(command[command.index(argument) + 1]).resolve()
        if actual != expected:
            raise ValueError('Native receipt belongs to another preparation case')

    result_path = case / 'closed-office-log-cleanup.json'
    if result_path.exists():
        previous = json.loads(result_path.read_bytes())
        if previous['receipt_sha256'] != receipt_sha256 or previous['status'] != 'complete':
            raise ValueError('Previous cleanup does not match this closed job')
        return previous

    candidates = []
    for root in (
        case / 'temp/Diagnostics/EXCEL',
        case / 'generated/workers/temp/Diagnostics/EXCEL',
    ):
        for directory in (root, root / 'Additional', root / 'Primary'):
            if not directory.is_dir() or directory.is_symlink() or directory.is_junction():
                continue
            directory.resolve().relative_to(case)
            for path in directory.iterdir():
                if not LOG_NAME.fullmatch(path.name) or not path.is_file() or path.is_symlink():
                    continue
                path.resolve().relative_to(root.resolve())
                candidates.append({'file': str(path), 'bytes': path.stat().st_size})

    plan_path = case / 'closed-office-log-cleanup-plan.json'
    with plan_path.open('x', encoding='utf-8') as stream:
        json.dump({'receipt': str(receipt_path), 'receipt_sha256': receipt_sha256,
                   'candidates': candidates}, stream, indent=2)
    deleted = []
    skipped = []
    for item in candidates:
        path = Path(item['file'])
        try:
            path.unlink()
            deleted.append(item)
        except PermissionError:
            skipped.append(item)
    result = {'status': 'complete', 'receipt': str(receipt_path),
              'receipt_sha256': receipt_sha256, 'deleted': deleted, 'skipped_locked': skipped,
              'deleted_bytes': sum(item['bytes'] for item in deleted),
              'scope': 'Named Additional/Primary logs in closed case-local diagnostics only.'}
    with result_path.open('x', encoding='utf-8') as stream:
        json.dump(result, stream, indent=2)
    return result
