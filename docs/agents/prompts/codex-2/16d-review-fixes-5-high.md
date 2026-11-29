Effort: high (block B2, prompts 16c and 16d)

# 16d: Devin's findings on 17, 18 and 19 (PRs #22, #23, #24)

Run straight after 16c, at the same effort, before block C. Fix each item on the branch where its code was added (named per item), then merge forward through the stack in order (`codex/c2-journal` to `c2-audio-clips` to `c2-automation` to `c2-hardening`), run the checks on each branch, and push. Never rebase or force-push.

Devin flagged these on the PRs at 31c42c8, 9e3c263 and c35acb4. Claude read the code for items 2 and 3 and confirmed them; items 1 and 4 match the code paths cited but weren't run.

## 1. One size budget for migration, replay and undo (Devin, red on #22 and #23, yellow on #24)

Same class as 16c items 1 and 2, so design them together. Each schema bump adds empty fields: schema 4 to 5 adds about 108 bytes (assets, audioClips, tempoMap) and 5 to 6 adds about 21 (automationLanes). `replay_record` checks every recovered revision against the live snapshot limit, so an acknowledged journal edit made near the old limit now fails replay, and writable open truncates it and everything after it. Separately, `project_payload` can expand compact `f32` values, so a migrated model can be larger than its file, and undo after shrinking it fails in `Journal::prepare` because the undo record exceeds the record cap.

Fix: keep the live edit budget for new edits, but give recovery and history their own bounded limits derived from the checkpoint storage limit in 16c item 2, with the migration overhead accounted for. A record the live session acknowledged must replay after any schema migration. A replay that fails only because of a format or size change keeps the journal tail and reports a warning instead of truncating. Undo and redo records use a bounded compact model encoding.

Tests: a near-limit schema 4 checkpoint with an acknowledged gain edit, and a near-limit schema 5 checkpoint with a near-limit edit followed by a second edit, each reopen with every edit restored and the journal intact. A paged legacy project: remove a track, undo, reopen, and the undo is recovered.

## 2. Saving a project onto an audio asset overwrites the audio (Devin, red on #22; branch `codex/c2-audio-clips`)

`check_destination` in `storage.rs` accepts any regular file, so `project.save` to `takes/vocal.wav`, a registered asset, replaces the audio with checkpoint JSON, while clips still point at that path and hash.

Fix: `project.save` refuses a destination that is a registered asset path, and refuses to replace an existing file that isn't a XynOS checkpoint (check the envelope before replacing), with a clear error. Creating a new file and overwriting an existing checkpoint still work.

Test: saving to a registered asset fails and leaves its bytes unchanged; saving over any other non-checkpoint file fails the same way; saving over an existing checkpoint still succeeds.

## 3. Cloning a channel drops its automation (Devin, yellow on #23; branch `codex/c2-automation`)

`Project::clone_track` copies static settings and retained effects but no automation lanes, so `channel3 = channel2` loses the volume ramp and plugin envelopes, against docs/04-xynscript.md.

Fix: copy the source's lanes inside the staged clone, remapping the track id and each retained effect id, skipping lanes for excluded effects, and going through the lane capacity checks.

Test: clone a channel with a volume lane and a plugin lane; both appear under the new ids, undo removes them, and editing the clone's lanes leaves the source unchanged.

## 4. MCP rejects a valid latency report for a full mixer (Devin, yellow on #24; branch `codex/c2-hardening`)

`unix::call` runs `check_json_limits` on responses with the request item limit. `mixer_latency` returns one map entry per insert, so 128 tracks with 32 inserts plus a master insert makes 4,097 entries, and the MCP tool returns an I/O error.

Fix: give native response parsing its own item limit sized to the largest valid response, with the bound and Big-O documented. Don't raise the limit for requests or files.

Test: an MCP round trip of the maximum-size latency map succeeds; a response over the new limit still fails.

Done when: each new test fails without its fix and passes with it, and fmt, clippy with `-D warnings`, and `cargo test --workspace --locked` pass on every branch in the stack. Update `contracts/control-api.md`. Log as chain 16d in `docs/agents/codex-2.md`, with `scripts/check` marked "pending: Claude runs scripts/check". Then stop for Ethan before block C.
