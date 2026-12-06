# Find a keyboard barrier in a packing list

The packing list has three actions. Try marking a bag as packed using only your keyboard, then use an agent to locate the cause in the HTML.

## Install the agent

1. Copy the [starter folder](starter/) to a new project folder. Open its `index.html` in your browser.
2. In Agent Part Picker, search for **Accessibility Auditor**. Select the **Agent** from **Agency Agents** (`agency`). Choose the project copy and **Claude Code**.
3. Select **Review changes**. The native install adds one file, `.claude/agents/testing-accessibility-auditor.md`. **Proposed** starts with `name: Accessibility Auditor` and contains the agent’s keyboard-testing instructions. Select **Install changes**.

## Try the packing list

1. Tab to **Show contents**, then press Enter. The contents should appear.
2. Press Tab again. Focus jumps past **Mark as packed** to **Reset list**. Shift+Tab returns to **Show contents**. Click **Mark as packed** with a pointer and watch the status change from **Unpacked** to **Packed**.
3. Start Claude Code in the project copy and paste this prompt. [Claude Code subagents](https://code.claude.com/docs/en/sub-agents)

   > Use the Accessibility Auditor agent to inspect index.html. Why can I show the contents from the keyboard but only mark the bag as packed with a pointer? Identify the responsible element, suggest the smallest HTML fix, and give me a keyboard retest. Leave the file as it is.

Look for the `span` with `id="pack"`. Its click handler works with a pointer, but Tab skips the element. To try the suggested fix, change its opening and closing tags to `<button type="button" id="pack">` and `</button>`. Reload, Tab from **Show contents** to **Mark as packed**, and press Space. The status should change to **Packed**.
