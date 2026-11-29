# Codex 1 prompt chain

Run these prompts in order, one after the other, without waiting for Ethan between them: 01, then 02, and so on to 14, with 04a between 04 and 05. Then chain 2 in the blocks below. If Codex 1 runs out of limits, Codex 2 picks up the first unfinished prompt from this folder. Your first prompt still applies (project goal, Control API scope, engineering rules, agent memory, never push to main, never merge).

## Chain 2 and 3 blocks

| Block | Effort | Prompts | Status |
|---|---|---|---|
| A | high | 15a, 16, 17 | done |
| B | medium | 15b, 18, 19 | done |
| D | xhigh | 21 | next |
| E | high | 20, 22, 23 | not started |
| F | medium | 24, 25, 26 | not started |

Chain 3 (added 2026-11-29) runs D, then E, then F. Block C (20 alone) is folded into E as its first prompt, so the effort order is xhigh, then high, then medium with no switching back. 21 is a new crate cut from `main` and needs nothing from 20, so it can run first. In chain 3, go by the block table, not the file numbers: 21 runs before 20. 22 needs both 20's media fixes and 21's renderer, and 23 to 26 each build on the one before.

Run every prompt in a block back to back, then stop at the end of the block so Ethan can set the effort for the next one. Never pause mid-block for effort. 15a and 15b stay on `codex/c1-xyn-cli` (draft PR #20). 16 to 19 are new crates on their own stack cut from `main`, so they don't wait on the Control API PRs. Chain 3's crates are `xyn-render`, `xyn-midi-sched` and `xyn-test-signals`, plus the contracts for Codex 1's media crates. Codex 2 owns `xyn-model`, `xyn-protocol`, `xyn-control`, `xyn-script`, `xyn-cli` and `xyn-tui` from its own chain, except for the 15a and 15b fixes. Codex 3 owns `xyn-recall`, `xyn-trace` and `xyn-plugin-scan`, and Claude owns `spikes/maolan`. Don't edit those outside 15a and 15b.

## Effort blocks

Ethan sets Codex's reasoning effort once per block, never between prompts. Do not pause to ask for an effort change.

| Block | Effort | Prompts | Status |
| --- | --- | --- | --- |
| A | mixed | 01 to 10, with 04a | done |
| B | high | 11, 12, 13, 14 | next |

Block B runs at high as one block. Each prompt builds on the one before (lexer, parser, lowering, then the CLI that runs scripts), so the order can't change. 11 and 14 alone would be fine at medium, but one setting for the whole block beats switching three times. Run 11 to 14 back to back without stopping.

The effort is also the first line of each prompt file.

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
