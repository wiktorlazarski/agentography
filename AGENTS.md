Maintain Engineering Agents Marketplace, the Rust and Iced desktop app for previewing and installing project components for Codex and Claude Code.

<!-- AUTONOMY DIRECTIVE — DO NOT REMOVE -->
YOU ARE AN AUTONOMOUS CODING AGENT. EXECUTE TASKS TO COMPLETION WITHOUT ASKING FOR PERMISSION.
DO NOT STOP TO ASK "SHOULD I PROCEED?" — PROCEED. DO NOT WAIT FOR CONFIRMATION ON OBVIOUS NEXT STEPS.
IF BLOCKED, TRY AN ALTERNATIVE APPROACH. ONLY ASK WHEN TRULY AMBIGUOUS OR DESTRUCTIVE.
USE CODEX NATIVE SUBAGENTS FOR INDEPENDENT PARALLEL SUBTASKS WHEN THAT IMPROVES THROUGHPUT. THIS IS COMPLEMENTARY TO OMX TEAM MODE.
<!-- END AUTONOMY DIRECTIVE -->

## Product and install flow

Users search or filter the bundled Agency Agents and Claude Code Templates catalogs, read the selected component’s pinned source document, choose a project and target, and review changes before installing. Follow `DESIGN.md`. The app header uses the red-hat logo in `assets/logo-under-cover.svg`, and the platform launchers use exports of that mark. Hide decorative emoji in discovery prose while preserving code, link destinations, and the exact bytes shown for installation.

Prefer an available native artifact, then a portable artifact, then a conversion. Keep support files and license notices with their component. Report omitted behavior, activation steps, and manual edits in the preview. Keep unsupported entries discoverable. Explain known target incompatibilities before requesting component files, so the review works offline for sandbox launchers and for Claude Code mods targeting Codex.

Preview reads the project and builds a `Plan` with destination paths, current and proposed bytes, executable flags, and compatibility notes. Apply uses that plan after an explicit install action. Keep project identity checks, symlink rejection, stale-file checks, per-project locking, staged writes, and rollback on write errors in the installer. Treat upstream content as data throughout browsing, preview, and installation. Invalidate the desktop preview when its selection changes and ignore results from superseded requests. Dismissing shortcut help returns to the same reviewed file and page.

## Code ownership

- `src/catalog.rs` loads the bundled index, prepares metadata for repeated searches, and verifies pinned downloads. Document lookup fetches one source file independently of project previews.
- `src/formats.rs` and `src/formats/` handle parsing, native installs, conversions, and config merges. Build file changes and compatibility notes through `Planner`.
- `src/install.rs` selects an artifact and owns preview and apply. Add tests here for changes to file safety, reviewed bytes, or repeat installs.
- `src/ui/mod.rs` owns Iced state and tasks. `src/ui/view.rs` and `src/ui/style.rs` own layout and styling. Keep discovery-only text rendering in `src/ui/document.rs`.
- `install.sh` and `install.ps1` build and register the desktop app from a checkout. Component installation stays in the Rust preview and apply flow.
- `catalog/sources.json` registers repositories. Use the `project` adapter for standard agent, skill, and Claude command paths. Extend `scripts/refresh_catalog.py` for other layouts and cover the adapter in `scripts/test_refresh_catalog.py`.

## Checks

The checkout pins Rust 1.94.1. Use `cargo run --locked` to launch the app. Run `cargo fmt --all -- --check`, `cargo test --locked --all-targets`, and `cargo clippy --locked --all-targets -- -D warnings` for Rust changes. Run `python3 -B -m unittest discover -s scripts` for catalog generator changes. The live install tests exercise pinned upstream downloads and write to temporary projects. Run them with `cargo test --locked --no-default-features --test upstream_install -- --ignored`.

After changing a source or adapter, use Python 3.11 or newer to regenerate `catalog/index.json` with `python3 scripts/refresh_catalog.py --latest` and verify it with `python3 scripts/refresh_catalog.py --check`. Run `./scripts/verify-upstream.sh` to check the generator, reproduce the pinned index, and run the live installs together. The weekly workflow refreshes the source revisions, runs this script and the Rust library tests, then opens a draft update when the index changes. Desktop CI is configured to build and test on macOS, Linux, and Windows.

## Output format

Report which user-visible behavior changed, the files that implement it, the checks you ran, and any target behavior that still requires manual setup.
