Effort: high (block B3, prompt 16f)

# 16f: projects that open must stay editable (Devin, red on #10)

Run straight after 16e, before block C. Fix on the branch named, then merge forward through the stack in order (`codex/c2-mixer-buses` to `c2-journal` to `c2-audio-clips` to `c2-automation` to `c2-hardening`), run the checks on each branch, and push. Never rebase or force-push.

## The finding

Devin flagged this on #10 at f23693a (`session.rs`, `check_snapshot`): `project.open` checks the opened project with a 1,024-byte envelope reserve, but single edits and transactions call `check_snapshot`, which uses 4,096. A project that lands between the two opens cleanly, then every normal edit, even arming a track, fails with `RESOURCE_LIMIT`.

Claude read the code on every branch. The same mismatch exists higher in the stack in a wider form. From 16a on (`c2-journal` and up), open only checks the checkpoint limit (`MAX_CHECKPOINT_BYTES`, 2 MiB) and `project.get` pages large snapshots, but `check_snapshot` still requires the edited model to fit one native frame (`MAX_MESSAGE_BYTES` minus the envelope reserve, and minus `SNAPSHOT_HEADER_RESERVE` on `c2-hardening`). So any project between about 1 MiB and 2 MiB, including 16a's large legacy case, opens and pages but can't take a single edit. That's from reading the code, not from a run, so write the failing test first.

## Rule

One size rule decides both open and edit: if a project opens writable, every edit that doesn't grow it past that same limit succeeds, and an edit that shrinks it always succeeds. The protocol frame limit stays where it is.

## Fix

- `codex/c2-mixer-buses`: make single edits and transactions use the same reserve as open (`SNAPSHOT_ENVELOPE_RESERVE`), as Devin suggests, so the two checks can't drift. One named constant, no literal `4096`.
- `c2-journal` and up (resolve the merge in favour of this): now that `project.get` pages, edits no longer need to fit one frame. Check a staged edit with the same bound open uses (`checkpoint::check_history_size`, or one shared helper that open, edits, transactions, undo and redo all call), so nothing can be opened and then refused. Keep refusing an edit that would grow the model past the checkpoint limit, with `RESOURCE_LIMIT` and no change to the model, journal or engine. Keep `mixer.latency` and paged `project.get` working for every project that opens. State the Big-O in the helper's doc comment, and update `contracts/control-api.md` so it names the one limit that open and edits share.

## Tests

- On `codex/c2-mixer-buses`: extend the legacy size-limit test. Open a checkpoint whose snapshot sits between the old two reserves, arm a track, and the edit succeeds. It must fail on the code before the fix.
- From `c2-journal` up: a project over one frame but under the checkpoint limit opens writable, then a track arm, a single edit, a transaction, an undo and a redo all succeed, and `project.get` pages the result. An edit that removes a track from a project at the limit succeeds. An edit that would push the model past the checkpoint limit fails with `RESOURCE_LIMIT` and leaves the model, the journal bytes and the engine state unchanged.

Done when each new test fails without its fix and passes with it, and fmt, clippy with `-D warnings` and `cargo test --workspace --locked` pass on every branch in the stack. Log as chain 16f in `docs/agents/codex-2.md`, with `scripts/check` marked "pending: Claude runs scripts/check". Then stop for Ethan before block C.
