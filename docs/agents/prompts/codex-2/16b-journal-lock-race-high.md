Effort: high (block B, prompts 16a, 16b, 17, 18 and 19)

# 16b: writer lock survives drop when another thread spawns a process

Branch: `codex/c2-journal`, right after 16a. Do this before 17.

`scripts/check` fails on `codex/c2-journal` at 2965cfc: `crash_after_checkpoint_rename_cannot_reapply_the_old_journal` gets `PROJECT_LOCKED` when it reopens the project after `drop(writer)`. It is a race, not a sandbox quirk. With the default parallel test threads it failed 2 times in 60 runs outside Nix too, and 0 times in 30 with `--test-threads=1`.

Cause: `crash_replays_a_validated_prefix_and_requires_explicit_takeover` spawns the test binary. Between fork and exec, the child holds copies of every descriptor in the process, including another test's lock file (CLOEXEC only closes them at exec). A `flock` lock belongs to the open file description, so closing our descriptor in `WriterLock::drop` doesn't release it while the child's copy exists. Any host that spawns processes (plugin scans, exports) would hit the same thing on close then reopen.

Fix: in `WriterLock::drop`, after clearing the marker, call `flock(&self.0, FlockOperation::Unlock)`. Unlocking acts on the open file description, so it releases the lock even while a forked child still holds a copy. Claude tried exactly this on 2965cfc: 0 failures in 200 parallel runs.

Test: add a regression test that holds a forked child mid-spawn, or loop open, drop and reopen while another thread spawns `true` in a tight loop for a bounded time, and asserts every reopen succeeds. Keep it under a second.

Done when: the new test fails without the fix and passes with it, the journal tests pass 100 times in a row with parallel threads, and fmt, clippy with `-D warnings`, and `cargo test --workspace --locked` pass. Log as chain 16b in `docs/agents/codex-2.md`, with `scripts/check` marked "pending: Claude runs scripts/check".
