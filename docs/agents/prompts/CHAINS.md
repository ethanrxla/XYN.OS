# How prompt chains are written

Rules for any chain of prompts written for a coding agent (Codex or Claude) in this repo, set by Ethan on 2026-11-28.

1. Group prompts into effort blocks: all xhigh first, then all high, then all medium. Ethan sets the effort once per block.
2. A prompt may leave its block only when it depends on an earlier prompt's output. Say so in the README next to the block.
3. When a block is all one dependency chain with mixed needs, run the whole block at the highest effort any of its prompts needs rather than switching.
4. The first line of every prompt file is `Effort: <level> (block <X>, prompts <range>)`.
5. The chain's `00-README.md` opens with the block table: block, effort, prompts, status.
6. Agents never pause between prompts to ask for an effort change. They stop only at the end of a block.
7. Give Ethan one paste line per block, naming the effort to set before pasting.
