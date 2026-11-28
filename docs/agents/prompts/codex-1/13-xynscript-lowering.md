Effort: high (block B, prompts 11 to 14)

# 13: XynScript lowering to the Control API (L2)

Branch: `codex/c1-xynscript-lowering`, from 12's branch.

Lower the AST to Control API commands against the mock engine: `insert`, `fx.add/remove/replace`, `route`, `compress(...)` via the 10 manifests, `channelN = channelM` as clone, `.except(...)`, `bpm`. A multi-statement script runs as one transaction (02) and one undo record. No file, network or OS access from scripts; bound statements and execution time. Quick aliases (`ch2 vol -6`, `ch2 add egg`, `bpm 140`) lower to the same commands.

Done when: a T05-style test builds the same kick channel once through direct API calls and once through a script, and the two project snapshots match except for IDs the test supplies.
