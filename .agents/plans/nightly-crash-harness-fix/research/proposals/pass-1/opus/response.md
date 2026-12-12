# nightly-crash-harness-fix: implementation proposal (Opus seat)

## 1. Central idea

Make every crash-suite signal **deterministic where it must be and random only where randomness is the point**.

- **Batch verifier.** Replace the "count the marker over all rows" check. The new check has three parts, all scoped to a fixed, known batch row set:
  - (a) a per-journaled-batch, `updated_at`-scoped check (all-or-nothing, cardinality-checked);
  - (b) a whole-set uniformity check that catches torn batches that were never acknowledged;
  - (c) a durability floor from the latest acknowledged batch.
- **Clean-run oracle.** Prove the verifier against an in-process, no-kill run of the real child workload. This is red on `origin/main` with exactly `256/257`.
- **Negative controls.** Prove the verifier still catches tearing with deliberately torn databases built through the public `MetaDb` API.
- **Kill timer.** Start the random kill delay from a child "ready" file, for `sqlite-batch` only.
- **Real child in integration tests.** Point integration tests at the real child binary. Today they spawn the libtest runner, which is a vacuity hole. Count how often kills land after at least one acked batch.
- **Repro hints.** Make every printed repro command actually reproduce. Today none can: see §3.B.
- **GC R2 coverage.** Replace the racing reader with a `GcHooks`-driven stale-location read. It captures old locations at `BeforeFinalize(p)` and replays one at `AfterUnlink(p)` through the real `read_sealed_with_retry`, via a one-line, feature-gated pagestore entry point.

No production path changes. The only non-test code touched is:
- the `snapstore-crash` harness and child (a test tool);
- one `#[cfg(any(test, feature = "gc-test-hooks"))]` method in pagestore.

## 2. Ownership and state

| State | Owner | Lifetime |
|---|---|---|
| Batch row set (root `NodeId(0)` + leaves `1..=256` in `batch-exp`) | `child.rs` constants, read by `harness.rs` | per cycle scratch |
| Journal `batch_update` entries `marker@updated_at` | child writes (O_SYNC), harness parses | per cycle scratch |
| Ready file `scratch/child.ready` | child creates after setup; parent polls | per cycle scratch (tempdir, never stale) |
| Child stderr `scratch/child.stderr` | parent redirects; tail read on harness error | per cycle |
| Kill delay | parent, `StdRng(cycle_seed ^ 0xdeadbeef).gen_range(2..250)` (unchanged draw) | per cycle |
| Coverage counters (`batch_killed_after_ack`, `batch_completed_before_kill`) | `Summary` | per run |
| `GC_READ_RETRIES` | pagestore static (process-global, monotone) | per test process |
| Stale-location capture | `gc_model` exerciser closure (`Arc<Mutex<..>>`) | per exerciser call |

## 3. Design

### A. Batch invariant

**Root exclusion: yes.**
- **Intended set.** The workload intended 256 leaves; `take(256)` over `[root]+leaves` is an off-by-one. Batching exactly leaves `1..=256` gives a fixed, known set of size 256.
- **Free control row.** No batch may ever stamp the root. Its `updated_at` and `attrs` must never match a batch, which detects writes leaking outside the transaction's row set.
- **Alternative.** Including all 257 rows would also be consistent, but it gives up the control row.

**Child changes (`run_sqlite_batch`):**
- `node_ids` holds leaves only. Batches update all of `node_ids`, and `take(256)` is removed.
- Root and leaf `create_node` become `.expect(...)`. With the ready gate, setup is never killed, so any setup failure is a real error. Swallowing it would let the batch set silently shrink.
- After setup, the child creates `scratch/child.ready` (an empty file, written after the anchor snapshot and all 257 creates). It is not fsync'd: SIGKILL is not power loss, so the dentry survives.
- New shared constants in `child.rs`:
  - `pub(crate) const BATCH_EXPERIMENT: &str = "batch-exp";`
  - `pub(crate) const BATCH_LEAVES: u64 = 256;`
  - `pub(crate) const READY_FILE: &str = "child.ready";`

**Verifier changes (`harness.rs`):**

```rust
struct BatchAck { marker: u64, updated_at: u64 }          // parsed "m@t"
struct LeafState { updated_at: u64, attrs: Vec<u8>, visit_count: u64 }

fn parse_batch_acks(journal: &[JournalEntry]) -> Vec<BatchAck>;
fn check_sqlite_batch(meta: &MetaDb, acks: &[BatchAck], strict_setup: bool) -> Result<BatchStats, String>;
//   loads all rows of batch-exp (limit 1024), splits root / leaves
//   strict_setup (ready file present): root present && leaves.len() == 256
fn check_leaf_uniformity(leaves: &[NodeRow]) -> Result<Option<LeafState>, String>;   // (b)
fn check_journaled_batches(root: Option<&NodeRow>, leaves: &[NodeRow], acks: &[BatchAck]) -> Result<(), String>; // (a)
fn check_batch_durability(state: Option<&LeafState>, acks: &[BatchAck]) -> Result<(), String>;                    // (c)
```

**(a) Scoped check.** This is the operator-mandated check, made tear-sensitive. For each ack `(M, T)`:
- Let `S_T` be the leaves with `updated_at == T`.
- `S_T` must be empty (superseded by a later commit) or equal to all leaves (`|S_T| == leaves.len()`).
- Every row in `S_T` must carry `attrs == M`.
- The root's `updated_at != T`.

"All rows stamped with T carry M" on its own does **not** fail a torn batch. Torn rows carry both T and M, and the untouched rows simply keep older stamps. The cardinality clause is what makes it fail.

**(b) Uniformity.** Every batch touches every leaf, so after any recovery, either:
- no leaf has `visit_count > 0` or `attrs.is_some()` (no batch ever committed), or
- all leaves share identical `(updated_at, attrs, visit_count)`.

This is the only check that catches a torn batch that was killed mid-COMMIT and therefore **never journaled**. That is the actual crash case. Both the old check and a purely journal-scoped check are blind to it.

**(c) Durability.** Let `A` be the last journaled ack. If acks exist:
- the uniform state must exist;
- `state.updated_at >= A.updated_at`;
- if equal, `state.attrs == A.marker`;
- `state.visit_count >= acks.len()`.

This holds because acks are sent after COMMIT under `synchronous=FULL`. The equal-or-greater case allows a later committed batch whose ack was lost to the kill. This does not overclaim: the out-of-scope `0vhg` COMMIT-failure ack issue cannot trigger under SIGKILL, and the sqlite-batch loop runs without failpoints.

**Scenario-aware dispatch.** `recover_and_verify(scratch, cycle_seed, scenario)` runs `check_sqlite_batch` iff `scenario == SqliteBatch`, with `strict_setup = scratch.join(READY_FILE).exists()`. The other scenarios' checks are unchanged.

**Malformed entries.** Malformed `batch_update` keys keep the existing skip semantics, which tolerates a torn journal tail. Verify `parse_journal`'s tail handling; see §8.

**Tests** (unit tests in `harness.rs`'s `#[cfg(test)] mod tests`, which reach private items; no new public API):

1. `sqlite_batch_clean_run_passes_invariant` (the deterministic repro)
   - Run `crate::child::run_child(tmp, 7, 3, Scenario::SqliteBatch, false)` in-process with no kill.
   - Then call `recover_and_verify` and assert `Ok`.
   - Also assert all leaves have `visit_count == 3` and the root `visit_count == 0`.
   - Written first against the current `recover_and_verify(path, seed)` signature, it must fail on `origin/main` with `SQLite batch atomicity violated ... 256/257`.
2. `torn_journaled_batch_is_detected`
   - Clean run with ops=2.
   - Open `MetaDb` and `update_nodes` only leaves `1..=128` with marker `M` to get `T`.
   - Append `batch_update` `M@T` with the child's journal writer.
   - Assert `check_journaled_batches` errors (128 of 256), and that `recover_and_verify` errors.
3. `torn_unjournaled_batch_is_detected`
   - Same corruption without a journal entry.
   - Assert `check_leaf_uniformity` errors, and that `recover_and_verify` errors.
   - This proves the never-acked torn case.
4. `lost_acked_batch_is_detected`
   - Clean run, then append a fabricated ack `M@(T_last+1000)`.
   - Assert the durability error.
5. `root_stamp_is_detected`
   - `update_nodes` on `[root]` alone, journaled.
   - Assert the scoped check errors.

These use the public `MetaDb::update_nodes` to produce exactly the "subset of a batch's rows carry the marker" state, so no raw SQL and no new dependency is needed. If the child's `Journal` is not reachable from `harness.rs`, make it `pub(crate)`.

Note: the binary re-declares the same modules, so these unit tests run in both the lib and bin test targets. That doubles about 8 s, which is acceptable.

### B. Repro hints: name the scenario and make the seed correct

Verified gap: `run_cycles` derives `cycle_seed = StdRng(opts.seed).gen()`. Printing `--seed {cycle_seed} --cycles 1` therefore replays a **different** cycle in all three hints (invariant, matrix, full-stack). The invariant and matrix hints also omit `--scenario`, and none include `--ops-per-cycle`.

The fix is minimal and confined to the harness:

- **`RunOptions.cycle_seed: Option<u64>`.** When it is `Some(s)`, `run_cycles` runs exactly one cycle with seed `s` in the main loop (or the full-stack loop) and ignores `cycles` and `seed`.
- **New CLI flag.** `run --cycle-seed <u64>`.
- **`fn cycle_seeds(opts: &RunOptions) -> Vec<u64>`.** Used by both loops, so the hint and the replay share one derivation.
- **`fn repro_command(scenario: Scenario, cycle_seed: u64, ops: u64, failpoint: Option<&str>) -> String`.** It yields:
  - `cargo run -p snapstore-crash --features failpoints -- run --scenario <name> --cycle-seed <s> --ops-per-cycle <n> --matrix-passes 0 [--failpoint <fp>]`
  - For full-stack, it omits `--features failpoints`.
- **`Scenario::as_str()`.** Shared by `spawn_child` and `repro_command`, replacing the inline match.
- **All three hints** call `repro_command`.

Unit tests:
- `repro_command_names_scenario`: every scenario, with and without a failpoint.
- `repro_seed_replays_failing_cycle`: for `opts{seed:42,cycles:5}`, the 4th entry of `cycle_seeds` equals `cycle_seeds(opts{cycle_seed:Some(that)})[0]`.

Manual gate: paste the printed command and confirm it parses and runs.

`RunOptions` gains fields, so the integration test struct literals switch to `..Default::default()`. Backward compatibility is not required.

### C. Ready-gated kill timer and real child in tests

**Ready gate.**
- `spawn_child` returns `std::process::Child` instead of a pid. Child stderr goes to `scratch/child.stderr`.
- The kill becomes `child.kill()` + `child.wait()`. That is SIGKILL on Unix, and it removes the non-Linux `unsafe libc::kill`.
- New `fn wait_for_ready(child: &mut Child, ready: &Path, timeout: Duration) -> Result<Duration, String>`:
  - polls every 2 ms for the file and checks `child.try_wait()`;
  - early exit → `Err("harness: child exited before ready (status …); stderr tail: …")`;
  - timeout → kill, then `Err("harness: child did not signal ready within 60s …")`.
  - `READY_TIMEOUT = 60 s`. The slowest known setup is about 1.6 s in debug.
- **Gate rule:** `gated = scenario == SqliteBatch && failpoint.is_none()`.
  - Default scenario and every failpoint/matrix cycle stay timed from spawn, exactly as today. The default loop's early kills (during store open or first ingest) are valuable coverage, and the 1000-cycle plus matrix timing stays unchanged.
  - Failpoint cycles crash on the failpoint itself.
- **Seeded reproducibility.** The delay value is the same draw from the same RNG. Only the reference point moves to "ready observed".
- **Pre-kill check (gated cycles):** `try_wait()` decides the outcome.
  - Child already exited: it counts as completed-before-kill, and a non-zero status is a harness error (an unexpected panic).
  - Ungated cycles keep today's tolerance of child panics.

**Coverage evidence.**
- `run_one_cycle` returns `CycleOutcome { leaked, acked_batches, killed_while_running }`.
- `Summary` gains `batch_killed_after_ack` (gated cycles killed while running with `acked_batches >= 1`) and `batch_completed_before_kill`.
- The DONE line prints both. When a sqlite-batch run of 10 or more cycles has `batch_killed_after_ack == 0`, a `WARNING` line is printed.

**Integration-test vacuity.**
- `spawn_child` uses `current_exe()`. In `tests/harness.rs` that is the libtest runner, which treats `child --dir …` as a filter plus an unknown flag and exits. So `sqlite_batch_10_cycles` and `randomized_kill_cycles_5` very likely never ran a child, which explains why PR CI never saw 256/257 (assumption, verify in P0).
- Add `RunOptions.child_exe: Option<PathBuf>`, defaulting to `current_exe()`. Every `run_cycles` integration test sets `child_exe: Some(env!("CARGO_BIN_EXE_snapstore-crash").into())`. Cargo builds that binary with the same features as the test.
- Once gated, a vacuous child would now fail fast ("exited before ready") instead of silently passing.

**Tests:**
- `sqlite_batch_10_cycles`:
  - `ops_per_cycle: 1024`, so the child is always still batching when the ≤250 ms post-ready kill lands;
  - `assert invariant_failures == 0`;
  - `assert summary.batch_killed_after_ack >= 1`, printing the distribution.
- New `ready_gate_reports_early_exit`: `child_exe` set to a binary that exits immediately, e.g. the test binary itself; assert a single cycle fails with a message containing `before ready`. This is cheap.
- `randomized_kill_cycles_5` and `failpoint_matrix_one_pass` get `child_exe` and now run real children.

**Nightly change.** In `.github/workflows/nightly.yaml` line 34, add `--ops-per-cycle 1024`. With the CLI default of 64, a fast host may finish all batches before a 250 ms kill.

**Timings.** These are estimates; P3 must measure them and record the numbers in `evidence/timings.md`.

| Run | Today | After | Budget (acceptance) |
|---|---|---|---|
| PR `sqlite_batch_10_cycles` (×2: workspace + failpoints) | ~vacuous | 10 × (setup 0.3–1.6 s + ≤0.25 s + recovery ~0.2 s) ≈ 8–20 s each | ≤ 60 s each, debug |
| PR crash-smoke (default, 25 + 1 matrix pass) | unchanged | unchanged (ungated) | ±10% of baseline |
| PR `randomized_kill_cycles_5` + matrix one pass with real child | ~vacuous | ≈ 5–10 s | ≤ 30 s |
| Nightly 1000-cycle default + 50 matrix passes | ~6 min ref | unchanged | unchanged |
| Nightly 200 sqlite-batch | partial | 200 × ~0.8–2.2 s ≈ 3–8 min | ≤ 15 min hosted (job budget 120) |

### D. Deterministic GC R2 coverage

**Why the hook alone is not enough.** At normal `AfterUnlink`, the index already points to the new pack, so an ordinary `get_batch` never retries. The retry path needs a lookup that happened before the repoint, followed by an open after the unlink.

**Pagestore entry point.** Add to `PageStore`, gated exactly like the counter:

```rust
#[cfg(any(test, feature = "gc-test-hooks"))]
#[doc(hidden)]
pub fn read_via_stale_loc_for_gc_test(&self, hash: &PageHash, stale: PageLoc)
    -> Result<Option<bytes::Bytes>, StoreError> {
    self.read_sealed_with_retry(0, hash, stale)
}
```

- **Why it is justified.** The server integration test must reach a private pagestore method across a crate boundary. It is compiled out of feature-off builds and follows the `GC_READ_RETRIES` / `GcHooks::with_callback` precedent. It runs the **real** retry function, entered exactly as `get_batch`'s `Err(_)` branch enters it. No production path changes.
- **Pagestore unit test `stale_loc_read_takes_retry_path`:**
  - ingest one page, `rotate_active`, capture `pack_entries(P)`;
  - `delete_pack(P)` + `remove_if_in_pack` → helper returns `Ok(None)`;
  - a second page with the index left stale and its pack deleted → `Err(NotFound)`;
  - assert the counter delta is ≥ 2. The counter is monotone, so concurrency can only add to it.

**`gc_model` exerciser.** In `crates/snapstore-server/tests/gc_model/mod.rs`, replace `exercise_r2_retry(max_cycles)` with:

```rust
pub struct R2Evidence { pub stale_reads: u64, pub counter_delta: u64, pub gc_cycles: u32 }
pub fn exercise_r2_retry_deterministic(force_stale_read: bool) -> Result<R2Evidence, String>
```

Setup:
- `TapeExec`, `CommitFull` 48 fresh pages (same as today), `reff`;
- an expected-bytes map of hash → page bytes from model content (as `put_with_retry` does).

Hooks via `GcHooks::with_callback`:
- **`BeforeFinalize(p)`.** Capture `pages().pack_entries(p)` filtered to live hashes. The index still points into `p` at this point.
- **`AfterUnlink(p)`.**
  - Assert preconditions: `pack_entries(p)` is empty and `p ∉ sealed_pack_ids()`. Together these prove that the first open of each captured location must fail with NotFound, which is a local proof independent of the global counter.
  - If forcing, call the helper for up to 4 captured `(h, loc)` and require `Some(bytes) == expected[h]`. This is a byte-verified read. Count `stale_reads`.
  - In both modes, also run an ordinary `verify_ref`.
- Callback errors go into an `Arc<Mutex<Option<String>>>` and are returned after the cycle.

Run `run_gc_cycle(aggressive_opts)` up to 8 times, until one `AfterUnlink` has seen a non-empty capture. Otherwise return `Err("GC never relocated a live page; exerciser setup invalid")`.

**Asserts in `gc_properties.rs`** (both kept):
- The deep test falls back to `exercise_r2_retry_deterministic(true)?.counter_delta`, and keeps `assert!(retries > 0, "deep run … never exercised the R2 read-retry path")`.
- `r2_retry_path_exercised` asserts `ev.stale_reads > 0` and keeps `assert!(ev.counter_delta > 0, "R2 read-retry path was never taken")`. This assert can no longer fail spuriously: our own increments guarantee it.

**Negative proof (cheap and isolated).** The counter is process-global and `gc_properties` tests run in parallel, so an exact-zero assert there would be flaky. Instead:
- Add a new target `crates/snapstore-server/tests/gc_r2_retry.rs` with `[[test]] required-features = ["gc-test-hooks"]` and `#[allow(dead_code)] mod gc_model;`.
- It holds **one** `#[test]`. It first runs `(false)` and asserts `counter_delta == 0`: hooks fire and ordinary reads happen at `AfterUnlink`, but there is no retry. Then it runs `(true)` and asserts `counter_delta == stale_reads > 0`.
- A separate process with a single test gives exact attribution.
- Wire it in `ci.yaml` line 60: `--test gc_properties --test gc_r2_retry`. The clippy line 58 `--tests` already covers it.

`negative_proof_unlink_before_repoint` is untouched and must still pass.

## 4. Change points

| File | Change |
|---|---|
| `crates/snapstore-crash/src/child.rs` | constants; `Scenario::as_str`; root excluded; setup `expect`; ready file |
| `crates/snapstore-crash/src/harness.rs` | `RunOptions.{cycle_seed, child_exe}`; `Summary` counters; `cycle_seeds`; `repro_command`; `spawn_child→Child`; `wait_for_ready`; `CycleOutcome`; `recover_and_verify(.., scenario)`; batch check fns; unit tests |
| `crates/snapstore-crash/src/main.rs` | `--cycle-seed`; DONE line counters |
| `crates/snapstore-crash/tests/harness.rs` | `..Default::default()`, `child_exe`, new asserts, early-exit test |
| `crates/snapstore-pagestore/src/ingest.rs` | gated `read_via_stale_loc_for_gc_test` + unit test |
| `crates/snapstore-server/tests/gc_model/mod.rs` | deterministic exerciser replaces racing one |
| `crates/snapstore-server/tests/gc_properties.rs` | use deterministic exerciser |
| `crates/snapstore-server/tests/gc_r2_retry.rs`, `crates/snapstore-server/Cargo.toml` | new isolated negative-proof target |
| `.github/workflows/ci.yaml`, `nightly.yaml` | add `--test gc_r2_retry`; batch `--ops-per-cycle 1024` |

## 5. Dependency-ordered packages

Each package is red→green inside one commit, with the red evidence captured. A failing test is not committed alone, so bisect stays clean. Commit with `git -c user.name="Matt Spurlin" -c user.email=<operator-provided email> commit -m …`. Never push.

**P0. Probe workspace and baseline (no commit; evidence files under `.agents/plans/nightly-crash-harness-fix/evidence/`, repo-relative, no hostnames or paths).**
- Build the probe (§7).
- Confirm control-plane is at pin `ca9ee904…`; if it is unavailable, the plan is **Blocked**.
- Baseline on unmodified HEAD:
  - full CI gates;
  - `run --scenario sqlite-batch --cycles 20 --seed 1 --matrix-passes 0`, expecting about 30% failures with `256/257`;
  - crash-smoke wall time; `sqlite_batch_10_cycles` wall time.
- Confirm the integration-test child vacuity: read `crates/snapstore-crash/Cargo.toml` for `harness = false` and bin name, and run one cycle with `RUST_LOG`/stderr unredirected, or temporarily print journal length in a throwaway probe copy.

**P1. Batch invariant (commit `crash: scope sqlite-batch invariant to the batch row set`).**
- Write test 1 against the old signature and run it: red with `256/257`. Save the output.
- Implement §3.A and add tests 2–5.
- Acceptance:
  - test 1 is green;
  - tests 2–5 are green, and each asserts its specific error text;
  - the `sqlite-batch --cycles 20` CLI run has 0 invariant failures.

**P2. Repro hints (commit `crash: repro commands name scenario and exact cycle seed`).**
- Implement §3.B and its unit tests.
- Force one failure: in a throwaway probe-only edit, or with test 2's state, check that the printed command includes `--scenario sqlite-batch --cycle-seed`.
- Acceptance: the hint for all three paths names the scenario, and the seed-replay test passes.

**P3. Ready gate and real child (commit `crash: start kill timer at child ready; run real child in tests`).**
- Implement §3.C and update `nightly.yaml`.
- Acceptance:
  - `sqlite_batch_10_cycles` green with `batch_killed_after_ack >= 1` (print the distribution);
  - the early-exit test passes;
  - `run --scenario sqlite-batch --cycles 50 --seed 3 --matrix-passes 0 --ops-per-cycle 1024` reports 0 failures and `batch_killed_after_ack >= 40`;
  - crash-smoke time is within 10% of baseline;
  - timings are recorded.

**P4. GC deterministic R2 (commit `gc tests: deterministic R2 retry coverage via GcHooks`).** Independent of P1–P3.
- Show red first: run `r2_retry_path_exercised` with the old exerciser capped at 1 cycle in a probe-only edit to demonstrate the luck dependence. This is optional evidence.
- Implement §3.D.
- Acceptance:
  - pagestore unit test green;
  - `r2_retry_path_exercised` green on 20 consecutive runs;
  - `gc_r2_retry` green (delta 0, then delta == stale_reads);
  - `negative_proof_unlink_before_repoint` still green;
  - `GC_PROP_CASES=1000` deep run reports `retries > 0`.

## 6. Failure modes, compatibility, risks, rollback

**Failure modes and compatibility.**
- **Harness errors.** Ready timeout, early exit, and unexpected panics are counted as invariant failures with a `harness:` prefix, a stderr tail, and a repro. They fail loudly rather than vacuously.
- **Compatibility.** No product code, schema, or on-disk changes. `RunOptions` and the CLI gain fields and flags (backward compatibility is not required). Feature-off builds of pagestore are byte-identical in behavior.

**Risks.**
1. **Batch latency on hosts where batches are slow (over 250 ms in debug).** `batch_killed_after_ack` could approach 0; see §8. The test asserts ≥1 out of 10, and the DONE line plus WARNING make it visible.
2. **Exposed real defects.** Real-child integration tests may reveal genuine matrix or default failures that were previously hidden. Triage them; product bugs go out of scope as new beans, which the operator files.
3. **`aggressive_opts` might not relocate fully-live packs** (evidence gap). The exerciser then errors clearly. The fallback setup is `CommitFull` A (24) + `CommitFull` B (24) sharing packs, then reap A, so live B records are copied.
4. **Dead code from the second `mod gc_model` include.** Mitigated with `#[allow(dead_code)]`.
5. **The scoped check relies on `update_nodes` returning the same counter it stamps.** Test 1 verifies this (`T` must match the rows).

**Rollback.** Each package is one commit and can be reverted independently. P4 touches no crash code. Reverting P3 alone restores spawn-timed kills; the P1 verifier stays correct. Reverting P1 reintroduces the false 256/257.

## 7. Commands

```sh
export PATH=$HOME/.cargo/bin:$HOME/.local/bin:$PATH
WORK=$(mktemp -d); export CARGO_TARGET_DIR="$WORK/target"
# CONTROL_PLANE_SRC = operator's local control-plane clone (not recorded in artifacts)
git -C "$CONTROL_PLANE_SRC" cat-file -e ca9ee9048d7fca8eec5fe512011b011128e2b0c3^{commit}
git clone --quiet --shared --no-checkout "$CONTROL_PLANE_SRC" "$WORK/control-plane"
git -C "$WORK/control-plane" checkout --quiet --detach ca9ee9048d7fca8eec5fe512011b011128e2b0c3
sync_probe() { rsync -a --delete --exclude target --exclude .git ./ "$WORK/repo/"; }
sync_probe && cd "$WORK/repo"
```

**Per-package gates.** Run all of them at P4 end. P1–P3 may skip the server lines; P4 may skip the crash runs.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p snapstore-crash -p snapstore-store -p snapstore-pagestore -p snapstore-meta --all-targets --features failpoints -- -D warnings
cargo clippy -p snapstore-server --tests --features snapstore-server/gc-test-hooks -- -D warnings
cargo clippy -p snapstore-pagestore --all-targets --features gc-test-hooks -- -D warnings
cargo build --workspace && cargo test --workspace
cargo test -p snapstore-store -p snapstore-crash -p snapstore-meta --features failpoints
GC_PROP_CASES=500 cargo test -p snapstore-server --test gc_properties --test gc_r2_retry --features snapstore-server/gc-test-hooks
cargo test -p snapstore-crash --features failpoints sqlite_batch -- --nocapture
cargo run -p snapstore-crash --features failpoints -- run --cycles 25 --seed 42 --matrix-passes 1          # crash-smoke, time it
cargo run -p snapstore-crash --features failpoints -- run --cycles 50 --seed 1 --matrix-passes 2
cargo run -p snapstore-crash --features failpoints -- run --scenario sqlite-batch --cycles 50 --seed 1 --matrix-passes 0 --ops-per-cycle 1024
for i in $(seq 20); do cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks r2_retry_path_exercised -q || break; done
# P4 final, run in background (~13 min est. at 6.5 min/500):
GC_PROP_CASES=1000 GC_PROP_SEED=20261212 cargo test -p snapstore-server --test gc_properties --features snapstore-server/gc-test-hooks prop_gc_safety_r1_completeness_and_read_r2 -- --nocapture
```

**P1 red evidence (before the fix):**

```sh
cargo test -p snapstore-crash --lib sqlite_batch_clean_run_passes_invariant
```

Expect a FAIL containing `256/257`.

## 8. Tradeoff, rejected alternative, uncertain fact

**Main tradeoff.** The design buys determinism by **synthesizing** interleavings instead of observing them:
- an in-process clean run as the verifier oracle;
- an exact stale-location replay for R2.

The cost is one feature-gated pagestore method. The real-crash loop remains as the randomized layer, now with measured coverage. The R2 replay enters `read_sealed_with_retry` directly rather than through `get_batch`'s lookup and partition code. That entry is the exact `Err(_)` branch call, so the retry logic under test is the real one.

**Rejected alternative: a feature-gated "pause after index lookup" hook inside `get_batch`.** A reader thread would block between lookup and pack open, GC would run to `AfterUnlink`, and the hook would release the reader. That exercises the full read path, but it has three problems:
- it inserts a hook into the hottest production read function, which is cfg'd but still an edit to the production body;
- it needs a process-global callback that every concurrent `gc_properties` test's reads would hit, risking deadlock or cross-test interference unless thread-scoped;
- it adds cross-thread barrier choreography.

The stale-location replay gets the same guarantee with no change to any production function body.

**Uncertain fact that would change the recommendation: per-batch `update_nodes` latency in debug on the slowest host.**
- If a 256-row batch plus journal O_SYNC typically takes more than about 200 ms, the post-ready `2..250` ms window would rarely include an acked batch. In that case I would keep the seeded draw but widen the gated range to `2..(250 + k·first_batch_ms)`, using a `first_batch_ms` measured once per run, or gate on "ready + first ack observed in journal".
- P0/P3 measurements decide this.
- Secondary evidence gaps to verify in P0:
  - `aggressive_opts` relocating fully-live packs;
  - `parse_journal` torn-tail handling;
  - `[[bin]]` name and `harness` settings;
  - `MetaDb` drop flushing before in-process verify;
  - `update_nodes_impl` returning the stamped counter and applying `visit_count_delta`.

**Open questions for Matt:** none blocking. One optional decision, which I recommend: changing the nightly batch step to `--ops-per-cycle 1024`. Without it, coverage still exists but depends on host speed.
