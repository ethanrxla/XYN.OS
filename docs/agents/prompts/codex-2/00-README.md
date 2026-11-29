# Codex 2 prompt chain (15 to 21)

You are Codex 2 on XynOS, a music-only operating system where the DAW is the OS (NixOS base, Rust-first, spec rev 0.3). This chain continues the Control API work after Codex 1's chain (01 to 14, all done; see `docs/agents/codex-1.md` and `docs/agents/prompts/codex-1/`). Read `AGENTS.md`, `contracts/control-api.md`, `docs/03-daw.md`, `docs/05-audio.md`, `docs/07-runtime.md`, `docs/10-verification.md` and `docs/13-rust-tui.md` before the first prompt.

Your area is the Control API crates: `xyn-model`, `xyn-protocol`, `xyn-control`, `xyn-script`, `xyn-cli`, plus a new `xyn-tui` in prompt 21. Codex 3 owns `xyn-recall`, `xyn-trace` and `xyn-plugin-scan`, and Claude owns `spikes/maolan`. Don't edit those.

## Effort blocks

Ethan sets your reasoning effort once per block. Run every prompt in a block back to back, then stop at the end of the block so he can change effort. Never pause mid-block to ask for an effort change.

| Block | Effort | Prompts | Status |
| --- | --- | --- | --- |
| A | xhigh | 15, 16 | done |
| B | high | 16a, 16b, 17, 18, 19 | done |
| B2 | high | 16c, 16d | done |
| B3 | high | 16e, 16f | done |
| B4 | high | 16g | next |
| C | medium | 20, 21 | not started |

16a fixes Devin's review findings on 15 and runs first in block B, then 16b fixes the writer-lock race that fails `scripts/check` on 16, both on 16's branch, after merging `origin/codex/c2-mixer-buses` in. 16c fixes Devin's findings on 16a and 16b; 16d fixes Devin's findings on 17 to 19. Both run after 19, at the same effort, then merge forward into 17 to 19. 16e merges Codex 1's 15b fixes into the stack and fixes Devin's last two findings on #21; it runs after 16d and before block C. 16f makes every project that opens editable (Devin's red finding on #10) and runs straight after 16e. 16g makes every project that can be edited saveable (Devin's findings on #21 and #22) and runs after 16f, before block C. No prompt is out of its block. 20 needs 15, 17 and 18, and 21 needs 14; each runs after what it needs. The effort is also the first line of each prompt file.

## How to run the chain

1. At the start of each session, fetch, read `docs/agents/codex-2.md` (your notes file) and find the first prompt not marked done there.
2. Each prompt names its branch. Branches are stacked: cut each new branch from the previous prompt's branch. 15 uses the existing `codex/c2-mixer-buses`, which starts from `codex/c1-xyn-cli`. If main moves, merge main into your branch; never rebase or force-push a pushed branch.
3. Finish the prompt, run the checks below, commit, push, and add a done entry to the notes file: prompt number, branch, head commit, checks with test count, new dependencies and licences, anything pending, how to roll back. Then start the next prompt in the block straight away.
4. Stop and wait for Ethan only at the end of a block, or for: a blocker below the prompt can't work around, a dependency with an unclear licence, any file outside your area (the crates above, `tests/fixtures/` files you add, `contracts/control-api.md` and your notes file), any paid service, or anything on his machines. Write the question in the notes file and carry on with the next prompt if it doesn't depend on the answer.

## Checks for every prompt

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`. Give real output and counts. Every new route or behaviour gets tests against the mock engine and goes into `contracts/control-api.md`. Every model change bumps the project schema version with a migration test from the previous version. State the Big-O of new operations in doc comments. No allocation, locks or syscalls on the audio side. New dependencies: permissive licence compatible with AGPL-3.0-or-later, checked at the locked version.

## Blockers and workarounds

- No engine selected (Maolan spike PR #4 and ADR 004 pending). Everything goes through the `EngineControl` trait and the mock engine. Don't depend on Maolan or the spike branch.
- No RXLA test build. Never obtain, download or imitate RXLA binaries; use the CC0-1.0 test manifests under `tests/fixtures/`.
- No Nix, audio device or PipeWire in Codex Cloud. Report `scripts/check`, lint and VM tests as "pending: Claude runs scripts/check". Never claim they passed, and never claim audio behaviour.
- Codex Cloud can't open pull requests (api.github.com is blocked). Push and move on; Claude opens the draft PR for each branch, stacked on the previous one. Don't retry api.github.com or look for another route.
- No fabricated numbers. A benchmark is labelled mock or cloud-only with the machine it ran on.
