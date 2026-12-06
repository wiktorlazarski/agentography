# Explain a pagination cursor

A teammate asks why a timeline stores both a time and an event ID in its cursor. Three events arrived at 09:00, and only two fit on a page. Use a Claude Code command from the catalog as a Codex skill to trace what happens at the page boundary.

Copy the [starter folder](starter/) to a new project folder. It contains one Python 3 file, `timeline.py`. Each event has a unique ID.

## Install the command for Codex

1. In **Search components**, find **explain-code**. Select the **Command** from **Claude Code Templates** (`claude-code-templates`). Its source is `cli-tool/components/commands/utilities/explain-code.md`.
2. Choose the copied folder, select **Codex**, then **Use project** and **Review changes**.
3. Expect **Review required** and one file to add, `.agents/skills/explain-code/SKILL.md`. In **Proposed**, find the skill name `explain-code` and the literal `$ARGUMENTS` in the instructions. The conversion retains that Claude Code placeholder. Select **Install changes**.

## Trace the second page

Open the copied folder in a fresh Codex session and supply the filename explicitly.

```text
Use $explain-code with timeline.py as the value of $ARGUMENTS. Walk me through
the two calls to page() for the supplied events. Show the cursor after each
call and explain which event a time-only cursor would skip. Leave the file as is.
```

Run `python3 timeline.py` from the copied folder to check the trace. On Windows, use `py -3 timeline.py`.

```text
['a', 'b'] next: ('09:00', 'b')
['c', 'd'] next: None
```

Python orders the pairs by time, then by ID. Event `c` compares greater than the first page’s cursor even though it has the same time. A filter that required a time later than 09:00 would skip it. The final cursor is `None` because both remaining events fit on the second page.
