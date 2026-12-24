import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import health_boundary_stop as routing


class BoundaryStopTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.parent = Path(self.temporary.name)
        self.base = self.parent / 'bindings'
        self.base.mkdir()
        self.name = 'production-v118-worker1-fixture'
        self.work = self.parent / self.name
        self.work.mkdir()
        launcher = self.base / ('run-' + self.name + '.py')
        launcher.write_text('# Inert fixture\n')
        self.summary = {
            'physical_work_root': str(self.work),
            'launcher_template_sha256': hashlib.sha256(launcher.read_bytes()).hexdigest(),
        }
        self.summary_path = self.base / (self.name + '-summary.json')
        self.summary_path.write_text(json.dumps(self.summary))

    def deliver(self):
        with patch.object(routing, 'WORK_PARENTS', (self.parent,)):
            return routing.request_boundary_stops([{'name': self.name}], 'Stop safely', self.base)

    def test_delivers_to_manifest_root_instead_of_default_drive(self):
        result = self.deliver()
        self.assertEqual(result[0]['status'], 'stop_file_written')
        self.assertEqual((self.work / 'stop-after-current').read_text(), 'Stop safely\n')

    def test_changed_launcher_prevents_delivery(self):
        (self.base / ('run-' + self.name + '.py')).write_text('# Changed fixture\n')
        self.assertEqual(self.deliver()[0]['status'], 'stop_delivery_failed')
        self.assertFalse((self.work / 'stop-after-current').exists())

    def test_manifest_cannot_redirect_stop_outside_allowed_parent(self):
        outside = self.parent / 'outside' / self.name
        outside.mkdir(parents=True)
        self.summary['physical_work_root'] = str(outside)
        self.summary_path.write_text(json.dumps(self.summary))
        self.assertEqual(self.deliver()[0]['status'], 'stop_delivery_failed')
        self.assertFalse((outside / 'stop-after-current').exists())

    def test_malformed_manifest_is_reported_as_delivery_failure(self):
        self.summary_path.write_text('{')
        self.assertEqual(self.deliver()[0]['status'], 'stop_delivery_failed')
        self.assertFalse((self.work / 'stop-after-current').exists())

    def test_legacy_controller_without_summary_keeps_default_root(self):
        self.summary_path.unlink()
        root = routing.boundary_stop_root(self.name, self.base, default_parent=self.parent,
                                          allowed_parents=[self.parent])
        self.assertEqual(root, self.work)

    def test_controller_name_cannot_traverse_directories(self):
        with self.assertRaises(ValueError):
            routing.boundary_stop_root('../elsewhere', self.base,
                                       default_parent=self.parent, allowed_parents=[self.parent])


if __name__ == '__main__':
    unittest.main()
