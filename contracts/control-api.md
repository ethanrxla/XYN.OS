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
