Effort: medium (block B, prompts 15b, 18 and 19)

# 15b: Devin review fixes for PRs #13, #16, #17, #18, #19 and #20

Branch: stay on `codex/c1-xyn-cli` after 15a. Commit each fix with its test. Each test must fail before its fix and pass after.

1. Ratios at the range limit (PR #16, `manifests.rs` `parse_display`). `2.7:0.3` gives 9.000000000000002 in floating point, so it fails the Orbit compressor's 1 to 9 range, although `9:1` passes. Compare the terms against the bounds before dividing (`left <= max * right` and `left >= min * right`, using the decimal terms), with no blanket clamp. Test `2.7:0.3` and `9:1` (both accepted) and `9.1:1` (rejected).

2. Seek with a whole decimal tick (PR #13, `transport.rs` `TransportSeek`). The MCP schema says integer, which JSON Schema meets with `240.0`, but `u32` rejects it. Accept finite, non-negative, whole-valued numbers up to `u32::MAX` and convert after checking. Add an MCP test for `240.0` and keep the tests that reject `240.5` and out-of-range ticks.

3. Leading-dot ratio denominator (PR #17, `lexer.rs` `number`). `5:.5` lexes as Number, Colon, Number instead of one Ratio. Use the same number-start check for the colon denominator as for a standalone number, and keep the slash branch integer-only. Add a golden test for `5:.5` with its full span.

4. Note lookahead eats decimal subtraction (PR #17, `lexer.rs` `word`). `A-1.5` lexes as note `A-1` then `.5`, and the minus disappears. Before accepting a negative octave, check whether a dot and a digit follow; if so, roll back so it lexes as `A`, `-`, `1.5`. Test that, and that `Bb-1` and member access after a note still work.

5. Duration context leaks into nested calls (PR #18, `parser.rs` call arguments, around line 454). In `outer(duration=inner(scale=1/16))`, `scale` parses as a duration. Pass `false` for the duration flag when parsing a nested call's arguments. Test that `1/16` inside the inner call parses as division.

6. Quoted exact track names and UUIDs (PRs #19 and #20, `lowering.rs` `Planner::track` and `named_track`). docs/04-xynscript.md promises quoted exact names and UUIDs. Prompt 14 added a string branch, but it reuses the case-insensitive `named_track`, so `"Kick"` also matches `kick`, and UUIDs aren't tried. In the string branch, try the track ID first, then an exact, case-sensitive, unique name, and error on duplicates. Keep case-insensitive matching for bare identifiers only. Test `channel2.route("Drum bus")`, the quoted UUID form, tracks `Kick` and `kick` (each quoted name finds its own track), a quoted `"Kick"` when only `kick` exists (unknown track), and a duplicate exact name.

7. A v1 checkpoint whose project is a JSON array opens as an empty project (PR #20, Devin red, at eb2a169; `checkpoint.rs` `decode`, the `1 =>` arm from 15a). Serde's derived struct deserializer also takes positional arrays, so `{"schemaVersion":1,"project":[{},{}]}` decodes as empty tracks and routes, passes `validate_checkpoint`, and `project.open` replaces the active project and clears undo history. Fix: reject a project payload that isn't a JSON object with `LOAD_FAILED` before deserializing, for every schema version, and keep the direct decode so duplicate keys still fail. Test: create a track, open that file, and assert `LOAD_FAILED` with the revision, model, history and engine restore count unchanged; also an array payload at the current schema version.

Done when: each test fails before its fix and passes after, and fmt, clippy with `-D warnings`, and `cargo test --workspace --locked` pass. Log as chain 15b in `docs/agents/codex-1.md`, with `scripts/check` marked "pending: Claude runs scripts/check".
