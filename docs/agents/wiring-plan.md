# Wiring the DAOS end to end: status and task list

Snapshot 30 Nov 2026, 01:45 UTC. Read-only review of every `codex/*` branch and open PR against `main`
(`78e39f4`). [status.md](../status.md) stays the record of what was run; this file proposes the next
chains. Nothing here has been run on hardware or in the VM.

## Where XynOS is

The libraries are ahead of the roadmap and the integration is behind it. On `main` plus the open stacks
there is a project model, Control API, journal, undo, XynScript, CLI, TUI, scenes, bundles, an offline
renderer, a sampler, a crash-safe take writer, slicing, metering, Recall, Trace, a sandboxed plugin
scanner and Plugin Lab, each with its own tests (the Codex 1 tip reports 236 workspace tests, the Codex 2 tip 196). What does not exist is a single
path that turns a project into sound:

- `EngineControl` is implemented only by mocks. No crate talks to Maolan, PipeWire or a plugin.
- No per-user daemon. `xyn-control` is a library plus an MCP bridge binary; nothing runs as a service.
- The model to `RenderPlan` adapter was deliberately deferred until both sides merged.
- Trace reads saved `pw-dump` files and Recall has no live tap; both are fixture-only.
- ADR 004 (engine) is due 15 Dec and not written. The 0.1 milestone (Dec) needs audible audio, a native
  plugin editor and the CLI driving it.

So the priority for the next chains is the first audible path:
`xyn` CLI or shell → per-user daemon → Maolan adapter → PipeWire → back as events and meters,
proven by a VM test that captures the output.

## State of each Codex branch

### Codex 1 (media, render, sampler, take, MIDI scheduling)

- Done: chains 1 to 3, and chain 4 blocks H and I (prompts 28 to 33: take writer, sampler, live
  waveform, slices, sampler in the renderer, loop/tail/stems export). Last run: 236 tests pass.
- Next: block J (34 metronome and count-in, 35 benchmarks, 36 contracts), not started.
- Open PRs: #38 (media fixes, onto `main`), and the stack #39 → #40 → #41 → #51 → #52 → #53.
  #53 has no CI result.
- Pushed with no PR yet (six branches, stacked on `c1-contracts`): `c1-take`, `c1-sampler`,
  `c1-live-waveform`, `c1-slices`, `c1-render-sampler`, `c1-render-stems`.
- Stale: `c1-control-api` (one commit from 28 Nov, 178 behind; checkpoints have since landed on `main`,
  so it looks superseded). `c1-xyn-cli` now only carries prompt files and is 123 behind `main`.

### Codex 2 (model, protocol, control, script, CLI, TUI)

- Done: chain 2 blocks D to E3 (22 to 27b: event stream, agent scopes, note edits, scenes, bundles,
  two rounds of review fixes). Last run: 196 tests pass.
- Next: block F (28 action registry, 29 loop region and markers, 30 TUI editors), not started.
- Open PRs: #36 → #37 → #54 → #55 → #56 → #57 → #58. CI on #58 is green.
- The prompt branch `c2-chain-2` is 55 behind `main` and its block table still says E2 "running".

### Codex 3 (Recall, Trace, plugin scanner, Plugin Lab)

- Done: all of chain 3 (blocks F to H and G2 to G6). 20e landed at 01:39 UTC today. It needs a new chain.
- Open PRs: one 23-deep stack, #31 → #32 → #33 → #42 … #50 → #59 … #69. #69 was pushed minutes ago.
- Sandbox decisions, answered by Ethan on 30 Nov 2026 (02:11 UTC): **S1 yes**, scanner and validator
  workers run in their own PID namespace with a trusted init and reaper, the supervisor stays outside it,
  and process isolation is reported separately. **S2 yes**, a scan is refused with a typed failure
  before the tool runs when the network and process-group filter (seccomp) cannot be installed; an
  unsupported kernel means no scans until the deployment supports it.

### Merge health

Every stack bottom (#31, #36, #38, #39) and every stack tip merges cleanly into `main`. The Codex 1
tip conflicts with the Codex 2 and Codex 3 tips only in `Cargo.lock`. 38 PRs are open in total,
including the design thread's #30 and the SoundCraft review #34.

## Task list per branch

Model picks: **Opus** for new architecture, real-time and lock-free code, process and crash boundaries,
security, and anything that crosses two owners' crates. **Sonnet** for work that follows an existing
pattern: routes and schema bumps with migration tests, CLI and script parity, contracts, fixtures,
benchmarks, and review-fix lists with a clear repro. Each line says who should own it.

### 0. Integration (Claude, outside `crates/`) — do first

| # | Task | Model |
|---|---|---|
| I-1 | Open the six missing Codex 1 PRs; merge the three stacks bottom up, resolving `Cargo.lock` | Sonnet |
| I-2 | Write ADR 004 (Maolan with the three patches) with the spike evidence; open the patches upstream | Opus |
| I-3 | New crate `xyn-engine-maolan`: `EngineControl` over pinned Maolan (tracks, gain/mute, transport, plugin insert, offline bounce) | Opus xhigh |
| I-4 | Nix module: systemd user services for the daemon and engine, plugin search paths (VST3/LV2/CLAP) | Opus |
| I-5 | VM test `daos-smoke`: `xyn` creates a track, plays a generated tone, test captures it from PipeWire | Opus |

### Codex 2 — chain 3 "the daemon and the API the shell needs"

Run current block F first (28 Sonnet, 29 Sonnet, 30 Opus because it is event-driven UI state).

| # | Task | Model |
|---|---|---|
| W2-1 | `xynd`: per-user daemon hosting `Session`, socket and MCP, journal, writer lock, crash recovery on start, clean shutdown | Opus xhigh |
| W2-2 | Engine process boundary: run the adapter out of process behind a small IPC so an engine crash does not lose the project; reconnect and replay | Opus xhigh |
| W2-3 | Model → `RenderPlan` adapter and `project.bounce` / `render.export` / `render.stems` routes over Codex 1's renderer | Opus |
| W2-4 | Gaps from `docs/design/08-tracks.md`: solo, pan, input monitor, track colour, order, height, fold, bus vs return, track main output, insert mix; plus item 11, which Ethan asked for in full: phase invert (both channels), swap L/R, stereo separation from -1 to 1 (proposed `side *= 1 - amount`: 1 is mono, 0 untouched, -1 twice as wide), and a track FX-off switch that holds every insert without touching each insert's own bypass flag. The engine defines where these sit in the signal path | Sonnet |
| W2-5 | Move or copy a plug-in with its state; patterns that play several tracks | Opus |
| W2-6 | Meter stream: latest-value meter frames on `events.subscribe` at UI rate, tap point per track | Opus |
| W2-7 | Routes for Codex 3's libraries: `recall.*`, `trace.graph`, `patch.destinations`, `plugin.scan`, `lab.*` | Sonnet |
| W2-8 | CLI, XynScript and TUI parity for W2-3 to W2-7, contracts update | Sonnet |

### Codex 1 — chain 5 "the real-time pieces the engine calls"

Run current block J first (34 Opus because the click is real-time, 35 and 36 Sonnet).

| # | Task | Model |
|---|---|---|
| W1-1 | Engine-neutral block API: one per-block call for sampler, MIDI scheduler, meter taps and take writer that the Maolan adapter hosts; no-alloc tests | Opus xhigh |
| W1-2 | Meter taps on the audio side feeding W2-6 through a lock-free ring | Opus |
| W1-3 | Record path: `transport.record` → take writer → `asset.register` → `clip.place` in one transaction, salvage on daemon start | Opus |
| W1-4 | Render parity harness: same project through `xyn-render` and the engine's offline bounce, null test within a stated tolerance | Opus |
| W1-5 | Sampler as an instrument track the engine can host (zones, pattern notes from W2 note edits) | Sonnet |
| W1-6 | Fixtures and benchmarks for the integrated path; contracts | Sonnet |

### Codex 3 — chain 4 "live PipeWire"

S1 and S2 are approved (see above), so W3-5 can start with the rest.

| # | Task | Model |
|---|---|---|
| W3-1 | Live Trace: a PipeWire registry observer (or `pw-dump --monitor` child) feeding the existing graph model | Opus |
| W3-2 | Live Recall tap: opt-in PipeWire capture stream into the ring, consent checks unchanged | Opus |
| W3-3 | Patch apply: turn a validated patch plan into link changes with rollback and a dry run | Opus |
| W3-4 | Scanner on NixOS: read plugin paths from the Nix profile, write the registry the daemon loads, back `has_plugin_descriptor` | Sonnet |
| W3-5 | Scanner as a standalone sandboxed helper binary, with S1 (PID namespace and reaper) and S2 (refuse the scan when seccomp setup fails), plus lifecycle and injected-failure tests | Opus |
| W3-6 | VM fixtures: record real `pw-dump` and `pw-top` output from the VM test (Claude runs), contracts | Sonnet |

## Order

1. I-1 (merge), then I-2 and I-3 in parallel with Codex 2's block F and Codex 1's block J.
2. W2-1 and W1-1 next; they define the two seams the adapter plugs into.
3. I-4 and I-5 as soon as I-3 and W2-1 exist: that VM test is the first end-to-end evidence.
4. Then W2-3 to W2-6, W1-2 to W1-4 and W3-1 to W3-3, which the design thread wires into the shell.

No VM or hardware test was run for this review.
