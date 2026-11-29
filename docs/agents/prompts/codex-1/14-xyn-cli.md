Effort: high (block B, prompts 11 to 14)

# 14: Plain `xyn` CLI and REPL client (D10)

Branch: `codex/c1-xyn-cli`, from 13's branch. New crate `crates/xyn-cli` producing a `xyn` binary.

A client of the running control service over its Unix socket, never a second session: `xyn get`, `xyn run <file.xyn>`, `xyn -c '<script>'` and an interactive REPL with history, completion of track names, plugin aliases, parameter IDs and units, error positions, and undo/redo commands. Use well-known crates (for example `clap` and `reedline`), with licences checked. The REPL restores the terminal on exit, errors and Ctrl-C. No TUI yet.

Done when: integration tests start the service with the mock engine, run a script through `xyn`, and read back the expected snapshot; terminal restore is covered by a test or a documented manual check.
