# Codex 3 prompt chain

You are Codex 3 on XynOS, a music-only operating system where the DAW is the OS (NixOS base, Rust-first, spec rev 0.3). Read `AGENTS.md`, `docs/02-architecture.md`, `docs/05-audio.md` (XynRecall, XynTrace), `docs/06-plugin-lab.md` (scanner), `docs/10-verification.md` (T04, T11, T12, T19, T26) and `docs/13-rust-tui.md` before the first prompt.

Your area is three service crates that nothing else touches yet: `xyn-recall`, `xyn-trace` and `xyn-plugin-scan`. Codex 1 and 2 own the Control API chain (`xyn-model`, `xyn-protocol`, `xyn-control`, `xyn-script`, `xyn-cli`) and Claude owns `spikes/maolan`. Don't edit those.

## Effort blocks

Ethan sets your reasoning effort once per block. Run every prompt in a block back to back, then stop at the end of the block so he can change effort. Never pause mid-block to ask for an effort change.

| Block | Effort | Prompts | Status |
| --- | --- | --- | --- |
| A | xhigh | 01 | done |
| B | high | 02, 03, 04 | done |
| C | xhigh | 08 | next |
| D | high | 09, 10, 11, 12 | not started |
| E | medium | 05, 06, 13, 07 | not started |

Chain 2 (added 2026-11-29) is blocks C to E. The old medium block (05 to 07) moved behind the new xhigh and high work, so the effort order is xhigh, then high, then medium with no switching back. Go by the block table, not the file numbers. Branches stack in run order: 08 from 04, then 09, 10, 11, 12, 05, 06, 13 and 07, each from the one before. 05 now also reads 08's plans and 09's event logs, 06 also persists 12's backoff state, and 07 documents everything, so it runs last.

No prompt is out of its block. 02 builds on 01, 05 on 03 and 06 on 04, and each of those runs in a later block than the one it needs. The effort is also the first line of each prompt file.

## How to run the chain

1. At the start of each session, fetch, read `docs/agents/codex-3.md` (your notes file; create it on prompt 01) and find the first prompt not marked done there.
2. Each prompt names its branch. Branches are stacked: cut each new branch from the previous prompt's branch. 01 uses the existing `codex/c3-recall-ring`, which starts from `main`. If main moves, merge main into your branch; never rebase or force-push a pushed branch.
3. Finish the prompt, run the checks below, commit, push, and add a done entry to the notes file: prompt number, branch, head commit, checks with test count, new dependencies and licences, anything pending, how to roll back. Then start the next prompt in the block straight away.
4. Stop and wait for Ethan only at the end of a block, or for: a blocker below the prompt can't work around, a dependency with an unclear licence, any file outside your area (the three crates, `tests/fixtures/pipewire/`, `tests/fixtures/scan/`, `contracts/recall.md`, `contracts/trace.md`, `contracts/plugin-scan.md` and your notes file), any paid service, or anything on his machines. Write the question in the notes file and carry on with the next prompt if it doesn't depend on the answer.

## Checks for every prompt

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`. Give real output and counts. The workspace forbids `unsafe_code`; keep it that way. State the Big-O of new operations in doc comments. No allocation, locks, blocking or syscalls on any path marked real-time. Every new dependency: permissive licence compatible with AGPL-3.0-or-later, checked at the locked version, listed in the notes file. Lockfile changes only for dependencies you add.

## Blockers and workarounds

- No PipeWire, audio device or MIDI device in Codex Cloud. Everything is a pure library or a process supervisor tested with fixtures and fake inputs. Never claim live capture, live graph observation or real plugin scanning works.
- No engine selected. Don't depend on Maolan, the spike branch or any engine crate.
- No RXLA or third-party plugin binaries. Never obtain, download or imitate them. Scanner tests use a fake scanner binary built from this workspace.
- No Nix in Codex Cloud. Report `scripts/check`, lint and VM tests as "pending: Claude runs scripts/check". Never claim they passed.
- Codex Cloud can't open pull requests (api.github.com is blocked). Push and move on; Claude opens the draft PR for each branch, stacked on the previous one. Don't retry api.github.com or look for another route.
- No fabricated numbers. A benchmark is labelled mock or cloud-only with the machine it ran on.
