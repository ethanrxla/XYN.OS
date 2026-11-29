Effort: high (block E3, prompt 27b)

# 27b: keep the old MCP feed when a replacement filter is rejected (#54)

Run this after 27a. Branch: fix on `codex/c2-events` (#54), one commit with its test, then merge forward in order: `codex/c2-agent-scopes`, `codex/c2-note-edits`, `codex/c2-scenes`, `codex/c2-bundle`. Push each. Never rebase or force-push. The test must fail before the fix and pass after.

Devin found a new issue in `crates/xyn-control/src/mcp.rs` (around line 267), in the filter replacement from 27a item 2 (commit d97f00e). Confirm it against the code first. If it's wrong, say why in the notes file and stop.

1. When a replacement subscription filter fails native validation (for example kinds `["history","history"]`, which returns INVALID_ARGUMENT), `call_tool` has already dropped the active subscription, so the client silently loses its original feed. Fix the order:
   - Try the new native subscription while the old pump stays alive.
   - Only if that hits the 16-subscriber cap, release the old slot and retry.
   - On success, stop the old pump before you acknowledge, then start the new one.
   - On a validation error, keep the old pump and return the error.
   - If the retry after releasing the slot fails, say in the notes file what the client gets, and make it an explicit error, never a silent loss.

Tests: a rejected replacement still receives an event on the original filter; a replacement at the cap still succeeds (keep 27a's test).

Done when: `scripts/check` passes on each branch you touched (or say in the notes file that Nix isn't available and which cargo tests you ran), and all five branches are merged forward and pushed. Then stop.
