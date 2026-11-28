# 07 — XynRuntime, projects and reproducibility

## Three independent layers

NixOS generation = OS packages, drivers and service configuration; pinned studio environment = engine and plugin builds and dependencies; project revision = mutable clips, notes, recordings, automation and routing. OS rollback does not restore project data. Nix `flake.lock` locks inputs but does not guarantee availability, bit-perfect audio, third-party licensing, GPU/driver compatibility or preservation of store paths. Manage GC roots and archives explicitly. Never modify the immutable Nix store in place.

## Proposed project bundle (directory `.xyn`, not arbitrary executable)

```
MySong.xyn/
  project.json       # schema version, UUID, timeline, tracks, state references
  environment.lock.json  # engine build, plugin versions/hashes, platform and pins
  flake.nix / flake.lock # optional trusted generated environment, not auto-executed
  assets/            # immutable content-addressed audio / MIDI
  recordings/        # journaled in-progress and completed takes
  plugin-state/      # opaque binary states, hashed
  automation/        # events in tick/sample domains
  renders/           # frozen tracks/stems, manifest and license metadata
  history/           # snapshots, command journal, migration metadata
```

JSON schema version and stable IDs, canonical file references (no absolute path by default), asset SHA-256, plugin vendor/format/UID/version/build/ABI, exact parameter manifest version, engine adapter/version, sample rate, tempo/meter map, clock and random seed as appropriate. SQLite optional for local searchable index / autosave journal, not single proprietary binary project format. Atomic write via temporary file + fsync/rename where appropriate, journal recording chunks, recover orphan takes; lock project against concurrent writers, optional read-only view. Backups separate from project and VM disk. Validate archives against traversal/symlinks, max file size and decompression limits. Never auto-install or evaluate arbitrary flakes from downloaded songs. Resolve approved registry artifacts, show dependency plan and request trust/consent. Unknown fields preserve or fail with version error; no silent state loss.

## Save / open lifecycle

Save new revision with immutable assets and plugin state snapshot, validate, atomic commit. On open: verify schema, assets, environment manifest; show missing/incompatible dependencies; fetch only approved packages; restore available pinned engine/plugin versions or offer current-compatible copy; if unavailable preserve missing plugin placeholder, original state, routing, render/frozen fallback if provided; warn audio differences. Do not overwrite old version on migration. Support export stems/dry tracks and project archive with explicit licensing. Retain dependencies of selected project versions with GC roots and optional signed binary cache / `nix copy` archive; private builds local only if redistribution prohibited. Periodic integrity checks and recovery test after garbage collection. Document platform limits and state migrations. Security fixes can require running newer engine; old environment opt-in isolated/offline as practical. Hardware-specific behavior, randomized plugins, external devices and inaccessible assets can prevent identical playback.

## Version history

P0 autosave/undo and manual snapshot with timestamp/name, restore copy. P1 named revision snapshots, diff of track/plugin/automation metadata, content-addressed dedup of audio, compare old/new renders. P2 branches/merges (audio and opaque plugin state are not text-mergeable), remote collaboration and richer revision history. Nix pins software, not song changes; Git for source and small declarative manifests, not every large recording. Test missing assets, duplicate IDs, crash mid-save, schema migration, stale locks, recovery of recordings and export/import path portability.

Pin the selected Rust toolchain, Cargo.lock, engine revision and target ABI along with Nix closure and plugin builds. Store no executable Rust or XynScript code in automatically executed project metadata. Preserve canonical schema independently of upstream engine crate types.
