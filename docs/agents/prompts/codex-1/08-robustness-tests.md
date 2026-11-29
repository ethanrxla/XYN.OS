# 08: Property and malformed-input tests (T07, T19)

Branch: `codex/c1-robustness`, from 07's branch.

1. Property tests with proptest: random command sequences against the mock never leave a partial mutation, never accept a routing cycle, keep revisions monotonic, and undo-all returns to the initial snapshot.
2. Malformed input for the Unix frame decoder and the MCP bridge: oversized frames, truncated frames, invalid JSON, wrong types, unknown routes, deep nesting. Each gives a bounded structured error and leaves the service usable for the next request. Use proptest on stable Rust; skip cargo-fuzz (nightly).

Done when: both suites run in `cargo test` within a reasonable time budget (document case counts) and any bug they find is fixed in this branch with a regression test.
