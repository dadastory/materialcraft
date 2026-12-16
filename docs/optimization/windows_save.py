"""Exercise Windows replacement and retry through the shipping package-save interface."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as ET
import zipfile

from audit_replay import original_png
from replay import BUILD_NAMES, command, mcp_tools, release_cli


def editor_save(cli, path):
    script = path.parent / "edit.json"
    steps = [command("graph.open", graph="Save sharing"), command("graph.node.add", **{"def": "blur"}), command("file.save")]
    script.write_text(json.dumps({"open": str(path), "steps": steps}), encoding="utf8")

    def batch():
        reply = subprocess.run([cli, "batch", script], stdout=subprocess.PIPE, check=False)
        return json.loads(reply.stdout)

    before = path.read_bytes()
    files = {p for p in path.parent.rglob("*") if p.is_file()}
    with path.open("rb") as reader:
        failed = batch()["failed"]
        if not failed or failed["id"] != "file.save":
            raise RuntimeError(f"The editor save did not report the locked destination: {failed}")
        error = re.search(r"\(os error (5|32)\)", failed["error"])
        if not error or reader.read() != before or path.read_bytes() != before:
            raise RuntimeError("The editor save did not preserve the locked file")
        if {p for p in path.parent.rglob("*") if p.is_file()} != files:
            raise RuntimeError("The editor save left a staging file")
    if batch()["failed"] is not None or path.read_bytes() == before:
        raise RuntimeError("The editor save did not replace the file after the reader closed")
    with mcp_tools(cli, path.parent, path.parent) as other:
        other("package_open", {"path": path.name})
        other("command_run", command("graph.open", graph="Save sharing"))
        nodes = other("command_run", command("session.inspect"))["graph"]["nodes"]
    if [node["def"] for node in nodes] != ["uniform", "blur"]:
        raise RuntimeError("The edit made by the ordinary file.save command did not reopen")
    return int(error[1])


def run(cli, root, suffix):
    root.mkdir(parents=True, exist_ok=False)
    path = root / f"material.{suffix}"
    with mcp_tools(cli, root, root) as tool:
        tool("command_run", command("file.new", template="empty", name="Save sharing", newPackage=True))
        tool("package_save", {"path": path.name})
        before = path.read_bytes()
        names = {p.relative_to(root) for p in root.rglob("*")}
        tool("command_run", command("graph.node.add", **{"def": "uniform"}))
        # A CRT reader permits data sharing but withholds delete sharing on Windows.
        with path.open("rb") as reader:
            try:
                tool("package_save", {"path": path.name})
            except AssertionError as e:
                match = re.search(r"\(os error (\d+)\)", str(e))
                if not match or int(match[1]) not in (5, 32):
                    raise
                error = int(match[1])
            else:
                raise RuntimeError("Replacement unexpectedly succeeded while the reader was open")
            if reader.read() != before or path.read_bytes() != before:
                raise RuntimeError("Failed replacement changed the saved bytes")
            if {p.relative_to(root) for p in root.rglob("*")} != names:
                raise RuntimeError("Failed replacement left a staged file")
        tool("package_save", {"path": path.name})
        after = path.read_bytes()
    with mcp_tools(cli, root, root) as other:
        other("package_open", {"path": path.name})
        other("command_run", command("graph.open", graph="Save sharing"))
        nodes = other("command_run", command("session.inspect"))["graph"]["nodes"]
    if after == before or [n["def"] for n in nodes] != ["uniform"]:
        raise RuntimeError("The retry did not persist the edited material")
    return {"format": suffix, "error": error, "editorSaveError": editor_save(cli, path), "oldSha256": hashlib.sha256(before).hexdigest(),
            "retriedSha256": hashlib.sha256(after).hexdigest(), "reopenedNodes": len(nodes)}


def save_with_sidecars(cli, root, caller):
    """Hold the SBS entry open while a save adds a second content-addressed bitmap."""
    root.mkdir(parents=True, exist_ok=False)
    entry = root / "material.sbs"
    for index, name in enumerate(("first.png", "second.png")):
        original_png(root / name, index * 97)

    def digest(data):
        return hashlib.sha256(data).hexdigest()

    def referenced_assets():
        names = [element.attrib["v"] for element in ET.parse(entry).findall(".//resource/source/externalcopy/filename")]
        return {digest((root / name).read_bytes()) for name in names}

    def stored_assets():
        return {path.name: digest(path.read_bytes()) for path in (root / "resources").glob("*.png")}

    first, second = (digest((root / name).read_bytes()) for name in ("first.png", "second.png"))
    with mcp_tools(cli, root, root) as tool:
        tool("command_run", command("file.new", template="empty", name="Save sharing", newPackage=True))
        tool("bitmap_import", {"path": "first.png", "name": "First"})
        tool("package_save", {"path": entry.name})
        old_entry = entry.read_bytes()
        old_files = stored_assets()
        assert referenced_assets() == set(old_files.values()) == {first}
        if caller == "rooted":
            tool("bitmap_import", {"path": "second.png", "name": "Second"})
        else:
            recipe = root / "add-bitmap.json"
            steps = [command("file.importBitmap", path=str(root / "second.png"), name="Second"), command("file.save")]
            recipe.write_text(json.dumps({"open": str(entry), "steps": steps}), encoding="utf8")

        def save():
            if caller == "editor":
                reply = subprocess.run([cli, "batch", recipe], stdout=subprocess.PIPE, check=False)
                failed = json.loads(reply.stdout)["failed"]
                if failed and failed["id"] != "file.save":
                    raise RuntimeError(failed)
                return failed["error"] if failed else None
            try:
                tool("package_save", {"path": entry.name})
            except AssertionError as error:
                return str(error)
            return None

        with entry.open("rb") as held:
            failure = save()
            error = re.search(r"\(os error (5|32)\)", failure or "")
            if not error or held.read() != old_entry or entry.read_bytes() != old_entry or referenced_assets() != {first}:
                raise RuntimeError("The failed save did not preserve the previous SBS and its bitmap")
        after_failure = stored_assets()
        assert all(after_failure[name] == value for name, value in old_files.items())
        assert set(after_failure.values()) <= {first, second}
        retry_error = save()
        if retry_error or referenced_assets() != {first, second}:
            raise RuntimeError(f"The SBS retry did not publish both bitmaps: {retry_error}")
    with mcp_tools(cli, root, root) as reader:
        reader("package_open", {"path": entry.name})
        reader("package_save", {"path": "reopened.mcraft"})
    with zipfile.ZipFile(root / "reopened.mcraft") as archive:
        archived = {digest(archive.read(name)) for name in archive.namelist() if name.lower().endswith(".png")}
    assert archived == {first, second} and len(stored_assets()) == 2
    return {"caller": caller, "windowsError": int(error[1]), "oldManifestAndAssetPreserved": True,
            "reusableNewSidecarsAfterFailure": len(after_failure) - len(old_files),
            "exactReopenedBitmaps": len(archived), "reopenedPngSha256": sorted(archived)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("build", choices=BUILD_NAMES)
    p.add_argument("output", type=Path)
    p.add_argument("--sidecars", action="store_true", help="exercise a locked SBS manifest while adding a bitmap")
    args = p.parse_args()
    if os.name != "nt":
        p.error("Windows file sharing is required")
    binary = release_cli(original=args.build == "original", candidate=args.build == "candidate")
    if args.sidecars:
        for caller in ("editor", "rooted"):
            print(json.dumps(save_with_sidecars(binary, args.output.resolve() / caller, caller)))
    else:
        for suffix in ("sbs", "mcraft"):
            print(json.dumps(run(binary, args.output.resolve() / suffix, suffix)))
