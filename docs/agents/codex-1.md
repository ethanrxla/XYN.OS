# Codex 1

Codex 1 owns the XYN OS Control API in `xyn-protocol` and `xyn-control` on `codex/c1-control-api` from `main`. Ethan assigned the MacBook role and approved implementation and testing in Codex Cloud for this session.

- Claude cloud A owns the NixOS flake, PipeWire/musnix, VM tests and CI.
- Claude cloud B owns the Maolan spike on `claude/d04-maolan-spike`.
- Codex 2 and 3 are unassigned.

The agent-memory MCP connection and skill are unavailable in this session. Sync these notes when the connection returns.

## Control API v1 draft

Preserve the existing envelope. Decode command arguments at the session boundary. Use stable IDs and represent device, track, plugin input and sidechain endpoints explicitly. Plugin instances have one owning track. Parameter values are normalized. The engine spike remains independent.

Open questions for review include RXLA parameter ID discovery, bus numbering and the engine's audio-boundary acknowledgment contract.

The draft includes fifteen routes and an MCP 2025-06-18 stdio bridge. The native service uses one bounded request/response per Unix connection. The adapter confirms application before the session publishes a new revision. Adapter handoff uses fixed-capacity command and acknowledgment queues from `rtrb` 0.3.6 (MIT option).

Verified on Codex Cloud with Rust 1.99.1. Formatting, Clippy, build and 19 tests passed. Full `scripts/check` needs Nix. No native audio or RXLA plugin was exercised.

GitHub PR #3 merged the initial Control API and ordered FX work into `main`. The checkpoint and reconnect work is a separate follow-up on the same branch.

Effect chain edits retain stable instance IDs and use zero-based processing slots. Bypass preserves instance state and routes. Removal rejects connected plugin inputs and sidechains so clients can explicitly unpatch them first.

## Handoff

- **Branch and scope.** `codex/c1-control-api` targets `main`. The Control API includes ordered FX edits, route-checked track removal, a 64-edit reconnect journal with session-aware cursor reset, and save/open for a single host-configured checkpoint.
- **Integration entry points.** Wire the production adapter to `EngineControl::apply` and `EngineControl::restore_project`. Restore receives validated commands ordered for an empty project and needs an atomic graph replacement. Keep queue commands and acknowledgments fixed-size. The mock tests cover project roundtrip, rejected restore, duplicate save receipts, journal expiry and restart, and routed-track removal.
- **Verification.** Rust 1.99.1 on Codex Cloud. Passed `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline` (19 tests), and `cargo build --workspace --locked --offline`. Run `scripts/check` on a Nix runner. macOS, native audio and real RXLA validation remain pending.
- **Next decisions.** The engine owner and Ethan need to confirm the selected adapter, RXLA parameter discovery and bus numbering, and completion or cancellation behavior at the audio boundary. The API owner can then extend transport and recording semantics. Track cloning, undo/redo, atomic batches, push subscriptions, patterns and clips, project assets and opaque plugin state remain draft contract work.
- **Licence and rollback.** This follow-up adds no dependencies. Roll back with a revert of the relevant branch commit. Keep user checkpoint files outside the checkout. Sync this note to agent memory when the hub returns.
