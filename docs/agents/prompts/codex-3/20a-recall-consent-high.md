Effort: high (block G2, prompt 20a)

# 20a: Recall stops listening on time (two #45 findings, Ethan's decision)

Branch: `codex/c3-recall-consent`, cut from 20's branch (`codex/c3-trace-stats`), so the fix sits at the stack tip. One commit per item with its test. Push. Never rebase or force-push. Code in `crates/xyn-recall`. Line numbers are at `codex/c3-review-fixes` b3bfbdd.

Ethan decided (2026-11-29) that both must be fixed in code, not only documented. Revocation and expiry decide when Recall stops capturing and what it may publish, so these outrank convenience.

1. Revoke waits on a stuck file save. `export.rs:362-373` holds `publication_guard()` (the audit mutex, `policy.rs:106-109`) across `fs::rename`. `GrantHandle::revoke` (`policy.rs:155-161`) takes the same mutex before it stores the deadline, so while a rename is stuck (slow or hung filesystem) the deadline stays open and the callback keeps capturing. Fix: `revoke` stores `deadline = 0` (Release) and advances the tick before taking any lock, so the next callback stops capturing no matter what publication is doing. The audit entry is appended afterwards. Publication must not hold the audit mutex across a filesystem call; give it its own ordering (a separate publication mutex, or the re-check in item 2).
2. A grant can expire between the check and the rename. `publication_guard` checks `allowed()` once, then the rename runs while the callback tick moves past the deadline. Fix: after the rename returns, check `allowed()` again. If revoke or expiry happened before the rename completed, remove the published file, sync the directory, append an audit entry for the withdrawn publication, and return `ExportError::PermissionDenied`. If you find a safer equivalent (for example publishing only when the deadline is far enough past `now`), use it only if it gives the same guarantee and you say why in the doc comment.

Tests (each fails before its fix):
- Revoke while a rename is blocked: add a test hook that blocks inside the rename step (like the existing `before_rename` hook at `export.rs:317`, but inside the guarded section). From another thread, `revoke` returns within a bounded time, and the next callback captures nothing.
- Expiry during a blocked rename: grant with a deadline, block the rename, advance the callback tick past the deadline, release. The export returns `PermissionDenied`, the target file does not exist, and the audit shows the withdrawn publication.
- Existing revoke-before-rename and grant tests still pass.

Update `contracts/recall.md` (or wherever 07 documents consent ordering) with the new guarantee: revoke takes effect at the next callback without waiting on I/O, and nothing stays published if consent ended before its rename completed.

Done when the tests pass, the branch is pushed, and the notes file logs the commits. Block H (21) is cut from this branch.
