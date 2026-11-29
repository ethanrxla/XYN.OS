Effort: high (block B, prompts 16a, 16b, 17, 18 and 19)

# 19: Untrusted-input hardening (T19)

Branch: `codex/c2-hardening`, from 18's branch.

Property and corpus tests (stable Rust, `proptest` is already locked) that throw random and malformed input at every entry point that reads outside data:

- Socket framing and request JSON, including the new 15 to 18 routes.
- `project.open` with random, truncated, deeply nested, huge-array and unknown-field project files, and journal files from 16.
- The XynScript lexer, parser and planner.

Each must return a structured error without panicking, within a stated time and memory bound. Add explicit limits where one is missing (nesting depth, array lengths, string lengths) and document them in the contract. Keep a small regression corpus of any input that once failed under `tests/fixtures/hardening/`.

Done when: the property suites run in the normal test run with fixed seeds and a documented case count, every limit has a test at and just over the bound, and no panic is reachable from these inputs in the tests.
