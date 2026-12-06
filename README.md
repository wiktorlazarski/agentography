<p align="center">
  <img src="assets/brand-mark.svg" width="104" alt="Under Cover, the Engineering Agents Marketplace logo">
</p>

# Engineering Agents Marketplace

A desktop catalog for finding and installing subagents, skills, hooks, and other components into Codex and Claude Code projects.

## Table of contents

- [About](#about)
- [Screenshots](#screenshots)
- [Quickstart](#quickstart)
- [Project structure](#project-structure)
- [Contributing](#contributing)
- [License](#license)

## About

Search 2,517 entries from Agency Agents and Claude Code Templates in one window. Select a component to read its source Markdown, then choose a project and target to see which files will be added or updated. The review shows current and proposed contents alongside any behavior that needs manual setup. [Agency Agents](https://github.com/msitarzewski/agency-agents) · [Claude Code Templates](https://github.com/davila7/claude-code-templates)

You can search and filter the bundled catalog offline. To show a source document or prepare an installable preview, the app fetches files from the pinned revision and checks their hashes. It prefers a native definition for your target. When a conversion is needed, the review shows the result and identifies settings that need your attention.

Some entries need a different runtime. For example, sandbox launchers need an external provider, and Claude Code mods use TypeScript hooks that Codex cannot load. The review explains these limits even when you’re offline.

## Screenshots

**Browse and read a component**

![Marketplace catalog with a selected agent and its rendered Markdown](docs/screenshots/catalog.png)

**Review project changes before installing**

![Marketplace review showing a converted Codex agent and its proposed file](docs/screenshots/review.png)

## Quickstart

### Installation

Run the command for your platform from a checkout. The installer builds the app with its pinned Rust toolchain.

| Platform | Command | Where to open it |
| --- | --- | --- |
| macOS | `./install.sh` | Finder → Applications, or `~/Applications` when the system folder is unwritable |
| Linux | `./install.sh` | The desktop app launcher |
| Windows | `powershell -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1` | The Start menu |

Build prerequisites are Rust via rustup and your platform’s native toolchain. On macOS, use the Xcode Command Line Tools. On Windows, use the MSVC Rust toolchain and Visual C++ build tools. [Install Rust](https://rustup.rs/)

On Ubuntu, the build uses the packages below. The folder picker uses XDG Desktop Portal and needs a backend for your desktop session.

```bash
sudo apt-get install libfontconfig1-dev libwayland-dev libx11-dev libxkbcommon-dev pkg-config
```

### Install a component

1. Search by name or filter by type, source, and category. Select a result to see its source formats, read its documentation, or inspect its pinned source.
2. Select **Codex** or **Claude Code**, then click **Choose project folder** and pick the project that should receive the files.
3. Click **Review changes**. Check the destination paths, compare the current and proposed contents, and read any compatibility notes.
4. Click **Install changes**. The app reports how many files it changed. If you edited a proposed file after opening the review, open a fresh review before installing.

For a first install, try **Frontend Developer** from Agency Agents. The bundled revision provides a native Claude Code definition. Selecting Codex previews a converted TOML file under `.codex/agents/`.

Open **Shortcuts** or press **F1** for keyboard controls. Press **Esc** to close the guide and return to the same file and page in your review.

## Project structure

| Path | Purpose |
| --- | --- |
| [`src/ui/`](src/ui/) | Iced catalog, document, and review screens |
| [`src/catalog.rs`](src/catalog.rs) | Search and verified upstream downloads |
| [`src/install.rs`](src/install.rs) and [`src/formats/`](src/formats/) | File previews, target conversions, and installation |
| [`catalog/`](catalog/) and [`scripts/`](scripts/) | Source registry, generated index, and refresh tooling |
| [`DESIGN.md`](DESIGN.md) | Desktop design reference |

## Contributing

Run the app from source with `cargo run --locked`.

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s scripts
```

For the network checks, run `./scripts/verify-upstream.sh` with Bash and Python 3.11 or newer. It checks that the pinned sources reproduce the bundled index, then installs an Agency agent, a Templates skill, and a hook in temporary projects. To run just those installs, use `cargo test --locked --no-default-features --test upstream_install -- --ignored`.

To add a GitHub catalog, put its ID, display name, repository, branch, and adapter in [the source registry](catalog/sources.json). Use the `project` adapter for standard project folders or add an adapter for a different layout. With Python 3.11 or newer, run the generator and include the updated index in your pull request.

```bash
python3 scripts/refresh_catalog.py --latest
python3 scripts/refresh_catalog.py --check
```

The weekly GitHub Actions workflow refreshes the source revisions, runs the same verification script and Rust library tests, then opens a draft pull request if the index changed. Enable pull request creation under **Settings → Actions → General** for the workflow to open the draft. [Refresh workflow](.github/workflows/refresh-catalog.yml)

## License

The app is MIT licensed. Third-party components and fonts keep their upstream licenses. [MIT license](LICENSE) · [Upstream licenses](catalog/UPSTREAM-LICENSES.md) · [Inter license](src/ui/fonts/Inter-OFL.txt) · [JetBrains Mono license](src/ui/fonts/JetBrainsMono-OFL.txt)
