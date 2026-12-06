#!/usr/bin/env bash
set -euo pipefail

if (( $# > 0 )) && [[ $# != 2 || $1 != --cache-dir || -z ${2:-} ]]; then
    echo "Usage: $0 [--cache-dir DIRECTORY]" >&2
    exit 2
fi

repo_root=$(cd -- "$(dirname -- "$0")/.." && pwd)
python3 -B -m unittest discover -s "$repo_root/scripts"
python3 "$repo_root/scripts/refresh_catalog.py" --check "$@"
cd -- "$repo_root"
cargo test --locked --no-default-features --test upstream_install -- --ignored
