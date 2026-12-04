"""Exercise bounded owner teardown and fail-closed certificate publication."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

SPEC = importlib.util.spec_from_file_location(
    'profile_recovery_v2', Path(__file__).parents[1] / 'native_resource_profile_recovery_v2.py')
recovery = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(recovery)


class Clock:
    def __init__(self):
        self.now = 0.0
        self.sleeps = []

    def monotonic(self):
        return self.now

    def sleep(self, seconds):
        self.sleeps.append(seconds)
        self.now += seconds


class OwnerExitTests(unittest.TestCase):
    def test_already_exited_owner_requires_no_wait(self):
        clock = Clock()
        with mock.patch.object(recovery, 'time', clock), mock.patch.object(
                recovery, 'live_process_birth_ms', return_value=None):
            recovery.wait_for_owner_exit(42, 1000)
        self.assertEqual(clock.sleeps, [])

    def test_delayed_exit_is_observed_before_certification(self):
        clock = Clock()
        with mock.patch.object(recovery, 'time', clock), mock.patch.object(
                recovery, 'live_process_birth_ms', side_effect=[1000, 1000, None]) as observe:
            recovery.wait_for_owner_exit(42, 1000)
        self.assertEqual(observe.call_count, 3)
        self.assertAlmostEqual(clock.now, 0.1)

    def test_reused_pid_does_not_wait_for_unrelated_new_owner(self):
        clock = Clock()
        with mock.patch.object(recovery, 'time', clock), mock.patch.object(
                recovery, 'live_process_birth_ms', return_value=2000):
            recovery.wait_for_owner_exit(42, 1000)
        self.assertEqual(clock.sleeps, [])

    def test_live_owner_is_rejected_at_bounded_deadline(self):
        clock = Clock()
        with mock.patch.object(recovery, 'time', clock), mock.patch.object(
                recovery, 'live_process_birth_ms', return_value=1000):
            with self.assertRaisesRegex(ValueError, 'remains alive'):
                recovery.wait_for_owner_exit(42, 1000)
        self.assertAlmostEqual(clock.now, recovery.OWNER_EXIT_TIMEOUT_SECONDS)
        self.assertTrue(all(0 < delay <= recovery.OWNER_EXIT_POLL_SECONDS for delay in clock.sleeps))

    def test_identity_inspection_failure_is_not_an_exit(self):
        with mock.patch.object(recovery, 'live_process_birth_ms', side_effect=OSError('denied')):
            with self.assertRaises(OSError):
                recovery.wait_for_owner_exit(42, 1000)


class CertificateTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        root = Path(self.temporary.name)
        self.case = root / 'case'
        self.comparison = self.case / 'comparison'
        self.comparison.mkdir(parents=True)
        self.pool = root / 'pool'
        slot = self.pool / 'slot-000'
        slot.mkdir(parents=True)
        self.marker = slot / 'in-use'
        self.lease = dict(version=1, lease_id='synthetic-lease', owner_pid=424242,
                          owner_started_ms=1000000,
                          session=str(self.comparison / 'resident-O' / 'session'))
        self.marker.write_text(json.dumps(self.lease), encoding='utf-8')
        self.stop = dict(finished=12345, job_counters_after_cleanup={'active_processes': 0},
                         owned_processes=[{'pid': 424242, 'birth': 1000.0, 'name': 'deltasieve.exe'}])
        self.stop_path = self.case / 'native-resource-stop.json'
        self.save_stop()

    def save_stop(self):
        self.stop_path.write_text(json.dumps(self.stop), encoding='utf-8')

    def publish(self):
        return recovery.publish_closed_profile_exits(self.case, self.pool, self.stop_path)

    def certificates(self):
        return list(self.comparison.glob('owned-job-exit-*.json'))

    def test_delayed_owner_exit_publishes_one_certificate_without_freeing_marker(self):
        clock = Clock()
        marker_before = self.marker.read_bytes()
        with mock.patch.object(recovery, 'time', clock), mock.patch.object(
                recovery, 'live_process_birth_ms', side_effect=[1000000, None]):
            result = self.publish()
        self.assertEqual(len(result), 1)
        self.assertEqual(len(self.certificates()), 1)
        self.assertEqual(self.marker.read_bytes(), marker_before)
        certificate = json.loads(self.certificates()[0].read_bytes())
        self.assertTrue(certificate['whole_job_exit_confirmed'])
        self.assertEqual(certificate['profile_leases'][0]['lease_id'], 'synthetic-lease')

    def test_undrained_job_is_rejected_before_owner_inspection(self):
        self.stop['job_counters_after_cleanup']['active_processes'] = 1
        self.save_stop()
        with mock.patch.object(recovery, 'live_process_birth_ms') as observe:
            with self.assertRaisesRegex(ValueError, 'not proven drained'):
                self.publish()
        observe.assert_not_called()
        self.assertEqual(self.certificates(), [])

    def test_owner_outside_drained_job_is_rejected(self):
        self.stop['owned_processes'][0]['pid'] = 424243
        self.save_stop()
        with mock.patch.object(recovery, 'live_process_birth_ms') as observe:
            with self.assertRaisesRegex(ValueError, 'not a member'):
                self.publish()
        observe.assert_not_called()
        self.assertEqual(self.certificates(), [])

    def test_live_owner_never_gets_a_certificate(self):
        clock = Clock()
        with mock.patch.object(recovery, 'time', clock), mock.patch.object(
                recovery, 'live_process_birth_ms', return_value=1000000):
            with self.assertRaisesRegex(ValueError, 'remains alive'):
                self.publish()
        self.assertEqual(self.certificates(), [])
        self.assertTrue(self.marker.exists())

    def test_lease_changed_during_wait_is_rejected(self):
        def changed_owner(_pid):
            replacement = dict(self.lease, lease_id='different-lease')
            self.marker.write_text(json.dumps(replacement), encoding='utf-8')
            return None

        with mock.patch.object(recovery, 'live_process_birth_ms', side_effect=changed_owner):
            with self.assertRaisesRegex(ValueError, 'Lease changed'):
                self.publish()
        self.assertEqual(self.certificates(), [])

    def test_conflicting_existing_certificate_is_not_overwritten(self):
        target = self.comparison / 'owned-job-exit-424242-1000000.json'
        target.write_text(json.dumps({'owner_pid': 1}), encoding='utf-8')
        before = target.read_bytes()
        with mock.patch.object(recovery, 'live_process_birth_ms', return_value=None):
            with self.assertRaisesRegex(ValueError, 'conflicts'):
                self.publish()
        self.assertEqual(target.read_bytes(), before)

    def test_matching_certificate_is_idempotent(self):
        with mock.patch.object(recovery, 'live_process_birth_ms', return_value=None):
            self.publish()
            before = self.certificates()[0].read_bytes()
            repeated = self.publish()
        self.assertEqual(repeated[0]['status'], 'existing_matching_receipt')
        self.assertEqual(self.certificates()[0].read_bytes(), before)


if __name__ == '__main__':
    unittest.main()
