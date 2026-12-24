"""Route boundary-stop requests to each verified launcher's physical work root."""

import hashlib
import json
from pathlib import Path


MAX_SUMMARY_BYTES = 256 * 1024
WORK_PARENTS = tuple(Path(f'{drive}:/deltasieve-work/post-icde2027')
                     for drive in ('D', 'E', 'F', 'G', 'I', 'J', 'V'))


def boundary_stop_root(name, base, *, default_parent=None, allowed_parents=None):
    """Use a launcher-bound physical root, retaining the legacy I: default."""
    default_parent = default_parent or Path('I:/deltasieve-work/post-icde2027')
    allowed_parents = WORK_PARENTS if allowed_parents is None else allowed_parents
    if not name or Path(name).name != name or '/' in name or '\\' in name:
        raise ValueError('Controller name must be one path component')
    root = default_parent / name
    summary_path = base / (name + '-summary.json')
    if summary_path.exists():
        with summary_path.open('rb') as stream:
            raw = stream.read(MAX_SUMMARY_BYTES + 1)
        if len(raw) > MAX_SUMMARY_BYTES:
            raise ValueError('Controller summary exceeds its byte bound')
        summary = json.loads(raw)
        if not isinstance(summary, dict):
            raise ValueError('Controller summary must be an object')
        if 'physical_work_root' in summary:
            launcher = base / ('run-' + name + '.py')
            with launcher.open('rb') as stream:
                identity = hashlib.file_digest(stream, 'sha256').hexdigest()
            if identity != summary.get('launcher_template_sha256'):
                raise ValueError('Physical work root is not bound to the launcher')
            root = Path(summary['physical_work_root'])

    permitted = {parent.resolve() for parent in allowed_parents}
    resolved = root.resolve()
    if root.name != name or resolved.name != name or resolved.parent not in permitted:
        raise ValueError('Controller work root escapes the allowed named directories')
    if not root.is_dir():
        raise FileNotFoundError('Controller work root does not exist: ' + str(root))
    return root


def request_boundary_stops(active, reason, base):
    """Return delivery evidence instead of reporting an undelivered stop as sent."""
    results = []
    for controller in active:
        name = controller['name']
        try:
            root = boundary_stop_root(name, base)
            path = root / 'stop-after-current'
            path.write_text(reason + '\n', encoding='utf-8')
            results.append({'name': name, 'status': 'stop_file_written', 'path': str(path)})
        except (OSError, ValueError, TypeError) as error:
            results.append({'name': name, 'status': 'stop_delivery_failed',
                            'error': f'{type(error).__name__}: {error}'})
    return results
