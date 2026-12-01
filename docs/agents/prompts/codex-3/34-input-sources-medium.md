Effort: medium (block Z, prompts 34 and 35)

# 34: recording inputs from the live graph

Branch: `codex/c3-input-sources`, from 33's branch.

Recording needs a list of inputs the user can pick per track. From Trace's graph model (live or replayed), derive `input_sources(graph) -> Vec<InputSource>`: hardware capture ports and PipeWire sources, grouped into mono and stereo pairs, with stable IDs that survive a restart and a device replug (the same keys Trace already uses), the device's name, and whether Recall's consent rules allow it. Pure function, tested on the recorded `pw-dump` fixtures; Codex 2 adds the route later.

Done when: fixtures with one interface, two interfaces and a replug give stable IDs, and the contract documents the type.
