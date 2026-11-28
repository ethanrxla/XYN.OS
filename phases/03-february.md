# Phase 3 — February 2027: professional recording and mixing

**Target:** v0.3 Feb 28. Leads E/U/S/Q. Prerequisite playable beat and stable project schema. Goal: record guitar/vocal, edit and mix with direct inserts, export song; basic Recall and Trace.

| Week | Issue / owner | Work and deliverable | Exit evidence |
|---|---|---|---|
| Feb 1–7 | F01 E | Input selection, arm/monitor, multitrack capture worker, file journal and latency offsets. | Record/stop/reopen without file loss; safe device disconnect. |
| | F02 U | Arrange timeline with waveforms, track headers, visible insert/send columns, split/trim/move/fade/gain. | Drag plugin to track directly, non-destructive edits. |
| | F03 S | Recall prototype on selected PipeWire output; bounded ring, timestamps and capture indicator. | Wrap/gap tests, opt-in only. |
| Feb 8–14 | F04 E/U | Mixer buses/sends, PDC and monitor bypass policy, automation parameter envelopes; safe graph swap. | T10 with latency fixture; no unintended feedback, timeline and mixer sync. |
| | F05 S/U | Recall preview, trim/select/export WAV, drag to sampler; Trace registry and graph view. | T11/T12; private inputs excluded, export duration correct. |
| | F06 P/L | Plugin roles/mappings and lab validation; inspect and route/send commands, clone/preset roundtrip. | Compress updates correct instance; invalid range rejected. |
| Feb 15–21 | F07 E/U | WAV bounce, tail selection, master vs monitor path; freeze/stems P1, take comping P1. | Reference audio length and content match, no monitor FX in export. |
| | F08 S/E | Patch typed graph, sidechain if supported, MIDI learn and basic Ape mapping P1. | Validate cycles and port channels; MIDI fixture. |
| | F09 Q | Crash while saving/recording, missing plugin, scanner crash; project backups and migration tests. | T02/T04/T13; recovery docs. |
| Feb 22–28 | F10 all | End-to-end song: drums/MIDI, guitar or vocals, insert EQ/comp and reverb send, automation, bounce and listen. | T09/T10/T11/T12/T22; tag 0.3; review scope. |

**Dependencies:** F01/F02→F04/F07/F10; F03→F05; F04→F08. If USB passthrough unavailable, virtual input fixture for functional test and label physical test pending. By Feb 28 if complete song workflow fails, cut P1 live scene view, advanced editing, CLAP and MIDI Recall first; keep safe recording/export. No GPU DSP or hardware products.

Rust RT addendum: review preallocated queues, worker deadline handling, deferred destruction and panic/FFI boundaries (T26). Keep Recall/Trace in Rust control-plane services. Do not implement advanced TUI panels at expense of recording and export.
