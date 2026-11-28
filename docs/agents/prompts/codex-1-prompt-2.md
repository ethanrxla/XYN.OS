You are Codex 1 on XYN OS, picking up after the Control API v1 preview (PR #3, merged into main on 28 Nov 2026). Your first prompt still applies: project goal, scope, engineering rules, agent-memory notes and "never push to main, never merge". This prompt adds your next work queue and how to handle the blockers you hit.

If Codex 1 runs out of limits, Codex 2 continues from this same file. Whoever picks it up reads docs/agents/codex-1.md and agent memory first, takes the next unfinished package, and records progress in that notes file.

START
1. Fetch, then check out codex/c1-review-fixes. It already exists, cut from main, holding this prompt at docs/agents/prompts/codex-1-prompt-2.md, with a draft PR open for it. Read docs/agents/codex-1.md, contracts/control-api.md, docs/04-xynscript.md (built-in API and "Programming and data structures"), docs/10-verification.md (T06, T07, T19, T26) and docs/13-rust-tui.md (real-time rules).
2. Use one branch per work package, named codex/c1-<slug>. Do P1 on codex/c1-review-fixes; cut each later package's branch from the latest main. Keep each one small enough to review in one sitting. Prompts for you are committed under docs/agents/prompts/ on your branch; treat the newest one there as current.

BLOCKERS: HOW TO WORK AROUND THEM
- No engine selected yet. The Maolan spike (PR #4) is waiting on Ethan, and the engine decision (ADR 004) follows it. Do not integrate any engine and do not depend on the spike branch. Keep everything behind the existing engine trait, tested with the mock engine. If the trait needs to change, change it and note why in the notes file.
- No authorized RXLA test build. Do not try to obtain, download or imitate RXLA binaries. Model RXLA parameters with an open test manifest fixture (made-up plugin, stable parameter IDs, units, ranges) under tests/fixtures/, licensed CC0-1.0 like the other fixtures. Keep open RXLA questions in the notes file for Ethan.
- No Nix in Codex Cloud. Run cargo fmt --check, cargo clippy --workspace --all-targets -- -D warnings and cargo test --workspace --locked yourself. Report the Nix-only checks (scripts/check, lint, VM tests) as "pending: Claude runs scripts/check". Never claim they passed.
- Draft PRs cannot be opened from Codex Cloud (api.github.com is blocked). Push the branch, then stop and report the branch name and head commit. Ethan passes it to the Claude XYN OS thread, which runs scripts/check on it and opens the draft PR. Do not retry api.github.com or look for another route to it.

WORK QUEUE (in order; finish, push and report each before starting the next)

P1. Review fixes from PR #3 (branch codex/c1-review-fixes)
  a. Snapshot size guard: Session::execute measures the staged project with serde_json::to_vec(&staged), but project.get returns serde_json::to_value(...), which widens f32 to f64 digits (0.1 becomes 0.10000000149011612). A project near the 1 MiB frame limit can be accepted and then never be readable. Use one serialization path for both the guard and the response. Add a boundary test that fills a project with non-exact f32 parameter values and checks that every accepted state fits in a native project.get frame.
  b. Track name length: the MCP schema advertises maxLength 128 (characters) but validate_label counts bytes. Pick one unit (characters, matching JSON Schema), apply it in both the schema and the validator, and add a multibyte name test through MCP.

P2. Transactions and undo/redo (LANG-01, DAW-04, T06, T07)
  - Implement transaction_id: a multi-command transaction applies all-or-nothing, with no partial mutation and one revision bump. Validate fully against a staged copy before anything reaches the engine adapter.
  - Undo/redo as a bounded stack of reversible command records. A new edit clears redo. Coalesce repeated gain or parameter sets on the same target within one gesture. Add the routes project.undo and project.redo, and expose undo/redo depth in project.get.
  - Add channel clone (new track and instance IDs, copied state, existing bus links kept) and "clone except" (copy without named instances), matching docs/04 semantics. T06 is the acceptance test: the original stays unchanged, the copy's IDs are unique, and undo/redo restores both.
  - State the Big-O of each operation in doc comments.

P3. Test hardening (T07, T19, T26)
  - Property tests (proptest): random command sequences against the mock engine never leave a partial mutation, never accept a routing cycle, and keep revision numbers monotonic.
  - Malformed-input tests for the Unix frame decoder and the MCP bridge: oversized, truncated and invalid JSON, wrong types, unknown routes. Each must give a bounded structured error and keep the session usable. Use proptest on stable Rust. cargo-fuzz needs nightly, so leave it out.
  - Real-time boundary test (T26): prove that the control-to-audio SPSC handoff and the audio-side drain do not allocate or block, and that queue overflow follows the documented policy. Workspace code forbids unsafe, so use a vetted allocation-counting crate as a dev-dependency (for example assert_no_alloc or allocation-counter), and record its licence in the notes file.
  - Command latency benchmark: a criterion bench from request parse to acknowledged apply against the mock engine. Report p50, p95 and p99 against the 50 ms p95 guideline as mock-only numbers, not engine numbers.

P4. XynScript L1, only if P1 to P3 are done (new crate xyn-script)
  - Lexer, parser and AST with source spans, per the simplified EBNF in docs/04, plus typed units (db, Hz/kHz, ms/s, st, %, bars, beats, samples, ratios like 5:1, note names, 1/16 in duration context). Reject NaN, unit mismatches and ambiguous aliases with positioned errors.
  - Use a hand-written Pratt parser or a small, well-known parser crate with a compatible licence. No interpreter yet. Lowering to Control API commands is L2 and comes later.
  - Add golden tests: source text to expected AST, and error position for bad input.

REPORT FORMAT (end of each package, in the notes file and in your reply to Ethan)
- Branch, head commit, files touched.
- Checks run here, with actual output: fmt, clippy, tests (count).
- Pending: Nix scripts/check (Claude), anything not exercised.
- Open questions for Ethan, and any change to the engine trait or the API contract (also update contracts/control-api.md).

STOP AND ASK ETHAN BEFORE
Anything outside xyn-protocol, xyn-control, xyn-script, tests/fixtures/, contracts/ and your notes file; a new dependency with a licence you are unsure of; any paid service; anything on his PC.
