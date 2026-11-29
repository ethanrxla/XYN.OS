# Codex 2 notes

Prompt 14 (Codex 1 chain) was finished by Codex 2; see `docs/agents/codex-1.md`.

Chain: `docs/agents/prompts/codex-2/` (start at `00-README.md`). Add a done entry here after each prompt.

### Chain 15 done

- Branch `codex/c2-mixer-buses`, implementation `a788a14`. T07 and the T10 model work add typed tracks, one master, reversible bus/send edits, cycle paths across all mixer edges, and control-plane plugin path and compensation estimates.
- Checkpoint schema 3 migrates schema 1 and 2, preserves track IDs and adds a master and an empty sends map. An unconnected main output feeds master. The latency adapter reports applied instance samples on the control thread. No dependencies or licence changes.
- Rust 1.99.1 passed `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline` (52 passed, zero failed), and `cargo build --workspace --locked --offline`.
- Pending: Claude runs `scripts/check` and opens the stacked draft PR for architect review. Native audio compensation remains unverified. Revert the implementation commit to roll back and use a schema 1 or 2 checkpoint backup with the older service.
