Effort: high (block B2, prompts 16c and 16d)

# 16c: Devin's findings on 16a and 16b (PR #21)

Branch: `codex/c2-journal`. Run this after 19, at the same effort as block B, before block C. When it's pushed, merge `codex/c2-journal` into each later branch in the stack in order (17, 18, 19), fix any conflicts, run the checks on each, and push. Then go straight on to 16d. Never rebase or force-push.

Devin flagged 1 to 3 on PR #21 at 8b89979. Claude checked the code each one cites; the master alias bug is confirmed by reading `lowering.rs`, the other two are confirmed only as far as the code paths match.

## 1. Recovery drops an acknowledged undo of a large legacy project (Devin, red)

Writable open accepts a validated legacy checkpoint whose migrated model is over the snapshot size limit (paging covers reads). An edit can shrink it under the limit, and history keeps the larger model for undo. Live undo journals that full model and reports success, but `replay_record` in `journal.rs` runs `check_snapshot` on undo and redo replacements, rejects it, and recovery stops there. Writable open then truncates the undo and every later record, so the undone deletion comes back after reopen and later edits are lost.

Fix: live and replayed history replacements must follow the same size rule. A replacement model that passed `validate_checkpoint` and is no larger than the largest model this session legitimately opened (or the checkpoint storage limit from item 2) replays. Never trim a journal record that the live session acknowledged as written.

Test: open a paged legacy project over the snapshot limit, delete a track so it fits, undo, reopen writable, and assert the track is back and the journal is untouched. Also redo and one more edit, then reopen, and assert both survive.

## 2. Large legacy projects open but can't be saved (Devin, yellow)

Migration to schema 4 adds a kind per track, a master track and an empty sends map, so a legacy checkpoint just under `MAX_MESSAGE_BYTES` (1,048,576) can grow past it. `checkpoint::decode` bounds the original file, `encode` bounds the larger output, and `save_project` uses `encode` for every destination, so open succeeds but saving in place or under a new name fails.

Fix: give checkpoint storage its own bounded limit (a named constant, sized for migration and envelope growth with a stated margin, for example 2 MiB), used for checkpoint reads, encoding and atomic writes. Don't raise the native protocol frame limit. Document the limit and the Big-O in `contracts/control-api.md`.

Test: open a legacy checkpoint that needs paging and grows past 1 MiB on migration, save it under a new name, reopen it, and assert every track, effect and send is intact. A checkpoint over the new storage limit is still rejected with `LOAD_FAILED`.

## 3. An alias named `master` sends edits to the mixer master (Devin, red)

`Planner::track` in `crates/xyn-script/src/lowering.rs` matches `Identifier("master")` before alias lookup, and `Planner::statement` lets `let master = channel2` bind. So `master.insert(egg)` adds the effect to the mixer master, not channel 2, and the CLI sends that edit to the live service.

Fix: reserve `master` (and any other built-in selector) at alias declaration. `let master = ...` fails with a source-span error before any command is planned or sent. The unbound `master` selector keeps working.

Test: `let master = channel2` then `master.insert(egg)` returns the span error and submits nothing; plain `master.insert(egg)` with no alias still targets the master.

## 4. Checkpoints accept array projects and silently drop duplicate keys (Claude, from Devin's PR #20 finding)

Devin found on Codex 1's PR #20 that a v1 checkpoint with `"project":[{},{}]` opens as an empty project, because serde's derived struct deserializer takes positional arrays; `project.open` then replaces the active project and clears history. Claude read `checkpoint.rs` on `codex/c2-hardening`: the project payload is decoded as a `serde_json::Value`, the object check runs only for schemas below 6, so an array is still accepted at the current schema, and parsing to `Value` keeps the last of any duplicate key instead of rejecting it (Codex 1's 15a fixed that on its branch). Not run, only read.

Fix: reject any project payload that isn't a JSON object with `LOAD_FAILED`, at every schema version, before migration or deserializing, and reject duplicate keys anywhere in the payload (decode from the raw text with duplicate-rejecting maps, or check before converting to `Value`). A failed open leaves the active project, revision, history and engine untouched.

Test: an array payload at schema 1 and at the current schema, and a payload with a duplicated track key, each return `LOAD_FAILED` with the active project unchanged.

Done when: each new test fails without its fix and passes with it, and fmt, clippy with `-D warnings`, and `cargo test --workspace --locked` pass on `codex/c2-journal` and on every branch you merged it into. Update `contracts/control-api.md`. Log as chain 16c in `docs/agents/codex-2.md`, with `scripts/check` marked "pending: Claude runs scripts/check".
