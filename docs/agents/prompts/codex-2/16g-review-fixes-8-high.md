Effort: high (block B4, prompt 16g)

# 16g: projects that can be edited must be saveable (Devin, red on #21 and yellow on #22)

Run before block C. Fix on `codex/c2-journal`, then merge forward through the stack in order (`c2-journal` to `c2-audio-clips` to `c2-automation` to `c2-hardening`), run the checks on each branch, and push. Never rebase or force-push. `codex/c2-mixer-buses` doesn't change unless a test needs it there.

Claude read the code for both findings at the 16f heads (8cf0557 and 9e9bdef) and confirmed them; neither was run. Write each failing test first. Both are about the size limits from 16e and 16f, so design them together.

## 1. An accepted edit can leave a project that can't be saved (Devin, red on #21)

Since 16f, single edits and transactions check the serialized model with `check_history_size` against `MAX_CHECKPOINT_BYTES` (2 MiB). `checkpoint::encode` wraps the same model in the envelope (`schemaVersion`, `revision`, `journalCoverage`) and checks the result against the same 2 MiB. So an edit that leaves the model within one envelope of 2 MiB is acknowledged and journaled, but saving fails with `RESOURCE_LIMIT` in place and at a new path. A failed save never clears the journal, so once the journal reaches its record cap even an edit that shrinks the project is refused. Nothing is lost, because the journal still replays, but the session is stuck.

## 2. Saving over a near-limit older checkpoint is refused (Devin, yellow on #22)

16e put the migrated-model check (`check_open_model_size`) inside `checkpoint::decode`. `save_project` also calls `decode` to check that an existing destination is a XynOS checkpoint before replacing it. A valid schema 4 checkpoint near the limit grows by about 108 bytes when migrated, so decode rejects it, and saving a small project over it returns `PERMISSION_DENIED`. That destination check exists to protect files that aren't checkpoints, not to judge an old model's size.

## Rule

The 2 MiB limit applies to the canonical model, for open, edits, transactions, undo, redo and replay. A checkpoint file may be larger by a fixed, documented envelope allowance, sized for the largest envelope (maximum-width revision and full journal coverage). Every model that is accepted can be saved, in place and at a new path, and every saved file can be reopened.

## Fix

- Add one named file limit, `MAX_CHECKPOINT_FILE_BYTES` = the model limit plus the envelope allowance, and use it for every checkpoint read, the `encode` check and the atomic write path (`storage.rs` reads and `check_destination`). Keep `MAX_CHECKPOINT_BYTES` as the model limit. Native framing and the journal record cap stay as they are, unless a test shows an undo or redo record of a maximum model doesn't fit, in which case give it the same envelope allowance.
- Move `check_open_model_size` out of `decode` into `open_project`, after decoding and before recovery and the engine restore, so open still rejects an oversized migrated model with nothing changed. Save's destination check keeps strict parsing, migration and model validation, but not the open-only size check.
- When the journal is full, an edit that shrinks the project must still succeed, or saving must still work, so the session never reaches a state where nothing can be saved or edited. Pick the simpler of the two and say which in the notes.
- State the Big-O of the changed paths in their doc comments, and update `contracts/control-api.md` to name the model limit and the file allowance.

## Tests

- An edit that leaves the model exactly at the model limit succeeds, then save in place and save to a new path both succeed, and both files reopen with the same project.
- With the journal at its record cap, removing a track succeeds (or save succeeds and clears the journal), and the project reopens correctly.
- Saving a small project over a valid near-limit schema 4 checkpoint succeeds. Saving over a file that isn't a checkpoint still fails and leaves it unchanged.
- Open still rejects a schema 2 checkpoint whose migrated model is over the limit, with the file and journal unchanged (16e's test still passes).

Done when each new test fails without its fix and passes with it, and fmt, clippy with `-D warnings` and `cargo test --workspace --locked` pass on every branch in the stack. Log as chain 16g in `docs/agents/codex-2.md`, with `scripts/check` marked "pending: Claude runs scripts/check". Then stop for Ethan before block C.
