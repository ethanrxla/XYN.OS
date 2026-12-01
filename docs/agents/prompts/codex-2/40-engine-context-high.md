Effort: high (block W, prompts 39 to 41)

# 40: what the engine needs to load a project (asset base, plug-in locations)

Branch: `codex/c2-engine-context`, from 39's branch.

The Maolan adapter (Claude's, `engine/maolan`) gets the model as JSON in `restore_project` and commands in `apply`. Two things it can't find on its own:

1. **Where a project's audio lives.** A `.xyn` bundle keeps its assets inside the bundle, so the adapter refuses bundles with audio today. Give `EngineControl` the asset base of the attached project: a `ProjectContext { asset_root, bundle: bool }` passed to `restore_project` (and updated on open, save-as-attach and new), with a default method so other engines compile unchanged. Test: open a bundle with an audio clip through a mock engine that records the context.
2. **Where a plug-in is.** `fx.add`, instrument track creation and restore name a `pluginId`. Resolve it through the registry 37 loads (Codex 3's format, `contracts/plugin-scan.md`) into an engine-neutral `PluginLocation { plugin_id, format, path, sha256, quarantined }` and hand that to the engine with the command (a new `EngineControl::resolve_plugin` hook or an extra argument; pick one and document it). Unknown or quarantined plug-ins are refused before the engine is touched; a project naming a missing plug-in still restores with its placeholder, as today.

Never name a Maolan type in `xyn-control` or `xyn-daemon`.

Done when: both are tested with a mock engine, the contract in `contracts/control-api.md` describes them, and the notes file says what the adapter must do with each (Claude wires the Maolan side).
