# Codex 3 notes

Chain: `docs/agents/prompts/codex-3/` (start at `00-README.md`). Add a done entry here after each prompt.

## Prompt 01 — done

- Branch `codex/c3-recall-ring`. Implementation commit `e113855e00e83c0a16b4badfe14278d1c80d8e73`.
- Rust 1.99.1 on Codex Cloud. `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` passed. `cargo test --workspace --locked` passed 25 tests, including 9 Recall tests, with 0 failures or ignored tests. The allocation regression test failed independently when a heap allocation was injected into each push path, then passed after both injections were removed.
- Reused `rtrb 0.3.6` (MIT OR Apache-2.0). Added `allocation-counter 0.8.1` as a test-only dependency (MIT OR Apache-2.0, no transitive dependencies). Both licenses are compatible with AGPL-3.0-or-later.
- The adapter supplies the initial sample-clock timestamp. Pause freezes that clock. Reads expose the exact expired range and distinguish queue loss within the retained window. Cumulative stats count dropped and overwritten frames separately, including after expiry. Disconnect is a zero-frame boundary marker.
- Pending: Claude runs `scripts/check` and opens the draft PR for architect review. VM, live PipeWire capture, and native real-time timing were not exercised. This block covers the capture core of T11 and allocation/overflow checks in the style of T26.
- Roll back by reverting this notes commit and the implementation commit on the branch.

## Prompt 02 — done

- Branch codex/c3-recall-export. Implementation commit 443ce189d7c63114339ab7f0940a947765d033a0.
- Rust 1.99.1 on Codex Cloud. cargo fmt --all --check and cargo clippy --workspace --all-targets -- -D warnings passed. cargo test --workspace --locked passed 29 tests with 0 failures or ignored.
- No dependency or license changes. Four export and consent tests. The worker copies at most 4096 frames between drains, and the sealed snapshot can be written on a scoped I/O thread. The simulation exercises error cleanup before rename. Abrupt process termination can leave a private temporary file.
- Pending: Claude runs scripts/check and VM validation and opens the stacked draft PR for architect review.
- Roll back by reverting the implementation and notes commits.

## Prompt 03 — done

- Branch codex/c3-trace-graph. Implementation commit 7d87ad391ed67b0aee82f3d2a676d4811b158e20.
- Rust 1.99.1 on Codex Cloud. cargo fmt --all --check and cargo clippy --workspace --all-targets -- -D warnings passed. cargo test --workspace --locked passed 35 tests with 0 failures or ignored.
- Reused the locked serde_json 1.0.154 dependency (MIT OR Apache-2.0). Six Trace tests. Semantic errors carry object and field positions. Input is capped at 1 MiB, stable key components at 512 bytes. Fixtures are CC0-1.0. No live PipeWire connection.
- Pending: Claude runs scripts/check and VM validation and opens the stacked draft PR for architect review.
- Roll back by reverting the implementation and notes commits.

## Prompt 04 — done

- Branch codex/c3-plugin-scan. Implementation commit 488655e8731daa864997f579c445875b7d5950dd.
- Rust 1.99.1 on Codex Cloud. cargo fmt --all --check and cargo clippy --workspace --all-targets -- -D warnings passed. cargo test --workspace --locked passed 41 tests with 0 failures or ignored.
- Six scanner integration tests use a fake Rust executable. Timeout and cancel were checked by waiting for the actual child PID to disappear. The Linux supervisor runs one scan at a time and holds quarantine in memory. The deployment launcher is responsible for sandboxing. No real plugins were loaded.
- Reused serde 1.0.229 and serde_json 1.0.154 (MIT OR Apache-2.0). Added rustix 1.1.6 and linux-raw-sys 0.12.1 (MIT OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception). Added locked transitive bitflags 2.13.2, errno 0.3.15, libc 0.2.191, windows-link 0.2.1 and windows-sys 0.61.2 (all MIT OR Apache-2.0). Checked the locked crate license declarations for AGPL-3.0-or-later compatibility.
- Pending: Claude runs scripts/check and VM validation and opens the stacked draft PR for architect review.
- Roll back by reverting the implementation and notes commits.
