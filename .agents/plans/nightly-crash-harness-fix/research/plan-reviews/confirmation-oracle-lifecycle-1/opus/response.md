# Focused confirmation: oracle and lifecycle slice, including shared handoff gates

This is a planning review only. Nothing was implemented, and no Rust gate was run. The evidence is limited to the plan text and source excerpts supplied in the request.

## Coverage map

| Requirement | Plan location | Observable acceptance |
|---|---|---|
| A: check scoped to `updated_at` | 01 Oracle contract steps 1–4 | Marker, partial-row and root-in-group tests each reject with the per-ack diagnostic and the stated selected/matching counts |
| A: an empty touched set means superseded or rolled back | 01 step 2; `sqlite_batch_superseded_ack_passes` | Older empty groups pass; a uniform unjournaled later batch passes |
| A: a torn batch still fails, with a hand-corrupted negative control | 01 tests: partial_rows, marker_corruption, uniform_wrong_marker, unacked_partial, timestamp_only | Each fails through `recover_and_verify` with the named diagnostic prefix, in the stated order |
| A: no-crash repro is red on ad82117 and green after the fix | 01 "Write the red test first" | Saved revision, diff, exit code and output contain `256/257`; build failure or zero acks is rejected as proof; same test passes after the fix |
| A: decision on excluding the root | 01 Workload membership | Root unchanged (`attrs=None`, `visit_count=0`, `updated_at==created_at`); exactly 256 leaves carry the final marker |
| A: setup and journal errors are checked | 01 Workload membership; journal parser test | Checked create/update/record calls; final fragment and malformed records do not count as acks |
| C: ready signal after setup | 02 READY_FILE, published after setup plus one warm-up batch (deviation recorded) | `sqlite_batch_10_cycles` ready=10; finite repro asserts ready exists |
| C: delay starts from the signal | 02 Parent lifecycle; `readiness_ordering` | Exact event order; one delay draw; no DelayStarted before release |
| C: bounded wait, clear error on no signal or early exit | 02 `wait_for_ready`, CycleError, abort test | Never-ready, exit-before-ready, ready-then-exit and I/O-error cases fail; abort gives cycles=1, inv=1, matrix=0, exit nonzero, ESRCH |
| C: which scenarios use readiness | 02 Timing policy table | Default and failpoint cycles stay spawn-relative; full-stack unchanged; continuous mode rejected for default/full-stack |
| C: seeded delay stays reproducible | 02 `kill_delay_ms`; 01 baseline vectors | Three or more literal baseline vectors pinned; polling consumes no RNG |
| C: kill lands mid-batch | 02 CLI test; direct-child test | killed_after_ack=10; direct child shows ≥2 valid acks while still running, then SIGKILL |
| C: CI wall-clock cost | 05 Timing and evidence | Pristine vs. after timings for both CI test commands; 20-cycle SQLite sample; 60-second investigation budgets |
| Constraints: counts preserved, harness only | 00; 02 gates; 05 | No count or timeout edits; nightly 1000/50/200 unchanged |
| Shared gates | 01 and 02 gate blocks; 05 baseline/after | fmt, clippy in both CI configurations, lib/bins in both features, harness tests, CLI runs |

## Findings

### F1 — High improvement (not a blocker by itself)
- **Plan section:** 02 "Finite exit contract and default baseline"; 05 "Timing and evidence".
- **Evidence gap:**
  - The plan makes a nonzero exit in an explicit-failpoint or matrix cycle fatal unless the exit code is 101 and stderr names the failpoint.
  - The baseline status sample covers only the default loop. Matrix children currently send stderr to null and their status is discarded (`harness.rs:293-294`, `:315`).
  - The workspace `[profile]` panic strategy was not supplied. With `panic="abort"`, failpoint children would die by SIGABRT, not exit 101.
  - Failpoints firing on non-main threads (the meta actor, or GC threads, e.g. `gc-reap-txn`) were not observed.
  - PR smoke runs 15 matrix cases; nightly runs 750. A rare exit pattern could first appear nightly.
- **Failure mode:** The implementer adds a new fatal check on assumed behavior. Nightly turns red for a reason this PR introduced, which defeats the "green and meaningful" goal.
- **Correction:**
  - In the disposable baseline archive, also redirect child stderr to a scratch file. Run `run --cycles 0 --seed 42 --matrix-passes 10` (150 cases) with the same status instrumentation.
  - Record the exit code and signal for each case, and whether the full stderr contains `failpoint <name> panic`. Also record the profile panic setting.
  - Add a stop gate: if any baseline nonzero matrix exit fails the contract, make it a report-only counter like `default_unexpected_exits` and record it. Do not make it fatal.
  - Specify that the named-text match reads the whole stderr file, not the 4 KiB diagnostic tail.
  - Specify that a matrix lifecycle failure increments `matrix_failures` once, and a random-cycle failure increments `invariant_failures` once.

### F2 — Medium improvement
- **Plan section:** 02 `readiness_ordering`.
- **Evidence gap:**
  - The plan requires the order `[ReadyObserved, DelayStarted, KillRequested, Waited(SIGKILL)]` but never states the cycle's final Result.
  - After Waited, the parent runs the valid-ack check and then `recover_and_verify`. A fake `/bin/sh` child has no store, and the ready file triggers the full-fixture check.
- **Failure mode:** An implementer can't tell whether the test should succeed. They may weaken the ack or fixture check, or add a verifier bypass, to make it pass.
- **Correction:**
  - Have the fake child append one valid newline-terminated `batch_update\t<m>@<t>\t0` line before creating ready.
  - The test asserts the exact event vector plus `Err(CycleError::Verification(_))` whose message starts with `SQLite fixture incomplete`.
  - No verifier injection seam is needed.

### F3 — Medium improvement
- **Plan section:** 00 Outcome C ("120-second lifetime cap"); 02 "Child lifetime if the parent disappears".
- **Evidence gap:**
  - The cap is stated as an acceptance outcome, but no test is named.
  - The suggested "shorter Duration for isolated watchdog subprocess tests" can't reach a subprocess without the hidden option or environment switch the plan forbids.
  - Calling it in-process would exit the test runner.
- **Failure mode:** One of three things happens: the watchdog ships untested, the implementer adds a forbidden hidden option, or a test kills libtest.
- **Correction:**
  - Implement a private `spawn_lifetime_watchdog(limit: Duration, on_expire: impl FnOnce() + Send + 'static)`.
  - Production passes 120 s and a closure that prints `continuous child lifetime cap exceeded` and calls `std::process::exit(nonzero)`. It is armed only in continuous mode.
  - Add `child::tests::readiness_watchdog_fires_after_limit`: a ~50 ms limit, a channel-sending closure, and a check that it fires within a bounded wait and not before the limit.
  - State in 00 that the end-to-end process exit is covered by review, not a behavioral test.

### F4 — Low improvement
- **Plan section:** 02 "Child lifetime if the parent disappears".
- **Evidence gap:**
  - `PR_SET_PDEATHSIG` fires when the spawning *thread* exits, not the parent process.
  - The supplied `main.rs:163` calls `run_cycles` directly, but the `main` attribute and runtime setup were not supplied.
- **Failure mode:** Children spawned from a short-lived or pooled thread get SIGKILLed early. The result is spurious lifecycle failures.
- **Correction:** Add one sentence: library-mode children must be spawned on the thread that owns the guard and outlives the cycle. Never spawn them from a temporary helper thread or a tokio blocking pool. The direct-child tests already spawn from the test thread, which is acceptable.

### F5 — Low improvement
- **Plan section:** 02 "Gates and commit".
- **Evidence gap:** CI's plain `cargo test --workspace` (`ci.yaml:46`) runs every converted integration test without failpoints. Package 02's pre-commit gates run only selected plain `--test harness` tests; 05 covers the full command only after all packages.
- **Failure mode:** A converted default or GC workload test that fails without failpoints gets committed in package 02 and is found only at handoff.
- **Correction:** Add `cargo test -p snapstore-crash` (all targets, no features) to package 02's gates before its commit.

## Already addressed

These are not findings. Each is already explicit in the plan or is an acknowledged limit:
- The warm-up readiness deviation.
- No proof of mid-statement crashes.
- Empty timestamp groups are not a durability proof.
- The tiny race between the pre-kill check and an external SIGKILL.
- No 249 ms post-ready ack threshold.
- Default unexpected exits are report-only.

The 03/04 replay and GC contracts belong to the other slice.

**Seat status: Ready** for the oracle/lifecycle/shared-gate slice. No true blocker was found. F1 should be folded before implementation authorization; F2 and F3 are recommended.
