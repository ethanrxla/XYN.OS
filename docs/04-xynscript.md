# 04 — XynScript language design

## Purpose

An optional musical command language and programmable project interface, not shell replacement. It controls the entire studio: audio, MIDI, parameters, mixing, routing, testing and arrangement. REPL dock, system terminal `xyn` client and script files share one interpreter and API. Prefer short operations and completion over boilerplate. All examples below describe intended behavior, not executable commands today.

## Core syntax and semantic rules

```
channel2 = sample("kick.wav").insert(eggplant)
channel2.route(mixer[8])
mixer[8].fx.add(coconut)
mixer[8].fx.remove(coconut)
channel2.fx[8].replace(eggplant) # slot must exist
channel2.compress(threshold=-24db, ratio=5:1, mix=100%)
channel3 = channel2
channel4 = channel2.except(coconut)
channel5 = link(channel2)
selected.fx.add(eggplant)
```

`sample("kick.wav")` resolves approved project/library asset path; support a file-picker/auto-completion alias instead of requiring unquoted `kick.wav` (dot is member access). `insert(...)` appends independent plugin instances and returns receiver for chaining. `route(mixer[8])` links channel output to another strip; its FX affect all routed sources. For `channel3 = channel2`, assignment into a reserved channel binding creates independent track copy with new UUID, plugin instance IDs, copied state and local automation, shared immutable sample assets and existing bus connections; it does NOT duplicate a physical input recording or shared bus. Existing target requires confirmation or explicit replace. `link(...)` creates explicit linked configuration/clip reference, not a second live DSP owner; define link kind (`link(pattern)` P0; linked track config P1). For ordinary variables, use `let ref = channel2` for reference, `clone(channel2)` for independent copy. `.except(coconut)` returns staged copy minus matching instances; if duplicate name matches, error or use `all=true`. `fx.remove()` mutates target; remove automation for deleted parameters only with transaction/undo; no silent discard. `fx[8]` is 1-based slot and distinct from `mixer[8]`. Names case-insensitive aliases only if unique; quoted exact names and UUID resolution available.

### Typed units

Numbers dimensioned by suffix: dB (`-24db`, amplitude gain or dBFS as declared by parameter), Hz/kHz, ms/s, semitones `st`, `%`, `bars`, `beats`, `samples`; ratio `5:1`, note duration `1/16` in musical context, notes `F#2`, key `F#minor`. Normalize internally; reject dimension mismatches, NaN, out-of-range values and ambiguous aliases. `range` is not mix: compression range limits gain reduction where supported and is typically dB; `range=100` is invalid unless manifest defines unitless parameter. `mix=100%` is wet/dry. Pan -100% to +100%, volume dB, gain staging engine defined. Explicit division `a / b` versus note duration context; grammar must avoid ambiguous `1/16` arithmetic. Ratios valid positive; tempo >0 within engine limits. No silent clamping except explicitly documented UI mapping.

### Proposed grammar (simplified EBNF)

```ebnf
program    = { statement, ( newline | ";" ) } ;
statement  = assignment | letDecl | expr | forStmt | ifStmt | funcDecl ;
assignment = lvalue, ( "=" | "+=" | "-=" ), expr ;
letDecl    = "let", identifier, "=", expr ;
expr       = primary, { postfix }, { binaryOp, primary, { postfix } } ;
postfix    = ".", identifier | "[", expr, "]" | "(", [ args ], ")" ;
args       = arg, { ",", arg } ;
arg        = [ identifier, "=" ], expr ;
primary    = literal | identifier | "(", expr, ")" | list ;
literal    = string | number | unitNumber | ratio | note | bool ;
```

Actual parser must implement precedence, unary negation, comments, escaped strings, multi-line continuation, bounded loops and AST source spans. `for/if/function` P1; no `eval`, arbitrary OS exec, network/file access by default. Rhai is a candidate interpreter for object registration and evaluation, not guaranteed to parse this grammar; prototype custom tokenizer/unit parsing, or use a small Rust Pratt parser (e.g. hand-written or parser library). Strudel/TidalCycles inspire compact patterns; do not import JS/Haskell runtime unless justified. See catalogue.

## Built-in API (P0 unless marked)

| Object | Operations |
|---|---|
| project | open/save, bpm, key, tempo, list tracks, inspect, undo/redo |
| transport | play, stop, record, loop, seek; `schedule` P1 |
| track/channel | volume/pan/mute/solo, source, route/send, insert, compress/eq, clone, except, inspect, steps, notes |
| fx chain | list/add/remove/replace/move/swap/bypass; filter/reverse P1 |
| plugin instance | id, name, parameters, get/set, preset, latency, state |
| pattern/clip | steps, notes, length, clone, place on timeline; with/except P1 |
| recall | list authorized sources, last(duration), preview, export/sample |
| lab | load build, validate, compare, report latency/cpu; benchmark stress P1 |
| collection (P1) | filter, map, sort (display only), bulk set, group, count |
| MIDI (P1) | enumerate ports, map controller to parameter, inspect mappings |

`compress` finds designated compressor role; if none exists, add configured default; if multiple with no designated target, ask/select by ID; preserve unspecified settings; reject unsupported parameter names and invalid values. `plugin("Eggplant EQ")` denotes descriptor; `channel2.fx.find(eggplant)` returns instance. RXLA parameter manifests bind role (compressor/EQ/etc.), stable parameter IDs, units, range, type, display conversions, version compatibility. For third-party plugins expose standard automatable parameters; no generic mapping guessed from names. EQ band, synth oscillator/modulator and reverb lane methods require native manifests/adapters.

```
lead.fx.find(eggplant).band(3).gain = -4db
lead.fx.find(coconut).threshold = -24db
tracks.filter(name="Vocal*").compress(ratio=3:1) # P1 transaction
tracks.sort(by=name) # display order only
melody.notes.transpose(7st) # P1
schedule(scene2.launch, at=next.bar) # deferred command, not eager call
```

Quick command aliases `ch2 vol -6`, `ch2 add egg`, `ch2 rm coco`, `bpm 140`, `recall 30s`, `help selected`; all translate to same typed API. Tab complete tracks/plugin aliases/parameters/units; history, search, context selected track, dry-run/preview for bulk changes, command explanation, error positions and undo. Multi-command script transaction atomic for reversible edits, async loading prepared first; playback/export/record are non-undoable side effects and clearly separated. Bounded execution/operations/time, cancellation; no arbitrary code from downloaded project.

## Programming and data structures

| Concept | Application |
|---|---|
| OOP / composition | typed track, plugin, clip and pattern objects; templates and polymorphic play actions |
| Stack | undo/redo reversible command transactions; new edit clears redo; coalesce fader drags |
| Vector / list | ordered FX chain; array traversal often cache-friendlier than linked list; control-side reorder |
| Hash map | UUID, alias, plugin and parameter index |
| Min-heap / priority queue | scheduled musical events, deterministic tie-break by sequence |
| SPSC ring | preallocated control→RT events and audio→worker Recall data; bounded overflow policy |
| Tree / interval tree | track folders, timeline overlap and automation lookup; not mandatory if simple sorted vector suffices |
| Directed graph | audio routing, sidechain dependencies; topological sort for DAG, explicit delayed feedback only |
| Sorting | mixer display ordering, event order, note transforms; never silently sort FX chain |
| Immutable snapshots | graph swaps and project history; stable IDs with copy-on-write assets |

## Implementation plan

L1 lexer/parser/AST and units tests; L2 mock API adapter and transaction semantics; L3 native CLI/REPL and completion; L4 beat scripts and scheduled events; L5 plugin manifests, loops/functions and collection operations. Implement interpreter in Rust; Rust adapter to selected engine, with reviewed C ABI or local IPC only if foreign-engine fallback selected. Expose Python/Lua advanced bindings after core stable; no scripting on RT callback. API feature negotiation and versioned language grammar; test fixtures with expected command AST/project state; deterministic seeded randomization P1. Programmatic tests compare GUI mutation and DSL mutation resulting state. See [example](../examples/beat.xyn) and [control contract](../contracts/control-api.md).

The Rust TUI and plain REPL share parser, completion, command registry and API client. TUI-specific shortcuts must not change language semantics. See [Rust/TUI](13-rust-tui.md).
