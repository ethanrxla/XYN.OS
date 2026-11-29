Effort: high (block A, prompts 15a, 16 and 17)

# 15a: Devin review fixes for PRs #11, #12, #13 and #19

Branch: stay on `codex/c1-xyn-cli` (draft PR #20). Commit each fix with its test. Each test must fail before its fix and pass after.

1. Duplicate keys in project files (PR #11, `checkpoint.rs` `decode`). The file is parsed into a generic JSON map first, so a repeated `tracks` key keeps only the last copy, and `project.open` restores the smaller project and clears history. Check `schemaVersion` while keeping the raw project JSON, then deserialize the project straight into `Project` so Serde rejects duplicate struct fields. Use a map deserializer that rejects duplicate keys for tracks, effects, parameters and routes. Test: a v1 file with a filled `tracks` map followed by `"tracks": {}` returns `LOAD_FAILED`, and the engine, revision and history are unchanged.

2. Migration overhead at the snapshot limit (PR #12, `checkpoint.rs` migration and `session.rs` `check_snapshot`). Migrating a v1 project adds 25 bytes of empty timeline maps, so a v1 project that was just under the old snapshot limit now fails with `RESOURCE_LIMIT`. Measure the largest native response envelope, then take the migration overhead out of the envelope reserve rather than raising the frame limit. Test: a v1 file near the old limit opens, round-trips over native framing and saves as v2.

3. Transport state before the engine has answered (PR #13, `session.rs` `Session::new`). The snapshot starts as stopped, tick 0, 120 BPM without asking the engine, even for adapters that return `UNSUPPORTED` for transport. Store the acknowledged state as `Option<TransportState>` and report it as `null` in `project.get` until the engine acknowledges one. Update `contracts/control-api.md`. Test: with an adapter that doesn't support transport, `project.get` returns `transport: null`.

4. Alias case falls through to a project track (PR #19, `lowering.rs` `Planner::statement` and `Planner::track`). `let` aliases are stored with their exact spelling, but project track names match case-insensitively. So after `let KICK = channel8`, `kick.compress(...)` edits the track named Kick instead of Drum bus. Normalise alias keys at declaration and lookup with the same case rule as track names, and reject two aliases that collide after normalising. Test the fixture case above, plus a duplicate alias that differs only in case.

Done when: all four tests fail before their fixes and pass after, and `cargo fmt --all --check`, clippy with `-D warnings`, and `cargo test --workspace --locked` pass. Log as chain 15a in `docs/agents/codex-1.md`, with `scripts/check` marked "pending: Claude runs scripts/check".
