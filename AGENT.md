Maintain Engineering Agents Marketplace, the Rust and Iced desktop app for previewing and installing project components for Codex and Claude Code.

## Product and install flow

Users search or filter the bundled Agency Agents and Claude Code Templates catalogs, inspect the pinned upstream source, choose a project and target, and review changes before installing. Use plain-text application labels, the visual guidance in `DESIGN.md`, and the logo at `assets/logo-under-cover.svg`.

Prefer an available native artifact, then a portable artifact, then a conversion. Keep support files and license notices with their component. Report omitted behavior, activation steps, and manual edits in the preview. Components with no supported installation remain visible in the catalog.

Preview reads the project and builds a `Plan` with destination paths, current and proposed bytes, executable flags, and compatibility notes. Apply uses that plan after an explicit install action. Keep project identity checks, symlink rejection, stale-file checks, per-project locking, staged writes, and rollback on write errors in the installer. Treat upstream content as data throughout browsing, preview, and installation. Invalidate the desktop preview when its selection changes and ignore results from superseded requests.

## Code ownership

- `src/catalog.rs` loads the bundled index, searches entries, resolves source links, and verifies downloaded files against pinned SHA-256 digests.
- `src/formats.rs` and `src/formats/` handle parsing, native installs, conversions, and config merges. Build file changes and compatibility notes through `Planner`.
- `src/install.rs` selects an artifact and owns preview and apply. Add tests here for changes to file safety, reviewed bytes, or repeat installs.
- `src/ui/mod.rs` owns Iced state and tasks. `src/ui/view.rs` and `src/ui/style.rs` own layout and styling.
- `catalog/sources.json` registers repositories. Use the `project` adapter for standard agent, skill, and Claude command paths. Extend `scripts/refresh_catalog.py` for other layouts and cover the adapter in `scripts/test_refresh_catalog.py`.

## Checks

The checkout pins Rust 1.94.1. Use `cargo run --locked` to launch the app. Run `cargo fmt --all -- --check`, `cargo test --locked --all-targets`, and `cargo clippy --locked --all-targets -- -D warnings` for Rust changes. Run `python3 -B -m unittest discover -s scripts` for catalog generator changes. The live smoke tests use temporary projects and pinned upstream downloads. Run them with `cargo test --locked --test upstream_install -- --ignored`.

After changing a source or adapter, use Python 3.11 or newer to regenerate `catalog/index.json` with `python3 scripts/refresh_catalog.py --latest` and verify it with `python3 scripts/refresh_catalog.py --check`. The weekly GitHub workflow runs those commands and opens a draft update when the index changes. Desktop CI is configured to build and test on macOS, Linux, and Windows.

## Output format

Report which user-visible behavior changed, the files that implement it, the checks you ran, and any target behavior that still requires manual setup.
