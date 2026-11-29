Effort: xhigh (block C, prompt 08)

# 08: XynPatch route planner with feedback safety (docs/03-daw.md Patch, docs/05-audio.md XynTrace / XynPatch, T12)

Branch: `codex/c3-patch-plan`, from 04's branch (`codex/c3-plugin-scan`). First merge `origin/codex/c3-recall-ring` into each of `c3-recall-export`, `c3-trace-graph` and `c3-plugin-scan` in that order, and push, so the Recall drop-order fix (1ee13aa) and the chain 2 prompts reach the whole stack. Code goes in `crates/xyn-trace`.

Patch is the editing side of Trace. Given 03's graph and a list of proposed link changes, return either a validated plan or a structured error. It never touches PipeWire. A later adapter applies the plan.

- Typed ports: audio, MIDI and control never connect across types. Direction must be output to input. Channel counts and positions map by an explicit rule (mono to stereo duplicates, stereo to mono is refused unless the edit asks for a downmix), and every mismatch is named in the error.
- Feedback safety: refuse any edit that closes an instantaneous cycle, and name the cycle as a path of node and port IDs. A cycle is allowed only through an edge the edit marks as an explicit delay, as docs/05-audio.md says.
- Capture safety: refuse a link from a microphone, a communication stream (for example `media.role` = `Communication`) or an unknown source into a Recall capture node, unless the edit carries a consent marker for that exact stable source ID. Classify sources by stable properties, never by node IDs, which change.
- Batches are atomic. Validate the whole batch against the graph as it would be after the batch, then return the plan in the order it must be applied: removals before additions, with no moment where a cycle exists mid-plan.
- Applying a plan to a cloned graph gives a graph that 03's diff reports as exactly the planned change. Planning the same edit twice gives the same plan, and a link that already exists is a no-op, not an error.
- Cycle checks are incremental, not a full search per link. State the Big-O for single edits and batches.

Done when:

- Tests cover each rejection with its error path: type, direction, channels, cycle, delayed-edge exception, capture consent.
- Batch atomicity is tested: one bad link rejects the whole batch with no partial plan.
- Plan ordering, no-op links and plan application matching the diff are tested.
- A property test (proptest is already a test-only dependency) shows that no accepted plan ever leaves an instantaneous cycle in random graphs with random edits.

Fixtures are CC0-1.0 under `tests/fixtures/pipewire/`.
