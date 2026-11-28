# Phase 5 — April 2027: stabilization and release

**Target:** v1.0 Apr 30, conditional. Leads Q/A with founder approval. Feature freeze Apr 1; only bug fixes, documentation, compatibility and release work. No hardware product work.

| Week | Issue / owner | Work and deliverable | Exit evidence |
|---|---|---|---|
| Apr 1–7 | A01 Q/A | RC1 from locked clean checkout, full P0 requirement/test matrix, triage severity and regressions. | Reproducible VM and ISO, T01–T20 status, blockers explicitly assigned. |
| | A02 E/P | Plugin state/editor/scan regressions, crash and audio export checks; RXLA private tests + open public fixture. | T03/T04/T17, no private binaries shipped. |
| Apr 8–14 | A03 E/Q | Native reference audio run, loopback RTL, 1h stability and competing workload tests, direct vs software monitoring. | T16, actual logs; no fake latency target claim. |
| | A04 S/O | Device disconnect, audio settings/preset transitions, Recall privacy, resource budgets, runtime GC and backup recovery. | T11/T13/T14/T15/T19. |
| Apr 15–21 | A05 A/Q | License/SBOM audit pinned deps, source/notice obligations, Elk/JUCE questions, security permissions, fuzzing and secret scan. | Legal path documented, no unresolved distribution blocker. |
| | A06 U/L | UX fixes, accessibility, DSL help and command examples, installer and migration docs. | First-use beat/record tutorial tested by founder. |
| Apr 22–28 | A07 O/Q | RC2, clean install on blank VM, native smoke, checksum/signature, rollback, full music production session and independent host compatibility. | T20/T21/T22, supported hardware and known limits. |
| Apr 29–30 | A08 A/Q + founder | Review P0 gates, severity, docs, open source license and release artifacts; human approves tag/publish. | Publish v1 only if gates pass, otherwise preview/beta or defer. |

## Release package

- Bootable x86_64 ISO + SHA-256 + signing/verification instructions; exact source commit/tag, lockfile, build docs, dependency notices and SBOM. No claim bit-for-bit image reproducibility unless demonstrated.
- Open sample project, test fixture licenses, supported native hardware, plugin formats and editor limitations, measured performance with methodology, known P1 deferrals.
- Quick start: install/rollback safely, create beat, record guitar/vocal, drag insert, run XynScript, capture Recall, test plugin, save and export. Issue reporting template and sanitized diagnostics.
- Backup and restore guidance, security/contact policy, upstream acknowledgements, no proprietary RXLA bundle unless licensed/approved.

**Go/no-go:** no P0 blockers, no known data loss, unsafe feedback or core security issue, documented native stability, user can complete song and plugin test. If April is missed, release a labeled preview only if safe and useful; do not call incomplete software stable v1. Post-v1 roadmap includes advanced live workflow, deeper Nix archive/history, CLAP/LV2 if deferred, plugin isolation, Windows plugin bridge, broader audio hardware support; non-musical modes, AI and distributed compute are outside v1 and require a separate future scope decision.

Release gate includes T23, T25, T26 and T24 if TUI shipped. Audit Rust/Cargo SBOM, unsafe/FFI inventory, pinned engine licenses and inherited SoundCraft/Transit provenance. No claims that memory-safe code guarantees low latency or plugin sandbox security.
