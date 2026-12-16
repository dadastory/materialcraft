"""Replay full inspection, linked edits, embedded resources and history pressure through shipping callers."""
import argparse
import copy
import hashlib
import json
import shutil
import struct
import subprocess
import time
import zlib
import xml.etree.ElementTree as ET
from pathlib import Path

from replay import BUILD_NAMES, release_cli, archive_members, command, has_editing_limit, mcp_tools, reference_rows


def emit(work, **fields):
    print(json.dumps({"work": work, **fields}), flush=True)


def checksum(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def original_png(path, seed):
    """A deterministic 64-square RGBA raster authored for the replay, with no external assets."""
    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload))
    rows = bytearray()
    for y in range(64):
        rows.append(0)
        for x in range(64):
            rows.extend(((x * 5 + seed) % 256, (y * 7 + seed) % 256, ((x ^ y) * 3 + seed) % 256, 255))
    header = struct.pack(">IIBBBBB", 64, 64, 8, 6, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def inspect_replay(cli, case):
    with mcp_tools(cli, case, case) as call:
        def run(name, /, **params):
            return call("command_run", command(name, **params))

        def snapshot():
            start = time.perf_counter_ns()
            info = call("session_inspect", {})
            elapsed = (time.perf_counter_ns() - start) / 1e6
            means = {n["id"]: n["cooked"]["mean"] for n in info["graph"]["nodes"] if n.get("cooked") and n["cooked"]["mean"] is not None}
            return elapsed, means, info

        legacy_cap = has_editing_limit(cli)
        if legacy_cap:
            run("view.previewSize", size=64)
        call("package_open", {"path": "mixed.mcraft"})
        if legacy_cap:
            run("view.previewSize", size=2048)
        run("graph.select", ids=[9])
        stages = [("cold", None), ("repeat", None),
                  ("moved", command("graph.node.move", ids=[9], by=[20, 40])),
                  ("edited", command("graph.node.param", id=9, param="intensity", value=5.375)),
                  ("undo", command("edit.undo"))]
        reference = {}
        checks = {}
        for stage, edit in stages:
            if edit:
                call("command_run", edit)
            cook = run("graph.cook")
            assert len(cook["nodes"]) == 12 and all(n["error"] is None for n in cook["nodes"])
            times = []
            for _ in range(5):
                elapsed, means, info = snapshot()
                assert len(means) >= 8 and means[7] == means[9] and means[11] == means[12]
                assert info["graph"]["size"] == [2048, 2048]
                assert means == reference.setdefault(stage, means)
                times.append(round(elapsed, 3))
            checks[stage] = means
            emit("inspection", stage=stage, ms=times, cook_ms=cook["ms"], cached=[n["id"] for n in cook["nodes"] if n["cached"]],
                 means=means)
        assert checks["cold"] == checks["repeat"] == checks["moved"] == checks["undo"]
        assert checks["edited"][7] != checks["cold"][7] and checks["edited"][12] == checks["cold"][12]
        return checks


def bitmap_replay(cli, case):
    for name, seed in [("a", 0), ("b", 97)]:
        original_png(case / f"{name}.png", seed)

    def invoke(*args):
        return json.loads(subprocess.check_output([cli, *map(str, args)]))

    def batch(package, steps, save=None):
        recipe = case / "bound.json"
        recipe.write_text(json.dumps({"open": str(package), "steps": steps, "save": str(save) if save else None}))
        result = invoke("batch", recipe)
        assert result["failed"] is None, result.get("failed")
        return result["results"]

    project = case / "bound.mcraft"
    # Keep both downstream branches of the measured graph. The new input is node 13.
    setup = [command("graph.node.add", **{"def": "input_color"}, params={"identifier": "audit_source"}),
             command("graph.connect", **{"from": 13, "to": 6, "toPort": "input"}),
             command("graph.input.bind", identifier="audit_source", path=str(case / "a.png"), linear=True)]
    batch(case / "mixed.mcraft", setup, project)
    steps = []
    for stage in ["cold", "edit", "undo"]:
        if stage == "edit":
            steps.append(command("graph.input.bind", identifier="audit_source", path=str(case / "b.png"), linear=True))
        if stage == "undo":
            steps.append(command("edit.undo"))
        steps.append(command("file.export", dir=str(case / stage), outputs=["height", "normal"], format="png", depth=16,
                             colorSpaces={"height": "raw", "normal": "raw"}))
    batch(project, steps)
    portable = case / "bound.mcmat"
    invoke("publish", project, portable, "--graph", "0")
    # Fresh readers get no loose bitmap from the original directory.
    (case / "a.png").rename(case / "a.original")
    (case / "b.png").rename(case / "b.original")
    for stage, source in [("project_reader", project), ("material_reader", portable)]:
        stages = [command("file.export", dir=str(case / stage), outputs=["height", "normal"], format="png", depth=16,
                          colorSpaces={"height": "raw", "normal": "raw"})]
        batch(source, stages)
    def files(folder):
        images = {f.name: checksum(f) for f in sorted((case / folder).glob("*.png"))}
        assert len(images) == 2
        return images
    images = {stage: files(stage) for stage in ["cold", "edit", "undo", "project_reader", "material_reader"]}
    archives = {f.name: archive_members(f) for f in (project, portable)}
    source_sha = checksum(case / "a.original")
    assert all(source_sha in members.values() for members in archives.values())
    assert images["cold"] == images["undo"] == images["project_reader"] == images["material_reader"]
    assert all(images["cold"][k] != images["edit"][k] for k in images["cold"])
    emit("embedded-bitmap", source_sha256=source_sha, images=images, members=archives)
    return images, archives


def pressure_replay(cli, case):
    # Ask the shipping writer for a valid SBS uniform, then repeat it with distinct values and UIDs.
    seed = case / "seed.sbs"
    subprocess.run([cli, "new", "empty", seed, "--size", "16"], check=True, stdout=subprocess.DEVNULL)
    template = case / "uniform.sbs"
    recipe = case / "seed.json"
    recipe.write_text(json.dumps({"open": str(seed), "save": str(template), "steps": [
        command("graph.node.add", **{"def": "uniform"}, params={"color_mode": False, "color": [0.25, 0.25, 0.25, 1]})]}))
    result = json.loads(subprocess.check_output([cli, "batch", recipe]))
    assert result["failed"] is None
    document = ET.parse(template)
    nodes = document.find(".//compNodes")
    uniform = nodes.find("compNode")
    nodes.remove(uniform)
    for count in (4096, 8192):
        while len(nodes) < count:
            index = len(nodes)
            node = copy.deepcopy(uniform)
            node.find("uid").set("v", str(2_000_000 + 2 * index))
            node.find("compOutputs/compOutput/uid").set("v", str(2_000_001 + 2 * index))
            channel = (1 + index) / 16384
            node.find(".//constantValueFloat4").set("v", f"{channel} {channel} {channel} 1")
            nodes.append(node)
        package = case / f"pressure-{count}.sbs"
        document.write(package, encoding="utf-8", xml_declaration=True)
        for trial in range(3):
            with mcp_tools(cli, case, case) as call:
                def run(name, /, **params):
                    return call("command_run", command(name, **params))
                call("package_open", {"path": package.name})
                warm = run("session.resources")
                assert warm["entries"] == count and warm["retainedBytes"] == 1024 * count
                start = time.perf_counter_ns()
                result = run("graph.cook")
                report_ms = (time.perf_counter_ns() - start) / 1e6
                assert [n["id"] for n in result["nodes"]] == sorted(n["id"] for n in result["nodes"])
                assert len(result["nodes"]) == count and all(n["cached"] and not n["error"] for n in result["nodes"])
                start = time.perf_counter_ns()
                trimmed = run("session.resources", cacheMib=1)
                trim_ms = (time.perf_counter_ns() - start) / 1e6
                assert trimmed["retainedBytes"] == 1 << 20 and trimmed["entries"] == 1024
                emit("history-pressure", count=count, trial=trial + 1, report_ms=round(report_ms, 3),
                     cook_ms=result["ms"], trim_ms=round(trim_ms, 3), before=warm["entries"], after=trimmed["entries"])


def linked_layout_replay(cli, case):
    # Keep the linked source active. Full cooks of graph 1 run the parent in the same session.
    with mcp_tools(cli, case, case) as call:
        def run(name, /, **params):
            return call("command_run", command(name, **params))
        run("file.new", newPackage=True, template="empty", name="Source", size=512)
        info = call("session_inspect", {})
        document = next(d["id"] for d in info["documents"] if d["active"])
        source = run("graph.node.add", **{"def": "uniform"}, params={"color_mode": True, "color": [1, 0, 0, 1]})["id"]
        run("graph.node.add", **{"def": "output"}, connectFrom={"node": source}, params={"identifier": "tint"})
        run("file.new", template="empty", name="Caller", size=512)
        instance = run("graph.instance.add", document=document, graph="Source")["id"]
        blur = run("graph.node.add", **{"def": "blur"}, connectFrom={"node": instance, "port": "tint"}, params={"intensity": 10})["id"]
        output = run("graph.node.add", **{"def": "output"}, connectFrom={"node": blur}, params={"identifier": "result"})["id"]
        run("graph.open", graph=0)
        run("graph.select", ids=[source])
        hashes = {}
        for stage in ("cold", "repeat", "move", "edit", "undo"):
            if stage == "move":
                run("graph.node.move", ids=[source], by=[20, 40])
            elif stage == "edit":
                run("graph.node.param", id=source, param="color", value=[0, 0, 1, 1])
            elif stage == "undo":
                run("edit.undo")
            result = run("graph.cook", graph=1, full=True)
            nodes = result["nodes"]
            assert {n["id"] for n in nodes} == {instance, blur, output} and all(not n["error"] for n in nodes)
            folder = "linked-" + stage
            (case / folder).mkdir()
            call("outputs_export", dict(graph=1, dir=folder, outputs=["result"], format="png", depth=16))
            files = list((case / folder).glob("*.png"))
            assert len(files) == 1
            hashes[stage] = checksum(files[0])
            emit("linked-source", stage=stage, ms=result["ms"], cached=[n["id"] for n in nodes if n["cached"]], pixels=hashes[stage])
        assert hashes["cold"] == hashes["repeat"] == hashes["move"] == hashes["undo"] != hashes["edit"]
        return hashes


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", choices=BUILD_NAMES)
    parser.add_argument("mixed_2k_project", type=Path, help="2048/mixed.mcraft from replay.py")
    parser.add_argument("new_directory", type=Path)
    parser.add_argument("--work", nargs="+", choices=["inspection", "bitmap", "pressure", "linked"], default=["inspection", "bitmap"])
    parser.add_argument("--reference", type=Path, nargs="+", help="verify means, image digests and archive contents against original audit replay files")
    args = parser.parse_args()
    cli = release_cli(original=args.build == "original", candidate=args.build == "candidate")
    dest = args.new_directory.resolve()
    dest.mkdir(parents=True, exist_ok=False)
    shutil.copyfile(args.mixed_2k_project, dest / "mixed.mcraft")
    references = [row for path in args.reference or [] for row in reference_rows(path)]
    for work in args.work:
        result = {"inspection": inspect_replay, "bitmap": bitmap_replay, "pressure": pressure_replay, "linked": linked_layout_replay}[work](cli, dest)
        if not args.reference or work == "pressure":
            continue
        if work == "inspection":
            expected = {r["stage"]: r["means"] for r in references if r["work"] == "inspection"}
            assert json.loads(json.dumps(result)) == expected, "inspection differs from the pinned oracle"
        elif work == "bitmap":
            expected = next(r for r in references if r["work"] == "embedded-bitmap")
            assert result == (expected["images"], expected["members"]), "bitmap round trip differs from the pinned oracle"
        else:
            expected = {r["stage"]: r["pixels"] for r in references if r["work"] == "linked-source"}
            assert result == expected, "linked edit differs from the pinned oracle"
