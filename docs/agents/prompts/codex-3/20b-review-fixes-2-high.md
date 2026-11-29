Effort: high (block G3, prompt 20b)

# 20b: Devin review fixes for #59 and #61 to #63

Branches: put each fix on the branch its PR lives on, one commit per item with its test, then merge forward to the stack tip in order: `codex/c3-lab-builds` (#59), `codex/c3-lab-ab`, `codex/c3-scan-sandbox` (#61), `codex/c3-review-fixes` (#62), `codex/c3-lab-measure` (#63), `codex/c3-validator` (#64), `codex/c3-trace-stats` (#65), `codex/c3-recall-consent` (20a), `codex/c3-recall-timeline` (21), `codex/c3-patch-destinations` (22), `codex/c3-lab-contracts` (23). Push each. Never rebase or force-push. Run the suite under `umask 022`. Each test must fail before its fix and pass after. Block H (21 to 23) already ran before this prompt, so merge forward into its branches instead of re-cutting them.

Items marked (verified) Claude traced in the code. The rest are Devin's claims: confirm each first, and if one is wrong, skip it and say why in the notes file. Do the red items first.

## Do first: CI regression from 685fe28 (#62, `codex/c3-review-fixes`)

0. (red, verified in GitHub CI) 685fe28 ("Use explicit private modes for verified scan staging") breaks #62. Five `xyn-plugin-scan` supervisor tests fail (`successful_manifest_is_typed_and_complete`, `snapshot_harvests_child_success_even_before_polling` and three `sandbox_*` tests), each as `Quarantined(BadExit { code: 126 })`, so the scanner exec failed. The staged bundle now sits in a 0700 dir from `private_tempdir()`. It passes in Claude's cloud only because that runs as root and skips permission checks. CI runs unprivileged, and there the sandboxed scanner (unshare and Landlock) can't traverse or exec from the staged dir. 2c69631 was green.
   Keep the staging dir private, and make sure the sandboxed scanner can still read and exec what it needs (for example make the dir owned by and private to the user the scanner runs as, or give Landlock explicit read and execute rights on it; say which and why). Add a test that covers the unprivileged path: run it as non-root, or skip loudly with a reason when the test runs as root, so a root-only pass can't hide it. Fix on `codex/c3-review-fixes`, then merge forward with the rest. Item 6 below (exec failures reported as the plugin's `BadExit`) is the same failure seen from the other side; do it right after.

## #59 `codex/c3-lab-builds`

1. (red, verified) `inspect_vst3` parses only `Contents/moduleinfo.json`. The standard VST3 location is `Contents/Resources/moduleinfo.json`, so standard bundles stay Pending forever. This matters for RXLA builds. Parse `Resources` first, fall back to the legacy path with a fixed precedence, and include both in the digest.
2. (red, verified) Discovery calls `inspect_vst3(...)?`, so one symlink inside a bundle (`UnsafeEntry`) aborts the whole scan and drops unrelated plugins, though the contract says symlinks are skipped. The scanner skips them (never follows them); Lab registration stays strict. Regression: an in-bundle symlink plus an unrelated plugin that must still be found.
3. (red) `register` doesn't check serialized size, so a history over 1 MiB can't be saved. Enforce the byte budget before insert and return a distinct capacity error.
4. (red) Loading with a lower `max_records` treats a valid file as corrupt and moves it aside. Return a capacity error and leave the file where it is.
5. Rejected manifests (schema errors) stay in the pending queue and block later builds at `max_pending`. Drop those observations with a terminal error.

## #61 `codex/c3-scan-sandbox`

6. If the scanner binary exists but exec fails (for example no execute bit), the launcher has already sent its report, so exit 126 is read as the plugin's `BadExit` and the plugin is quarantined. Report exec errors on a close-on-exec channel and tell them apart from a real 126 or 127 from the plugin, with fixtures for both.

## #62 `codex/c3-review-fixes`

7. (red) `xyn-trace` `Graph::eq` ignores member-to-member edges, so a rewire between indistinguishable members compares equal. `apply_to` trusts that equality and can close an instantaneous feedback loop. Compare member adjacency independently of ID renumbering, or re-run cycle detection on the target before mutating. Regression: an equal-observation rewire that would close a loop is refused.
8. (red) Queue `reconcile` frees slots but keeps supervisor completion and quarantine records for removed paths, so memory grows without bound. Evict them on reconcile, and test that removed paths return no results.
9. A queued plugin that changes before dispatch still spends a child-start budget slot though no child runs. Charge the slot only on a confirmed launch.
10. Staging-limit errors are reported as `Changed`, so an unchanged oversized bundle is never scanned. Use consistent limits and keep limit and I/O errors as distinct outcomes.

13. Hotplug restores a deleted route (`xyn-trace` `device.rs` about lines 304-318). History keeps a route the user deliberately unlinked while the device stayed plugged in, so with auto-restore on, an unplug and replug brings it back. Tell an explicit unlink apart from device teardown, and clear that route's history when the unlink is applied (`forget_route` exists but nothing calls it). Test both orders: an explicit unlink then unplug, and a teardown where the link disappears before the device.

## #63 `codex/c3-lab-measure` (`measure.rs`)

11. (red) Correlation uses one comparison length taken from the shortest overlap. When `max_lag` reaches the end of the capture, every lag compares only the first frame, so a silent first frame yields no latency at all. Use the overlap at each lag with a minimum frame count, and keep the work cap as the sum over lags. Regression: a silent first frame with a lag range spanning the capture.
12. When every score is 0, correlation still reports the first lag with energy, giving a false mismatch. Leave the lag unset unless a score is above 0, and test with signal on disjoint channels.

## #64 `codex/c3-validator`

14. (red) When the relative path is empty, `discovery::stage` does `staged.join(relative)`, which leaves a trailing slash on a bundle root (`Compressor.vst3/`). pluginval then misses the `.vst3` suffix, and the Steinberg Linux loader derives an empty module name. Return `staged` itself for an empty relative path, keep joining non-empty ones, and assert the exact argument suffix in the fixture.
15. (red) `Validator::run` probes `--help` and treats any failure as `ProbeFailed`, but the Steinberg SDK 3.8.0 validator prints its usage and exits 1. Only for `Kind::Vst3`, accept exit 1 when the output matches the SDK usage format, and keep rejecting every other probe failure. Make the fake validator emit SDK usage and exit 1, and check that the run goes ahead.

## #65 `codex/c3-trace-stats` (`stats.rs`)

16. `parse_profiler` rejects the whole capture if a node name contains a `"`, because pw-profiler 1.6.11 doesn't escape names. Fix it at the producer XynOS uses, or document the limit and return an actionable error. Don't repair malformed JSON. Add a fixture with quotes and backslashes in names.
17. `profiler_row` reports the previous cycle's busy time for a follower that was signalled but hasn't woken yet (stale awake and finish timestamps before the signal). Validate wait and busy as one activation sequence, and withhold durations when that phase didn't happen. Add a fixture with a triggered follower whose awake and finish come before its signal.
18. `time_ns` drops pw-top times recorded in decimal-comma locales (`1,5us`). Accept a comma decimal separator.
19. When the clock geometry is missing, `profiler_row` reports driver node latency as the quantum. Keep latency separate from processing geometry, and set the driver quantum only from a valid clock duration and rate. Add a partial-clock fixture.

## For Ethan: two sandbox security findings (#61), confirm and propose only

Ethan chose to keep these (2026-11-29). Don't change code for them yet. Confirm each against the code, then write a short proposed fix in the notes file (what, where, and what it costs, such as needing a PID namespace or a new dependency). The fix itself comes in a later prompt once Ethan has read the proposal.

S1. Code under `block_sockets` can still signal the same-user supervisor, and the filesystem policy doesn't isolate signals either, yet both report `Applied`.
S2. When `block_sockets` is `Unavailable`, `confine` still launches the scanner, so plugin code keeps sockets and process-group cleanup can't be enforced.

Devin has 11 more flags visible only on its own site. Don't go looking for them.

Done when every confirmed item has its test, every branch up to the stack tip is merged forward and pushed, the notes file lists the commit per item, any skipped item with the reason, and the two proposals.
