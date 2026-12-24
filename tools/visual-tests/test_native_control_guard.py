"""Safety boundaries of the native-control supervisor, without starting Excel."""

import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import native_control_guard as guard


class NativeControlGuardTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.directory = Path(self.temporary.name)
        (self.directory / "temp").mkdir()
        self.events = []
        self.process = SimpleNamespace(pid=4242, poll=Mock(return_value=None), returncode=1)
        self.job = Mock()
        self.job.__enter__ = Mock(return_value=self.job)
        self.job.__exit__ = Mock(return_value=False)
        self.job.spawn.return_value = self.process
        self.job.terminate.side_effect = lambda: self.events.append("terminate")
        self.native = SimpleNamespace(
            HELPERS="test helpers",
            MemoryJob=Mock(return_value=self.job),
            wait_for_owned_job_exit=Mock(side_effect=self.drain),
        )
        self.recover = Mock(side_effect=self.recover_profiles)
        self.owners = [{"pid": 1234, "birth": 123.456, "name": "deltasieve.exe"}]

    def drain(self, job):
        self.assertIs(job, self.job)
        self.events.append("drain")
        return {"active_processes": 0}

    def recover_profiles(self, directory, pool, proof_path):
        self.events.append("recover")
        proof = json.loads(proof_path.read_text(encoding="utf-8"))
        self.assertEqual(proof["job_counters_after_cleanup"]["active_processes"], 0)
        self.assertEqual(proof["owned_processes"], self.owners)
        return [{"path": "test certificate"}]

    def run_control(self, health):
        def observe(job):
            self.assertIs(job, self.job)
            self.events.append("observe")
            return self.owners

        with patch.object(guard.psutil, "Process"), \
                patch.object(guard, "observe_owned_processes", side_effect=observe):
            return guard.run_control(
                ["native-test"], self.directory,
                native=self.native, profile_pool=self.directory / "pool",
                publish_profile_exits=self.recover, require_healthy_desktop=health,
            )

    def test_health_abort_captures_owners_drains_then_recovers(self):
        health = Mock(side_effect=[None, RuntimeError("DWM pressure")])
        with self.assertRaisesRegex(RuntimeError, "DWM pressure"):
            self.run_control(health)
        self.assertEqual(self.events, ["observe", "terminate", "drain", "recover"])
        proof = json.loads((self.directory / "native-control-resource-stop.json").read_bytes())
        self.assertEqual(proof["owned_processes"], self.owners)
        self.assertEqual(proof["error"], "DWM pressure")
        self.assertFalse((self.directory / "native-control.receipt.json").exists())

    def test_expected_nonzero_workbook_result_is_not_a_resource_abort(self):
        self.process.poll.return_value = 1
        receipt = self.run_control(Mock())
        self.assertEqual(receipt["returncode"], 1)
        self.assertEqual(receipt["job_counters"]["active_processes"], 0)
        self.job.terminate.assert_not_called()
        self.recover.assert_not_called()
        self.assertFalse((self.directory / "native-control-resource-stop.json").exists())

    def test_preflight_failure_starts_no_job(self):
        with self.assertRaisesRegex(RuntimeError, "preflight"):
            self.run_control(Mock(side_effect=RuntimeError("preflight")))
        self.native.MemoryJob.assert_not_called()
        self.assertFalse((self.directory / "native-control.log").exists())

    def test_unconfirmed_drain_cannot_publish_or_recover(self):
        self.native.wait_for_owned_job_exit.side_effect = RuntimeError("drain failed")
        with self.assertRaisesRegex(RuntimeError, "drain failed"):
            self.run_control(Mock(side_effect=[None, RuntimeError("health")]))
        self.job.terminate.assert_called_once()
        self.recover.assert_not_called()
        self.assertFalse((self.directory / "native-control-resource-stop.json").exists())

    def test_recovery_failure_preserves_drain_proof_and_original_error(self):
        self.recover.side_effect = ValueError("owner not proven")
        with self.assertRaisesRegex(RuntimeError, "recovery remains unconfirmed") as caught:
            self.run_control(Mock(side_effect=[None, RuntimeError("DWM pressure")]))
        self.assertEqual(str(caught.exception.__cause__), "DWM pressure")
        recovery = json.loads((self.directory / "native-control-profile-recovery.json").read_bytes())
        self.assertEqual(recovery["status"], "recovery_not_confirmed")
        proof = json.loads((self.directory / "native-control-resource-stop.json").read_bytes())
        self.assertEqual(proof["job_counters_after_cleanup"]["active_processes"], 0)

    def test_nonzero_active_process_count_never_certifies_recovery(self):
        self.process.poll.return_value = 1
        self.native.wait_for_owned_job_exit.side_effect = [
            {"active_processes": 1}, {"active_processes": 1},
        ]
        with self.assertRaisesRegex(RuntimeError, "Cannot confirm aborted native job exit"):
            self.run_control(Mock())
        self.recover.assert_not_called()
        self.assertFalse((self.directory / "native-control-resource-stop.json").exists())

    def test_failed_membership_inspection_still_terminates_the_job(self):
        self.job.process_ids.side_effect = OSError("membership unavailable")
        with self.assertRaisesRegex(OSError, "membership unavailable"):
            guard.observe_owned_processes(self.job)
        owners, error = guard.observe_and_terminate_owned_job(self.job)
        self.assertEqual(owners, [])
        self.assertIn("membership unavailable", error)
        self.job.terminate.assert_called_once()

    def test_json_publication_cannot_overwrite_an_earlier_proof(self):
        path = self.directory / "proof.json"
        guard.publish_json(path, {"first": True})
        with self.assertRaises(FileExistsError):
            guard.publish_json(path, {"second": True})
        self.assertEqual(json.loads(path.read_bytes()), {"first": True})
        self.assertEqual(list(self.directory.glob("*.pending")), [])


if __name__ == "__main__":
    unittest.main()
