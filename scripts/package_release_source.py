#!/usr/bin/env python3
"""Package only the app's public build inputs and reviewed catalog.

Extract each version into a new directory and use a fresh Cargo target directory
for it. Archive timestamps are fixed, so older build artifacts can appear current.
"""

import argparse
import gzip
import hashlib
import os
from pathlib import Path
import re
import tarfile
import tempfile
import tomllib

from project_release_catalog import ROOT, release_inputs, stage_files


# Exact files, never directories or globs. Review additions as public source.
BUILD_FILES = """
Cargo.lock
Cargo.toml
LICENSE
rust-toolchain.toml
install.sh
assets/app-icon.icns
assets/app-icon.svg
assets/window-icon-64.rgba
packaging/homebrew/CATALOG-NOTICES.txt
src/catalog.rs
src/formats.rs
src/formats/config.rs
src/formats/hooks.rs
src/formats/mcp.rs
src/formats/packages.rs
src/formats/prompts.rs
src/install.rs
src/install/global.rs
src/install/global/tests.rs
src/lib.rs
src/main.rs
src/ui/appearance.rs
src/ui/chooser.rs
src/ui/document.rs
src/ui/fonts/Inter-OFL.txt
src/ui/fonts/Inter.ttf
src/ui/fonts/JetBrainsMono-OFL.txt
src/ui/fonts/JetBrainsMono.ttf
src/ui/icons.rs
src/ui/mod.rs
src/ui/recent_projects.rs
src/ui/style.rs
src/ui/view.rs
src/ui/view/browse.rs
src/ui/view/chooser.rs
src/ui/view/inspector.rs
src/ui/zoom.rs
""".split()


def package(output_dir):
    output_dir = output_dir.resolve(strict=True)
    if output_dir.is_relative_to(ROOT):
        raise ValueError("Choose an existing output directory outside the source checkout")
    files = {Path(name): ROOT / name for name in BUILD_FILES}
    for path in files.values():
        if path.resolve(strict=True) != path or not path.is_file():
            raise ValueError(f"Expected a regular release input at {path}")
    version = tomllib.loads(files[Path("Cargo.toml")].read_text())["package"]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError(f"Expected a numeric release version, got {version!r}")
    prefix = f"agentography-{version}"
    archive = output_dir / f"{prefix}-source.tar.gz"
    with tempfile.TemporaryDirectory(dir=output_dir) as tmp:
        stage = Path(tmp)
        reviewed = release_inputs()
        stage_files(stage, reviewed, check=False)
        stage_files(stage, reviewed, check=True)
        files.update({path: stage / path for path in reviewed})
        pending = stage / archive.name
        with pending.open("xb") as raw, gzip.GzipFile(
                filename="", fileobj=raw, mode="wb", compresslevel=9, mtime=0) as zipped:
            with tarfile.open(fileobj=zipped, mode="w|", format=tarfile.USTAR_FORMAT) as tar:
                for name, path in sorted(files.items(), key=lambda item: item[0].as_posix()):
                    member = tarfile.TarInfo(f"{prefix}/{name.as_posix()}")
                    member.mode = 0o755 if name == Path("install.sh") else 0o644
                    with path.open("rb") as source:
                        member.size = os.fstat(source.fileno()).st_size
                        tar.addfile(member, source)
        os.link(pending, archive)  # Publish a complete file without replacing an earlier candidate.
    return archive


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    try:
        archive = package(args.output_dir)
    except (OSError, KeyError, ValueError) as error:
        parser.exit(1, f"Source packaging failed: {error}\n")
    with archive.open("rb") as artifact:
        print(f"{hashlib.file_digest(artifact, 'sha256').hexdigest()}  {archive}")


if __name__ == "__main__":
    main()
