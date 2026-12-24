import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import resume_checkpoint_verification as verification


class ResumeCheckpointTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.receipt = self.root / 'receipt.json'
        self.receipt.write_text(json.dumps({'returncode': 0, 'job_counters': {'active_processes': 0}}))
        self.rows = []
        for index in range(2):
            candidate = self.root / f'candidate-{index}.xlsx'
            candidate.write_bytes(b'closed candidate ' + str(index).encode())
            self.rows.append({
                'name': candidate.name, 'effective_candidate': str(candidate),
                'effective_candidate_sha256': hashlib.sha256(candidate.read_bytes()).hexdigest(),
                'producer_receipt': str(self.receipt),
                'producer_receipt_sha256': hashlib.sha256(self.receipt.read_bytes()).hexdigest(),
            })

    def test_reports_start_intermediate_progress_and_completion(self):
        reports = []
        with patch.object(verification.time, 'monotonic', side_effect=[0, 3]):
            result = verification.verify_resume_checkpoint(self.rows, lambda *args: reports.append(args))
        self.assertEqual(reports[0][0], 0)
        self.assertIn(1, [row[0] for row in reports])
        self.assertEqual(reports[-1], (2, 1, None))
        self.assertEqual(result, {'verified_candidates': 2, 'verified_closed_receipts': 1})

    def test_checks_a_shared_receipt_once_without_skipping_candidate_hashes(self):
        with patch.object(verification, 'file_hash', wraps=verification.file_hash) as hashes:
            verification.verify_resume_checkpoint(self.rows, lambda *args: None)
        receipt_reads = [call for call in hashes.call_args_list if Path(call.args[0]) == self.receipt]
        self.assertEqual(len(receipt_reads), 1)
        self.assertEqual(hashes.call_count, 3)

    def test_modified_candidate_is_rejected(self):
        Path(self.rows[1]['effective_candidate']).write_bytes(b'changed')
        with self.assertRaises(ValueError):
            verification.verify_resume_checkpoint(self.rows, lambda *args: None)

    def test_contradictory_shared_receipt_binding_is_rejected(self):
        self.rows[1]['producer_receipt_sha256'] = '0' * 64
        with self.assertRaises(ValueError):
            verification.verify_resume_checkpoint(self.rows, lambda *args: None)

    def test_failed_or_live_job_is_rejected(self):
        for receipt in [{'returncode': 1, 'job_counters': {'active_processes': 0}},
                        {'returncode': 0, 'job_counters': {'active_processes': 1}}]:
            with self.subTest(receipt=receipt):
                self.receipt.write_text(json.dumps(receipt))
                identity = hashlib.sha256(self.receipt.read_bytes()).hexdigest()
                for row in self.rows:
                    row['producer_receipt_sha256'] = identity
                with self.assertRaises(ValueError):
                    verification.verify_resume_checkpoint(self.rows, lambda *args: None)

    def test_stop_callback_prevents_further_file_reads(self):
        def stop(*args):
            raise RuntimeError('Stop requested')
        with patch.object(verification, 'file_hash') as hashes:
            with self.assertRaises(RuntimeError):
                verification.verify_resume_checkpoint(self.rows, stop)
        hashes.assert_not_called()


if __name__ == '__main__':
    unittest.main()
