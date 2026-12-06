# Engineering Agents Marketplace

A desktop app for finding subagents, skills, hooks, and other components and installing them into a local project for Codex or Claude Code. The initial catalog has 2,517 entries, including 283 from Agency Agents and 2,234 from Claude Code Templates. [Agency Agents](https://github.com/msitarzewski/agency-agents/tree/main) · [Claude Code Templates](https://github.com/davila7/claude-code-templates)

## 🖥️ Run from source

Install Rust with rustup. The checkout selects Rust 1.94.1. On macOS, install the Xcode Command Line Tools. On Windows, use the MSVC Rust toolchain and Visual C++ build tools. [Rust installation](https://rustup.rs/)

On Ubuntu, install the libraries used by the desktop build. The folder picker uses XDG Desktop Portal and needs a backend for your desktop session.

```bash
sudo apt-get install libfontconfig1-dev libwayland-dev libx11-dev libxkbcommon-dev pkg-config
```

From the repository root, launch the Iced app with `cargo run --locked`. To put the executable on your Cargo bin path, run `cargo install --path . --locked` and launch `engineering-agents-marketplace`.

## 🔎 Find and install a component

1. Search the catalog or filter by source and component type. Open an entry to see its upstream repository, path, and pinned revision.
2. Select **Codex** or **Claude Code**, then click **Choose folder** and select your project.
3. Click **Preview changes**. Review the paths, current and proposed text, and compatibility notes. The preview reports the size of binary files and marks executable files.
4. Click **Install changes** to apply the preview. If a reviewed file changed in the meantime, build a fresh preview.

You can browse offline. Previewing a component downloads its files from pinned GitHub revisions and verifies them against the bundled catalog.

Open **Shortcuts** or press **F1** for keyboard controls for search, target selection, previews, and installation.

## What transfers between tools

The app uses a native format when the catalog has one. It can translate Markdown and TOML subagents in both directions, install skill bundles under the target tool's skills directory, and convert Claude Code commands into Codex skills. It maps supported hook events and MCP transports into the target's project configuration.

Review notes call out behavior that needs attention, such as a tool restriction that can't transfer or an MCP server that needs credentials. Some packages need activation in the target tool. A sandbox launcher or a mod with target-specific runtime hooks may have no project-local equivalent. The preview explains which changes you can apply for the selected target.

## 🛠️ Contribute

Run the app and generator checks from the repository root. The live smoke tests download pinned upstream files and install them into temporary projects.

```bash
cargo fmt --all -- --check
cargo test --locked --all-targets
python3 -B -m unittest discover -s scripts
cargo test --locked --test upstream_install -- --ignored
```

To add a GitHub catalog, add its ID, display name, repository, branch, and adapter to [catalog/sources.json](catalog/sources.json). Use the `project` adapter for a repository with standard project folders such as `.claude/agents` and `.codex/agents`. For a custom layout, add an adapter in [scripts/refresh_catalog.py](scripts/refresh_catalog.py).

With Python 3.11 or newer, run the generator and include the updated index in your pull request.

```bash
python3 scripts/refresh_catalog.py --latest
python3 scripts/refresh_catalog.py --check
```

The weekly refresh opens a draft pull request when the catalog changes. For it to create pull requests, enable the corresponding setting under **Settings → Actions → General**. [Refresh workflow](.github/workflows/refresh-catalog.yml)

The app is MIT licensed. [License](LICENSE) · [Upstream licenses](catalog/UPSTREAM-LICENSES.md)
