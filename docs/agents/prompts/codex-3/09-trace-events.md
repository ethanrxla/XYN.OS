Effort: high (block D, prompts 09 to 12)

# 09: Live graph updates from registry events (T12)

Branch: `codex/c3-trace-events`, from 08's branch. Code in `crates/xyn-trace`.

## Review fix first (Devin on #31, branch `codex/c3-recall-export`)

Do this before 09's own work, unless `docs/agents/codex-3.md` already logs it. Fix it on `codex/c3-recall-export`, push, then merge it forward into `c3-trace-graph`, `c3-plugin-scan` and `c3-patch-plan`, and cut 09's branch after that. (It arrived after block C had started, so it lives here.)

Export preparation stalls capture drains (yellow; `export.rs` `ExportAccess::begin`). `begin` holds `&CaptureWorker` while it reserves and zeroes the whole snapshot (115.2 MB for five minutes of 48 kHz stereo), so the worker can't `drain` and `push` drops audio once the queue fills. Split it in two. A cheap planning step borrows the worker only to read the range, geometry, channels, rate and generation, and returns a plan that holds no borrow. A second step turns the plan into an `Export` with no worker at all: budget reservation, `try_reserve_exact` and zeroing. Keep the source and generation checks in `copy_next` so a ring cleared during preparation still fails with `Cleared`. Test: plan, then drain and push between planning and allocation (this must compile, which proves the borrow ended), then copy; and plan, clear, allocate, copy returns `Cleared`. Update contracts/recall.md.

Today 03 builds a graph from a whole `pw-dump`. Live Trace has to follow a stream of registry events instead. Add an event model for the PipeWire registry shapes that matter: global added and removed for nodes, ports, links and devices, and info or param changes. Apply events incrementally to the graph.

- Removing a node removes its ports and every link that touches them, so no link is ever left stale.
- Events can arrive out of order (a link before its ports, or a port before its node). Hold these in a bounded pending set, apply them when their parents arrive, and drop them with a counted warning when the set is full or the parent is removed.
- Each event updates the graph in O(1) amortized time, or O(degree) for removals. State the bound.
- Emit change notifications that 03's diff would agree with, so a UI can follow along without re-diffing the whole graph.
- Read recorded event logs as JSON lines. Size limits match 03's parser.

Done when:

- Replaying an event log ends in the same graph as parsing the matching final `pw-dump`, for each fixture.
- Tests cover: removing a node with live links, out-of-order arrival, a pending-set overflow, a parent removed while its children are pending, and replay matching diff output.
- A proptest shows that any event order of the same log converges to the same graph, or reports the same dropped count.

Hand-made fixtures are CC0-1.0.
