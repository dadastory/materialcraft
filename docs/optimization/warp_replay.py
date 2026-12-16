"""Exercise a two-input Directional Warp through confined MCP and compare its published height map."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from replay import BUILD_NAMES, release_cli, command, mcp_tools


def run(cli, directory, route):
    directory.mkdir(parents=True, exist_ok=False)
    atomic = directory / "atomic.sbs"
    subprocess.run([cli, "new", "atomics", atomic, "--size", "2048"], capture_output=True, check=True)
    recipe = directory / "build.json"
    recipe.write_text(json.dumps({"open": str(atomic), "save": str(directory / "warp.mcraft"), "steps": [
        command("graph.node.add", **{"def": "grayscale_conversion"}, connectFrom={"node": 3}),
        command("graph.node.add", **{"def": "directional_warp"}, connectFrom={"node": 9},
                params={"intensity": 40.125, "angle": 0.7125}),
        command("graph.connect", **{"from": 4}, to=10, toPort="intensity_input"),
        command("graph.connect", **{"from": 10}, to=7, toPort="input"),
        # The atomic template's Blend and Blur no longer feed either output.
        command("edit.delete", ids=[5, 6]),
    ]}))
    built = json.loads(subprocess.check_output([cli, "batch", recipe]))
    if built["failed"] is not None:
        raise ValueError(built["failed"])

    out = directory / "export"
    out.mkdir()
    samples = []
    with mcp_tools(cli, directory, out) as tool:
        tool("command_run", command("session.resources", cacheMib=0))
        tool("package_open", {"path": "warp.mcraft"})
        for _ in range(12):
            cook = tool("command_run", command("graph.cook", full=True))
            errors = [n["error"] for n in cook["nodes"] if n["error"]]
            if errors:
                raise ValueError(errors)
            warp, = (n for n in cook["nodes"] if n["def"] == "directional_warp")
            samples.append({"cookMs": cook["ms"], "warp": warp, "gpuOperations": cook.get("gpuOperations")})
            if len(samples) >= 6 and (route != "gpu" or sum(s["warp"]["backend"] == "gpu" for s in samples) >= 2):
                break
        exported = tool("outputs_export", {"dir": ".", "outputs": ["height"], "format": "png", "depth": 16, "colorSpaces": {"height": "raw"}})
    image, = out.glob("*.png")
    digest = hashlib.sha256(image.read_bytes()).hexdigest()
    # Captured from the CPU before the warp kernel was added.
    expected = "e5cd2e8b239aec5d715e6e8c336927d01b3f748694da6a14b8798fb620f99e40"
    (directory / "results.json").write_text(json.dumps({"samples": samples, "exportGpuOperations": exported["gpuOperations"], "heightSha256": digest}, indent=2))
    if digest != expected:
        raise ValueError(f"Height PNG differs from the frozen CPU result ({digest})")
    export_gpu = bool(exported["gpuOperations"].get("directional_warp"))
    if route and export_gpu != (route == "gpu"):
        raise ValueError(f"Unexpected route for exported height: {exported['gpuOperations']}")
    routes = [sample["warp"]["backend"] for sample in samples]
    if route == "cpu" and any(r != "cpu" for r in routes) or route == "gpu" and "gpu" not in routes:
        raise ValueError(f"Expected {route} execution, observed {routes}")
    print(f"Matched CPU height PNG. Warp routes across {len(samples)} uncached cooks: {', '.join(routes)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", choices=[name for name in BUILD_NAMES if name != "original"])
    parser.add_argument("new_directory", type=Path)
    parser.add_argument("--expect", choices=["cpu", "gpu"])
    args = parser.parse_args()
    cli = release_cli(candidate=args.build == "candidate")
    run(cli, args.new_directory.resolve(), args.expect)
