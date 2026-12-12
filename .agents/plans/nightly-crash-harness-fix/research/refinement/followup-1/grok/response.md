## Finding: a continuous-SQLite lifecycle failure can still finish exit 0

**Evidence.** `main.rs:179-182` exits nonzero only when `invariant_failures + fsck_violations + matrix_failures > 0`. Document 02 replaces that `Err(String)` arm with `CycleError::{ChildLifecycle, Verification}` and leaves `run_cycles` on the first continuous-SQLite lifecycle error “after counting/reporting that attempted cycle.” The only instruction that preserves a failure total is limited to unexpected nonzero default-child exits. The same parent-lifecycle section says “Keep recovery after reaping,” while the timeout path only says to kill, wait, and return a harness error. No section in 02, 03, or 05 adds `ChildLifecycle` to that `failed` sum. The nightly-equivalent gate in 05 is `cargo run --scenario sqlite-batch ...`, which observes process status alone. A ready timeout or pre-ready death that is reaped, recovered, and summarized with zero invariant failures leaves the 200-cycle step green with no batch-phase kill.

**Correction.** In `02-child-lifecycle.md` (Parent lifecycle and Reporting) and the done criteria in `05-execution-handoff.md`:

- Ready timeout, pre-ready exit, post-ready unexpected exit, and ready-file I/O errors return `ChildLifecycle` immediately after the single reap. Recovery runs only after an intentional in-window SIGKILL (ready observed, seeded delay elapsed, `signal() == Some(SIGKILL)`). Those failure paths leave `sqlite_ready_cycles` and `sqlite_killed_after_ack` unchanged.
- `run_cycles` increments `summary.lifecycle_failures` on every `ChildLifecycle`, including the aborting cycle, before it returns. `Verification` stays on `invariant_failures` and the existing collect-and-continue policy.
- `main.rs` prints `lifecycle_failures` in DONE and adds it to the existing `failed` sum before `exit(1)`.
- The abort test requests at least two cycles, uses the injected short deadline, and asserts one attempt, `lifecycle_failures == 1`, and a nonzero value of that same sum. The ten-cycle CLI test asserts `lifecycle_failures=0`, `sqlite_ready_cycles=10`, and `sqlite_killed_after_ack=10`.

## Coverage of the other three traces

Timestamp selection includes every `batch-exp` row at the journaled `updated_at`, then requires leaf IDs 1–256 and the marker, before cohort uniformity and the unchanged-root check. The named controls separate those outcomes: marker 255/256, uniform wrong marker, root selected=257, partial 128/128, and the zero-ack non-uniform fallback. `01`’s `sqlite_batch` gate runs those tests.

Continuous mode flushes the existing `O_SYNC` journal record before `child.ready`, the parent has one `Child` reaper, the real binary is `CARGO_BIN_EXE_snapstore-crash`, and the direct child test requires two acks under `--ops 1` outside the 2–249 ms window. The exit-sum gap above is the hole in that chain.

`03` keeps the master seed, replays `--cycles k+1 --matrix-passes 0` or `--matrix-passes p+1`, and checks the result with `Cli::try_parse_from` plus `next_cycle_seed` and `FAILPOINTS.len()`.

`04` calls `pages().read_via_stale_loc_for_gc_test`, which delegates to `read_sealed_with_retry`. `BeforeFinalize` is before the sweep gate (`gc.rs:334` then `341`); `pack_entries` drops its shard guards before returning; `AfterUnlink` is after that gate is dropped (`392–401`). The zero-counter control is one test in `gc_r2_retry` with `required-features`, checked by `--list`.
