# 10 — Verification, benchmarks and release gates

All results are pending. The following are acceptance criteria and targets, not measured values. Every evidence record includes commit, lockfile hash, engine, OS profile, hardware, test command, expected vs actual, timestamps, logs and pass/fail/blocked. VM functional tests never certify native latency.

| ID | Test / procedure | Pass criterion |
|---|---|---|
| T01 | Build clean x86_64 flake closure from locked revision, boot VMware guest | Boot directly into Music shell, no alternate OS mode or separate DAW launch; no manual undocumented configuration; rerun from clean checkout |
| T02 | Kill GUI during loop/record, reconnect | Engine keeps audio/recording as applicable; UI reconstructs state; no silent loss. Switching musical views and opening ordinary supporting apps preserves project/transport. |
| T03 | Scan/open open fixture and RXLA Linux VST3, instrument & effect | Native editor opens/changes param, audio/MIDI works, close/reopen and state restore pass; private RXLA result local |
| T04 | Invalid/crashing plugin scanner fixture | Scanner times out/quarantines, session remains responsive, no repeated scan loop |
| T05 | Generate same kick pattern via GUI and DSL, compare snapshots | Same notes, routing, FX, transport; stable IDs aside from independent creates |
| T06 | Clone channel with FX and remove compressor from copy | Original unchanged; copy IDs unique; state and intended bus links retained; undo/redo |
| T07 | Run invalid unit/ambiguous plugin/bulk edit/graph cycle | Clear structured error; no partial mutation; no unintended routing |
| T08 | Create 16-step beat, add MIDI melody, arrange clips, reopen | Musical timing correct, pattern reuse, WAV render has expected length and no unexpected clipping |
| T09 | Record 2 tracks or sequential guitar/vocal, trim/split/fade and mix | Audio files intact, edits non-destructive, monitored route correct, export matches arrangement |
| T10 | Buses/sends/sidechain and latency plugin fixture | Correct graph and expected audio; measured path alignment within stated sample tolerance; sidechain P1 if not P0 |
| T11 | Recall wrap, pause/clear, export range, permission denial | Correct samples/duration with gap disclosure; no hidden mic/call recording, bounded RAM |
| T12 | Trace add/remove app/device and patch | Graph reflects changes; no stale links, unsafe feedback rejected; actual route visible |
| T13 | Project missing plugin/asset, migrate copy, simulate save crash | Clear status, original preserved, saved snapshot recoverable, no path traversal |
| T14 | Pin/archive two builds, GC and restore old project | Restore approved available build and state or clearly identify missing artifact; no arbitrary flake eval |
| T15 | Device unplug/replug and audio settings/preset change | No unsafe output, state preserved, defer disruptive settings, reconnect with consent |
| T16 | Native latency and one-hour recording stress | Stable 64 samples @48k on reference supported interface, zero xruns in reference run; document actual RTL; <5ms aspirational |
| T17 | Plugin Lab compare and pluginval | Repeatable fixture, actual GUI/state/test report; validator passes agreed strictness for release fixtures, failures disclosed |
| T18 | Session scenes & arrangement capture (P1) | Correct quantized launch, one clip/track, no double play, events captured |
| T19 | Security/permissions/fuzz | Unauthorized IPC/capture denied, untrusted project no code execution, oversized/malformed inputs bounded |
| T20 | Clean install ISO to disposable blank VM, rollback | Verified hash, installs only target disk, boots, rollback system generation without deleting songs |
| T21 | Independent DAW plugin test | Record supported RXLA compatibility on REAPER/FL as available; distinguish test result from certification |
| T22 | Full human music production session | Make beat, record guitar/vocal, mix with FX, save/reopen, export and listen; owner confirms usability |

## Benchmark protocol

Baseline native 48 kHz, 64/128 samples, fixed device, exact kernel/drivers and profile; 32 stretch. Test empty, 16-track workload with known fixed FX, stress until deadline failure, recording + background compile, Recall on/off, GUI interactions. Record duration, number of tracks/plugins, callback p50/p95/p99/max relative to block budget, CPU/RSS, xruns, device rate/quantum and round-trip latency via safe loopback. Report direct vs software monitoring separately. Repeat at least three short runs and one hour reference; no cherry-picking. VM only for smoke/regression. Suggested lightweight command p95 <50 ms from parse to acknowledged apply (exclude plugin scan/load; measure separately); idle engine <1% CPU aspirational, specify CPU accounting. No audible dropouts in reference tests, no clipping from accidental routing; compare dry/wet level matched where appropriate. Validate under expected workload not artificial peak only.

## Release decision

- P0 requirements in product spec pass linked tests; P1 exclusions listed. If native latency target or safe recording not met, do not claim stable low-latency production; preview/beta or postpone. No known data-loss, privilege escalation, unsafe output or repeatable core crash blockers. High severity bugs need fix/explicit deferral only if outside supported scope.
- Reproducible source and artifact checksums, installer and supported hardware matrix, documented minimum requirements, licensing review + notices + SBOM, release notes and backup/rollback instructions.
- Public open test project, XynScript reference, basic tutorial, known plugin limits, issue reporting with sanitized logs. No RXLA redistribution without approval.
- Owner and QA sign off release candidate, rollback path and published commit; April 30 not a hard obligation to release broken software.

## Rust-first and TUI gates
| ID | Test | Pass criterion |
|---|---|---|
| T23 | Rust build and safety audit (P0) | Locked workspace builds; fmt/clippy/test pass for shipped feature set; unsafe/FFI inventory and ADR for non-Rust Xyn code; no unaudited unwind across ABI. |
| T24 | TUI command/state parity (P1) | Keyboard-only track select, gain, insert/remove, step toggle, command completion and undo match GUI/API state; resize and exit restore terminal; native plugin editors remain available in graphical session. |
| T25 | Engine decision evidence (P0) | Shared fixture runs and capability gaps recorded for Maolan, SoundCraft/Transit family, Tracktion fallback as applicable; selected engine passes hard gates, ADR approved. No false independence or timing claims. |
| T26 | RT Rust boundary regression (P0) | Instrumented test checks no Xyn-owned allocation/free/blocking in callback, bounded event queue overflow behavior, worker timeout, panic policy and off-thread reclamation. Native stress remains T16. |
