import json
from pathlib import Path
import tempfile
import unittest
import zipfile

import plan


class AssignmentTests(unittest.TestCase):
    def test_deterministic_disjoint_coverage_and_large_file_admission(self):
        members = [{"identity": f"corpus:{i}:book.xlsx", "bytes": size * 1024 * 1024}
                   for i, size in enumerate([340, 100, 70, 32, 20, 10, 4, 1, 0, 0])]
        assigned, loads = plan.allocate(members, plan.MACHINES)
        self.assertEqual(plan.allocate(list(reversed(members)), plan.MACHINES), (assigned, loads))
        ordered = sorted(members, key=lambda row: (row["bytes"], row["identity"]))
        host_order = sorted(plan.MACHINES, key=lambda row: (row["ram_gib"], row["weight"], row["id"]))
        flattened = [identity for host in host_order for identity in assigned[host["id"]]]
        self.assertEqual(flattened, [row["identity"] for row in ordered])
        self.assertIn(members[0]["identity"], assigned["windows-vm"])
        self.assertEqual(sum(map(len, assigned.values())), len(members))

    def test_catalog_preserves_zip_member_indices_and_plan_is_closed(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            archive = root / "corpus.zip"
            with zipfile.ZipFile(archive, "w") as writer:
                writer.writestr("README.txt", "fixture")
                writer.writestr("nested/book.xlsx", "fixture bytes")
            corpus = plan.catalog(archive, "fixture")
            self.assertEqual(corpus["members"][0]["index"], 1)
            self.assertEqual(corpus["members"][0]["identity"], f"{plan.file_hash(archive)}:1:nested/book.xlsx")
            output = root / "plan"
            result = plan.write_plan([corpus], output)
            self.assertFalse(result["ready_to_run"])
            self.assertFalse((output / ".incomplete").exists())
            identities = []
            for row in result["corpora"][0]["assignments"].values():
                selection = output / row["selection"]
                self.assertEqual(plan.file_hash(selection), row["selection_sha256"])
                identities.extend(json.loads(selection.read_text()))
            self.assertEqual(identities, [corpus["members"][0]["identity"]])
            with self.assertRaises(FileExistsError):
                plan.write_plan([corpus], output)


if __name__ == "__main__":
    unittest.main()
