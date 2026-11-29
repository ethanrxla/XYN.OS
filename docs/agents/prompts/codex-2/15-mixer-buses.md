Effort: xhigh (block A, prompts 15 and 16)

# 15: Buses, sends and graph latency (T07, T10 model half)

Branch: `codex/c2-mixer-buses` (already exists, from 14's branch).

Today a project has tracks and routes only. Add the mixer graph from docs/03-daw.md and docs/05-audio.md:

- Track kinds: audio/instrument, bus and one master. `bus.create`, and a master that exists in every project and can't be removed.
- `send.add`, `send.set`, `send.remove`: pre- or post-fader, gain in dB, target a bus. Sends and sidechain routes take part in one graph with normal routes.
- Reject any edit that would create a cycle across routes, sends and sidechains, with a structured error naming the path. No partial mutation.
- Path latency: each plugin instance reports a latency in samples (mock engine supplies it; add an `EngineControl` query or extend the acknowledgment, and update the contract). Compute each track's path latency to the master and the compensation delay every branch needs to align, and expose both in `project.get`. Recompute when a latency or the graph changes.
- All edits are undoable, work in transactions and save with a schema bump and migration test.

Done when: tests cover a bus with two sends, pre versus post fader, every cycle rejection (direct, through a send, through a sidechain), compensation values for a three-branch graph with different plugin latencies, latency change recomputation, undo and save/reopen. Document the Big-O of the cycle check and the latency pass.
