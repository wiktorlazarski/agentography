# Agent Part Picker examples

Pick a project to try in Codex or Claude Code. Each walkthrough includes a small starter project, the files to look for in the install preview, and a way to check the result.

| What you want to do | Search for | Target |
| --- | --- | --- |
| [Remove an unnecessary allocation in Rust](rust-borrowing/README.md) | `rust-best-practices` · Skill | Codex |
| [Catch a regression in a changed prompt](prompt-regression/README.md) | `prompt-regression-tester` · Agent | Codex |
| [Find a keyboard barrier in a web page](keyboard-access/README.md) | `Accessibility Auditor` · Agent | Claude Code |
| [Explain how a pagination cursor handles a tie](explain-pagination/README.md) | `explain-code` · Command | Codex |
| [Run a quick test after Claude edits a file](quick-test-hook/README.md) | `run-tests-after-changes` · Hook | Claude Code |

## Try a walkthrough

1. Copy the walkthrough’s entire `starter/` folder to a separate project folder, including hidden files. Each walkthrough gives paths relative to that copy.
2. Open Agent Part Picker and search for the component. **Documentation** shows its upstream instructions. **Source** identifies the repository, pinned revision, and definition file. The app needs network access to fetch the pinned files.
3. Select **Choose project folder** (or **Change folder**). Use **Add project…** if the copy is new, select the target in its row, then choose **Use project**.
4. Open **Review changes**. Compare **Current** with **Proposed** and check the paths and notes in the walkthrough. Select **Install changes**, then open the copied project in the indicated coding assistant to try the prompt or action.

For app setup and screenshots, see the [desktop app guide](../README.md#install-the-desktop-app).
