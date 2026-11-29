Effort: high (block B3, prompt 16e)

# 16e: Codex 1's 15b fixes, plus Devin's two remaining findings on #21

Run before block C. Fix each item on the branch it names, then merge forward through the stack in order (`codex/c2-mixer-buses` to `c2-journal` to `c2-audio-clips` to `c2-automation` to `c2-hardening`), run the checks on each branch, and push. Never rebase or force-push.

Claude ran `scripts/check` on 16d's heads (e8d60b2, 844a943, 966469a, 2a4046e) and read the code for items 2 and 3 at e8d60b2; both are still present.

## 1. Merge Codex 1's 15b fixes (branch `codex/c2-mixer-buses`)

Codex 1's 15b review fixes are on `codex/c1-xyn-cli` (checkpoint array and non-object rejection, exact quoted track names, lexer and parser fixes, whole-tick seek, BigDecimal ratio bounds, adding `bigdecimal` 0.4, MIT/Apache). Your stack doesn't have them yet. Merge `origin/codex/c1-xyn-cli` into `codex/c2-mixer-buses` first, then carry it forward with each merge below.

A trial merge conflicts in `checkpoint.rs`, `session.rs`, `tests/control.rs` and `contracts/control-api.md` at the base, and also in `manifests.rs` and `xyn-script/src/lowering.rs` by `c2-hardening`. Keep both sides' behaviour. In `checkpoint.rs`, keep Codex 1's object checks and your strict duplicate-key parser and schema 6 migration. In `lowering.rs`, keep Codex 1's exact quoted-name lookup and 16c's reservation of `master`, `mixer` and numbered channel selectors. Codex 1's tests must still pass on every branch.

## 2. A damaged separator between two large journal records blocks edits (Devin, yellow on #21; branch `codex/c2-journal`)

`decode_line` in `journal.rs` returns `incompatible` for any line over `MAX_RECORD_BYTES` before it checks framing or the checksum. When the newline between two large valid records is damaged, the joined line is over the limit, so it's kept as an unreadable "incompatible" tail and further edits are refused until a save, when it should be treated as corruption and trimmed like any other damaged tail.

Fix: check framing and the checksum first, and only call a line incompatible when it is well-formed with a matching checksum but too large or of an unknown shape. Keep a size bound before JSON parsing, and bound the checksum pass so an unbounded line can't be hashed (a line far past the limit with no valid frame is corrupt). Document the Big-O.

Test: write two large valid records, damage the newline between them, reopen writable, and the tail is trimmed with a corruption warning and a new edit succeeds. A well-formed over-size record with a valid checksum is still kept as incompatible.

## 3. Open accepts a checkpoint whose migrated model can't be undone (Devin, yellow on #21; branch `codex/c2-journal`)

`checkpoint::decode` checks the file size before migration, and `open_project` never checks the migrated model's canonical size. Migration adds fields and a master track and can expand compact numbers (`0` to `0.0`), so a 2,093,451-byte schema 2 file can migrate to 2,101,788 bytes. Removing a track then succeeds, but undo calls `check_history_size` on the original model and returns `RESOURCE_LIMIT`, leaving the track deleted.

Fix: after migration and validation, check the model with `check_history_size` in `decode` (or in open before `restore_project`), so open rejects it cleanly with `RESOURCE_LIMIT` and a message saying the migrated project is too large. Reject before the engine restore, the journal trim or any file write, so the file and journal are untouched. Read-only open takes the same check.

Test: a schema 2 checkpoint that fits the read limit but migrates past it fails to open with `RESOURCE_LIMIT`, leaves the file and journal bytes unchanged, and leaves the session's current project as it was. A just-under case opens, a track removal undoes, and reopening restores the undo.

Done when: each new test fails without its fix and passes with it, and fmt, clippy with `-D warnings`, and `cargo test --workspace --locked` pass on every branch in the stack. Update `contracts/control-api.md`. Log as chain 16e in `docs/agents/codex-2.md`, with `scripts/check` marked "pending: Claude runs scripts/check". Then go straight on to 16f, the last prompt in block B3.
