Effort: medium (block C, prompts 20 and 21)

# 20: CLI and XynScript coverage for the new routes

Branch: `codex/c2-cli-parity`, from 19's branch.

Add XynScript statements and quick forms for buses, sends, audio clips and automation where docs/04-xynscript.md describes them (lowered through 13's planner into transactions), and extend `xyn` REPL completion to bus names, send targets and automatable parameters. Add a `:latency` REPL command that prints 15's per-track path latency and compensation.

Done when: tests run each new statement through the planner and the mock service, completion covers the new names, and `:latency` output has a golden test.
