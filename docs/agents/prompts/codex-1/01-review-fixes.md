# 01: PR #3 review fixes

Branch: `codex/c1-review-fixes` (exists, has draft PR #5).

1. Snapshot size guard. `Session::execute` measures the staged project with `serde_json::to_vec(&staged)`, but `project.get` returns `serde_json::to_value(...)`, which widens f32 to f64 digits (`0.1` becomes `0.10000000149011612`). A project near the 1 MiB frame limit can be accepted and then never be readable. Use one serialization path for the guard and the response. Add a boundary test that fills a project with non-exact f32 parameter values and checks that every accepted state fits in a native `project.get` frame.
2. Track name length. The MCP schema advertises `maxLength: 128` (characters) but `validate_label` counts bytes. Count characters in both places and add a multibyte name test through MCP.

Done when: both tests fail before the fix and pass after.
