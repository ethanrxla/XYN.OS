Effort: medium (block F, prompts 24 to 26)

# 26: Contracts for Codex 1's media crates

Branch: `codex/c1-contracts`, from 25's branch.

Write contracts from the code as built:

- `contracts/meter.md`
- `contracts/media.md` (import, export and waveform cache)
- `contracts/midi-file.md`
- `contracts/render.md` (plan format and report)
- `contracts/midi-sched.md`
- `contracts/test-signals.md`

Each covers: public types and calls, errors, limits and defaults, Big-O, what is real-time safe, and what isn't verified without an engine, device or listening test. List open questions for the architect, such as how the renderer and scheduler plug into the selected engine and the Control API's export job. Don't edit `contracts/control-api.md`.

Done when every public item in those crates appears in its contract, and `cargo test --workspace --locked` still passes.
