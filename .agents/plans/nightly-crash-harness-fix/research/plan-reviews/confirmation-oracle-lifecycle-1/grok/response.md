The oracle and lifecycle slice is blocked. One integration-test contradiction makes the required continuous-child proof uncompilable as written. The other items below are concrete plan corrections, not new scope.

## Coverage map

| Requirement | Plan location | Observable acceptance |
|---|---|---|
| Red 256/257 proof before any workload or oracle edit | 01 “Write the red test first” | On ad82117 plus only `sqlite_batch_no_crash_repro`, `--lib` exact test fails and the output contains `256/257 nodes updated (not all-or-nothing)`; revision, test-only diff, command, exit code, and output are saved |
| Same test green after the fix; three real acks; root unchanged; 256 leaves at the final marker, stamp, and visit count | 01 tests | `sqlite_batch_no_crash_repro` passes; package 02 adds `child.ready` for this finite `ops=3` run |
| Root 0 stays out of batches; leaves 1–256 are the cohort; failed creates do not shrink the cohort | 01 “Workload membership” | Workload built from leaf ids only; `.take(256)` removed; create and `update_nodes` or journal errors abort the child with context |
| Journaled `(marker, updated_at)` selects every `batch-exp` row with that `updated_at`, including a stamped root | 01 oracle steps 1–4 | `sqlite_batch_root_in_timestamp_group_is_detected` fails in `recover_and_verify` with selected=257 or id 0 and the atomicity prefix, before the root check |
| Empty timestamp group is legal; nonempty group must be exactly ids 1–256 and every row must carry the marker | 01 oracle; superseded and partial-row tests | `sqlite_batch_superseded_ack_passes` passes with an older empty group, a uniform unjournaled later batch, and a no-batch fixture; `sqlite_batch_partial_rows_are_detected` rejects selected=128 matching=128 on the atomicity prefix |
| Marker-only and uniform wrong-marker tears | 01 tests | Attrs corruption rejects selected=256 matching=255 on the atomicity prefix; uniform wrong marker stays cohort-uniform and still rejects on that same prefix |
| Unacknowledged and timestamp-only tears; pristine leaves may have distinct `created_at` | 01 oracle and tests | `sqlite_batch_unacked_partial_rows_are_detected` and the leaf timestamp tear reject on `SQLite batch cohort non-uniform`; root-only `updated_at` corruption rejects on the immutable-root diagnostic; the distinct-create-time pristine control passes |
| Ready incomplete fixtures fail; unready partial setup with no batch passes; only newline-terminated valid acks count | 01 tests | `SQLite fixture incomplete` for a ready fixture missing a leaf; unready partial setup passes; unterminated tail and malformed lines are not acks; ready with zero valid acks, a missing journal, or an injected open or read error fails; unready missing journal stays legal |
| Same recovery path for crashes and unit fixtures; verifier stays private | 01 change surface | `recover_and_verify(scratch, cycle_seed)` remains the entry; `verify_sqlite_batch` is private; negative controls miss unrelated fsck failures |
| Journal flush is visible before drop; `gc_done` shape stays | 01 `journal_record_visible_before_drop`; oracle parser | Second handle reads the flushed line; non-batch replay, including an arbitrary `gc_done` third field, stays intact |
| Literal pre-change delay vectors | 01 before the workload change; 05 baseline archive | Three `(master_seed, cycle_index, cycle_seed, delay_ms)` vectors from seeds 42 and 77777, from the ad82117 `rand 0.8` schedule, recorded before the helper exists |
| SQLite random cycles: ready after checked setup plus one journaled warm-up, then the unchanged seeded delay, then SIGKILL and wait | 02 timing table and parent lifecycle | `kill_delay_ms` is `StdRng::seed_from_u64(cycle_seed ^ 0xdeadbeef).gen_range(2u64..250)` at the single library delay site; polling draws no RNG |
| Ten real CLI cycles killed after a valid ack | 02 `sqlite_batch_10_cycles`; 05 20-cycle sample | Real `snapstore-crash` binary, seed 77777, matrix 0: exit 0, cycles=10, inv/fsck=0, ready=10, killed_after_ack=10; `post_ready_acks` recorded and not gated on 249 ms |
| Continued batching past warm-up and past `--ops 1` | 02 `sqlite_batch_continuous_child_progresses` | Direct child, `--until-killed --parent-pid <supervisor>`, still running, at least two newline-terminated valid acks within 30 s, then reaped SIGKILL |
| Ready, then delay, then kill, including pre-kill exit | 02 `readiness_ordering` | Actual parent transitions record `[ReadyObserved, DelayStarted, KillRequested, Waited(SIGKILL)]`; pre-kill `try_wait` rejects an already exited child, including preexisting SIGKILL |
| Parent death and startup PID mismatch | 02 `readiness_parent_death_stops_writer` | Linux: ready and progress, then supervisor SIGKILL, then writer PID is Z or absent within 5 s; mismatched `--parent-pid` exits nonzero before ready |
| Abandoned-writer cap | 02 child lifetime | Continuous child only: `set_pdeathsig(SIGKILL)` plus expected-ppid recheck before stores; 120 s watchdog prints `continuous child lifetime cap exceeded` and exits nonzero; finite mode does not arm either |
| First continuous SQLite lifecycle failure aborts the run | 02 parent lifecycle; `readiness_lifecycle_error_aborts_continuous_run` | One spawn, `total_cycles=1`, `invariant_failures=1`, `fsck_violations=0`, `matrix_cycles=0`, existing failure sum exits 1; same assertion with `--features failpoints` |
| Finite cycles always recover; named failpoint panic is the only permitted nonzero child failure; default unexpected exits stay report-only | 02 finite exit contract; `readiness_finite_exit_contract` | Exit 101 and stderr containing `failpoint <requested-name> panic`; wrong name, generic panic, and argument errors are lifecycle failures; recovery still runs; `default_unexpected_exits` does not enter the failure sum when recovery succeeds |
| Default, explicit-failpoint, and full-stack timers stay as they are | 02 timing table | Default and any explicit failpoint or matrix case stay finite and spawn-relative; full-stack keeps its existing server readiness |
| Integration tests stop spawning the test binary | 02 “Reporting and actual executable” | Every former `run_cycles` use in `tests/harness.rs` becomes `env!("CARGO_BIN_EXE_…") run …`; existing inv, fsck, matrix, total-cycle, and full-stack skip assertions remain |
| Baseline cost and default status before edits | 05 timing excerpt | Disposable ad82117 archive; `harness.rs:315` wait status logged there only; warm `/usr/bin/time -p` workspace and failpoints test pairs; after implementation the same commands, plus sqlite 10, smoke 25/1, and sqlite 20 |
| Nightly counts, seeds, and budgets | 00 and 05 | 1000 default cycles, matrix passes, 200 sqlite cycles, 120 min and 90 min budgets unchanged |
| Scenario named in lifecycle and verification repros | 02, delegated to 03 | Both paths call 03’s formatter; this slice does not re-specify prefix replay or shell quoting |
| Product paths, 0vhg, mlnm, feature flags, and back-compat | 00 non-goals; 01–02 change surface | Crash crate and tests only in this slice; no metadata COMMIT or sidecar changes |

Cross-slice items left to the other seat: prefix replay’s master-seed command, and GC eviction, local probes, isolated counter equality, and the deep run. Sibling control-plane at CI pin `ca9ee9048d7fca8eec5fe512011b011128e2b0c3` (`.github/workflows/ci.yaml`) is a technical prerequisite already stated for 05, not a Matt question. Every cargo gate in 01, 02, and the 05 excerpt is a future implementation gate. None is claimed to have been run.

## Findings

### 1. Blocker — continuous-progress proof cannot call the shared parser

- Plan section: 02 “Tests and acceptance” (`sqlite_batch_continuous_child_progresses`) and its `--test harness` gate; 01 “Do not export the private verifier”; 02 `env!("CARGO_BIN_EXE_snapstore-crash")`.
- Evidence: `crates/snapstore-crash/Cargo.toml` names the bin `snapstore-crash`. `lib.rs` does not export a journal parser. Cargo sets `CARGO_BIN_EXE_<name>` only for integration tests and benchmarks, and it replaces `-` with `_`, so the macro that exists is `CARGO_BIN_EXE_snapstore_crash`. Integration tests link the library without `pub(crate)` or `#[cfg(test)]` items. `tests/harness.rs` is that separate crate.
- Failure mode: the agent copies the macro, the integration test does not compile, and the agent then either exports `recover_and_verify` or counts raw journal lines with a second parser. The `--ops 1` override and the two-ack rule can pass while the ack grammar drifts from the oracle.
- Correction: keep the verifier private. Put the pure newline and `BatchAck` grammar in one std-only file, `mod` it from the crash crate, and `#[path]` that same file from `tests/harness.rs`. The progress test calls that function and asserts at least two acks. Spawn `env!("CARGO_BIN_EXE_snapstore_crash")`. The shown manifest lists `tempfile` only under normal dependencies; add `tempfile = "3"` to `[dev-dependencies]`, or build the temp directory with `std`.

### 2. Important — ready membership is specified both with and before root immutability

- Plan section: 01 “Oracle contract” and `sqlite_batch_root_in_timestamp_group_is_detected`, `sqlite_batch_ready_fixture_missing_leaf_is_detected`, and `setup_sqlite_batch_fixture`.
- Evidence: `actor.rs` stamps `updated_at`, attrs, and `visit_count` on every updated row, so a root included in `update_nodes` fails immutability and the exact id set. The same 01 paragraph requires ready fixtures to have immutable root fields and also requires per-ack rejection of selected=257 before the unchanged-root check. A ready zero-ack pristine fixture hits the zero-ack rule. The helper’s return type is `Vec<NodeId>` while today’s code seeds that vector with `NodeId(0)` (`child.rs` 534–561).
- Failure mode: the first check rejects the root-in-group fixture as an immutable-root failure, the missing-leaf fixture is rejected as a zero-ack journal, and the agent edits the tests to match. The helper still returns root first, so deleting `.take(256)` keeps root in the batch.
- Correction: fix this order. If `child.ready` exists, require the id set `{0} ∪ {1..=256}` and a readable journal with at least one valid ack. Run per-ack checks next. Then apply root immutability whenever a root row exists: `attrs=None`, `visit_count=0`, `updated_at==created_at`. Then cohort uniformity. Use these prefixes: `SQLite fixture incomplete`, `SQLite batch atomicity violated for marker {marker} at updated_at {ts}`, `SQLite root mutated`, `SQLite batch cohort non-uniform`. The missing-leaf fixture must already contain one valid uniform ack. `setup_sqlite_batch_fixture` returns leaf ids `1..=leaf_count` only.

### 3. Important — closed SQLite copies still need a checkpoint

- Plan section: 01 fixture reuse; 05 “never copy a live SQLite WAL”.
- Evidence: the workload is WAL with `synchronous=FULL`. `MetaDbInner::drop` sends `Shutdown` and joins the actor (`lib.rs` 107–121). That excerpt does not show a `wal_checkpoint(TRUNCATE)`. Copying `-wal` and `-shm` after close is a common source of lock and malformed-image errors. The supplied evidence does not include `SnapshotStore`’s drop path.
- Failure mode: corruption tests fail while opening the copy. The agent then weakens the oracle assertions or points recovery at the shared pristine directory.
- Correction: after every handle is dropped, open the pristine file with the crate’s `rusqlite` and run `PRAGMA wal_checkpoint(TRUNCATE)`. Copy only `tree.db` into each test directory. Open the copy read-write once before mutation. The `OnceLock` source stays unmodified.

### 4. Important — finite report-only success needs a recoverable scratch

- Plan section: 02 `readiness_finite_exit_contract` and “Finite cycles ALWAYS recover/verify”.
- Evidence: `recover_and_verify` opens the scratch store and meta database. A `/bin/sh` child that only exits does not create one. Empty or missing scratch is not the successful default recovery the report-only rule depends on.
- Failure mode: recovery always returns `Err`, so `default_unexpected_exits` never stays out of the failure sum in this test. The agent stubs recovery as success and the finite path can skip real recovery while the test stays green.
- Correction: in the unit test, build one closed valid default-scenario scratch with the real meta and store types, and have the fake child copy those files into the parent-supplied directory before exiting. Use a copy that recovers `Ok` for the report-only nonzero default exit, and a mutated copy that recovers `Err` for “errors remain visible”. Production code keeps calling real `recover_and_verify` with no hook. On a lifecycle abort at attempt N, `total_cycles` is N, counting earlier successes and this attempt. Declare the child guard before `TempDir` so Rust drops the guard first.

### 5. Important — seeded delay is pinned on the helper, not on the parent run

- Plan section: 01 delay vectors; 02 `sqlite_batch_10_cycles` and `kill_delay_ms`; 05 20-cycle sample.
- Evidence: `harness.rs` 163 draws `cycle_seed` from the master RNG, and 248–249 sleep `gen_range(2u64..250)` from `cycle_seed ^ 0xdeadbeef`. The supplied excerpt starts at the loop, so initialization above line 162 is an evidence gap. DONE keys listed in 02 have sums only. No per-cycle `delay_ms` is visible to `tests/harness.rs`.
- Failure mode: the probe assumes the first master draw is cycle 0, or types the range as `2..250` without `u64`. The helper unit test passes, the parent sleeps a different value, and the ten-cycle test still passes because it never reads the delays.
- Correction: capture vectors by running the unmodified `run_cycles` seeding and draw sequence from ad82117, including any draw before the loop, using `2u64..250`. Keep the master RNG at exactly one `gen::<u64>()` per random cycle and per matrix case. Log `delay_ms=<u64>` from the actual parent delay site. The ten-cycle test compares all ten logged values to the captured seed-77777 vectors.

### 6. Important — one strict reader can change default and `gc_done` replay

- Plan section: 01 “Use one private journal reader” and “Preserve gc_done’s arbitrary third field and existing non-batch replay semantics.”
- Evidence: `parse_journal` (`harness.rs` 389–406) uses `BufRead::lines()`, keeps a final unterminated line when it has three fields, and turns open failure into an empty vector. `Journal::record_raw` writes `gc_done` with a non-numeric third field (`child.rs` 76–85). The GC replay checks that consume those entries are not in this packet.
- Failure mode: the strict batch reader becomes the only recovery parser. A torn `gc_done` line disappears, or a missing journal on an unready default cycle becomes a hard error. Default kill behavior changes even though this package is the SQLite oracle.
- Correction: parse `batch_update` only with the strict newline, UTF-8, three-field, `u64` step reader, and propagate its I/O errors. Leave the existing `parse_journal` path in place for every other op. Add one library fixture with a complete `gc_done` line plus a parseable unterminated tail, and require the complete `gc_done` entry to remain visible to existing non-batch replay.

**Seat status: Blocked**
