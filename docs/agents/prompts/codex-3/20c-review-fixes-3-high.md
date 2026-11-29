Effort: high (block G4, prompt 20c)

# 20c: one oversized bundle must not hide the rest of discovery (#62)

Run this after 20b. Fix on `codex/c3-review-fixes` (#62), one commit with its test, then merge forward to the stack tip in order: `codex/c3-lab-measure`, `codex/c3-validator`, `codex/c3-trace-stats`, `codex/c3-recall-consent`, `codex/c3-recall-timeline`, `codex/c3-patch-destinations`, `codex/c3-lab-contracts`. Push each. Never rebase or force-push. Run the suite under `umask 022`. The test must fail before the fix and pass after.

1. (red, verified at fb7ed72) 05e6c2e ("share discovery limits") made `inspect()` in `discovery.rs` (about lines 367-369) cap the running total at `MAX_BUNDLE_BYTES` (512 MiB) even when `stage` is `None`. Discovery calls `inspect(root, self.limits, None, true)?` (about line 195), so one VST3 bundle over 512 MiB in total, with every file under the 256 MiB file limit, makes `discover()` return `TooLarge` for the whole pass and drops unrelated candidates. Plugin Lab registration rejects it too. Apply `MAX_BUNDLE_BYTES` only when writing a staging copy, or make it a separate, named inspection limit. Discovery must skip or report the oversized bundle and keep every other candidate. Say in the notes file what Plugin Lab registration now does with such a bundle and why.

Regression: three 180 MiB resources plus a small module in one VST3 bundle, next to an unrelated CLAP; discovery still lists the CLAP, and reports the VST3 as oversized rather than failing. Use sparse files so the fixture doesn't need 540 MiB of disk, and keep it under `crates/`.

Done when: the test fails before the fix and passes after, `scripts/check` passes on each branch you touched (or say in the notes file that Nix isn't available and which cargo tests you ran), and all eight branches are merged forward and pushed. Then stop.
