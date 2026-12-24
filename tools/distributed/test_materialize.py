import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
import zipfile

import materialize
import plan


class TransferTests(unittest.TestCase):
    def test_transfer_has_separate_corpus_starters_and_verified_archives_without_starting_runs(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            archives = {}
            corpora = []
            for name in ("destatis", "datagov"):
                path = root / f"{name}.zip"
                with zipfile.ZipFile(path, "w") as writer:
                    writer.writestr("book.xlsx", b"metadata-only fixture")
                archives[name] = path
                corpora.append(plan.catalog(path, name))
            planning = root / "plan"
            plan.write_plan(corpora, planning)
            output = root / "transfer"
            materialize.materialize(planning, archives, output)
            self.assertEqual(len(list(output.glob("Start *.cmd"))), 12)
            self.assertFalse((output / ".incomplete").exists())
            for corpus in corpora:
                self.assertEqual(plan.file_hash(output / "data" / corpus["archive_name"]), corpus["sha256"])
                self.assertEqual(plan.file_hash(archives[corpus["name"]]), corpus["sha256"])
            self.assertFalse(json.loads((output / "plan.json").read_text())["ready_to_run"])
            if os.name == "nt":
                self.verify_only(output)

    def verify_only(self, output):
        """Use inert runtime bytes only for the launcher's non-executing integrity path."""
        members = ["deltasieve.exe", "excel-shrink-cli.exe", "office-capture/run-targeted-comparison.ps1",
                   "office-capture/targeted-comparison-host.ps1", "office-capture/control-room/sheet-scope.html",
                   "src/regression/archive_processes.ps1", "src/regression/ArchiveProcesses.cs"]
        runtime = output / "runtime"
        files = {}
        for name in members:
            path = runtime / name
            path.parent.mkdir(parents=True, exist_ok=True)
            content = b"inert fixture, never executed"
            path.write_bytes(content)
            files[name] = {"bytes": len(content), "sha256": hashlib.sha256(content).hexdigest()}
        (runtime / "release-manifest.json").write_text(json.dumps({"version": 1, "kind": "deltasieve-runtime", "files": files}))
        command = ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                   str(output / "launch.ps1"), "-Machine", "windows-vm", "-CorpusName", "datagov", "-ValidateOnly"]
        result = subprocess.run(command, capture_output=True, text=True, timeout=60)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("No files copied or Excel processes started", result.stdout)
        (runtime / "deltasieve.exe").write_bytes(b"corrupt")
        result = subprocess.run(command, capture_output=True, text=True, timeout=60)
        self.assertNotEqual(result.returncode, 0)


if __name__ == "__main__":
    unittest.main()
