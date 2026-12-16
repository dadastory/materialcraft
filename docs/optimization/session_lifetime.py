"""Measure a session through edits, undo, redo, closing its final project, and reopening it."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

from replay import BUILD_NAMES, release_cli, command, has_editing_limit, mcp_tools
from process_memory import process_kib


def windows_gpu_kib(pid):
    # WDDM accounts dedicated and shared allocations separately on every adapter.
    query = (f"$rows = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory "
             f"-Filter \"Name LIKE 'pid_{int(pid)}[_]%'\" -ErrorAction Stop; "
             "ConvertTo-Json -InputObject @($rows | Select-Object DedicatedUsage,SharedUsage) -Compress")
    try:
        result = subprocess.check_output(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", query],
                                         text=True, timeout=15)
        rows = json.loads(result)
        # WDDM may remove the entire process row when a context closes.
        return {name: sum(row[field] for row in rows) // 1024 if rows and all(row.get(field) is not None for row in rows) else None
                for name, field in (("dedicated", "DedicatedUsage"), ("shared", "SharedUsage"))}
    except (subprocess.SubprocessError, ValueError, OSError):
        return {"dedicated": None, "shared": None}


def gpu_memory_mib(pid):
    report = subprocess.check_output(["nvidia-smi", "-q", "-x"], timeout=10)
    devices = ET.fromstring(report).findall("gpu")
    if not devices or any(gpu.find("processes") is None or gpu.findtext("processes", "").strip() for gpu in devices):
        return None
    rows = [p.findtext("used_memory", "") for gpu in devices for p in gpu.findall("processes/process_info") if p.findtext("pid") == str(pid)]
    if any(not value.endswith(" MiB") for value in rows):
        return None
    return sum(int(value.split()[0]) for value in rows)


def replay(cli, project, directory, expect_release, nvidia_memory):
    directory.mkdir(parents=True)
    shutil.copyfile(project, directory / "mixed.mcraft")
    with mcp_tools(cli, directory, directory, with_pid=True) as (tool, pid):
        def run(name, /, **params):
            return tool("command_run", command(name, **params))

        has_resources = any(c["id"] == "session.resources" for c in tool("command_list", {"filter": "session.resources"}))
        stages = {}

        def snapshot(stage):
            stats = run("session.resources") if has_resources else {}
            usage = process_kib(pid)
            stages[stage] = {"processKiB": usage, **stats}
            if sys.platform.startswith("linux"):
                stages[stage]["linux_kib"] = {"VmRSS": usage["workingSet"], "VmHWM": usage["peakWorkingSet"]}
            if os.name == "nt":
                stages[stage]["gpuKiB"] = windows_gpu_kib(pid)
            if nvidia_memory:
                stages[stage]["nvidia_process_mib"] = gpu_memory_mib(pid)

        def exports(stage):
            (directory / stage).mkdir()
            tool("outputs_export", {"dir": stage, "outputs": ["height", "normal"], "format": "png", "depth": 16,
                                    "colorSpaces": {"height": "raw", "normal": "raw"}})
            hashes = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in (directory / stage).glob("*.png")}
            assert hashes.keys() == {"Atomic_sample_height.png", "Atomic_sample_normal.png"}
            return hashes

        # A headless session starts with a sample document. The measured project must be the last one.
        run("package.closeAll", discard=True)
        if has_editing_limit(cli):
            # Compare the same authored workload, including its GPU route, across revisions.
            run("view.previewSize", size=0)
        if has_resources:
            run("session.resources", cacheMib=128)
        snapshot("empty")
        tool("package_open", {"path": "mixed.mcraft"})
        original = exports("original")
        snapshot("opened")
        for step in range(48):
            run("graph.node.param", id=9, param="intensity", value=4.0 + step / 8)
            run("edit.finish")
            cooked = run("graph.cook")
            assert len(cooked["nodes"]) == 12 and all(n["error"] is None for n in cooked["nodes"])
            if step in (0, 15, 31, 47):
                snapshot(f"edit-{step + 1}")
        edited = exports("edited")
        assert edited["Atomic_sample_height.png"] != original["Atomic_sample_height.png"]
        assert edited["Atomic_sample_normal.png"] == original["Atomic_sample_normal.png"]
        for _ in range(48):
            run("edit.undo")
        assert exports("undone") == original
        for _ in range(48):
            run("edit.redo")
        assert exports("redone") == edited
        snapshot("before-close")
        run("package.close", discard=True)
        assert not tool("session_inspect", {})["documents"]
        snapshot("closed")
        if expect_release:
            assert stages["before-close"]["retainedBytes"] > 0
            assert stages["closed"]["retainedBytes"] == stages["closed"]["entries"] == 0
            assert stages["closed"]["cacheMib"] == 128
        tool("package_open", {"path": "mixed.mcraft"})
        assert exports("reopened") == original
        snapshot("reopened")
        if expect_release and nvidia_memory:
            assert (stages["before-close"]["nvidia_process_mib"] or 0) > 0, "the workload never obtained a measured GPU allocation"
            assert stages["closed"]["nvidia_process_mib"] == 0
            assert (stages["reopened"]["nvidia_process_mib"] or 0) > 0
        return {"edits": 48, "original": original, "edited": edited, "stages": stages}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", choices=BUILD_NAMES)
    parser.add_argument("project", type=Path)
    parser.add_argument("new_directory", type=Path)
    parser.add_argument("--expect-release", action="store_true")
    parser.add_argument("--nvidia-memory", action="store_true", help="read this MCP process's GPU allocation at each settled checkpoint")
    parser.add_argument("--reference-stdin", action="store_true", help="compare exported output bytes with reference JSON on standard input")
    args = parser.parse_args()
    cli = release_cli(original=args.build == "original", candidate=args.build == "candidate")
    reference = json.load(sys.stdin) if args.reference_stdin else None
    result = replay(cli, args.project, args.new_directory.resolve(), args.expect_release, args.nvidia_memory)
    if reference is not None:
        assert (result["original"], result["edited"]) == (reference["original"], reference["edited"])
    print(json.dumps(result))
