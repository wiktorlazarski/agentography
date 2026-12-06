# Release the macOS Homebrew formula

The formula builds the desktop app on the user’s Mac from a versioned Rust source archive. For v0.1.0, the public catalog contains 184 reviewed agent, skill, and command variants for both Project and Global installation. Six catalog source records refer to eight upstream repositories. The archive includes their attribution and pinned file digests. The app fetches the component files on demand. [Catalog notices](../packaging/homebrew/CATALOG-NOTICES.txt)

## Reproduce the source archive

Start in a clean checkout of the final, committed private release source with Python 3.11 or newer. The projector reads the full catalog and review manifest without changing either. It verifies the complete public index and manifest against two frozen SHA-256 digests, including the index’s revision pins and attribution. A mismatch calls for reviewing the changed inputs before approving a new release. [Catalog projector](../scripts/project_release_catalog.py)

Run the tests and package into a new directory outside the checkout. For v0.1.0 the packager writes 37 named build inputs plus the two reviewed catalog files, with fixed order, permissions, and timestamps. [Source packager](../scripts/package_release_source.py)

```bash
python3 -B -m unittest discover -s scripts
release_dir=$(mktemp -d)
python3 -B scripts/package_release_source.py --output-dir "$release_dir"
archive="$release_dir/agentography-0.1.0-source.tar.gz"
tar -tzf "$archive"
shasum -a 256 "$archive"
```

The expected SHA-256 for `agentography-0.1.0-source.tar.gz` is `26ddc0194319e7851deeb4fefb1e17f8a8cb185c2ce947a5a1d95b9adc0502f2`. Inspect the 39 listed files and compare the checksum before testing or distributing the archive.

## Test the packaged app

Extract the archive into the same empty release workspace and check the extracted catalog against the source projector. Use a fresh Cargo target directory for this build. The archive’s fixed timestamps can make objects from an older catalog look current. Cargo can reuse its registry downloads.

```bash
tar -xzf "$archive" -C "$release_dir"
source_tree="$release_dir/agentography-0.1.0"
python3 -B scripts/project_release_catalog.py --stage "$source_tree" --check
(
    cd "$source_tree" || exit 1
    export CARGO_TARGET_DIR="$release_dir/target"
    cargo test --locked --all-targets &&
        cargo test --locked --no-default-features --lib report_global_reviews -- --ignored --nocapture &&
        cargo build --locked --release
)
```

## Publish and check the tap

Tag the extracted public source in `wiktorlazarski/homebrew-tap` as `v0.1.0` and attach the verified source archive to that release. In `Formula/agentography.rb`, pin the release asset URL and its SHA-256. For a later release, use its own version, tag, and checksum. [Homebrew tap guide](https://docs.brew.sh/How-to-Create-and-Maintain-a-Tap)

The formula fetches the locked Cargo dependencies and compiles offline, using Homebrew Rust on Apple Silicon and a temporary copy of the official Rust 1.94.1 toolchain on Intel. When updating the Intel toolchain to match the checkout, verify the archive’s SHA-256 against Rust’s signed distribution manifest before pinning it in the formula. [Pinned Rust version](../rust-toolchain.toml) · [Homebrew Rust bottles](https://formulae.brew.sh/formula/rust)

From a clean macOS Homebrew installation, check that the tagged source and release asset are readable without credentials. Install from the public tap and run its formula test.

```bash
brew install wiktorlazarski/tap/agentography
brew test wiktorlazarski/tap/agentography
agentography
```

Confirm that the app opens and the catalog contains the reviewed entries. Record the macOS version and architecture actually tested. For the next release, run `brew update` and `brew upgrade wiktorlazarski/tap/agentography` from the preceding installed version, then repeat the formula test. [Homebrew command reference](https://docs.brew.sh/Manpage)
