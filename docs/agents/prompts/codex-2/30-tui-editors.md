Effort: medium (block F, prompts 28, 29 and 30)

# 30: TUI step grid, note list and live transport

Branch: `codex/c2-tui-editors`, from 29's branch.

Extend `xyn-tui` (docs/13-rust-tui.md) on the same socket client:

- A step grid panel for the selected pattern: move with the keyboard, toggle steps, set velocity, change length.
- A note list panel using 25's routes: select, move, resize, transpose, quantize.
- A transport bar driven by 22's event stream: mode, position, tempo, loop and the next marker, all from acknowledged events. Never show playing or recording before the engine acknowledges it.
- Reconnect after `resync` by re-reading the paged snapshot.

Done when: socket integration tests match TUI edits against direct API state, the pseudo-terminal smoke test still restores the terminal on quit, Ctrl-C, resize and connection loss, and a test shows the transport bar unchanged until the mock acknowledges.
