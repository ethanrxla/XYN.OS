# Draft contract — Xyn Control API v0

Status: design draft to ratify in December before parallel integration. Transport local Unix socket with framed JSON-RPC candidate, or protobuf if team chooses. Version handshake, max message size, peer credentials, structured errors, per-user authorization. Socket in `$XDG_RUNTIME_DIR/xyn/` mode 0600. No public TCP listener. Engine adapter is private; no UI or TUI directly calls the selected engine or Sushi RPC.

## Objects

Project {id, schemaVersion, revision, tempoMap, tracks[], patterns[], clips[], scenes[], assets[], transport}; Track {id, name, source, fx[], outputId, sends[], gainDb, pan, mute, solo, arm, monitor}; FX {id, descriptorId, buildHash, stateRef, params, bypass, latencySamples}; Asset {hash, format, lengthSamples, sampleRate, path}; Event {sequence, revision, type, payload, timestampSamples?, tick?}. Stable IDs UUID, never display indexes; track aliases and slots resolve on control plane using current revision.

## Command envelope (illustrative)

```json
{"apiVersion":1,"requestId":"req-42","expectedRevision":17,"command":"fx.add","args":{"trackId":"track-uuid","pluginId":"registry:eggplant","slot":1},"transactionId":"tx-7"}
```

Result `{requestId, status: accepted|applied|failed, revision, result?, error?}`. Accepted async operations yield completion event; GUI must not show success until applied. Error codes: INVALID_ARGUMENT, NOT_FOUND, AMBIGUOUS, REVISION_CONFLICT, UNSUPPORTED, PERMISSION_DENIED, RT_BUSY, LOAD_FAILED, RESOURCE_LIMIT, IO_ERROR. Commands idempotent by request ID within bounded session; conflict returns latest revision; clients refresh rather than replay destructive actions blindly. Snapshot and delta events with monotonically increasing sequence; on reconnect fetch full snapshot or replay from last sequence if available. Coalesce meters/progress; never flood command queue. RT command completion reports actual sample boundary when known. Recording and export have job IDs, cancellation and explicit non-undoable side effects.

## Methods and tests

| Command | Expected behavior |
|---|---|
| project.get/save/open | validated state and atomic save; path trust checks |
| track.create/clone/remove/set | stable IDs; clone independent FX, assets shared; deletion undoable |
| fx.add/remove/move/setParam/bypass | validate descriptor, index, units; prepare off RT, atomic apply |
| route.connect/disconnect | typed ports, graph validation, no instantaneous cycles |
| transport.play/stop/record/seek | confirmed engine state; safe stop and recording journal |
| pattern.setSteps/setNotes; clip.place | deterministic musical timing, valid references |
| undo/redo | transaction-level mutation, new edit clears redo |
| recall.list/preview/export | only authorized streams, explicit save, bounded history |
| lab.register/validate/compare | isolated job, artifact hash, results and logs |
| audio.preset.set; trace.snapshot | optional audio-only settings preset; defer disruptive changes, preserve project; truthful device and graph stats |

Batch operations stage all reversible changes, validate and commit as one revision; if any validation/load fails, revert staged state and preserve live graph. Side effects (record, export, external file write) must not occur inside reversible atomic batch. `expectedRevision` handles concurrent GUI/terminal operations. Tests: duplicate ID, stale revision, plugin ambiguity, cancellation, graph cycles, undo/redo and save/reopen, engine restart, GUI/CLI parity, bounded message size and unauthorized access. Ratify engine capabilities and protocol schema before implementation. No implemented endpoint is implied by this file.

Rust typed command/event structures are the implementation default; wire schema stays language-neutral and versioned. All clients, including Ratatui TUI, use the same snapshot/delta, command IDs and undo semantics. No Rust ABI across process boundaries; use versioned IPC or narrow reviewed C ABI.

## Implemented v1 preview

`xyn-control` provides the single-writer session, Unix transport and MCP stdio bridge. The route set below is the implemented draft. The wider method table above describes the target contract.

| Route | Arguments and result |
|---|---|
| `project.get` | Empty arguments. Returns the session ID and the in-memory tracks and routes keyed by ID, with the revision in the response envelope. Each track has an `effectChain` list of instance IDs in processing order. |
| `events.since` | `sessionId`, `afterRevision`. Replays up to 64 applied edits after the cursor, or returns `resetRequired`. |
| `project.save` | Empty arguments. Atomically replaces the host-configured checkpoint and retains the current revision. |
| `project.open` | Empty arguments. Validates and restores the host-configured checkpoint, advances the revision, and starts a new replay session. |
| `track.remove` | `trackId`. Remove the track and its effects after disconnecting all incoming and outgoing routes. |
| `track.create` | `trackId`, `name`. Creates a track with unity gain and recording disarmed. |
| `track.set` | `trackId` and one or both of `arm`, `gainDb`. |
| `fx.add` | `trackId`, `instanceId`, `pluginId`. Creates one plugin instance owned by the named track. Optional zero-based `slot` inserts at that position. The default appends. |
| `fx.move` | `trackId`, `instanceId`, `slot`. Moves an instance to a zero-based position in the resulting chain. |
| `fx.bypass` | `trackId`, `instanceId`, `bypass`. Sets the bypass state and preserves the instance, parameters, order and routes. |
| `fx.remove` | `trackId`, `instanceId`. Disconnect all plugin input and sidechain routes targeting the instance first. |
| `fx.parameters` | `trackId`, `instanceId`. Returns the adapter's list of `parameterId` and `name` pairs for that instance. |
| `fx.setParam` | `trackId`, `instanceId`, `parameterId`, normalized `value` from 0 through 1. |
| `route.connect` | `routeId`, `source`, `destination`. A source is a `device` or `track` port. A destination is a `track`, `plugin`, or `sidechain` port. All carry `channel`; plugin and sidechain ports also carry `instanceId` and `bus`. |
| `route.disconnect` | `routeId`. Removes one connection. |

Clients supply canonical lowercase UUIDs for tracks, instances and routes. A plugin instance can accept multiple routes on distinct inputs. An instance on a different track has its own ID and parameter state. The engine adapter validates available devices, descriptors, parameter IDs and bus/channel bounds. The session validates ownership and rejects track cycles, including cycles through sidechains.

A mutation can supply `expectedRevision`. A stale revision returns `REVISION_CONFLICT` with the current revision. The session remembers the last 128 mutation receipts. A caller can retry a lost response using the same request ID and identical request; if a transient failure needs another execution, send a new request ID after refreshing state. Transactions and push subscriptions are pending. On reconnect, send the last observed `sessionId` and revision to `events.since`. Events carry the applied revision, request ID, route name and arguments. A stale, future, or mismatched cursor yields `resetRequired: true`; fetch `project.get` for a fresh cursor. Checkpoint restore invalidates all older cursors.

### Project checkpoint

The host enables save/open with `Session::with_project_file`, using an absolute file path in an existing trusted directory. The server accepts that one path. Save writes a mode 0600 temporary file, syncs it and renames it over the checkpoint in the same directory. This draft schema stores the control model: track names, gain and arm state, ordered effects, normalized parameter values, bypass and routes. Assets, timeline content and opaque plugin state remain outside the checkpoint.

Open validates the schema and reconstructs the model through the live command validators. The adapter implements `EngineControl::restore_project` to atomically replace its graph using ordered commands for an empty project. A rejected restore leaves the current project, revision and replay cursor intact. Adapters without restore support return `UNSUPPORTED`.

### Transport and integration

The native service uses `LocalListener::bind` with a private runtime directory, normally `$XDG_RUNTIME_DIR/xyn`. It binds `control.sock` with mode 0600 inside the mode 0700 directory. Run the accept loop on the control side and call `serve_client` with the stream and a single `Session<Engine>`. A connection carries one request and one response. Each frame has a four-byte unsigned big-endian payload length followed by UTF-8 JSON, with a 1 MiB payload limit.

The adapter implements `EngineControl`. Application must be atomic from the session's perspective. Only acknowledge a mutation after the adapter has applied it. An adapter error must guarantee the command cannot apply later. For callback-bound changes, prepare resources on the control side and pass fixed-size, `Copy` commands and acknowledgments through the preallocated `rt::channel`. The audio endpoint processes at most one command per call in O(1) queue work. A full acknowledgment queue leaves the command pending. The adapter owns any pool of prepared graph resources and reclaims them off the audio thread.

Run `xyn-control-mcp [/absolute/path/to/control.sock]` as a local MCP stdio subprocess after starting the native service. It speaks MCP 2025-06-18 and maps tool calls to the same native routes. Tool names prefix the route with `xyn_` and replace dots with underscores, for example `xyn_fx_setParam`. Mutating tools accept optional `expectedRevision` and `requestId`. Native and MCP clients share the same revision. This preview ships only Unix socket and stdio transports. A non-local transport would require explicit configuration and token authentication.

This branch tests against a mock adapter. A production engine or RXLA MCP adapter supplies device, plugin and audio behavior. Creating a track called “Dusty snare” and configuring an effect exercises the control workflow. Rendering or recording audio requires that adapter.

### Dependency provenance

`rtrb` 0.3.6 provides the bounded SPSC queue. Its crate manifest declares MIT OR Apache-2.0. The MIT option is compatible with AGPL-3.0-or-later. The registry checksum is pinned in `Cargo.lock`. [Upstream source](https://github.com/mgeier/rtrb)
