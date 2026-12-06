# Catch a ticket-routing regression

A concert venue wants its support bot to recognize “money back” as a refund request. A broader keyword rule also catches a customer who explicitly declines a refund. Use a Codex agent to decide whether to adopt the new prompt.

## Set up the project

Copy the [starter folder](starter/) to a new location and use the copy as your project. Its [evaluation sheet](starter/routing-eval.md) contains both prompts and five messages with hand-labeled answers. Score the two columns of hand-written sample outputs offline by comparing each output with the expected label in its row.

## Install the agent

1. In agentography, search for `prompt-regression-tester`. Select the **Agent** from **VoltAgent Codex Subagents** (`voltagent`). Its source is `categories/13-llmops-evals-observability/prompt-regression-tester.toml`, a native Codex definition.
2. Select **Choose destination** → **Project**. Use **Add project…** to pick the copy that contains `routing-eval.md`, choose **Codex** in its row, then select **Use project** and **Review changes**.
3. Expect **Native format** and two additions. Inspect `.codex/agents/prompt-regression-tester.toml` and `.codex/licenses/prompt-regression-tester/LICENSE`. The role specifies `gpt-6.1-sol`, medium reasoning effort and a read-only sandbox. Check whether your Codex setup supports that model.
4. Select **Install changes**. If your setup requires a different model, edit the `model` field in the installed TOML. Open a fresh Codex chat in the copied project and paste this request.

```text
Delegate a read-only review of routing-eval.md to the prompt-regression-tester agent. Score the supplied outputs against the expected labels. Report each prompt’s total, which messages improved or regressed, and whether to ship the candidate. Reply in chat using only the supplied cases.
```

## Check the report

Both prompts score **4/5**. The baseline misses **R02** (“money back”). The candidate fixes R02 but regresses **R03** from `delivery` to `refund` when the customer says “I don’t want a refund.” Hold the candidate until it routes R03 to `delivery` while keeping the improvement on R02.
