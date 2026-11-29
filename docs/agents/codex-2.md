# Codex 2 notes

Prompt 14 (Codex 1 chain) was finished by Codex 2; see `docs/agents/codex-1.md`.

Chain: `docs/agents/prompts/codex-2/` (start at `00-README.md`). Add a done entry here after each prompt.

### Chain 15 done

- Branch `codex/c2-mixer-buses`, implementation `a788a14`. T07 and the T10 model work add typed tracks, one master, reversible bus/send edits, cycle paths across all mixer edges, and control-plane plugin path and compensation estimates.
- Checkpoint schema 3 migrates schema 1 and 2, preserves track IDs and adds a master and an empty sends map. An unconnected main output feeds master. The latency adapter reports applied instance samples on the control thread. No dependencies or licence changes.
- Rust 1.99.1 passed `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline` (52 passed, zero failed), and `cargo build --workspace --locked --offline`.
- Pending: Claude runs `scripts/check` and opens the stacked draft PR for architect review. Native audio compensation remains unverified. Revert the implementation commit to roll back and use a schema 1 or 2 checkpoint backup with the older service.

### Chain 16 done

- Branch `codex/c2-journal`, stacked on mixer handoff `cced0c0`. Implementation `dea39e5`. T13 adds per-edit journal fsync, validated prefix recovery, atomic checkpoint replacement, read-only open, and explicit takeover of a stale writer lock. The kernel lock prevents takeover while a writer is active.
- Schema 4 adds the checkpoint revision. Schema 3 migration is covered, and earlier projects retain their mixer and timeline migrations. The journal records normalized edits and undo/redo model replacements as data. No dependencies or licence changes.
- Rust 1.99.1 passed `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline` (62 passed, zero failed or ignored), and `cargo build --workspace --locked --offline`. Tests cover abrupt subprocess exit, torn tails, corrupt middle records, interruption after checkpoint rename, live and stale locks, read-only recovery, and journal write failure.
- Pending: Claude runs `scripts/check` and opens the stacked draft PR for architect review. Verification used a local Linux filesystem and a mock engine. To roll back, revert the implementation and restore a schema 3 checkpoint backup. Retain schema 4 checkpoints and their sidecars for recovery with the current service.
- Block A complete. Paused before prompt 17.

### Chain 16a done

- Branch `codex/c2-journal`, implementation `96f43e6` after merge `79343a9`. Added a dedicated mixer latency query and revision-checked snapshot paging. The bare XynScript `master` selector is separate from user track labels.
- Restoring the old snapshot sizing and name lookup made the corresponding regressions fail. With both fixes, Rust 1.99.1 fmt, Clippy and 63 locked tests passed. No dependencies or licence changes. Pending: Claude runs `scripts/check`. Revert the implementation commit to roll back.

### Chain 16b done

- Branch `codex/c2-journal`, implementation `603db1e`. Explicit flock release now covers both writer drop and failed initialization after lock acquisition. Checkpoints store coverage of the old journal by checkpoint identity, last revision, byte length and CRC-32. A foreign, higher-revision checkpoint cannot erase a journal on the strength of revision numbers.
- Pre-fix runs reproduced the inherited descriptor race and both unsafe coverage cases. The fixed journal suite passed 100 consecutive runs with four test threads. Rust 1.99.1 fmt, Clippy and 66 locked tests passed. No dependencies or licence changes. Pending: Claude runs `scripts/check`. Revert the implementation to roll back and retain checkpoint and journal backups together.

### Chain 17 done

- Reverified on the integrated stack after merging prompts 16a and 16b. Fmt, Clippy, build and all 69 locked tests passed.

- Branch `codex/c2-audio-clips`, implementation `6217b59`. Verified asset SHA-256 from the configured root, non-destructive clip edits, overlap validation with patterns, and exact tempo conversion in the T09 model. Asset metadata is host-supplied. Placement is elapsed time expressed at the source sample rate.
- Schema 5 migrates schema 4 and preserves old journal undo/redo replay. Rust 1.99.1 formatting, Clippy with warnings denied, locked build and 65 locked tests passed. The new tests checked source bytes, file escapes, split/trim/fade, undo, migration, reopen, and round trips at 44.1, 48 and 96 kHz.
- Added SHA-2 0.10.9 and checked all eight newly locked package manifests. Each offers MIT, with some also offering Apache-2.0. Pending: Claude runs `scripts/check` and opens the stacked draft PR. Playback is unverified. Roll back by reverting the implementation and restoring a schema 4 checkpoint backup with its sidecars.

### Chain 18 done

- Reverified on the integrated stack after merging prompts 16a and 16b. Fmt, Clippy, build and all 72 locked tests passed.

- Branch `codex/c2-automation`, implementation `eeee039`. Added reversible track and plugin automation, manifest display conversion, normalized journal data and allocation-free evaluation into a caller-provided block buffer. Schema 6 migrates schema 5 with empty lanes.
- Rust 1.99.1 formatting, Clippy with warnings denied, locked build and 68 locked tests passed. Tests cover endpoints and step/linear interpolation, zero allocation, normalized manifest values, plugin removal, undo and checkpoint reopen. No dependencies or licence changes.
- Pending: Claude runs `scripts/check` and opens the stacked draft PR. Engine playback is unverified. Revert the implementation and use a schema 5 backup with its sidecars to roll back.

### Chain 19 done

- Branch `codex/c2-hardening`, implementation `15cacde`. Added pre-deserialization JSON limits, journal record bounds, a bounded lexer, fixed-seed properties, boundary tests and a regression corpus. Full direct tempo and automation point arrays use a separate 16 KiB mutation limit. Other mutations and transactions retain their 8192-byte cap.
- Four input properties run 96 cases each. Rust 1.99.1 fmt, Clippy with warnings denied, locked build and all 83 locked workspace tests passed with zero ignored. The eight control robustness tests also passed from an isolated copy containing only the Rust inputs selected by `rust.nix`. Reused the already locked MIT-licensed proptest as an XynScript dev dependency. No new package or licence changes.
- Pending: Claude runs `scripts/check` and opens the stacked draft PRs. Roll back by reverting the implementation. Block B complete. Paused before prompt 20.

### Chain 20 done

- Branch `codex/c2-cli-parity`, implementation `9636143`. Added bus and send forms, registered sample placement and clip edits, automation statements, targeted REPL completion and `:latency`. The reserved master alias now returns a positioned error. The separate block B2 checkpoint changes are still pending.
- Rust 1.99.1 fmt, Clippy with warnings denied, locked build and all 85 locked tests passed. Mock service tests cover the new transaction, undo, completion and the latency report. No dependencies or licence changes. Pending: Claude runs `scripts/check` and opens the stacked draft PR. Revert the implementation to roll back.

### Chain 21 done

- Branch `codex/c2-tui`, implementation `6141a39`. The keyboard mixer uses the same socket client as `xyn` for track selection, gain, mute, arm, insert and remove, undo and redo. Schema 7 persists mute state and opens schema 6 with tracks unmuted.
- Rust 1.99.1 fmt, Clippy with warnings denied, locked build and 86 locked tests passed. The socket integration test matched direct API state and exercised stale-revision recovery and schema migration. The Linux pseudo-terminal smoke test verified terminal restoration after quit, Ctrl-C, resize followed by exit and connection failure.
- Added Crossterm 0.29.0 (MIT). Checked the 14 newly locked package manifests, including Crossterm. Each has an MIT option. Reused the existing Unicode Width package. No Xyn-owned licence changes.
- Pending: Claude runs `scripts/check` and opens the stacked draft PRs. Native audio was unverified. Roll back by reverting the implementation and retaining a schema 6 checkpoint backup and its sidecars. Block C complete. The separate block B2 checkpoint review remains pending.
