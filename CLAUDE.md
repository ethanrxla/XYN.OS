# Claude Code instructions

Read and follow [AGENTS.md](AGENTS.md) as the single canonical agent policy. Start from the repository README and assigned phase. Do not invent a separate architecture or modify the host. Enforce the music-only v1 scope in AGENTS.md and the product spec; no non-musical modes. Use issue-specific worktrees, preserve other agents' changes, and provide test evidence in each handoff. If the tool cannot access the test VM, mark integration tests pending rather than claiming they ran.

Follow the Rust-first mandate in AGENTS.md and docs/13-rust-tui.md; Maolan is the preferred spike, not an approved engine. Keep all work music-only and upstream-first.
