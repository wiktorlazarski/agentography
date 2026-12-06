<p align="center">
  <a href="assets/new-logo.svg#gh-light-mode-only"><img src="assets/new-logo.svg" width="104" alt="agentography logo with a green globe above an open book"></a>
  <a href="assets/new-logo-dark.svg#gh-dark-mode-only"><img src="assets/new-logo-dark.svg" width="104" alt="agentography logo with a green globe above an open book"></a>
</p>

<h1 align="center">agentography</h1>

<p align="center">
  <a href="https://github.com/wiktorlazarski/agentography/actions/workflows/ci.yml?query=branch%3Amain"><img src="https://github.com/wiktorlazarski/agentography/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status on main"></a>
  <a href="https://github.com/wiktorlazarski/agentography/actions/workflows/refresh-catalog.yml?query=branch%3Amain"><img src="https://github.com/wiktorlazarski/agentography/actions/workflows/refresh-catalog.yml/badge.svg?branch=main" alt="Upstream catalog refresh status on main"></a>
</p>

Use agentography to browse a bibliography of agents, skills, hooks, and other components for Codex and Claude Code. The desktop app lets you read the upstream instructions, choose a project, and see exactly which files an install would add or change.

## Table of contents

- [Install the desktop app](#install-the-desktop-app)
- [Five hands-on examples](examples/README.md)
- [Find a component by task](#find-a-component-by-task)
- [Install your first component](#install-your-first-component)
- [Catalog sources and updates](#catalog-sources-and-updates)
- [Screenshots](#screenshots)
- [Project structure](#project-structure)
- [Contributing](#contributing)
- [License](#license)

## Install the desktop app

The installer builds the app from source. You need Git with access to this repository, Rust installed through rustup, and a native build toolchain. The checkout selects the pinned Rust version automatically. [Install Rust](https://rustup.rs/)

| Platform | Build prerequisites |
| --- | --- |
| macOS | Xcode Command Line Tools (`xcode-select --install`) |
| Linux | A C/C++ toolchain and development libraries. On Ubuntu, install the packages below. The folder picker needs an XDG Desktop Portal backend for your desktop session. |
| Windows | Windows PowerShell 5.1, the MSVC Rust toolchain, and Visual Studio Build Tools with **Desktop development with C++** |

```bash
sudo apt-get install build-essential libfontconfig1-dev libwayland-dev libx11-dev libxkbcommon-dev pkg-config
```

Open a terminal in the folder where you want to keep the source. The command for your platform clones the repository, enters the new `agentography` folder, and runs the installer.

If you already cloned this repository as `agent-part-picker` or `engineering-agents-marketplace`, you can keep that folder. To update its GitHub remote, run this from the checkout:

```sh
git remote set-url origin https://github.com/wiktorlazarski/agentography.git
```

### macOS and Linux

```bash
git clone https://github.com/wiktorlazarski/agentography.git && cd agentography && ./install.sh
```

Already cloned the repository? Run `./install.sh` from its root folder.

On macOS, open **agentography** in Finder under **Applications** or, if that folder is unwritable, under `~/Applications`. On Linux, search for the app by name in your desktop launcher.

The proposed macOS Homebrew distribution is documented in the [Homebrew publishing plan](docs/homebrew-publishing.md).

### Windows

Run in PowerShell.

```powershell
git clone https://github.com/wiktorlazarski/agentography.git; if ($?) { Set-Location agentography -ErrorAction Stop; powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1 }
```

Already cloned the repository? Run `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1` from its root folder.

Open **agentography** from the Start menu.

## Find a component by task

You can browse without entering a search term. Choose a **Category**, then a **Topic** to narrow it down. The component type describes what you install. For example, choose **Skill** for reusable instructions or **Hook** for an action triggered by an event.

| What you want to do | Component type | Category → Topic | Example |
| --- | --- | --- | --- |
| Review the ownership and error-handling choices in Rust code | Skill | Software development → Languages & frameworks | `rust-best-practices` |
| Plan browser tests for a web app | Agent | Testing & review → Test automation | `playwright-test-planner` |
| Run tests after files change | Hook | Testing & review → Test automation | `run-tests-after-changes` |

Use **Source** to limit results to one publisher. **Clear filters** returns to the full catalog. [Category and topic guide](docs/catalog-categories.md)

The **Appearance** control follows your system by default. Choose **Light** or **Dark** to keep that appearance when you reopen the app.

Drag a window edge to resize the app. In a narrow window, click a result or press **Enter** to open the selected component. **Back to catalog** returns to the same search.

Press **Ctrl + Plus** (or **Ctrl + =**) to enlarge text and controls, **Ctrl + Minus** to shrink them, and **Ctrl + 0** to reset. Zoom ranges from 80% to 150% and starts at 100% each time you open the app. On macOS, **Command** works too.

## Install your first component

1. Type **Frontend Developer** in **Search components** and choose the result from **Agency Agents**.
2. Read **Documentation** for the agent’s instructions. Open **Source** to see its GitHub repository, pinned revision, and definition file. You can inspect a component before choosing a project.
3. Select **Choose project folder**. If your project is missing from the list, select **Add project…** and pick its folder. In that project’s row, choose **Codex** or **Claude Code**, then select **Use project** to return to the component.
4. Select **Review changes**. This agent comes as Claude Code Markdown. For Claude Code, the review shows a file under `.claude/agents/`. For Codex, it shows the converted TOML under `.codex/agents/`. Select a path to compare **Current** and **Proposed**, and read the notes for any manual setup.
5. Select **Install changes** to apply the reviewed files. The app reports how many files it changed. If a reviewed file changed on disk, open a fresh review before installing.

Open **Shortcuts** or press **F1** for keyboard controls. Press **Esc** to close the guide and return to the same file and page in your review.

### What gets installed

The app looks for a native definition for your target first, then a portable version, then a conversion. For example, a skill bundle goes under `.agents/skills/` for Codex or `.claude/skills/` for Claude Code. Other components can merge project settings or add companion scripts and license files. The review lists each destination and flags executable files and setup steps.

An entry marked **Review required** has settings or activation steps that need your attention. **Unavailable for this target** explains why the app cannot install that entry. Sandbox launchers need an external provider, and Claude Code mods rely on TypeScript hooks that Codex cannot load. You can review these two limits offline.

## Catalog sources and updates

The bundled catalog covers eight GitHub repositories. The first two supply collections. Each of the remaining six supplies one selected component from the path registered in the catalog. [Source registry](catalog/sources.json)

| Upstream repository | What you can find in the catalog |
| --- | --- |
| [msitarzewski/agency-agents](https://github.com/msitarzewski/agency-agents) | Specialist agents for roles such as frontend development, design, and incident response. |
| [davila7/claude-code-templates](https://github.com/davila7/claude-code-templates) | Agents, skills, commands, hooks, MCP servers, settings, mods, plugins, loops, sandbox launchers, and project templates. |
| [VoltAgent/awesome-codex-subagents](https://github.com/VoltAgent/awesome-codex-subagents) | `prompt-regression-tester`, a Codex agent for regression testing changes to prompts, models, and tools. |
| [proflead/codex-agents-library](https://github.com/proflead/codex-agents-library) | `figma_to_html`, a Codex agent that turns Figma designs or screenshots into frontend code. |
| [microsoft/playwright](https://github.com/microsoft/playwright) | `playwright-test-planner`, a Claude Code agent for planning web application tests using Playwright Test and its MCP server. |
| [apollographql/skills](https://github.com/apollographql/skills) | `rust-best-practices`, a portable skill for writing and reviewing idiomatic Rust. |
| [trailofbits/skills](https://github.com/trailofbits/skills) | `property-based-testing`, a portable skill for writing and reviewing property-based tests. |
| [getsentry/skills](https://github.com/getsentry/skills) | `skill-scanner`, a portable skill with a script for checking agent skills for security issues. |

Search and filters work offline. To display a source document or build an installable preview, the app downloads the files it needs from the pinned revision and verifies their SHA-256 hashes. The weekly refresh workflow checks the registered sources, verifies a rebuilt index and runs the Rust library tests. It opens a draft pull request when the index changes. After an update merges, update your checkout and rerun the desktop installer to get the new catalog. [Bundled index](catalog/index.json) · [Refresh workflow](.github/workflows/refresh-catalog.yml)

## Screenshots

**Find a skill by category and topic**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/catalog-dark.png">
  <img src="docs/screenshots/catalog.png" alt="The catalog filtered to skills in Testing and review and Test automation, with the selected end-to-end testing skill open">
</picture>

**Choose a project and target**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/choose-project-dark.png">
  <img src="docs/screenshots/choose-project.png" alt="Project chooser with one row per project and separate columns for Codex and Claude Code">
</picture>

**Review project changes before installing**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/review-dark.png">
  <img src="docs/screenshots/review.png" alt="agentography showing a converted Codex agent and its proposed file">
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

Run the app from source with `cargo run --locked`.

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s scripts
```

The desktop tests use `iced_test` to type into the catalog, select a result, and check the folder action at the minimum window size. Run `actionlint` from the repository root to check the GitHub Actions workflows.

For the network checks, run `./scripts/verify-upstream.sh` with Bash and Python 3.11 or newer. It reproduces the pinned index and installs components in temporary projects, including the six curated additions on both targets. Run just the installs with `cargo test --locked --no-default-features --test upstream_install -- --ignored`. Linux CI also validates the installed Apollo skill on both targets with the Agent Skills reference CLI. With the CI version of `skills-ref` on your path, run `cargo test --locked --test skills_ref -- --ignored`. [Pinned CI tools](.github/workflows/ci.yml)

To add a GitHub catalog, register its ID, display name, repository, branch, and adapter. The `project` adapter discovers standard project folders. Set its `path` to one agent definition or a skill's `SKILL.md` to import just that component and its companion files. See the existing entries for category, setup notes, and license paths. With Python 3.11 or newer, run the generator and include the updated index in your pull request. [Source registry](catalog/sources.json)

```bash
python3 scripts/refresh_catalog.py --latest
python3 scripts/refresh_catalog.py --check
```

For the weekly refresh workflow to open draft updates in your fork, enable pull request creation under **Settings → Actions → General**. [Refresh workflow](.github/workflows/refresh-catalog.yml)

## License

The app is MIT licensed. Third-party components and fonts keep their upstream licenses. [MIT license](LICENSE) · [Upstream licenses](catalog/UPSTREAM-LICENSES.md) · [Inter license](src/ui/fonts/Inter-OFL.txt) · [JetBrains Mono license](src/ui/fonts/JetBrainsMono-OFL.txt)
