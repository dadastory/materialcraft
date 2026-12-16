"""Replay a connected grayscale Warp and Switch instance through the shipping graph commands."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil

from replay import BUILD_NAMES, command, mcp_tools, release_cli


def replay(cli, project, out, expect, reference):
    out.mkdir(parents=True, exist_ok=False)
    shutil.copyfile(project, out / "source.mcraft")
    samples = []
    with mcp_tools(cli, out, out) as tool:
        def run(ident, **params):
            return tool("command_run", command(ident, **params))

        tool("package_open", {"path": "source.mcraft"})
        run("session.resources", cacheMib=0)
        nodes = run("session.inspect")["graph"]["nodes"]
        warp, = (n["id"] for n in nodes if n["def"] == "directional_warp")
        gray, = (n["id"] for n in nodes if n["def"] == "grayscale_conversion")
        height, = (n["id"] for n in nodes if n["def"] == "output" and n["params"].get("identifier", {}).get("v") == "height")
        blend = run("graph.node.add", **{"def": "blend"}, params={"mode": 7, "opacity": 0.375})["id"]
        for source, target, port in [(warp, blend, "foreground"), (gray, blend, "background"), (blend, height, "input")]:
            run("graph.connect", **{"from": source}, to=target, toPort=port)
        run("graph.createFromSelection", name="Resident filters", ids=[warp, blend])
        run("graph.open", graph="Resident filters")
        child = run("session.inspect")["graph"]
        # Extraction authors general color inputs. Give this grayscale material a grayscale interface.
        for node in child["nodes"]:
            if node["def"] == "input_color":
                bridge = run("graph.node.add", **{"def": "input_grayscale"}, params={"identifier": node["params"]["identifier"]["v"]})["id"]
                for edge in child["connections"]:
                    if edge["from"] == node["id"]:
                        run("graph.connect", **{"from": bridge}, to=edge["to"], toPort=edge["toPort"])
                run("edit.delete", ids=[node["id"]])
        run("graph.open", graph=0)
        for _ in range(4):
            cook = run("graph.cook", full=True)
            errors = [node["error"] for node in cook["nodes"] if node["error"]]
            if errors:
                raise ValueError(errors)
            samples.append({key: cook[key] for key in ("ms", "gpuOperations", "gpuDispatches", "gpuTransfers") if key in cook})
        exported = tool("outputs_export", {"dir": ".", "outputs": ["height"], "format": "png", "depth": 16, "colorSpaces": {"height": "raw"}})
    image, = out.glob("*.png")
    digest = hashlib.sha256(image.read_bytes()).hexdigest()
    result = {"sha256": digest, "cooks": samples, "exportGpuOperations": exported["gpuOperations"]}
    (out / "results.json").write_text(json.dumps(result, indent=2))
    if reference and json.loads(reference.read_bytes())["sha256"] != digest:
        raise ValueError(f"Height differs from the CPU reference: {digest}")
    export_ops = exported["gpuOperations"]
    if expect == "gpu" and not (export_ops.get("blend") and export_ops.get("directional_warp")) or expect == "cpu" and export_ops:
        raise ValueError(f"Unexpected route for exported height: {export_ops}")
    routes = [sample["gpuOperations"] for sample in samples]
    if expect == "gpu" and not any(route.get("blend") and route.get("directional_warp") for route in routes):
        raise ValueError(f"The resident Switch did not dispatch: {routes}")
    if expect == "cpu" and any(routes):
        raise ValueError(f"Expected CPU execution: {routes}")
    print(json.dumps(result))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", choices=[name for name in BUILD_NAMES if name != "original"])
    parser.add_argument("warp_project", type=Path, help="warp.mcraft created by warp_replay.py")
    parser.add_argument("new_directory", type=Path)
    parser.add_argument("--expect", choices=["cpu", "gpu"])
    parser.add_argument("--reference", type=Path, help="results.json from the CPU run")
    args = parser.parse_args()
    cli = release_cli(candidate=args.build == "candidate")
    replay(cli, args.warp_project, args.new_directory.resolve(), args.expect, args.reference)
