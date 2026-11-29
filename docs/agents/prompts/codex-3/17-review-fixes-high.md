Effort: high (block G, prompts 17, 18, 19 and 20)

# 17: Review fixes still open from chain 1

Branch: `codex/c3-review-fixes`, from 16's branch. Fix everything at this branch, the tip of your stack, so you don't have to merge through eleven branches. Note each fix's commit in the notes file and say which PR it answers.

Prompt 09 asked for three review fixes before its own work, and they aren't in the code yet: `ExportAccess::begin` still borrows the worker through allocation, `NodeKey` still holds `media_name`, and ambiguous links still drop their endpoint member. Do them now. Claude adds any findings from the new chain 1 PRs below as more numbered items.

## From PR #31 (`crates/xyn-recall/src/export.rs`)

1. Export preparation stalls capture drains. `begin` holds `&CaptureWorker` while it reserves and zeroes the whole snapshot (115.2 MB for five minutes of 48 kHz stereo), so the worker can't `drain`, and `push` drops audio once the queue fills. Split it. A cheap planning step borrows the worker only to read the range, geometry, channels, rate and generation, and returns a plan that holds no borrow. A second step turns the plan into an `Export` with no worker: budget reservation, `try_reserve_exact` and zeroing. Keep the source and generation checks in `copy_next`, so a ring cleared during preparation still fails with `Cleared`. Tests: plan, then drain and push between planning and allocation (this must compile, which proves the borrow ended), then copy; and plan, clear, allocate, copy returns `Cleared`. Update `contracts/recall.md`.

## From PR #32 (`crates/xyn-trace`)

2. Lost endpoints on ambiguous links (red). When two nodes share a key, each link is stored by port key only, so which member it touches is lost. A rewire from member X1 to X2 diffs as no change, and the cycle search treats the members as one vertex and can splice two disconnected routes into a false feedback loop. Keep each link's endpoint member when resolving link IDs. Inside one snapshot, give every ambiguous member its own vertex (dump-local ID is fine there, never across snapshots) and run feedback checks over those vertices, including 08's planner, 09's live events and 22 later. For the diff, compare each ambiguous group by a canonical form that ignores dump-local IDs: sort members by their sorted list of (own port, peer port key, link state), and compare the sorted lists. Tests: A → X1 and X2 → B, then B → A is accepted as no cycle; moving A's link from X1 to X2 shows as a change; renumbering either dump still gives an equal snapshot.
3. False route changes on media rename (yellow). `media.name` changes while a stream plays (a new track title), and it's in `NodeKey`, so the node, its ports and its links all diff as removed and added. Take `media.name` out of the key and keep it as a node observation that diffs as a change. Only properties that can't change while the node exists belong in the key (`node.name`, `object.path`, `application.name`); when those don't tell nodes apart, the ambiguity from item 2 applies. 09's event model must treat a `media.name` change as an info change, not remove and add. Test: two snapshots differing only in `media.name` show one node change and no port or link added or removed, and the same through the event log. Update `contracts/trace.md`.

## From the chain 1 PRs (added by Claude)

None yet. If this section still says none, carry on.

Done when each item has a regression test that fails before the fix and passes after.
