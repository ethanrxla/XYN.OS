Effort: high (block E3, prompt 27b)

# 27b: two MCP fixes on #54

Run this after 27a. Branch: fix on `codex/c2-events` (#54), one commit per item with its test, then merge forward in order: `codex/c2-agent-scopes`, `codex/c2-note-edits`, `codex/c2-scenes`, `codex/c2-bundle`. Push each. Never rebase or force-push. Each test must fail before its fix and pass after.

Devin found two new issues in `crates/xyn-control/src/mcp.rs`. Confirm each against the code first. If one is wrong, skip it and say why in the notes file. Do item 1 first.

1. (red) After a notification write times out, the worker drops the shared writer and exits, but `serve`'s request loop keeps reading and dispatches the next request (around lines 110-117). So an edit such as `xyn_project_undo` is applied with no acknowledgement. Make an output failure terminal for the request loop: wake or cancel the stdio reader, and check the terminal state before every dispatch. Test: keep stdin open after a forced notification write failure, and assert that a later edit never reaches the native service.

The second is in the filter replacement from 27a item 2 (commit d97f00e, around line 267).

2. When a replacement subscription filter fails native validation (for example kinds `["history","history"]`, which returns INVALID_ARGUMENT), `call_tool` has already dropped the active subscription, so the client silently loses its original feed. Fix the order:
   - Try the new native subscription while the old pump stays alive.
   - Only if that hits the 16-subscriber cap, release the old slot and retry.
   - On success, stop the old pump before you acknowledge, then start the new one.
   - On a validation error, keep the old pump and return the error.
   - If the retry after releasing the slot fails, say in the notes file what the client gets, and make it an explicit error, never a silent loss.

Tests for 2: a rejected replacement still receives an event on the original filter; a replacement at the cap still succeeds (keep 27a's test).

Done when: `scripts/check` passes on each branch you touched, both items are done or skipped with a reason, (or say in the notes file that Nix isn't available and which cargo tests you ran), and all five branches are merged forward and pushed. Then stop.
