# 12 — Roadmap, staffing, dependencies and risk

Target dates: Dec 1, 2026 through Apr 30, 2027. Four months implementation (Dec–Mar), one stabilization month. Dates are planning targets, not forecasts. 8 agent roles with shared review; not eight concurrent paid workers. Founder performs listening tests and privileged setup. Weekly phase files contain concrete tasks and exits.

| Month | Milestone | Critical gate | Lead |
|---|---|---|---|
| Dec | 0.1 — bootable plugin laboratory | Dec 15 engine decision; native editor, audible audio, CLI | A/O/E/P |
| Jan | 0.2 — make a beat | Rack, MIDI, mixer, terminal and save/reopen | U/E/L |
| Feb | 0.3 — record and mix song | Timeline, recording, inserts, compensation, WAV, Recall | E/U/S |
| Mar | 0.5 beta — integrated OS | integrated Music shell, audio presets, Trace, runtime, ISO; native smoke | O/S/A/Q |
| Apr | 1.0 candidate | feature freeze, native benchmark, installer, licensing and sign-off | Q/A + all |

```mermaid
flowchart LR
  B[WSL / VMware / flake] --> E[Engine selection + native editor]
  E --> C[Canonical model + API]
  C --> L[XynScript]
  C --> U[Mixer + Compose]
  C --> P[Plugin Lab]
  U --> A[Arrange + Record]
  A --> M[Mix / automation / export]
  C --> R[Recall + Trace]
  M --> I[Integrated shell / ISO]
  R --> I
  P --> I
  L --> I
  I --> T[Native validation and release]
```

### Critical path and parallel work

Boot/build → engine/native editor → control contract/model → mixer/step/piano roll → arrangement/recording → safe persistence/export → OS integration/installer → native validation. Recall/Trace, DSL parser, test fixture design and UI wireframes can start in parallel once contract and boundaries are agreed. Do not build complex live scenes before core tests pass. AI, Grid and non-musical OS modes are excluded from v1 regardless of schedule. By Jan 15 if core recording/timeline feasibility is weak, reduce UI complexity and prioritize supported engine features; by Feb 28 if no complete song workflow, cut P1s; Mar 31 freeze; Apr 30 label preview if P0 blockers remain. Engine selection should favor qualified Rust engines, actual reuse and sustainable maintenance; Rust preference does not waive hard gates.

## Risks and mitigation

| Risk | Trigger | Mitigation / owner |
|---|---|---|
| Rust engine maturity / native editor gap | No qualified Rust engine by Dec 15 | Qualified Tracktion fallback or preview/replan; avoid rewriting host; A/E |
| License conflict with RXLA | No clear proprietary distribution path | open test plugin, private experiments, clarification/alternative; A/P |
| Scope too wide | Two successive milestone misses | cut P1 (live, CLAP, MIDI Recall, advanced editing/audio presets), protect P0; A |
| VM hides timing issues | native xruns / poor latency | native test by March, conservative buffer, characterize driver; E/Q |
| Data loss or crash | recording/save corruption | journal, atomic write, backup/recovery tests; E/Q |
| Agent conflicts | repeated API breakages | contract owner, worktrees, merge queue and fixture tests; A |
| RAM/disk limits | host swapping or external drive full | bounded jobs, prune unused builds after ensuring GC roots, reduce VM allocation; O |
| Nix compatibility | upstream updates break build | pinned inputs, isolated update PR, cache and rollback; O |
| Plugin ABI/Wayland | editor crash or unresolved deps | XWayland fallback if tested, report unsupported, isolated scanner; P |
| Time/cost | subscription/build limits | serialize tasks, free local tools, no mandatory paid services; founder |

## Milestone review template

Date, tag/commit, owner, passed T IDs, pending T IDs, demo/video or logs, outstanding risks, licenses, decision (continue / reduce scope / preview / delay), next owner. P0 requirement traceability in docs/01-product.md and test matrix docs/10-verification.md. No milestone marked complete simply because calendar date arrived.

December includes a Rust toolchain/ABI gate; January adds a basic keyboard-first TUI if core command parity passes. Keep graphical production workflow and audio reliability above TUI polish. T23–T26 are additional traceable checks. No new operating modes.
