# 09: Real-time boundary and latency (T26)

Branch: `codex/c1-rt-boundary`, from 08's branch.

1. Prove the control-to-audio SPSC handoff and the audio-side drain do not allocate or block. Workspace code forbids unsafe, so use a vetted allocation-counting crate as a dev-dependency (for example `assert_no_alloc` or `allocation-counter`) and record its licence in the notes file.
2. Test queue overflow follows the documented policy, and that reclamation happens off the audio side.
3. Add a criterion benchmark from request parse to acknowledged apply against the mock engine and record p50, p95 and p99 in the notes file, labelled mock-only, against the 50 ms p95 guideline.

Done when: the no-allocation test fails if you deliberately allocate in the drain, and passes without it.
