import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from health_controller_snapshots import ControllerSnapshots, MAX_STATE_BYTES


class ControllerSnapshotsTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.path = Path(self.directory.name) / 'controller-state.json'
        self.reader = ControllerSnapshots()
        self.state = {'status': 'running', 'controller_pid': 123, 'started': 100}

    def write_state(self):
        self.path.write_text(json.dumps(self.state), encoding='utf-8')

    def test_sharing_violation_keeps_snapshot_and_tracks_unavailability(self):
        self.write_state()
        self.assertEqual(self.reader.read(self.path, 10), self.state)
        with patch.object(Path, 'open', side_effect=PermissionError('sharing violation')):
            self.assertEqual(self.reader.read(self.path, 15), self.state)
            self.assertEqual(self.reader.read(self.path, 45), self.state)
        self.assertEqual(self.reader.unavailable_for(45), 30)
        self.assertIn('PermissionError', self.reader.errors[str(self.path)])

    def test_recovery_clears_error_and_accepts_new_state(self):
        self.write_state()
        self.reader.read(self.path, 10)
        self.path.write_text('{', encoding='utf-8')
        self.assertEqual(self.reader.read(self.path, 20), self.state)
        self.state['status'] = 'stopped_at_boundary'
        self.write_state()
        self.assertEqual(self.reader.read(self.path, 30), self.state)
        self.assertEqual(self.reader.errors, {})
        self.assertEqual(self.reader.unavailable_for(60), 0)

    def test_missing_old_registration_is_expected_but_lost_snapshot_is_not(self):
        self.assertIsNone(self.reader.read(self.path, 0))
        self.assertEqual(self.reader.errors, {})
        self.write_state()
        self.reader.read(self.path, 1)
        self.path.unlink()
        self.assertEqual(self.reader.read(self.path, 2), self.state)
        self.assertEqual(self.reader.unavailable_for(32), 30)

    def test_first_read_error_does_not_invent_an_identity(self):
        with patch.object(Path, 'open', side_effect=PermissionError('locked')):
            self.assertIsNone(self.reader.read(self.path, 10))
        self.assertEqual(self.reader.unavailable_for(40), 30)

    def test_oversized_and_non_object_states_are_rejected(self):
        for raw in (' ' * (MAX_STATE_BYTES + 1), '[]'):
            with self.subTest(raw_length=len(raw)):
                self.path.write_text(raw, encoding='utf-8')
                self.assertIsNone(self.reader.read(self.path, 10))
                self.assertIn('ValueError', self.reader.errors[str(self.path)])

    def test_unrelated_programming_errors_are_not_swallowed(self):
        with patch.object(Path, 'open', side_effect=RuntimeError('unexpected bug')):
            with self.assertRaises(RuntimeError):
                self.reader.read(self.path, 10)


if __name__ == '__main__':
    unittest.main()
