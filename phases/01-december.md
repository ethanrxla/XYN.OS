# Phase 1 — December 2026: foundation and plugin laboratory

**Target:** v0.1 Dec 31. **Gate:** select engine Dec 15. Leads A/O/E/P, L/U/S/Q supporting. Do not start large DAW UI before model contract. Goal: boot guest, hear a plugin, control it, open native editor, save state and test repeatably.

| Week | Issue / owner | Work and deliverable | Exit evidence |
|---|---|---|---|
| Dec 1–6 | D01 O | Human bootstrap WSL2/Nix/VMware; Git, pinned Cargo workspace/toolchain and flake skeleton, vm/desktop/iso profiles, deploy/test scripts, SSH restricted account, guest baseline KDE. | Clean pinned guest boot, SSH and logs (T01); host untouched. |
| | D02 O/S | PipeWire, WirePlumber, Musnix config; audio device and virtual output smoke; graph diagnostics. | `wpctl status`, `pw-dump`, sample playback; no duplicate audio daemon. |
| | D03 A/Q | Ratify ADRs, API draft, issue tracker, CI, fixture assets/licensing. Define engine spike parity and benchmark template. | Contract review, deterministic WAV/MIDI fixtures, evidence format. |
| Dec 7–13 | D04 E | Maolan primary spike: package pinned engine/GUI, reuse native editor host if feasible; play/render WAV/MIDI, capture input, change FX, restore state, check worker isolation and timing. | Build recipe, editor evidence, logs/audio, measured functional gaps and estimates. |
| | D05 E/P | SoundCraft/Transit family: audit both, run full spike on stronger candidate and differential test if useful. D05b: bounded Tracktion/JUCE fallback spike; Sushi reference only unless architect approves contingency. | Same evidence; license review; feature gap table. |
| | D06 U/L | Rust GUI/TUI mock mixer and DSL parser/units against fake API only; no dependency on selected engine internals. | Mock snapshot/change parity, basic error tests. |
| Dec 14–20 | D07 A/Q | Dec 15 decision review: hard gates, scorecards, license and workload; select primary engine, fallback if necessary. | Accepted ADR 004 with actual results, upstream issue/PR plan. |
| | D08 E/A | Implement adapter/model, persistent per-user service, IPC version/events, safe load graph, transport, save state; shell reconnect. | T02 smoke, T03, command ack, no RT blocking. |
| | D09 P | Isolated scanner, registry and pluginval, native editor lifecycle; import authorized RXLA development build or open fixture if unavailable. | T03/T04; no private assets in public repo. |
| Dec 21–27 | D10 U/L | Basic mixer, terminal create sample/FX/set param/play/inspect; one shared project snapshot. | Audible loop and visual/CLI parity (T05 subset); invalid args rejected. |
| | D11 P/Q | Lab fixture audition dry/wet, compare builds, basic metrics, save/reopen; record plugin timing evidence (VM functional only). | T17 subset, state restore, screenshots and listening check. |
| Dec 28–31 | D12 all | Integrate, regression, dependency/license records, v0.1 tag and handoff. | Bootable VM build and demo, P0 gaps assigned, clean checkout reproduction. |

**Dependencies:** D01→D02/D04/D05; D03→D06; D04/D05→D07→D08/D09; D08→D10/D11. D04/D05/D05b can run sequentially if memory limited. No candidate gets unmeasured scores; T23/T25 required, T26 initial audit. 

**Do not defer:** real editor test, state roundtrip, data ownership, API contract, engine selection. **Cut first:** styling, advanced DSL, dual engine, custom compositor. If no candidate supports native editor and practical recording, deliver a minimal JUCE/Carla-based lab as temporary tool, explicitly not finished XynOS engine, and replan January. No unsupported performance claims.

D05b (E/P): Tracktion is a fallback, not a second shipped engine; assess licensing, Rust IPC/C ABI and native editor proof. D06 (U/L): compare Iced/egui and Ratatui prototype against mock API; decide GUI toolkit after editor tests. D07 requires owner-approved ADR 004 with pinned sources and actual evidence. D12 checks locked Cargo CI. TUI polish can slip; native editor, recording and safe project state cannot.
