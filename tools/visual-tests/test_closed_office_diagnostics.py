import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from closed_office_diagnostics import clean_closed_preparation_logs


class ClosedOfficeDiagnosticsTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary.name).resolve()
        self.addCleanup(self.clean_fixture)
        self.run = self.root / 'run'
        self.case = self.run / 'case-000001'
        self.diagnostics = self.case / 'generated/workers/temp/Diagnostics/EXCEL'
        self.diagnostics.mkdir(parents=True)
        self.receipt = self.case / 'native-control.receipt.json'
        self.document = {
            'returncode': 0, 'job_counters': {'active_processes': 0},
            'command': ['excel-check-performance.exe', '--source-manifest', str(self.case / 'source.json'),
                        '--output', str(self.case / 'generated')],
        }
        self.write_receipt()

    def clean_fixture(self):
        # Verify the generated target before TemporaryDirectory recursively removes it.
        self.root.relative_to(Path(tempfile.gettempdir()).resolve())
        self.temporary.cleanup()

    def write_receipt(self):
        self.receipt.write_text(json.dumps(self.document))
        self.identity = hashlib.sha256(self.receipt.read_bytes()).hexdigest()

    def log(self, parent=None):
        parent = parent or self.diagnostics
        parent.mkdir(parents=True, exist_ok=True)
        file = parent / 'Additional12345678_12345678-1234-1234-1234-123456789abc.log'
        file.write_bytes(b'disposable log')
        return file

    def clean(self):
        return clean_closed_preparation_logs(self.run, self.receipt, self.identity)

    def test_removes_only_named_case_local_logs_and_is_idempotent(self):
        logs = [self.log(), self.log(self.diagnostics / 'Additional'), self.log(self.diagnostics / 'Primary')]
        keep = self.diagnostics / 'result.xlsx'
        keep.write_bytes(b'keep')
        unrelated = self.case / 'Additional12345678_12345678-1234-1234-1234-123456789abc.log'
        unrelated.write_bytes(b'keep')
        first = self.clean()
        self.assertEqual(len(first['deleted']), 3)
        self.assertTrue(all(not path.exists() for path in logs))
        self.assertEqual(keep.read_bytes(), b'keep')
        self.assertEqual(unrelated.read_bytes(), b'keep')
        self.assertEqual(first, self.clean())

    def test_active_job_keeps_logs(self):
        log = self.log()
        self.document['job_counters']['active_processes'] = 1
        self.write_receipt()
        with self.assertRaises(ValueError):
            self.clean()
        self.assertTrue(log.exists())

    def test_failed_job_keeps_logs(self):
        log = self.log()
        self.document['returncode'] = 1
        self.write_receipt()
        with self.assertRaises(ValueError):
            self.clean()
        self.assertTrue(log.exists())

    def test_changed_receipt_keeps_logs(self):
        log = self.log()
        self.receipt.write_text('{}')
        with self.assertRaises(ValueError):
            self.clean()
        self.assertTrue(log.exists())

    def test_other_case_or_run_is_rejected(self):
        log = self.log()
        self.document['command'][-1] = str(self.root / 'foreign/generated')
        self.write_receipt()
        with self.assertRaises(ValueError):
            self.clean()
        (self.root / 'foreign').mkdir()
        with self.assertRaises(ValueError):
            clean_closed_preparation_logs(self.root / 'foreign', self.receipt, self.identity)
        self.assertTrue(log.exists())

    def test_locked_log_is_recorded_without_force(self):
        log = self.log()
        original_unlink = Path.unlink

        def guarded_unlink(path, *args, **kwargs):
            if path == log:
                raise PermissionError('synthetic locked file')
            return original_unlink(path, *args, **kwargs)

        with patch.object(Path, 'unlink', guarded_unlink):
            result = self.clean()
        self.assertEqual(result['deleted_bytes'], 0)
        self.assertEqual(len(result['skipped_locked']), 1)
        self.assertTrue(log.exists())


if __name__ == '__main__':
    unittest.main()
