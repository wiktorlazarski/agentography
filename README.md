<p align="center">
  <img src="assets/app-icon.svg" width="104" alt="agentography logo, an ivory book with a detective silhouette on a pine-green tile">
</p>

<h1 align="center">agentography</h1>

<p align="center">
  <a href="https://github.com/wiktorlazarski/agentography/actions/workflows/ci.yml?query=branch%3Amain"><img src="https://github.com/wiktorlazarski/agentography/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status on main"></a>
  <a href="https://github.com/wiktorlazarski/agentography/actions/workflows/refresh-catalog.yml?query=branch%3Amain"><img src="https://github.com/wiktorlazarski/agentography/actions/workflows/refresh-catalog.yml/badge.svg?branch=main" alt="Upstream catalog refresh status on main"></a>
</p>

agentography is a desktop app for browsing a bibliography of agents, skills, hooks, and other components for Codex and Claude Code. Browse by task, read the original instructions, and preview the changes before installing in a project or, for selected components, your personal configuration.

<a name="table-of-contents"></a>

## 🧭 Table of contents

- [📸 Inside the catalog and install review](#inside-the-catalog-and-install-review)
- [💻 Install the desktop app](#install-the-desktop-app)
  - [⌨️ macOS and Linux](#macos-and-linux)
  - [🪟 Windows](#windows)
  - [🔄 Automatic app updates](#automatic-app-updates)
- [🔎 Find a component by task](#find-a-component-by-task)
- [🧩 Install your first component](#install-your-first-component)
  - [📦 What gets installed](#what-gets-installed)
- [🧪 Five hands-on examples](examples/README.md)
- [🔄 Catalog sources and updates](#catalog-sources-and-updates)
- [📂 Project structure](#project-structure)
- [🤝 Contributing](#contributing)
- [⚖️ License](#license)

<a name="screenshots"></a>
<a name="inside-the-catalog-and-install-review"></a>

## 📸 Inside the catalog and install review

**Filter by category and topic, then scroll through the matching skills**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/catalog-dark.png">
  <img src="docs/screenshots/catalog.png" alt="The catalog shows 20 skills in a scrollable list under Test automation, with the e2e skill selected and its documentation open">
</picture>

**Choose a project and manage recent folders**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/project-list-dark.png">
  <img src="docs/screenshots/project-list-light.png" width="980" alt="Choose destination lists three recent folders, each with a Remove button. The rust-borrowing folder is selected for Codex.">
</picture>

**Review project changes before installing**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/review-dark.png">
  <img src="docs/screenshots/review.png" alt="The install review shows the proposed SKILL.md for git-status in the rust-borrowing project, with a compatibility note for Codex">
</picture>

<a name="install-the-desktop-app"></a>

## 💻 Install the desktop app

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

<a name="macos-and-linux"></a>

### ⌨️ macOS and Linux

```bash
git clone https://github.com/wiktorlazarski/agentography.git && cd agentography && ./install.sh
```

From an existing checkout, run `./install.sh`. On macOS, open **agentography** in Applications (or `~/Applications` if the system folder was unwritable). On Linux, search for **agentography** in your desktop launcher.

<a name="windows"></a>

### 🪟 Windows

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

<a name="automatic-app-updates"></a>

### 🔄 Automatic app updates

If you installed an earlier version, run the installer once more from a clean checkout of the official repository’s current `main` branch. In an existing clean checkout, run `git switch main` and `git pull --ff-only` first. If you have local changes, use the clone and install commands above in a new directory.

On launch, the installed app checks the official `main` branch for a newer commit. When one is available, agentography downloads it to a temporary folder, then builds the full app with its bundled catalog in the background. Keep Git, Rust, and the build tools for your platform installed. You can keep browsing while the build runs.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/update-building-dark.png">
  <img src="docs/screenshots/update-building-light.png" width="1180" alt="A banner above the open catalog reads “Building an app update. You can keep working.”">
</picture>

On Windows, close agentography when the banner says the update is ready so it can finish installing. On all platforms, the new version opens the next time you launch the app.

<a name="find-a-component-by-task"></a>

## 🔎 Find a component by task

Browse offline by **Category** and **Topic**, or type a name into **Search components**. Choose a component type to narrow the results.

| Task | Component | Category → Topic |
| --- | --- | --- |
| Review ownership and error handling in Rust | `rust-best-practices` (skill) | Software development → Languages & frameworks |
| Plan browser tests for a web app | `playwright-test-planner` (agent) | Testing & review → Test automation |
| Run tests after an edit | `run-tests-after-changes` (hook) | Testing & review → Test automation |

Use **Source** to filter by publisher or **Clear filters** to start over. [Category and topic guide](docs/catalog-categories.md)

In a narrow window, click a result or press **Enter** to read it. **Back to catalog** returns to your search. Open **Appearance** to switch between system, light, and dark themes. The app bundles Inter for interface text and JetBrains Mono for code and file paths. Zoom with **Ctrl** and **+**, **=**, or **−** (80–150%). **Ctrl + 0** restores 100%. On macOS, **Command** works too.

<a name="install-your-first-component"></a>

## 🧩 Install your first component

1. Search for **Frontend Developer** and select the agent from **Agency Agents**. Read its instructions under **Documentation**. The **Source** tab links to the repository, pinned revision, and definition file.
2. Select **Choose destination** (or **Change** if a destination is already selected).

   - **Project** is the default. Choose **Add project…** to pick a folder, or select a recent one. Pick **Codex** or **Claude Code** in its row, then **Use project**. **Remove** takes the folder off the recent list immediately, even if you cancel the chooser. Its files stay on disk.
   - Choose **Global** to install for your account across projects. Select **Codex** or **Claude Code**, check the configuration folder shown, then select **Use global**.

3. Select **Review changes**. Check the scope, target, and absolute path. Choose a file to compare **Current** with **Proposed**. For Frontend Developer, Claude Code gets a Markdown agent and Codex gets a converted TOML file. The review explains what the conversion omits.
4. Choose **Install changes** to apply the files you reviewed. If a file changed on disk, open a fresh review first. Returning to the catalog while the review is being prepared cancels it.

Press **F1** or open **Shortcuts** for keyboard controls. **Esc** closes the guide and returns to the same file and page.

<a name="what-gets-installed"></a>

### 📦 What gets installed

The app prefers the target’s native format, then a portable definition, then a conversion. In a project, a portable skill goes under `.agents/skills/` for Codex or `.claude/skills/` for Claude Code. Project components can also update settings or add scripts and license files. The review flags executables and manual setup.

Global installation covers 184 reviewed agent, skill, and command variants from six publishers in this catalog. For example, Apollo’s `rust-best-practices` skill can go in your personal skills folder. If a type or version lacks global support, its install review explains why before downloading component files. Choose **Project** to check support for a particular project and target.

| Personal component | Codex | Claude Code |
| --- | --- | --- |
| Agent | `~/.codex/agents/` | `~/.claude/agents/` |
| Skill | `~/.agents/skills/` | `~/.claude/skills/` |
| Command | Converted to a skill in `~/.agents/skills/` when supported | `~/.claude/commands/` |

Here `~` is your home directory. If you set `CODEX_HOME`, Codex agents go in its `agents/` folder. Claude Code uses `CLAUDE_CONFIG_DIR` in place of `~/.claude` when set.

**Review required** calls out settings or activation steps to check. **Unavailable for this target** explains a known incompatibility. For example, sandbox launchers need an external provider, and Claude Code mods use TypeScript hooks that Codex cannot load. Both explanations are available offline.

<a name="catalog-sources-and-updates"></a>

## 🔄 Catalog sources and updates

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

The refresh runs on the default branch every Monday at 05:23 UTC. It verifies the rebuilt index, tests component installs, and runs the Rust library tests. When the index changes, the workflow opens or updates a draft pull request containing only `catalog/index.json`. After it merges, the next app update includes the new catalog. [Automatic app updates](#automatic-app-updates) · [Refresh workflow](.github/workflows/refresh-catalog.yml)

<a name="project-structure"></a>

## 📂 Project structure

| Path | Purpose |
| --- | --- |
| [`src/ui/`](src/ui/) | Iced catalog, document, and review screens |
| [`src/catalog.rs`](src/catalog.rs) | Search and verified upstream downloads |
| [`src/install.rs`](src/install.rs) and [`src/formats/`](src/formats/) | File previews, target conversions, and installation |
| [`catalog/`](catalog/) and [`scripts/`](scripts/) | Source registry, generated index, and refresh tooling |
| [`DESIGN.md`](DESIGN.md) | Desktop design reference |

<a name="contributing"></a>

## 🤝 Contributing

Run the app with `cargo run --locked`. Before opening a pull request, run the local checks. Include what you changed and how you tested it.

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s scripts
```

For workflow edits, run `actionlint` from the repository root. CI builds and tests the desktop app on macOS, Linux, and Windows.

To add a catalog source, register its ID, name, GitHub repository, branch, and adapter. The `project` adapter discovers standard project folders. To select a single component and its companion files, set `path` to an agent definition or a skill’s `SKILL.md`. Follow an existing entry for category, setup notes, and licenses. [Source registry](catalog/sources.json)

Regenerate the index with Python 3.11 or newer, verify it, and include it in your pull request.

```bash
python3 scripts/refresh_catalog.py --latest
python3 scripts/refresh_catalog.py --check
```

To check whether a catalog refresh changed a variant reviewed for global installation, run the read-only report.

```bash
cargo test --locked --no-default-features --lib report_global_reviews -- --ignored --nocapture
```

The report lists removed entries and prints candidate fingerprints for changed ones. Inspect the changed variant’s pinned files before updating its line in the [reviewed variants list](src/install/global_entries.txt), then rerun the report. An unrelated upstream commit leaves the review valid when the files and install metadata match.

After reviewing a new bundle’s pinned files and global scope, add a temporary `pending <entry ID>` line to see candidates in the report, then replace the ineligible placeholder with the exact reviewed variant’s fingerprint and rerun the report.

<details>
<summary>Network checks and weekly updates on forks</summary>

Run `./scripts/verify-upstream.sh` with Bash and Python 3.11+ to test the generator, reproduce the pinned index, and install components in temporary projects on both targets. For the install tests alone, run `cargo test --locked --no-default-features --test upstream_install -- --ignored`. To validate the installed Apollo skill, put CI’s version of `skills-ref` on your path and run `cargo test --locked --test skills_ref -- --ignored`. [Pinned CI tools](.github/workflows/ci.yml)

To receive weekly draft updates in a fork, enable the refresh workflow in the **Actions** tab. Under **Settings → Actions → General → Workflow permissions**, keep the read-only default and enable **Allow GitHub Actions to create and approve pull requests**. If CI awaits approval on a generated pull request, someone with write access can select **Approve workflows to run** on that pull request. [GitHub workflow approval](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow)

</details>

<a name="license"></a>

## ⚖️ License

agentography uses the MIT license. Third-party components and fonts keep their upstream licenses. [MIT license](LICENSE) · [Upstream licenses](catalog/UPSTREAM-LICENSES.md) · [Inter license](src/ui/fonts/Inter-OFL.txt) · [JetBrains Mono license](src/ui/fonts/JetBrainsMono-OFL.txt)
