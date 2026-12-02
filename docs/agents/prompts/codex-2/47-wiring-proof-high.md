Effort: high (block X2, prompt 47; replaces 42)

# 47: parity, contracts and a VM test for everything in 39 to 44

Branch: `codex/c2-wiring-proof`, from 44's branch (`codex/c2-live-strip`). Fetch and merge `origin/main` first, and `origin/claude/project-thread-0oavtk` if it has commits not in main.

1. Parity for anything 39 to 44 added that 43 didn't cover: CLI, XynScript, TUI, MCP (the `record.take` event in the TUI status line, `plugin.scan` resume or exhausted state, the startup warning in the CLI). `contracts/control-api.md` and the crate READMEs say, for each route, whether the live engine plays it or refuses it, with the refusal text.
2. Extend `tests/nixos/daos-smoke.nix` (you may edit this file in this prompt; nothing else under `tests/nixos/` or `modules/`):
   - a track with pan hard left: the right channel of the null sink is silent;
   - `audioClip.remove` while stopped, then play: silence where the clip was;
   - (pattern playback through the sampler is the pattern playback thread's VM test; don't add it here).
3. A short list in your notes file, "What the window can use now", naming every control the XynOS window shows (mixer strip, playlist, transport, undo) and the route that drives it, or the refusal it gets. Claude passes it to the design thread.

VM tests run on GitHub with `workflow_dispatch` and `vm_test=true`; you can't trigger that from Codex. Push, write "VM test pending" in the done entry, and stop: Ethan tests next.
