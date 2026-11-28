# Codex 1

Codex 1 owns the XYN OS Control API in `xyn-protocol` and `xyn-control` on `codex/c1-control-api` from `main`. Ethan assigned the MacBook role and approved implementation and testing in Codex Cloud for this session.

- Claude cloud A owns the NixOS flake, PipeWire/musnix, VM tests and CI.
- Claude cloud B owns the Maolan spike on `claude/d04-maolan-spike`.
- Codex 2 and 3 are unassigned.

The agent-memory MCP connection and skill are unavailable in this session. Sync these notes when the connection returns.

## Control API v1 draft

Preserve the existing envelope. Decode command arguments at the session boundary. Use stable IDs and represent device, track, plugin input and sidechain endpoints explicitly. Plugin instances have one owning track. Parameter values are normalized. The engine spike remains independent.

Open questions for review include RXLA parameter ID discovery, bus numbering and the engine's audio-boundary acknowledgment contract.

The draft includes eleven routes and an MCP 2025-06-18 stdio bridge. The native service uses one bounded request/response per Unix connection. The adapter confirms application before the session publishes a new revision. Adapter handoff uses fixed-capacity command and acknowledgment queues from `rtrb` 0.3.6 (MIT option).

Verified on Codex Cloud with Rust 1.99.1. Formatting, Clippy, build and 16 tests passed. Full `scripts/check` needs Nix. No native audio or RXLA plugin was exercised.

The remote branch exists. Draft PR creation is blocked by an HTTP 403 from the cloud proxy for `api.github.com`. There is no PR number yet.

Effect chain edits retain stable instance IDs and use zero-based processing slots. Bypass preserves instance state and routes. Removal rejects connected plugin inputs and sidechains so clients can explicitly unpatch them first.
