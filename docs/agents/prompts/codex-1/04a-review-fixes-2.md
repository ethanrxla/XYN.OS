# 04a: PR #6 and #7 review fixes

Branch: stay on `codex/c1-clone` (draft PR #8). Do this before 05, then branch 05 from here.

1. Indexed errors for malformed transaction edits (PR #6). `Transaction.commands` is `Vec<TransactionCommand>`, so an edit with no `command`, or a non-string `command`, fails inside `Command::decode` and the client gets `missing field command` with no index. The contract promises `command[N]: ...` for per-edit failures. Decode `commands` as a list of raw JSON values, deserialize each `TransactionCommand` inside the staging loop, and wrap that error with `indexed_error`. Keep the count and empty-list checks working. Test: two valid edits followed by `{"args": {}}` returns `command[2]: ...` and leaves the project unchanged.
2. `track.set` gesture schema (PR #7). The MCP schema lets `gestureId` go with `arm`, but `Project::apply` rejects that, so a schema-valid call fails. Make the schema require `gainDb` and forbid `arm` when `gestureId` is present, still allowing `arm` plus `gainDb` with no gesture. Test through MCP `tools/list` that the schema says so, and that the native rejection is unchanged.
3. `transactionId` length (PR #6, nit). The MCP schema bounds it at 128 characters, the server at 128 bytes. Count characters in both, like track names in 01.

Done when: each test fails before its fix and passes after. Log it in `docs/agents/codex-1.md` as chain 04a.
