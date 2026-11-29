Effort: high (block E, prompts 24, 25, 26 and 27)

# 24: Review fixes on block C (chain 20 and 21)

Branches: the fixes go on the branch each finding names, then merge forward in order: `codex/c2-cli-parity`, `codex/c2-tui`, `codex/c2-events`, `codex/c2-agent-scopes`. Push each.

Claude is opening the draft PRs for `codex/c2-cli-parity` and `codex/c2-tui` and Devin reviews them. Claude adds each finding below as a numbered section with the file, the problem and the fix wanted.

## Findings

None yet. If this section still says none when you reach it, log "24: no findings" in your notes file and go straight to 25.

Done when: each listed finding has a regression test that fails before the fix and passes after, every branch above has the fix merged forward, and the notes file lists the commits.
