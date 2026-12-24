"""Keep controller identities observable through transient status-file failures."""

import json


MAX_STATE_BYTES = 256 * 1024


class ControllerSnapshots:
    """Retain last readable states, never treating a cached identity as proof of life.

    The caller must recheck the PID, process birth and launcher on every poll.
    Persistent read errors remain visible so it can request a boundary stop.
    Callers supply names from the existing bounded controller roster.
    """

    def __init__(self):
        self._snapshots = {}
        self._failure_since = {}
        self.errors = {}

    def read(self, path, now):
        key = str(path)
        try:
            with path.open('rb') as stream:
                raw = stream.read(MAX_STATE_BYTES + 1)
            if len(raw) > MAX_STATE_BYTES:
                raise ValueError('Controller state exceeds its byte bound')
            state = json.loads(raw)
            if not isinstance(state, dict):
                raise ValueError('Controller state must be an object')
        except (OSError, ValueError) as error:
            # Old registered controllers need not have a state file. Losing a
            # previously readable state, however, must remain observable.
            if isinstance(error, FileNotFoundError) and key not in self._snapshots:
                self.errors.pop(key, None)
                self._failure_since.pop(key, None)
                return None
            self.errors[key] = f'{type(error).__name__}: {error}'
            self._failure_since.setdefault(key, now)
            return self._snapshots.get(key)

        self._snapshots[key] = state
        self.errors.pop(key, None)
        self._failure_since.pop(key, None)
        return state

    def unavailable_for(self, now):
        return max((max(0, now - started) for started in self._failure_since.values()), default=0)
