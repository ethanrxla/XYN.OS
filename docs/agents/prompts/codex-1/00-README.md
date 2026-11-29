# Codex 1 prompt chain

Run these prompts in order, one after the other, without waiting for Ethan between them: 01, then 02, and so on to 14, with 04a between 04 and 05. Then chain 2 in the blocks below. If Codex 1 runs out of limits, Codex 2 picks up the first unfinished prompt from this folder. Your first prompt still applies (project goal, Control API scope, engineering rules, agent memory, never push to main, never merge).

## Chain 2 blocks (added 2026-11-28, after Codex 1's reset)

| Block | Effort | Prompts | Status |
|---|---|---|---|
| A | high | 15a, 16, 17 | next |
| B | medium | 15b, 18, 19 | done |
| C | high | 20 | next |

Run every prompt in a block back to back, then stop at the end of the block so Ethan can set the effort for the next one. Never pause mid-block for effort. 15a and 15b stay on `codex/c1-xyn-cli` (draft PR #20). 16 to 19 are new crates on their own stack cut from `main`, so they don't wait on the Control API PRs. Codex 2 owns `xyn-model`, `xyn-protocol`, `xyn-control`, `xyn-script`, `xyn-cli` and `xyn-tui` from its own chain, except for the 15a and 15b fixes; Codex 3 owns `xyn-recall`, `xyn-trace` and `xyn-plugin-scan`; Claude owns `spikes/maolan`. Don't edit those outside 15a and 15b.

## How to run the chain

1. At the start of each session, fetch, read `docs/agents/codex-1.md` (the notes file) and agent memory, and find the first prompt not marked done there.
2. Each prompt names its branch. Branches are stacked: cut each new branch from the previous prompt's branch (01 uses the existing `codex/c1-review-fixes`), so later work builds on earlier work before it merges. If main has moved, merge main into your branch; never rebase or force-push a branch you already pushed.
3. Finish the prompt, run the checks below, commit, push, and add a done entry to the notes file (prompt number, branch, head commit, checks with test count, anything pending). Then start the next prompt immediately.
4. Stop and wait for Ethan only for: a blocker in the list below that the prompt can't work around, a dependency with an unclear licence, anything outside `crates/`, `tests/fixtures/`, `contracts/` and the notes file, any paid service, or anything on his PC. Write the question in the notes file and move on to the next prompt if it doesn't depend on the answer.

## Checks for every prompt

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`. Give real output and counts. Every new route or behaviour gets tests against the mock engine. Update `contracts/control-api.md` whenever a route or the engine trait changes. State the Big-O of new operations in doc comments. No allocation, locks or syscalls on the audio side.

## Blockers and workarounds

- No engine selected (Maolan spike PR #4 and ADR 004 are pending). Do not integrate an engine or depend on the spike branch. Everything goes through the `EngineControl` trait and the mock engine.
- No RXLA test build. Never obtain, download or imitate RXLA binaries. Use the open CC0-1.0 test manifest from prompt 10 under `tests/fixtures/`.
- No Nix in Codex Cloud. Report `scripts/check`, lint and VM tests as "pending: Claude runs scripts/check". Never claim they passed.
- Codex Cloud cannot open pull requests (api.github.com is blocked). Push and move on; Claude opens the draft PR for each branch, stacked on the previous one. Do not retry api.github.com or look for another route.
