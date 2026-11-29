Effort: high (block B, prompts 16a, 16b, 17, 18 and 19)

# 18: Automation lanes

Branch: `codex/c2-automation`, from 17's branch.

- An automation lane per plugin parameter or track gain: breakpoints at tick positions with normalized values and a linear or step curve. Routes `automation.setPoints` and `automation.clear`; display values go through the 10 manifests where one exists.
- A pure function that evaluates a lane at a tick, and one that renders a lane into a preallocated buffer of per-block values for a later engine adapter (no allocation in that call).
- Undoable, transactions, saved with a schema bump and migration test. Removing a plugin removes its lanes, and undo brings them back.

Done when: tests cover evaluation at, between and outside points, step versus linear, the render call with an allocation-counting test, manifest display values, plugin removal and undo, and save/reopen.
