# Refinement review: nightly-crash-harness-fix

## Requirement and gate map

| Req / policy | Plan location | Observable acceptance | Status |
|---|---|---|---|
| A: updated_at-scoped check | 01 "Oracle contract" steps 1–4 | Per-ack nonempty selection equals leaves 1–256, all carrying the marker | Covered; see F1 (test isolation) |
| A: deterministic no-crash repro, red then green | 01 "Write the red test first"; 05 step 1 | `--lib` test fails with `256/257` on ad82117 plus test only; same test passes after fix | Covered; see F4 |
| A: root decision | 01 "Workload membership" | Root unchanged (`attrs=None`, `visit_count=0`), batch is leaves 1–256 | Covered and justified |
| A: torn-batch negative control | 01 "Required tests" (marker corruption, partial, unacked partial) | Recovery rejects each through `recover_and_verify` | Partly covered; F1 |
| B: scenario in every repro and a unit test | 03 | Table test over default, SQLite, full-stack, failpoint and matrix; prefix-seed test | Covered; F5 |
| C: ready signal, bounded wait, clear errors | 02 "Parent lifecycle", readiness unit tests | Timeout, early exit and ready-then-exit each produce a named error, then kill and reap | Covered |
| C: which scenarios, seeded delay | 02 timing table; delay unit test | SQLite random cycles only; `cycle_seed ^ 0xdeadbeef`, `gen_range(2..250)` unchanged | Covered; F6 (default justification) |
| C: CI wall clock | 05 "Timing and evidence"; experiments | Measured baselines; post-change samples required | Covered; F8 |
| C: kills land after ≥1 acked batch | 02 `sqlite_killed_after_ack=10` | Real CLI ten-cycle test | Covered; F2, F7 |
| D: deterministic R2 via GcHooks, byte-verified | 04 "Deterministic exerciser" | Local verified-probe count >0 plus byte compare; both asserts kept | Covered; F3 |
| D: negative proof | 04 `gc_r2_retry` target | Disabled run gives delta 0, enabled run gives delta >0, one test per process | Covered |
| No product behavior change | 04 seam justification; 05 DoD | Seam is cfg-gated; feature-off builds unchanged | Covered |
| fmt / clippy / test as CI runs them | 05 "Full CI-equivalent gates" | Listed commands, including the new `--test gc_r2_retry` | Covered |
| Small nightly runs, gc_properties env | 05 "Small nightly-equivalent gates" | 10-cycle runs, GC 64/500 cases, deep-branch focused test | Covered; F9 |
| `CARGO_TARGET_DIR` outside repo, PATH | 05 "Prepare" | Exports given | Covered |
| Clean-room | not mapped | — | Gap; F10 |
| Beans read-only | 05 "Prepare" (weak wording) | — | Gap; F10 |
| Commit identity, no git config change | 05 | Exact `git -c …` form | Covered |

## Findings

### F1 — Blocking: the uniformity check masks the required updated_at check in every negative control

- **Plan location:** 01 "Oracle contract" and "Required tests".
- **Evidence:** All three negative controls produce non-uniform leaves:
  - changing one leaf's attrs,
  - updating 128 of 256 leaves,
  - the unacked subset.
  
  So the cohort-uniformity check alone rejects all of them. The plan only requires "the intended batch error". It does not fix an order between the two checks or require distinct diagnostics.
- **Failure mode:** An implementer writes a buggy or vacuous timestamp-scoped check, for example comparing against the wrong field or skipping the cardinality test. Every test still passes because uniformity fires. Requirement A's specific check is then unverified.
- **Correction:**
  1. Run the per-ack timestamp/cohort check before the uniformity check.
  2. Give the two checks distinct message prefixes, e.g. `SQLite batch atomicity violated for marker … at updated_at …` versus `SQLite batch cohort non-uniform …`.
  3. Each control asserts its expected substring: marker corruption and acked partial hit the per-ack message; the unacked partial hits the uniformity message.
  4. Add `sqlite_batch_uniform_wrong_marker_is_detected`. Use raw SQL to rewrite all 256 leaves' attrs to a different marker while keeping the journaled `updated_at` and `visit_count`. The cohort stays uniform, so only the per-ack marker check can reject it.

### F2 — Improvement: readiness and ack counting assume the journal survives SIGKILL

- **Plan location:** 02 "Create it only after … first successful batch journal flush"; ack counting from complete journal records.
- **Evidence / gap:** No excerpt shows `Journal::record`'s buffering. The current code ignores its result (`.ok()`). If it writes into a userspace `BufWriter` without flushing each record, SIGKILL drops acked lines:
  - `sqlite_killed_after_ack` could read 0;
  - the per-ack oracle silently checks fewer batches.
- **Failure mode:** The ten-cycle test fails on `killed_after_ack` for a reason unrelated to timing. Or the implementer "fixes" it by loosening the assertion.
- **Correction:** Add a 01/02 prerequisite: read `Journal::record`. Require each record to reach the kernel (write plus flush per record; no fsync needed for a live-OS kill) before `update_nodes` acknowledgment is considered journaled. If it is buffered, flush per record in the crash tool's journal, which is harness code rather than product code. Add a unit assertion that a recorded line is readable from a second file handle before the writer is dropped.

### F3 — Improvement: the BeforeFinalize capture may contend with GC-held locks

- **Plan location:** 04 step 2, calling `pack_entries(pack)` inside the `GcPoint::BeforeFinalize` callback.
- **Evidence / gap:** The plan states only that AfterUnlink runs after the sweep gate is dropped. It is silent on what GC holds at BeforeFinalize. `pack_entries` reads the index, and the sabotage comment mentions an "under-gate read-only restriction".
- **Failure mode:** If the index lock is held and non-reentrant at that point, the fixture deadlocks or hangs a 90-minute shard.
- **Correction:** Require the implementer to cite the locks held at each candidate hook point from `gc.rs` before choosing. Preferred order:
  1. Capture at `BeforePackSweep(p)` or `AfterCopy(p)` if no index lock is held there. Both still precede repoint, so locations still point into p.
  2. Otherwise capture `index.get` results from outside the callback for the fixture's known hashes, after the hook reports the pack ID.

  Add a test timeout guard: the fixture runs in a thread joined with a 60-second bound and fails with "hook-point deadlock" rather than hanging.

### F4 — Improvement: the in-process red test assumes `run_child` returns

- **Plan location:** 01 red test, which calls `child::run_child` in-process.
- **Gap:** `run_child`'s tail and its child-binary wrapper are not shown. If `run_child` or the scenario path calls `std::process::exit`, installs a panic hook, or leaves the meta actor thread holding the DB, the test process dies or recovery races an open writer.
- **Failure mode:** The red proof shows an abort or "no matching test" instead of the `256/257` message. The plan correctly says this does not count, but the fix is not stated.
- **Correction:** Add a precheck to 01: confirm `run_child` returns normally and that dropping `SnapshotStore`/`MetaDb` joins actor threads. If either fails, wrap it with a private finite-workload function that returns, called by both `run_child` and the test. It must not be public.

### F5 — Improvement: the repro seed-schedule test can drift from production

- **Plan location:** 03 `repro_prefix_preserves_failing_cycle_seed`, which "reconstructs the actual StdRng draw schedule".
- **Failure mode:** The test re-implements the draw order. A later change to `run_cycles`, such as an extra draw, keeps the test green while printed repros stop replaying.
- **Correction:** Factor the derivation into one private function, e.g. `fn cycle_seed_schedule(master, cycles, passes) -> impl Iterator<Item = (Phase, u64)>`. Use it both inside `run_cycles` and in the test. Assert that the k-th element of the full schedule equals the last element of the schedule parsed from the emitted command's `--cycles`, `--matrix-passes` and `--seed`.

  Also verify the actual CLI flag spelling for the operation count, which the plan calls `--ops-per-cycle`, by parsing the emitted command through the real parser in the unit test, not just by string match.

### F6 — Improvement: the default-scenario timing decision lacks evidence

- **Plan location:** 02 timing table; C requires "decide … with justification".
- **Evidence / gap:** Default runs at about 0.157 s per cycle including recovery, while the kill window reaches 249 ms. A material share of default children may finish before the kill. The plan's only stated justification is cost.
- **Failure mode:** The decision is undocumented in evidence. Reviewers cannot tell whether the default loop still gives mid-workload kills.
- **Correction:** CycleOutcome already observes the exit status. Add a DONE field `default_completed_before_kill` (non-asserted). Record its value for `--cycles 25 --seed 42` and a 200-cycle sample in the evidence. Justify the spawn-relative choice with that number: default setup is milliseconds, unlike SQLite's ~1 s. If most children complete first, record it as a known coverage limit rather than widening scope.

  Also count "unexpected nonzero default exit" in a distinct summary field, not `invariant_failures`. This tightening may expose previously hidden child panics, and triage must distinguish them.

### F7 — Improvement: no evidence that kills land during continuous batching, not at the ready edge

- **Plan location:** 02 acceptance (`sqlite_killed_after_ack=10`).
- **Gap:** Each child is guaranteed exactly one acked warm-up before ready. `killed_after_ack` would be 10 even if the post-ready loop were broken, for example blocked or erroring silently.
- **Correction:** Add a DONE field `sqlite_post_ready_acks`, the sum over cycles of (complete acks − 1). Assert it is >0 in the ten-cycle CLI test. With delays mostly over 30 ms and batches of ~15–30 ms, a zero across ten seeded cycles indicates a broken loop, not slowness. Separately, the child must treat an `update_nodes` or journal error after ready as fatal (nonzero exit). The plan already makes that a harness failure, and this makes the progress claim observable.

### F8 — Improvement: PR CI cost omits test duplication

- **Plan location:** 05 timing; 02 converts integration tests to real CLI children.
- **Evidence:** CI runs `cargo test --workspace` and also `cargo test -p snapstore-store -p snapstore-crash -p snapstore-meta --features failpoints`. Both now execute `sqlite_batch_10_cycles`, each about 12–20 s locally, plus real default and matrix children that were previously vacuous (exit 101).
- **Correction:** State the expected PR CI delta explicitly, roughly 30–60 s locally, and require timing both CI test commands in the evidence. Keep both runs, since feature-on and feature-off binaries differ. If the delta exceeds the 60 s budget in 05, stop and report rather than reducing cycles.

### F9 — Improvement: removing the racing reader drops a concurrent-read safety exercise

- **Plan location:** 04 replaces `exercise_r2_retry(3000)` entirely.
- **Evidence:** The old exerciser also ran `verify_ref` concurrently with up to 3000 aggressive GC cycles. Any wrong bytes failed the test. That is a safety check, not only coverage.
- **Gap:** The plan says R1/R2 properties remain, but does not confirm the generated tapes include a concurrent reader.
- **Correction:** Check whether `run_case` performs reads concurrent with GC. If it does not, keep a bounded racing-reader loop, e.g. 100–200 cycles with no counter assertion, inside the deep branch only. This keeps a concurrent byte-safety check without coverage flakiness.

  Also mirror the nightly shard command form exactly in the 64/500-case gates (same env vars and features, any thread settings). The seed may differ.

### F10 — Improvement: clean-room and beans policy not mapped to an acceptance check

- **Plan location:** 05 "Prepare" ("Follow the session's current issue-tracking authorization"); no clean-room gate.
- **Gap:**
  - The plan text cites a specific host model for setup timings. Comments in workflow, test or commit text could carry host names or absolute paths.
  - The beans wording permits mutations if a later session is loosely authorized, contrary to the operator scope.
- **Correction:**
  1. Add to 05's DoD a grep over the staged diff and the plan directory for `<home-prefix>/`, `<user-prefix>/`, `$HOME`-expanded paths, hostnames and the host model name. Fail if found, and use neutral phrasing such as "slower-fsync host".
  2. State "No `bn` mutations in this PR's implementation; read-only `bn` only."

## Verdict

One blocking finding (F1), which is a small test-ordering and diagnostic correction plus one added control. The other findings are small additions inside the existing packages. No architectural change is needed; the selected design meets A–D and the gates once these corrections are folded in.
