<p align="center">
  <a href="assets/logo-under-cover.svg#gh-light-mode-only"><img src="assets/logo-under-cover.svg" width="104" alt="agentography logo, a figure in a field coat beneath a tilted green hat"></a>
  <a href="assets/logo-under-cover-dark.svg#gh-dark-mode-only"><img src="assets/logo-under-cover-dark.svg" width="104" alt="agentography logo, a figure in a field coat beneath a tilted green hat"></a>
</p>

<h1 align="center">agentography</h1>

<p align="center">
  <a href="https://github.com/wiktorlazarski/agentography/actions/workflows/ci.yml?query=branch%3Amain"><img src="https://github.com/wiktorlazarski/agentography/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status on main"></a>
  <a href="https://github.com/wiktorlazarski/agentography/actions/workflows/refresh-catalog.yml?query=branch%3Amain"><img src="https://github.com/wiktorlazarski/agentography/actions/workflows/refresh-catalog.yml/badge.svg?branch=main" alt="Upstream catalog refresh status on main"></a>
</p>

agentography is a desktop app for browsing a bibliography of agents, skills, hooks, and other components for Codex and Claude Code. Browse by task, read the original instructions, and see exactly what a component would add or change before you install it in your project.

## Table of contents

- [Install the desktop app](#install-the-desktop-app)
- 🔎 [Find a component by task](#find-a-component-by-task)
- [Install your first component](#install-your-first-component)
- 🧪 [Five hands-on examples](examples/README.md)
- [Catalog sources and updates](#catalog-sources-and-updates)
- [Screenshots](#screenshots)
- [Project structure](#project-structure)
- [Contributing](#contributing)
- [License](#license)

## Install the desktop app

The installer builds from source. You need Git, Rust installed via rustup, and the tools for your OS listed below. The checkout selects the pinned Rust version. [Install Rust](https://rustup.rs/)

| Platform | What you need |
| --- | --- |
| macOS | Xcode Command Line Tools (`xcode-select --install`) |
| Linux | A C/C++ toolchain and the development libraries below (Ubuntu package names). The folder picker also needs an XDG Desktop Portal backend for your desktop. |
| Windows | Windows PowerShell 5.1, the MSVC Rust toolchain, and Visual Studio Build Tools with **Desktop development with C++** |

On Ubuntu, install the build dependencies with this command.

```bash
sudo apt-get install build-essential libfontconfig1-dev libwayland-dev libx11-dev libxkbcommon-dev pkg-config
```

### macOS and Linux

```bash
git clone https://github.com/wiktorlazarski/agentography.git && cd agentography && ./install.sh
```

From an existing checkout, run `./install.sh`. On macOS, open **agentography** in Applications (or `~/Applications` if the system folder was unwritable). On Linux, search for **agentography** in your desktop launcher.

### Windows

In PowerShell, clone the repository and run the installer.

```powershell
git clone https://github.com/wiktorlazarski/agentography.git
if ($?) {
    Set-Location agentography -ErrorAction Stop
    powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1
}
```

Already cloned the repository? Run `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1` from its root. Open **agentography** from the Start menu.

<details>
<summary>Using a checkout with the old repository name?</summary>

You can keep a folder named `agent-part-picker` or `engineering-agents-marketplace`. If its `origin` still points to this project’s old GitHub URL, update it from the checkout.

```sh
git remote set-url origin https://github.com/wiktorlazarski/agentography.git
```

</details>

## Find a component by task

Browse offline by **Category** and **Topic**, or type a name into **Search components**. Choose a component type to narrow the results.

| Task | Component | Category → Topic |
| --- | --- | --- |
| Review ownership and error handling in Rust | `rust-best-practices` (skill) | Software development → Languages & frameworks |
| Plan browser tests for a web app | `playwright-test-planner` (agent) | Testing & review → Test automation |
| Run tests after an edit | `run-tests-after-changes` (hook) | Testing & review → Test automation |

Use **Source** to filter by publisher or **Clear filters** to start over. [Category and topic guide](docs/catalog-categories.md)

In a narrow window, click a result or press **Enter** to read it. **Back to catalog** returns to your search. Open **Appearance** to switch between system, light, and dark themes. Zoom with **Ctrl** and **+**, **=**, or **−** (80–150%). **Ctrl + 0** restores 100%. On macOS, **Command** works too.

## Install your first component

1. Search for **Frontend Developer** and select the agent from **Agency Agents**. Read its instructions under **Documentation**. The **Source** tab links to the repository, pinned revision, and definition file.
2. Select **Choose project folder**. On the first visit, choose **Add project…** and pick your folder. Select **Codex** or **Claude Code** in the project’s row, then **Use project**.
3. Select **Review changes**. For this agent, Claude Code gets a Markdown file in `.claude/agents/`. Codex gets a converted TOML file in `.codex/agents/`. Select the file to compare **Current** with **Proposed** and read the conversion notes. Returning to the catalog while the app builds a review cancels that review.
4. Choose **Install changes** to write the reviewed files. If a file changed on disk since you opened the review, review it again before installing.

Press **F1** or open **Shortcuts** for keyboard controls. **Esc** closes the guide and returns to the same file and page.

### What gets installed

The app prefers the target’s native format, then a portable definition, then a conversion. A portable skill goes under `.agents/skills/` for Codex or `.claude/skills/` for Claude Code. Components can also update project settings or add scripts and license files. The review shows each path and flags executable files and manual setup.

**Review required** calls out settings or activation steps to check. **Unavailable for this target** explains a known incompatibility. For example, sandbox launchers need an external provider, and Claude Code mods use TypeScript hooks that Codex cannot load. Both explanations are available offline.

## Catalog sources and updates

The bundled index includes two collections and six individually selected components. To show a document or prepare an installable preview, the app downloads files from the pinned revision and checks their SHA-256 hashes. [Source registry](catalog/sources.json) · [Bundled index](catalog/index.json)

| Repository | What it contributes |
| --- | --- |
| [Agency Agents](https://github.com/msitarzewski/agency-agents) | Specialist agents for work such as frontend development and design |
| [Claude Code Templates](https://github.com/davila7/claude-code-templates) | Agents, skills, commands, hooks, MCP servers, settings, and other project components |
| [VoltAgent](https://github.com/VoltAgent/awesome-codex-subagents) | `prompt-regression-tester` for testing changes to prompts |
| [Codex Agents Library](https://github.com/proflead/codex-agents-library) | `figma_to_html` for turning designs into frontend code |
| [Microsoft Playwright](https://github.com/microsoft/playwright) | `playwright-test-planner` for planning browser tests |
| [Apollo GraphQL](https://github.com/apollographql/skills) | `rust-best-practices` for writing and reviewing Rust |
| [Trail of Bits](https://github.com/trailofbits/skills) | `property-based-testing` for writing and reviewing property-based tests |
| [Sentry](https://github.com/getsentry/skills) | `skill-scanner` for checking agent skills |

The refresh runs on the default branch every Monday at 05:23 UTC. It verifies the rebuilt index, tests component installs, and runs the Rust library tests. When the index changes, the workflow opens or updates a draft pull request containing only `catalog/index.json`. After it merges, update your checkout and rerun the desktop installer for the new catalog. [Refresh workflow](.github/workflows/refresh-catalog.yml)

## Screenshots

**Find a skill by category and topic**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/catalog-dark.png">
  <img src="docs/screenshots/catalog.png" alt="Catalog filtered to skills in Testing &amp; review and Test automation, with the selected end-to-end testing skill open">
</picture>

**Choose a project and target**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/choose-project-dark.png">
  <img src="docs/screenshots/choose-project.png" alt="Project chooser listing recent project folders with a Codex and a Claude Code option for each">
</picture>

**Review project changes before installing**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/review-dark.png">
  <img src="docs/screenshots/review.png" alt="Install review for Frontend Developer showing the proposed Codex TOML file and which metadata the conversion omits">
</picture>

## Project structure

| Path | Purpose |
| --- | --- |
| [`src/ui/`](src/ui/) | Iced catalog, document, and review screens |
| [`src/catalog.rs`](src/catalog.rs) | Search and verified upstream downloads |
| [`src/install.rs`](src/install.rs) and [`src/formats/`](src/formats/) | File previews, target conversions, and installation |
| [`catalog/`](catalog/) and [`scripts/`](scripts/) | Source registry, generated index, and refresh tooling |
| [`DESIGN.md`](DESIGN.md) | Desktop design reference |

## Contributing

Run the app with `cargo run --locked`. Before opening a pull request, run the local checks. Include what you changed and how you tested it.

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s scripts
```

For workflow edits, run `actionlint` from the repository root. CI builds and tests the desktop app on macOS, Linux, and Windows. Packaging contributors can find the proposed macOS distribution in the [Homebrew publishing plan](docs/homebrew-publishing.md).

To add a catalog source, register its ID, name, GitHub repository, branch, and adapter. The `project` adapter discovers standard project folders. To select a single component and its companion files, set `path` to an agent definition or a skill’s `SKILL.md`. Follow an existing entry for category, setup notes, and licenses. [Source registry](catalog/sources.json)

Regenerate the index with Python 3.11 or newer, verify it, and include it in your pull request.

```bash
python3 scripts/refresh_catalog.py --latest
python3 scripts/refresh_catalog.py --check
```

<details>
<summary>Network checks and weekly updates on forks</summary>

Run `./scripts/verify-upstream.sh` with Bash and Python 3.11+ to test the generator, reproduce the pinned index, and install components in temporary projects on both targets. For the install tests alone, run `cargo test --locked --no-default-features --test upstream_install -- --ignored`. To validate the installed Apollo skill, put CI’s version of `skills-ref` on your path and run `cargo test --locked --test skills_ref -- --ignored`. [Pinned CI tools](.github/workflows/ci.yml)

To receive weekly draft updates in a fork, enable the refresh workflow in the **Actions** tab. Under **Settings → Actions → General → Workflow permissions**, keep the read-only default and enable **Allow GitHub Actions to create and approve pull requests**. If CI awaits approval on a generated pull request, someone with write access can select **Approve workflows to run** on that pull request. [GitHub workflow approval](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow)

</details>

## License

agentography uses the MIT license. Third-party components and fonts keep their upstream licenses. [MIT license](LICENSE) · [Upstream licenses](catalog/UPSTREAM-LICENSES.md) · [Inter license](src/ui/fonts/Inter-OFL.txt) · [JetBrains Mono license](src/ui/fonts/JetBrainsMono-OFL.txt)
