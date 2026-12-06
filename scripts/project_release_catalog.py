#!/usr/bin/env python3
"""Write or verify the two reviewed catalog inputs for a separate release build."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import tempfile


ROOT = Path(__file__).resolve().parents[1]
INDEX = Path("catalog/index.json")
MANIFEST = Path("src/install/global_entries.txt")
# Release review covers the entire projected metadata, including attribution,
# revision pins and display fields outside the Global install fingerprint.
RELEASE_DIGESTS = {
    INDEX: "875f36c80b1942cf6eca1187bbb21f6a778a448369b64bfbca897b47725a44d6",
    MANIFEST: "509fca1442371143894ef1a872b72e2fc3f7a256078eeddc3dbb7ef8f375828f",
}


def json_bytes(value, *, sort_keys=False):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=sort_keys).encode()


def fingerprint(entry, source, variant):
    """Match install/global.rs::fingerprint, as checked against the Rust-reviewed manifest."""
    assets = variant["files"]
    if (entry["kind"] not in {"agent", "skill", "command"} or not assets
            or any(file["executable"] for file in assets)):
        return None
    repository = variant.get("repository")
    upstream = variant.get("upstream_path")
    fields = [entry["id"], entry["source"], entry["kind"], entry["description"],
              source["repository"] if repository is None else repository, variant["format"], variant["path"],
              variant["path"] if upstream is None else upstream, variant.get("notice"),
              [[file["path"], file.get("relative_path"), file["executable"], file["sha256"]]
               for file in assets]]
    return hashlib.sha256(json_bytes(fields)).hexdigest()


def project(catalog, manifest):
    reviewed = {}
    for line in manifest.decode().splitlines():
        digest, entry_id = line.split(" ", 1)
        if not re.fullmatch(r"[a-f0-9]{64}", digest) or not entry_id:
            raise ValueError("Invalid reviewed variant record")
        allowed = reviewed.setdefault(entry_id, set())
        if digest in allowed:
            raise ValueError(f"Duplicate reviewed variant record for {entry_id}")
        allowed.add(digest)
    if not reviewed:
        raise ValueError("Empty reviewed variant manifest")

    sources = {source["id"]: source for source in catalog["sources"]}
    if len(sources) != len(catalog["sources"]):
        raise ValueError("Duplicate catalog source")
    selected = []
    seen = set()
    for entry in catalog["entries"]:
        entry_id = entry["id"]
        if entry_id not in reviewed:
            continue
        if entry_id in seen:
            raise ValueError(f"Duplicate catalog entry for {entry_id}")
        seen.add(entry_id)
        variants = []
        found = set()
        for variant in entry["variants"]:
            digest = fingerprint(entry, sources[entry["source"]], variant)
            if digest not in reviewed[entry_id]:
                continue
            if digest in found:
                raise ValueError(f"Ambiguous reviewed variant for {entry_id}")
            found.add(digest)
            variants.append(variant)
        if found != reviewed[entry_id]:
            raise ValueError(f"Missing or changed reviewed variant for {entry_id}")
        selected.append({**entry, "variants": variants})
    if seen != reviewed.keys():
        raise ValueError("A reviewed entry is missing from the catalog")
    used = {entry["source"] for entry in selected}
    return {"sources": [source for key, source in sources.items() if key in used], "entries": selected}


def release_inputs():
    manifest = (ROOT / MANIFEST).read_bytes()
    catalog = project(json.loads((ROOT / INDEX).read_bytes()), manifest)
    files = {INDEX: json_bytes(catalog, sort_keys=True) + b"\n", MANIFEST: manifest}
    for path, data in files.items():
        if hashlib.sha256(data).hexdigest() != RELEASE_DIGESTS[path]:
            raise ValueError(f"{path}: release review digest mismatch")
    return files


def stage_files(stage, files, check):
    stage = stage.resolve()
    if stage == ROOT:
        raise ValueError("Use a separate release staging directory")
    missing = []
    for relative, data in files.items():
        path = stage / relative
        if path.resolve() != path:
            raise ValueError(f"Linked staging path: {relative}")
        if check or path.exists():
            if path.read_bytes() != data:
                raise ValueError(f"{relative}: staged bytes differ from reviewed projection")
        else:
            missing.append((path, data))
    for path, data in missing:
        path.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
            output = Path(tmp) / path.name
            output.write_bytes(data)
            output.replace(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stage", required=True, type=Path, help="Separate release source tree")
    parser.add_argument("--check", action="store_true", help="Verify existing staged bytes")
    args = parser.parse_args()
    try:
        files = release_inputs()
        stage_files(args.stage, files, args.check)
    except (KeyError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f"Release catalog projection failed: {error}\n")
    print(f"{len(files[MANIFEST].splitlines())} reviewed variants")
    for path in files:
        print(f"{RELEASE_DIGESTS[path]}  {path}")


if __name__ == "__main__":
    main()
