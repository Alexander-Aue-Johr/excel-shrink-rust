"""Plan disjoint offline workbook assignments while retaining original archive identities."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import zipfile


MACHINES = [
    {"id": "windows-vm", "name": "Windows VM", "ram_gib": 100, "weight": 6, "groups": 4},
    {"id": "susann-mini-pc", "name": "Susann Mini PC", "ram_gib": 32, "weight": 4, "groups": 3},
    {"id": "alex-laptop", "name": "Alex Laptop", "ram_gib": 32, "weight": 3, "groups": 2},
    {"id": "alex-old-tower", "name": "Alex Old Tower", "ram_gib": 16, "weight": 1.5, "groups": 1},
    {"id": "susann-old-tower", "name": "Susann Old Tower", "ram_gib": 16, "weight": 1.5, "groups": 1},
    {"id": "susann-laptop", "name": "Susann Laptop", "ram_gib": 8, "weight": 0.75, "groups": 1},
]


def file_hash(path):
    value = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


def catalog(path, name):
    """Hash the supplied archive once, then read its central directory without extracting workbooks."""
    before = path.stat()
    identity = file_hash(path)
    with zipfile.ZipFile(path) as archive:
        members = [
            {"identity": f"{identity}:{index}:{entry.filename}", "index": index,
             "name": entry.filename, "bytes": entry.file_size, "crc32": entry.CRC}
            for index, entry in enumerate(archive.infolist())
            if not entry.is_dir() and entry.filename.lower().endswith((".xls", ".xlsx"))
        ]
    after = path.stat()
    if (before.st_size, before.st_mtime_ns) != (after.st_size, after.st_mtime_ns):
        raise ValueError("Source archive changed during cataloging")
    if not members:
        raise ValueError("Source archive contains no workbooks")
    return {"name": name, "archive_name": path.name, "sha256": identity,
            "archive_bytes": before.st_size, "members": members}


def allocate(members, machines):
    """Split the size ordering into contiguous partitions, smallest first on low-RAM hosts."""
    if not machines or any(machine["weight"] <= 0 for machine in machines):
        raise ValueError("Machine weights must be positive")
    if len({machine["id"] for machine in machines}) != len(machines):
        raise ValueError("Machine IDs must be distinct")
    assigned = {machine["id"]: [] for machine in machines}
    loads = {machine["id"]: 0.0 for machine in machines}
    ordered = sorted(members, key=lambda row: (row["bytes"], row["identity"]))
    hosts = sorted(machines, key=lambda row: (row["ram_gib"], row["weight"], row["id"]))
    costs = [1.0 + math.sqrt(row["bytes"] / (1024 * 1024)) for row in ordered]
    total_cost = sum(costs)
    total_weight = sum(host["weight"] for host in hosts)
    cursor = 0
    consumed_cost = 0.0
    cumulative_weight = 0.0
    for host_index, host in enumerate(hosts):
        cumulative_weight += host["weight"]
        boundary = total_cost * cumulative_weight / total_weight
        while cursor < len(ordered) and (host_index == len(hosts) - 1
                                        or consumed_cost + costs[cursor] / 2 <= boundary):
            assigned[host["id"]].append(ordered[cursor]["identity"])
            loads[host["id"]] += costs[cursor]
            consumed_cost += costs[cursor]
            cursor += 1
    all_ids = [identity for values in assigned.values() for identity in values]
    if len(all_ids) != len(set(all_ids)) or set(all_ids) != {row["identity"] for row in members}:
        raise ValueError("Assignments must cover every workbook exactly once")
    return assigned, loads


def write_plan(corpora, output, machines=MACHINES):
    """Publish a new planning directory. No native process or corpus run is started."""
    output.mkdir(parents=True, exist_ok=False)
    (output / ".incomplete").write_text("Planning in progress\n", encoding="utf-8")
    manifest = {"version": 1, "kind": "offline-corpus-plan", "ready_to_run": False,
                "cost_model": "contiguous-size-partitions;1+sqrt(compressed-xlsx-MiB)", "machines": machines, "corpora": []}
    for corpus in corpora:
        assignments, loads = allocate(corpus["members"], machines)
        summary = {key: value for key, value in corpus.items() if key != "members"}
        summary["workbooks"] = len(corpus["members"])
        summary["assignments"] = {}
        for machine in machines:
            folder = output / machine["id"]
            folder.mkdir(exist_ok=True)
            selection = folder / f"{corpus['name']}-workbooks.json"
            selection.write_text(json.dumps(assignments[machine["id"]], indent=2) + "\n", encoding="utf-8")
            summary["assignments"][machine["id"]] = {
                "workbooks": len(assignments[machine["id"]]), "estimated_cost": loads[machine["id"]],
                "selection": selection.relative_to(output).as_posix(), "selection_sha256": file_hash(selection),
                "minimum_input_bytes": min((row["bytes"] for row in corpus["members"] if row["identity"] in set(assignments[machine["id"]])), default=0),
                "maximum_input_bytes": max((row["bytes"] for row in corpus["members"] if row["identity"] in set(assignments[machine["id"]])), default=0),
            }
        manifest["corpora"].append(summary)
        (output / f"{corpus['name']}-catalog.json").write_text(json.dumps(corpus, indent=2) + "\n", encoding="utf-8")
    (output / "plan.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    (output / ".incomplete").unlink()
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--destatis", type=Path, required=True)
    parser.add_argument("--datagov", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    corpora = [catalog(args.destatis, "destatis"), catalog(args.datagov, "datagov")]
    manifest = write_plan(corpora, args.output)
    print(json.dumps({corpus["name"]: {machine: row["workbooks"] for machine, row in corpus["assignments"].items()}
                      for corpus in manifest["corpora"]}, indent=2))


if __name__ == "__main__":
    main()
