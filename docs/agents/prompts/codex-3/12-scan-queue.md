Effort: high (block D, prompts 09 to 12)

# 12: Scan queue, backoff and bundle discovery (T04, docs/06-plugin-lab.md)

Branch: `codex/c3-scan-queue`, from 11's branch. Code in `crates/xyn-plugin-scan`.

T04 asks for no repeated scan loop and a session that stays responsive. Build on 04's supervisor:

- Discovery: walk caller-given roots for Linux VST3 bundles (`*.vst3/Contents/x86_64-linux/*.so`) and CLAP files. Read `Contents/moduleinfo.json` when it exists. Never load or execute a plugin during discovery. Bound the walk's depth and entry count, and don't follow symlinks out of a root.
- A scan queue that never blocks the caller: submit returns at once, and status is polled or delivered by callback.
- Per-plugin attempt counts with exponential backoff and a maximum. A plugin that keeps crashing or timing out is quarantined and isn't retried until its content hash changes. A whole-scan budget stops a rescan of everything from running away.
- Keep this state in memory. 06 persists it later.

Done when tests use 04's fake scanner and fixture bundle trees (CC0-1.0 under `tests/fixtures/scan/`, built from empty or tiny generated files, never real plugins) and cover: discovery of nested bundles with and without `moduleinfo.json`, depth and count limits, a symlink escape refused, backoff timing with an injected clock, quarantine after the maximum, re-admission after a hash change, the scan budget, and submit staying non-blocking while a scan hangs.
