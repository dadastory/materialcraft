"""Replay the built-in atomic sample through the shipping CLI. Uses only the Python standard library."""

import argparse
import codecs
import hashlib
import io
import json
import os
import subprocess
import sys
import tempfile
import time
import zipfile
from contextlib import contextmanager
from pathlib import Path
from process_memory import wait_peak_kib


BUILD_NAMES = ("release", "original", "candidate")


def reference_rows(path):
    """Read JSONL written by PowerShell 5, PowerShell 7 or a UTF-8 shell."""
    with path.open("rb") as raw:
        prefix = raw.peek(2)[:2]
        encoding = "utf-16" if prefix in (codecs.BOM_UTF16_LE, codecs.BOM_UTF16_BE) else "utf-8-sig"
        with io.TextIOWrapper(raw, encoding=encoding) as lines:
            yield from (json.loads(line) for line in lines if line.strip())


def release_cli(*, original=False, candidate=False):
    """Select a fixed Cargo output. No part of an executable path comes from the arguments."""
    root = Path(__file__).resolve().parents[2]
    if original:
        directory = root / "target/optimization/reproduction/base-build/release"
    elif candidate:
        directory = root / "target/optimization/reproduction/candidate-build/release"
    else:
        directory = root / "target/release"
    cli = directory / ("materialcraft-cli.exe" if os.name == "nt" else "materialcraft-cli")
    if cli.resolve() != cli or not cli.is_file():
        raise SystemExit(f"Build the release CLI in {directory} first")
    return cli


def command(name, /, **params):
    return {"id": name, "params": params}


def archive_members(path):
    with zipfile.ZipFile(path) as archive:
        return {name: hashlib.sha256(archive.read(name)).hexdigest() for name in sorted(archive.namelist())}


def edit_stage(stage):
    if stage == "edit":
        return [command("graph.node.param", id=9, param="intensity", value=5.375)]
    if stage == "undo":
        return [command("edit.undo")]
    return []


def has_editing_limit(cli):
    """Older baselines expose a session-wide cook cap. Current editors always cook authored sizes."""
    commands = json.loads(subprocess.check_output([cli, "commands", "--filter", "view.previewSize"]))
    return any(c["id"] == "view.previewSize" for c in commands)


def active_preview(cli, case, cache_mib=None):
    stages = ["cold", "warm", "edit", "undo"]
    steps = [command("view.previewSize", size=int(case.name))] if has_editing_limit(cli) else []
    if cache_mib is not None:
        steps.append(command("session.resources", cacheMib=cache_mib, gpuFilters=False))
    for stage in stages:
        steps.extend([*edit_stage(stage), command("graph.cook"), command("session.inspect")])
    if cache_mib is not None:
        steps.append(command("session.resources"))
    script = case / ("active-preview.json" if cache_mib is None else "small-cache-preview.json")
    script.write_text(json.dumps({"open": str(case / "mixed.mcraft"), "steps": steps}))
    report = json.loads(subprocess.check_output([cli, "batch", script]))
    assert report["failed"] is None
    results = [r for r in report["results"] if isinstance(r, dict)]
    cooks = [r for r in results if "nodes" in r]
    inspections = [r["graph"] for r in results if "cookMs" in r]
    assert len(cooks) == len(inspections) == len(stages)
    work = "active-preview"
    resources = {}
    if cache_mib is not None:
        work = "small-cache-preview"
        resources = results[-1]
        assert resources["retainedBytes"] <= cache_mib << 20
        assert all(n["cached"] for n in cooks[1]["nodes"])
        assert {n["id"] for n in cooks[2]["nodes"] if not n["cached"]} == {7, 9}
        assert all(n["backend"] in ("cpu", "cache") for cook in cooks for n in cook["nodes"])
    means = {}
    for stage, cook, inspect in zip(stages, cooks, inspections):
        assert all(n["error"] is None for n in cook["nodes"])
        means[stage] = {n["id"]: n["cooked"]["mean"] for n in inspect["nodes"] if n["id"] in (7, 12)}
        print(json.dumps({"work": work, "size": int(case.name), "stage": stage,
                          "means": means[stage], **resources, **cook}), flush=True)
    assert means["cold"] == means["warm"] == means["undo"] and means["edit"][12] == means["cold"][12]
    return means


@contextmanager
def mcp_tools(cli, read_root, write_root, *, with_pid=False):
    argv = [cli, "mcp", "--headless", "--read-root", read_root, "--write-root", write_root]
    with subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as server:
        def send(message):
            server.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
            server.stdin.flush()

        identifier = 0
        def request(method, params):
            nonlocal identifier
            identifier += 1
            send({"id": identifier, "method": method, "params": params})
            for line in server.stdout:
                answer = json.loads(line)
                if answer.get("id") == identifier:
                    return answer["result"]
            raise RuntimeError(f"MCP server closed during {method}")

        def tool(name, arguments):
            result = request("tools/call", {"name": name, "arguments": arguments})
            assert not result.get("isError"), result
            return json.loads(result["content"][0]["text"])

        request("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                                  "clientInfo": {"name": "materialcraft-replay", "version": "1"}})
        send({"method": "notifications/initialized"})
        try:
            yield (tool, server.pid) if with_pid else tool
        finally:
            server.stdin.close()


def mcp_replay(cli, case, expected, require_gpu, require_cpu, resources):
    destination = case / "mcp-export"
    destination.mkdir()
    with mcp_tools(cli, case, destination) as tool:
        if has_editing_limit(cli):
            tool("command_run", command("view.previewSize", size=64))
        else:
            # Opening a package now cooks at the same size as export. Exercise a real filter dispatch.
            tool("command_run", command("session.resources", cacheMib=0))
        tool("package_open", {"path": "mixed.mcraft"})
        cook = tool("command_run", command("graph.cook", full=True))
        filters = [n for n in cook["nodes"] if n["def"] in ("blur", "directional_blur")]
        assert len(filters) == 2 and all(n["error"] is None for n in cook["nodes"])
        if require_gpu:
            assert all(n["backend"] == "gpu" for n in filters)
        if require_cpu:
            assert all(n["backend"] == "cpu" for n in filters)
        tool("outputs_export", dict(dir=".", outputs=["height", "normal"], format="png", depth=16,
                                       colorSpaces={"height": "raw", "normal": "raw"}))
        if resources:
            disabled = tool("command_run", command("session.resources", cacheMib=0, gpuFilters=False))
            assert disabled["retainedBytes"] == disabled["entries"] == 0 and not disabled["gpuFilters"]
            rerun = tool("command_run", command("graph.cook", full=True))
            assert all(n["backend"] == "cpu" and n["error"] is None for n in rerun["nodes"])
            print(json.dumps({"work": "mcp-resources", "size": int(case.name), "settings": disabled,
                              "uncached_cpu_nodes": len(rerun["nodes"])}), flush=True)
    hashes = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in destination.glob("*.png")}
    assert hashes == expected
    print(json.dumps({"work": "mcp", "size": int(case.name), "filters": filters, "sha256": hashes}), flush=True)


def resource_controls(cli, case, require_gpu):
    steps = []
    settings = [(256, False), (0, False), (512, True), (1, False)]
    for cap, gpu in settings:
        steps.extend([command("session.resources", cacheMib=cap, gpuFilters=gpu), command("graph.cook", full=True),
                      command("graph.cook", full=True), command("session.resources")])
    script = case / "resources.json"
    script.write_text(json.dumps({"open": str(case / "mixed.mcraft"), "steps": steps}))
    reply = json.loads(subprocess.check_output([cli, "batch", script]))
    assert reply["failed"] is None and len(reply["results"]) == len(steps)
    for index, (cap, gpu) in enumerate(settings):
        before, first, second, after = reply["results"][index * 4:index * 4 + 4]
        assert before["cacheMib"] == cap and before["gpuFilters"] == gpu
        assert before["retainedBytes"] <= cap << 20 and after["retainedBytes"] <= cap << 20
        for cook in (first, second):
            assert all(n["error"] is None for n in cook["nodes"])
            if not gpu:
                assert all(n["backend"] != "gpu" for n in cook["nodes"])
        hits = [sum(n["cached"] for n in cook["nodes"]) for cook in (first, second)]
        if cap == 0:
            assert hits == [0, 0] and after["entries"] == 0
        if cap == 512:
            assert hits[1] == len(second["nodes"])
            if require_gpu and int(case.name) == 2048:
                assert any(n["backend"] == "gpu" for n in first["nodes"])
        print(json.dumps({"work": "resource-controls", "size": int(case.name), "before": before, "after": after,
                          "hits": hits, "nodes": len(first["nodes"]), "cook_ms": [first["ms"], second["ms"]],
                          "filters": [[n["backend"] for n in cook["nodes"] if n["def"] in ("blur", "directional_blur")]
                                      for cook in (first, second)]}), flush=True)


def replay(cli, root, sizes, repeats, reference, require_gpu, require_cpu, sweep, mcp, paired_baseline, resources):
    baseline_cli = release_cli(original=True) if paired_baseline else None

    def run(*args, binary=cli, env=None):
        argv = [binary, *map(str, args)]
        start = time.perf_counter()
        with tempfile.TemporaryFile() as output, subprocess.Popen(argv, stdout=output, env=env) as proc:
            peak = wait_peak_kib(proc)
            if proc.returncode:
                raise subprocess.CalledProcessError(proc.returncode, argv)
            elapsed = (time.perf_counter() - start) * 1000
            output.seek(0)
            return json.load(output), elapsed, peak

    for size in sizes:
        case = root / str(size)
        case.mkdir(parents=True)
        atomic = case / "atomic.sbs"
        run("new", "atomics", atomic, "--size", size)
        # The stock graph ends at node 8. Add a second filter and a CPU normal-map branch.
        nodes = [
            command("graph.node.add", **{"def": "directional_blur"}, connectFrom={"node": 6}, params={"intensity": 3.125}),
            command("graph.connect", **{"from": 9}, to=7, toPort="input"),
            command("graph.node.add", **{"def": "grayscale_conversion"}, connectFrom={"node": 6}),
            command("graph.node.add", **{"def": "normal"}, connectFrom={"node": 10}),
            command("graph.node.add", **{"def": "output"}, params={"identifier": "normal", "usage": 1}, connectFrom={"node": 11}),
        ]
        mixed = case / "mixed.mcraft"
        script = case / "batch.json"

        def batch(package, steps, save=None):
            script.write_text(json.dumps({"open": str(package), "steps": steps, "save": str(save) if save else None}))
            return run("batch", script)

        batch(atomic, nodes, mixed)
        routes = ["base", "default", "cpu", "gpu", "auto"] if paired_baseline else [None]
        for n in range(repeats):
            for offset in range(len(routes)):
                route = routes[(n + offset) % len(routes)]
                env = os.environ.copy()
                if route:
                    env.pop("MATERIALCRAFT_COMPUTE", None)
                    if route in ("gpu", "cpu", "auto"):
                        env["MATERIALCRAFT_COMPUTE"] = route
                binary = baseline_cli if route == "base" else cli
                result, elapsed, rss = run("cook", atomic, "--full", binary=binary, env=env)
                assert all(node["error"] is None for node in result["nodes"])
                if route in ("default", "cpu"):
                    assert all(node["backend"] != "gpu" for node in result["nodes"])
                print(json.dumps({"size": size, "work": "atomic", "run": n, "route": route,
                                  "wall_ms": elapsed, "peak_kib": rss, **result}), flush=True)

        # PNG16 raw preserves every level of these U16 graphs, including alpha.
        steps = []
        stages = ("cold", "warm", "edit", "undo")
        for stage in stages:
            steps.extend(edit_stage(stage))
            steps.append(command("graph.cook", full=True))
            steps.append(command("file.export", dir=str(case / stage), outputs=["height", "normal"],
                                 format="png", depth=16, colorSpaces={"height": "raw", "normal": "raw"}))
        result, elapsed, rss = batch(mixed, steps)
        assert result.get("failed") is None
        cooks = [r for r in result["results"] if isinstance(r, dict) and "ms" in r and "nodes" in r]
        assert len(cooks) == len(stages)
        if require_gpu:
            assert {n["def"] for n in cooks[0]["nodes"] if n.get("backend") == "gpu"} == {"blur", "directional_blur"}
            adjacent = next(n for n in cooks[0]["nodes"] if n["def"] == "directional_blur")
            assert adjacent["gpu"]["inputUploadBytes"] == 0 and adjacent["gpu"]["dispatches"] > 0
        if require_cpu:
            assert all(n["backend"] in ("cache", "cpu") for cook in cooks for n in cook["nodes"])
        digests = {}
        for stage, cook in zip(stages, cooks):
            assert all(node["error"] is None for node in cook["nodes"])
            files = sorted((case / stage).glob("*.png"))
            assert len(files) == 2
            digests[stage] = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
            if reference:
                assert digests[stage] == reference[size, stage], (size, stage, digests[stage])
            print(json.dumps({"size": size, "work": "mixed", "stage": stage, "sha256": digests[stage], **cook}), flush=True)
        assert digests["cold"] == digests["warm"] == digests["undo"]
        assert sum(digests["cold"][k] != v for k, v in digests["edit"].items()) == 1
        print(json.dumps({"size": size, "work": "mixed-sequence", "wall_ms": elapsed, "peak_kib": rss}), flush=True)

        portable = case / "material.mcmat"
        _, publish_ms, _ = run("publish", mixed, portable, "--graph", "0")
        reopened = case / "published-export"
        options = dict(dir=str(reopened), outputs=["height", "normal"], format="png", depth=16,
                       colorSpaces={"height": "raw", "normal": "raw"})
        _, export_ms, export_rss = run("run", portable, "file.export", json.dumps(options))
        assert {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in reopened.glob("*.png")} == digests["cold"]
        members = {p.name: archive_members(p) for p in (mixed, portable)}
        if (size, "archives") in reference:
            assert members == reference[size, "archives"]
        print(json.dumps({"size": size, "work": "portable", "publish_ms": publish_ms, "export_ms": export_ms,
                          "export_peak_kib": export_rss, "package_bytes": portable.stat().st_size, "members": members}), flush=True)

    means = active_preview(cli, case)
    if sweep:
        # Each seed changes the content keys. The same process keeps its device across sizes.
        steps = []
        sequence = [1024, 2048, 256, 512, 256, 1024, 512, 2048]
        for seed, side in enumerate(sequence, 1):
            steps.extend([command("graph.size", width=side), command("graph.seed", seed=seed),
                          command("graph.node.param", id=6, param="intensity", value=4.0 + seed / 16),
                          command("graph.cook", full=True)])
        results, elapsed, peak = batch(atomic, steps)
        assert results.get("failed") is None
        cooks = [result for result in results["results"] if isinstance(result, dict) and "nodes" in result]
        assert len(cooks) == len(sequence)
        for side, cook in zip(sequence, cooks):
            node = next(n for n in cook["nodes"] if n["def"] == "blur")
            assert node["size"] == [side, side] and not node["cached"] and node["error"] is None
            print(json.dumps({"work": "sweep", "size": side, "cook_ms": cook["ms"], "filter": node}), flush=True)
        print(json.dumps({"work": "sweep-total", "wall_ms": elapsed, "peak_kib": peak}), flush=True)

    if mcp:
        mcp_replay(cli, case, digests["cold"], require_gpu, require_cpu, resources)
    if resources:
        resource_controls(cli, case, require_gpu)
        small_cache_means = active_preview(cli, case, cache_mib=1)
        assert small_cache_means == means


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", choices=BUILD_NAMES)
    parser.add_argument("new_directory", type=Path)
    parser.add_argument("--sizes", type=int, nargs="+", default=[512, 1024, 2048])
    parser.add_argument("--repeats", type=int, default=5)
    parser.add_argument("--paired-baseline", action="store_true", help="rotate original and candidate default, CPU, GPU-preferred and automatic CLI processes for cold atomic timings")
    parser.add_argument("--reference", type=Path, help="compare every staged PNG to a pinned CPU JSONL replay")
    routes = parser.add_mutually_exclusive_group()
    routes.add_argument("--require-gpu", action="store_true", help="require both filters to have dispatched on each cold mixed cook")
    routes.add_argument("--require-cpu", action="store_true", help="verify CPU fallback through every mixed cook")
    parser.add_argument("--sweep", action="store_true", help="also alternate sizes across the cold and warm thresholds in one session")
    parser.add_argument("--mcp", action="store_true", help="also open, cook and export the last size through the confined MCP stdio process")
    parser.add_argument("--resource-controls", action="store_true", help="resize the history budget and switch live filter permission in one CLI session")
    args = parser.parse_args()
    reference = {}
    if args.reference:
        for row in reference_rows(args.reference):
            if row["work"] == "mixed":
                reference[row["size"], row["stage"]] = row["sha256"]
            elif row["work"] == "portable" and "members" in row:
                reference[row["size"], "archives"] = row["members"]
    os.environ.setdefault("RAYON_NUM_THREADS", "8")
    cli = release_cli(original=args.build == "original", candidate=args.build == "candidate")
    replay(cli, args.new_directory.resolve(), args.sizes, args.repeats, reference,
           args.require_gpu, args.require_cpu, args.sweep, args.mcp, args.paired_baseline, args.resource_controls)
