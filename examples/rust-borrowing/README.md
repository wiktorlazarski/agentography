# Count stops without cloning the route

A route visits Harbor twice. The caller copies every stop name just to count those visits, then prints the route length. Use Apollo’s Rust skill to remove the copies while preserving the printed result.

## Set up the project

Copy the [starter project](starter/) to a new folder. It needs Rust 1.70 or later and Cargo. From the copy, run `cargo run --offline --quiet`. You should see `Harbor: 2 of 4 stops`. The two near matches, `Harbor East` and `harbor`, should stay out of the count.

## Install the skill

1. In agentography, search for `rust-best-practices`. Choose the **Skill** from **Apollo GraphQL Skills** (`apollo`). Its source is `skills/rust-best-practices/SKILL.md`, a portable skill.
2. Select **Choose destination** → **Project**. Use **Add project…** to pick the copied starter folder, choose **Codex** in its row, then select **Use project** and **Review changes**.
3. Expect **Review required** and 11 additions under `.agents/skills/rust-best-practices/`. The review includes `SKILL.md`, `LICENSE`, and `references/chapter_01.md` through `references/chapter_09.md`. Chapter 1 covers borrowing. The notes flag the Rust and Cargo requirements, the upstream `allowed-tools` setting that Codex omits, and Claude-specific substitution syntax to review.
4. Select **Install changes**. Start a Codex chat in the copied project and paste this request.

```text
Use $rust-best-practices to refactor count_visits and its caller in src/main.rs. Borrow the route and stop name so counting makes no copies. Preserve exact, case-sensitive matching and the printed summary. Run the program to check it.
```

## Check the result

Run `cargo run --offline --quiet` again. It should still print `Harbor: 2 of 4 stops`. Inspect `src/main.rs` as well. A signature such as `fn count_visits(stops: &[String], target: &str) -> usize` lets the caller pass `&stops` and `&target` and keep using both after the count. The call and the function body should contain no copies of either input.
