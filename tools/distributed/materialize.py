"""Create the local USB transfer folder from a checked six-machine plan."""
import argparse
import json
from pathlib import Path
import shutil

from plan import file_hash


def materialize(plan_root, archives, output):
    plan = json.loads((plan_root / "plan.json").read_text(encoding="utf-8"))
    if (plan_root / ".incomplete").exists() or plan["version"] != 1:
        raise ValueError("Planning input is incomplete or unsupported")
    if plan["ready_to_run"]:
        raise ValueError("Prepare a planning copy before separately accepting a runtime release")
    for corpus in plan["corpora"]:
        source = archives[corpus["name"]]
        if source.stat().st_size != corpus["archive_bytes"]:
            raise ValueError("Source archive size differs from the plan")
    output.mkdir(parents=True, exist_ok=False)
    marker = output / ".incomplete"
    marker.write_text("Transfer package copying in progress\n", encoding="utf-8")
    for source in plan_root.iterdir():
        if source.is_dir():
            shutil.copytree(source, output / source.name)
        else:
            shutil.copyfile(source, output / source.name)
    shutil.copyfile(Path(__file__).with_name("launch.ps1"), output / "launch.ps1")
    data = output / "data"
    data.mkdir()
    for corpus in plan["corpora"]:
        pending = data / (corpus["archive_name"] + ".copying")
        shutil.copyfile(archives[corpus["name"]], pending)
        if file_hash(pending) != corpus["sha256"]:
            raise ValueError("Copied archive does not match its frozen source checksum")
        pending.rename(data / corpus["archive_name"])
    for corpus in plan["corpora"]:
        for machine in plan["machines"]:
            command = (
                '@echo off\r\n'
                f'title SheetShrink - {corpus["name"]} - {machine["name"]}\r\n'
                'powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass '
                f'-File "%~dp0launch.ps1" -Machine "{machine["id"]}" -CorpusName "{corpus["name"]}" %*\r\n'
                'set "run_exit=%errorlevel%"\r\n'
                'if not "%run_exit%"=="0" echo The launcher stopped. Read the message above before retrying.\r\n'
                'pause\r\nexit /b %run_exit%\r\n'
            )
            (output / f'Start {corpus["name"]} - {machine["name"]}.cmd').write_bytes(command.encode("ascii"))
    lines = ["# Local six-machine transfer package", "",
             "This planning package is awaiting runtime release acceptance. Its starters refuse to launch a corpus until that acceptance is recorded.",
             "It is stored locally and has not been pushed to Git.", "",
             "| Machine | RAM GiB | Destatis files | Data.gov files | Initial comparison groups |",
             "| --- | ---: | ---: | ---: | ---: |"]
    by_name = {corpus["name"]: corpus for corpus in plan["corpora"]}
    for machine in plan["machines"]:
        counts = [by_name[name]["assignments"][machine["id"]]["workbooks"] for name in ("destatis", "datagov")]
        lines.append(f'| {machine["name"]} | {machine["ram_gib"]} | {counts[0]} | {counts[1]} | {machine["groups"]} |')
    lines += ["", "Each corpus has its own independent starters and disjoint partitions covering its archive exactly once.",
              "Weights and compressed-workbook sizes provide an initial workload estimate. Actual host throughput has not been measured.",
              "Each host receives one contiguous size-ranked partition per corpus. Low-memory hosts receive the smallest inputs and the VM receives the largest. A starter runs only its named corpus.",
              "", "After acceptance, copy this complete directory to the external drive and double-click the matching Start file on each computer.",
              "The launcher copies and verifies the supplied archives and runtime locally, creates durable selections and resumes the same output root on subsequent clicks.",
              "No download is required. Only selected archive members are prepared by the runner. Original archives remain intact.",
              "Check Performance is disabled. Equal captures are not retained. Each comparison group ordinarily owns Original and SheetShrink Excel processes.",
              "A local working drive with ample free space is selected. C is used only with at least 64 GiB additional reserve. Pass -WorkRoot to choose a drive explicitly.",
              "Preserve the entire local output directory when collecting results.", ""]
    (output / "README.md").write_text("\n".join(lines), encoding="utf-8")
    marker.unlink()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    parser.add_argument("--destatis", type=Path, required=True)
    parser.add_argument("--datagov", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    materialize(args.plan, {"destatis": args.destatis, "datagov": args.datagov}, args.output)
    print(args.output)


if __name__ == "__main__":
    main()
