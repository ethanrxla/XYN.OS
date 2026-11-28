Effort: medium (block C, prompts 20 and 21)

# 21: First TUI view (T24 start)

Branch: `codex/c2-tui`, from 20's branch. New crate `crates/xyn-tui`, a client of the same socket as `xyn`, never a second session (docs/13-rust-tui.md).

A keyboard-only mixer view: track list with gain, mute and arm, track select, gain nudge, insert and remove an effect, undo and redo, all through the Control API. Use a well-known crate such as `ratatui` after checking its licence. The TUI never owns transport or audio. It restores the terminal on exit, errors, Ctrl-C and resize.

Done when: integration tests drive the TUI's command layer against the mock service and compare snapshots with the same edits made through the API, and terminal restore is covered by a pseudo-terminal test like 14's.
