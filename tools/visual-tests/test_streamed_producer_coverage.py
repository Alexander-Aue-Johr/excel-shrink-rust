import copy
import unittest

from streamed_producer_coverage import rebase_candidate


class ReplayedCandidateTests(unittest.TestCase):
    def setUp(self):
        self.previous = {
            'corpus': 'fixture', 'name': 'book.xlsx', 'original_sha256': 'a' * 64,
            'original_bytes': 100, 'sheetshrink': 'old.xlsx',
            'sheetshrink_sha256': 'b' * 64, 'sheetshrink_bytes': 50,
            'workbook_reduction_percent': 50,
            'producer_revision_lineage': {'old_lineage': True},
            'sheetshrink_validation_status': 'native_current_workflow_completed_with_findings',
            'check_performance_status': 'pending_variant_inventory',
            'evidence_candidates': [{'researcher_reviewed': True, 'different_regions': 1}],
            'native_future_snapshot': {'old_candidate_only': True},
            'native_declaration_evidence': {'old_candidate_only': True},
            'capture_extent_revalidation': {'old_candidate_only': True},
            'worksheets': [{'name': 'Sheet1', 'part': 'xl/worksheets/sheet1.xml',
                            'xml_bytes': 100, 'optimized_xml_bytes': 50,
                            'pixel_comparisons_recorded': 3,
                            'issue': 'source_declaration_issue',
                            'declaration_issue_resolution': 'old_native_proof',
                            'declaration_evidence_source_sha256': 'd' * 64}],
        }
        self.generation = {
            'corpus': 'fixture', 'name': 'book.xlsx', 'original_sha256': 'a' * 64,
            'sheetshrink': 'old.xlsx', 'sheetshrink_sha256': 'b' * 64,
            'effective_candidate': 'new.xlsx', 'effective_candidate_sha256': 'c' * 64,
            'new_candidate_sha256': 'c' * 64,
            'producer_binary_sha256': 'e' * 64,
            'status': 'changed_output_requires_native_repeat',
            'old_payloads': {'xl/workbook.xml': 'f' * 64,
                             'xl/worksheets/sheet1.xml': '1' * 64},
            'new_payloads': {'xl/workbook.xml': 'f' * 64,
                             'xl/worksheets/sheet1.xml': '2' * 64},
        }

    def rebase(self):
        return rebase_candidate(self.previous, self.generation, candidate_bytes=70,
                                worksheet_sizes={'xl/worksheets/sheet1.xml': 70},
                                revision='fixture-new-producer')

    def test_changed_bytes_archive_all_prior_evidence_without_current_review_credit(self):
        before = copy.deepcopy(self.previous)
        result = self.rebase()
        self.assertEqual(self.previous, before)
        self.assertEqual(result['prior_revision_validation'], before)
        self.assertEqual(result['evidence_candidates'], [])
        self.assertNotIn('native_future_snapshot', result)
        self.assertNotIn('native_declaration_evidence', result)
        self.assertNotIn('capture_extent_revalidation', result)
        self.assertNotIn('producer_revision_lineage', result)
        self.assertEqual(result['check_performance_status'], before['check_performance_status'])
        sheet = result['worksheets'][0]
        self.assertEqual(sheet['issue'], 'source_declaration_issue')
        self.assertNotIn('declaration_issue_resolution', sheet)
        self.assertNotIn('declaration_evidence_source_sha256', sheet)
        self.assertEqual(sheet['pixel_comparisons_recorded'], 0)
        self.assertAlmostEqual(result['workbook_reduction_percent'], 30)
        self.assertAlmostEqual(sheet['reduction_percent'], 30)

    def test_container_only_difference_preserves_prior_adverse_observation(self):
        self.generation.update(status='unchanged_package_payloads',
                               effective_candidate='old.xlsx', effective_candidate_sha256='b' * 64)
        self.generation['new_payloads'] = copy.deepcopy(self.generation['old_payloads'])
        result = rebase_candidate(self.previous, self.generation, candidate_bytes=50,
                                  worksheet_sizes={}, revision='fixture-new-producer')
        self.assertEqual(result, self.previous)

    def test_foreign_original_cannot_rebind_existing_evidence(self):
        self.generation['original_sha256'] = '0' * 64
        with self.assertRaises(ValueError):
            self.rebase()

    def test_changed_declaration_graph_requires_fresh_inventory(self):
        self.generation['new_payloads']['xl/workbook.xml'] = '0' * 64
        with self.assertRaises(ValueError):
            self.rebase()

    def test_contradictory_changed_classification_is_rejected(self):
        self.generation['new_payloads'] = copy.deepcopy(self.generation['old_payloads'])
        with self.assertRaises(ValueError):
            self.rebase()


if __name__ == '__main__':
    unittest.main()
