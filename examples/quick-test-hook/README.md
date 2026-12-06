# Run a quick test after a Claude Code edit

A small test checks that two minutes equal 120 seconds. Install a hook into a project that already has a Claude Code setting, then deliberately break the calculation to see what the hook reports.

## Review the settings merge

1. Copy the whole [starter folder](starter/) to a new project folder, including its hidden `.claude/` directory. From the copy, run `npm run test:quick`. With Node.js and npm installed, it prints `2 minutes = 120 seconds`. The project has no package dependencies.
2. In Agent Part Picker, search for **run-tests-after-changes**. Select the **Hook** from **Claude Code Templates** (`claude-code-templates`). Choose the project copy and **Claude Code**, then select **Review changes**.
3. The native install modifies one file, `.claude/settings.json`. **Current** sets `env.EXAMPLE_MODE` to `local`. **Proposed** keeps that setting and adds a `PostToolUse` command with the matcher `Edit`. Read the command, then select **Install changes**.

## Trigger both results

Start Claude Code in the project copy. The hook needs npm on its path, a working directory containing this `package.json`, and a shell that accepts `[[ -f package.json ]]`. On macOS and Linux, Claude Code invokes `sh`. If your `sh` is dash, edit the *installed* command to use `[ -f package.json ]` after reviewing it. This changes the upstream command in your project copy. On Windows, use Git Bash for this hook. [Claude Code command hooks](https://code.claude.com/docs/en/hooks#command-hook-fields)

> Use the Edit tool to change the multiplier in minutes.cjs from 60 to 30. Leave the test as written.

The handler prints `⚠️ Tests may need attention`. Run `npm run test:quick` yourself to see the assertion fail with 60 instead of 120. Ask Claude to “Use Edit to restore the multiplier to 60.” The handler now prints `✅ Tests passed`.

To see either message directly, run this from the installed project in Bash after the corresponding edit. It runs the command you reviewed.

```bash
node -p 'require("./.claude/settings.json").hooks.PostToolUse[0].hooks[0].command' | bash
```

Only a matching Claude Code tool call triggers this hook. Saving in a text editor does not. The handler hides npm output and exits successfully after printing either message, so use `npm run test:quick` for the actual test exit code.
