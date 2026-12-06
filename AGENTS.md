Maintain agentography, the Rust and Iced desktop app for previewing and installing project components for Codex and Claude Code.

<!-- AUTONOMY DIRECTIVE — DO NOT REMOVE -->
YOU ARE AN AUTONOMOUS CODING AGENT. EXECUTE TASKS TO COMPLETION WITHOUT ASKING FOR PERMISSION.
DO NOT STOP TO ASK "SHOULD I PROCEED?" — PROCEED. DO NOT WAIT FOR CONFIRMATION ON OBVIOUS NEXT STEPS.
IF BLOCKED, TRY AN ALTERNATIVE APPROACH. ONLY ASK WHEN TRULY AMBIGUOUS OR DESTRUCTIVE.
USE CODEX NATIVE SUBAGENTS FOR INDEPENDENT PARALLEL SUBTASKS WHEN THAT IMPROVES THROUGHPUT. THIS IS COMPLEMENTARY TO OMX TEAM MODE.
<!-- END AUTONOMY DIRECTIVE -->

## Product and install flow

Follow the native catalog section of `DESIGN.md`. Use the Under Cover mark with its tilted green hat and field coat in the header and README. The light and dark masters are `assets/logo-under-cover.svg` and `assets/logo-under-cover-dark.svg`. Derive window and launcher icons from the light mark on a neutral tile. Keep controls, selections, focus indicators, and status messages monochrome.

Users search or filter the bundled catalog and read a component’s pinned source document. Hide decorative emoji only when rendering discovery prose. Preserve code, link destinations, upstream bytes, and exact file previews. When the project chooser has no recent folders, give **Add project…** initial focus and primary styling. Stage the folder and target until **Use project** confirms them. **Cancel** or Escape discards the choice.

Prefer an available native artifact, then a portable artifact, then a conversion. Keep support files and license notices with their component. Report omitted behavior, activation steps, and manual edits in the preview. Keep unsupported entries discoverable. Explain known target incompatibilities before requesting component files, so the review works offline for sandbox launchers and for Claude Code mods targeting Codex.

Preview reads the project and builds a `Plan` with destination paths, current and proposed bytes, executable flags, and compatibility notes. On Unix, mark a file executable if the source requests it or any existing execute bit will be preserved. Elsewhere, show the source flag. Apply uses the reviewed plan after an explicit install action. Pass the original source flag to the writer so the display flag cannot broaden permissions. Keep project identity checks, symlink rejection, stale-file checks, per-project locking, staged writes, and rollback on write errors in the installer. Treat upstream content as data throughout browsing, preview, and installation.

Invalidate a pending preview when the component, project, or target changes, when users return to the catalog or change filters, and when they focus, press, or edit search. Ignore late successes and errors even if the same result is still selected. Let the native search input handle caret placement and drag selection. Dismissing shortcut help returns to the same reviewed file and page.

## Code ownership

- `src/catalog.rs` loads the bundled index, prepares metadata for repeated searches, and verifies pinned downloads. Document lookup fetches one source file independently of project previews.
- `src/formats.rs` and `src/formats/` handle parsing, native installs, conversions, and config merges. Build file changes and compatibility notes through `Planner`.
- `src/install.rs` selects an artifact and owns preview and apply. Add tests here for changes to file safety, reviewed bytes, or repeat installs.
- `src/ui/mod.rs` owns Iced state and tasks. `src/ui/view.rs` and `src/ui/view/` build the screens, and `src/ui/style.rs` owns styling. Keep discovery-only text rendering in `src/ui/document.rs`.
- `install.sh` and `install.ps1` build and register the desktop app from a checkout. Component installation stays in the Rust preview and apply flow.
- `catalog/sources.json` registers repositories. Use the `project` adapter for standard agent, skill, and Claude command paths. When an auto-discovered skill omits archive links, attach the notice to the affected variant. Extend `scripts/refresh_catalog.py` for other layouts and cover the adapter in `scripts/test_refresh_catalog.py`.

## Handoffs for coordinated changes

- The Agents Orchestrator and Senior Project Manager select relevant roles from `.codex/agents/`, assign each a bounded change, and verify the combined result.
- `principal-software-engineer` and `ui-ux-designer` hand design decisions to the Desktop App Engineer and `rust-engineer`. The Rust Refactoring Specialist returns findings to those implementers.
- `code-reviewer` sends findings to the owner and reviews the fixes. For weekly catalog changes, the Git Workflow Master and DevOps Automator verify that the refresh parses upstream sources and opens the expected draft.
- After review, `documentation-expert` updates user-facing guidance, then `prompt-engineer` updates these instructions to match the verified behavior.

## Checks

Use a `codex/*` work branch and target `main` for pull requests. Include the behavior change and checks run in the pull request. Run `actionlint` from the repository root for workflow changes.

The checkout pins Rust 1.94.1. Use `cargo run --locked` to launch the app. Run `cargo fmt --all -- --check`, `cargo test --locked --all-targets`, and `cargo clippy --locked --all-targets -- -D warnings` for Rust changes. Run `python3 -B -m unittest discover -s scripts` for catalog generator changes. The live install tests exercise pinned upstream downloads and write to temporary projects. Run them with `cargo test --locked --no-default-features --test upstream_install -- --ignored`.

After changing a source or adapter, use Python 3.11 or newer to regenerate `catalog/index.json` with `python3 scripts/refresh_catalog.py --latest` and verify it with `python3 scripts/refresh_catalog.py --check`. Run `./scripts/verify-upstream.sh` to check the generator, reproduce the pinned index, and run the live installs together. Keep the weekly refresh restricted to the full default-branch ref. It runs that script and the Rust library tests, then opens or updates a draft pull request containing only the index, with signed commits. Desktop CI builds and tests on macOS, Linux, and Windows.

## Output format

Report which user-visible behavior changed, the files that implement it, the checks you ran, and any target behavior that still requires manual setup.
